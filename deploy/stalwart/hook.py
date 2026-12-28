"""Stalwart MTA hook. Only the loopback SMTP service can submit decisions."""
from http.client import HTTPConnection
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import sys

from policy import PUBLIC, Denied, Route, connect, event, plan, scanner_ready
from delivery import deliver, Unconfirmed
from mail_hook import extract_email_info, save_mail_record, finish_smtp_record


def scan(ctx, sender, recipients, raw, login):
    # A Stalwart DATA hook receives the original message, before milter header
    # edits are applied. Obtain the verdict before releasing a recipient or copy.
    if not scanner_ready():
        raise RuntimeError('Antivirus temporarily unavailable')
    client = ctx['client']
    connection = HTTPConnection('scan', 11333, timeout=42)
    try:
        connection.putrequest('POST', '/checkv2')
        connection.putheader('Content-Length', str(len(raw)))
        connection.putheader('Content-Type', 'application/octet-stream')
        connection.putheader('IP', client['ip'])
        for header, value in (('Helo', client.get('helo')), ('Hostname', client.get('ptr')),
                              ('From', sender or '<>'), ('User', login)):
            if value:
                connection.putheader(header, value.encode('utf-8'))
        for recipient in recipients:
            connection.putheader('Rcpt', recipient.encode('utf-8'))
        connection.endheaders(raw)
        response = connection.getresponse()
        if response.status != 200:
            raise RuntimeError('Scanner unavailable')
        verdict = json.load(response)
    finally:
        connection.close()
    action = verdict['action']
    symbols = verdict.get('symbols', {})
    if action in ('soft reject', 'greylist') or 'CLAM_VIRUS_FAIL' in symbols:
        raise RuntimeError('Scanner deferred delivery')
    if action == 'reject' or 'CLAM_VIRUS' in symbols:
        return 'reject'
    if action in ('add header', 'rewrite subject', 'quarantine'):
        return 'hold'
    if action != 'no action':
        raise RuntimeError('Unknown scanner action')
    return 'accept'


def decide(data):
    ctx = data['context']
    login = (ctx.get('sasl') or {}).get('login')
    incoming = ctx['server']['port'] == 25
    if not incoming and (not login or ctx['server']['port'] != 587):
        raise Denied('请使用本域账号登录')
    env = data['envelope']
    sender = env['from']['address']
    recipients = list(dict.fromkeys(dest['address'] for dest in env['to']))
    if not recipients:
        raise Denied('缺少收件人')
    rcpt = ctx['stage'] == 'rcpt'
    checked = {}
    with connect() as db, db.cursor() as cursor:
        for dest in (recipients[-1:] if rcpt else recipients):
            try:
                checked[dest] = plan(cursor, sender, dest, incoming=incoming, login=login, include_reviews=not rcpt)
            except Denied as exc:
                if login:
                    event(cursor, sender, dest, str(exc))
                    db.commit()
                raise
    if rcpt:
        return {'action': 'accept'}
    if ctx['stage'] != 'data':
        raise Denied('无效的投递阶段')

    message = data['message']
    header = ''.join(k + ':' + v for k, v in message['headers'])
    raw = (header + '\r\n' + message['contents']).encode('utf-8')
    if PUBLIC:
        try:
            verdict = scan(ctx, sender, recipients, raw, login)
        except Exception as exc:
            print('Scanner deferred delivery:', type(exc).__name__, file=sys.stderr, flush=True)
            return {'action': 'reject', 'response': {'status': 451, 'enhanced_status': '4.7.1',
                                                     'message': 'Temporary scanning failure'}}
        if verdict == 'reject':
            return {'action': 'reject', 'response': {'status': 554, 'enhanced_status': '5.7.1',
                                                     'message': 'Message rejected by scanning policy'}}
        if verdict == 'hold':
            raw = b'X-Spam: Yes\r\n' + raw
    info = extract_email_info(raw)
    info['发件人'] = sender
    # An address added to a DATA hook does not necessarily have a resolved
    # local account. Let the SMTP server resolve the complete final envelope in
    # a single private transaction whenever a recipient was expanded or held.
    final = Route()
    ready = []
    for dest, route in checked.items():
        info['收件人'] = dest
        record, held, _ = save_mail_record(info, direction='接收' if incoming else '发送',
                                       raw_email=raw, route=route, awaiting_smtp=True)
        if held:
            continue
        ready.append(record)
        for target in route.recipients:
            if target not in final.recipients:
                final.recipients.append(target)
        final.external |= route.external
        final.visible.update(route.visible)
        final.copies.update(route.copies)
    if not ready:
        return {'action': 'discard'}
    reroute = set(recipients) != set(final.recipients) or final.copies or final.external
    if reroute:
        try:
            deliver(sender, final, raw, ready[0])
        except Unconfirmed:
            for n in ready:
                finish_smtp_record(n, '未收到队列确认，请人工核对')
            return {'action': 'discard'}
        except Exception as err:
            for n in ready:
                finish_smtp_record(n, type(err).__name__)
            raise
    for n in ready:
        finish_smtp_record(n)
    return {'action': 'discard' if reroute else 'accept'}


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_POST(self):
        if self.path != '/check':
            return self.send_error(404)
        try:
            self.connection.settimeout(30)
            count = int(self.headers.get('Content-Length', 0))
            if not 0 < count <= 115_343_360:
                return self.send_error(413)
            result = decide(json.loads(self.rfile.read(count)))
        except Denied:
            result = {'action': 'reject', 'response': {'status': 550, 'enhanced_status': '5.7.1',
                                                       'message': 'Delivery prohibited by policy'}}
        except Exception as exc:
            print('Stalwart policy failure:', type(exc).__name__, file=sys.stderr, flush=True)
            return self.send_error(503)
        body = json.dumps(result).encode()
        self.send_response(200)
        self.send_header('Content-Type', 'application/json')
        self.send_header('Content-Length', str(len(body)))
        self.end_headers()
        self.wfile.write(body)


class PolicyHTTP(ThreadingHTTPServer):
    def __init__(self):
        super().__init__(('127.0.0.1', 18081), Handler)
