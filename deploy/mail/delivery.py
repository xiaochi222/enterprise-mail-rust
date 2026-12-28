"""Final submission on loopback. Approval requests arrive on a private Unix socket."""
import json
import os
import re
import smtplib
import socketserver
import sys
from email import policy as email_policy
from email.parser import BytesHeaderParser
from email.utils import getaddresses
from pathlib import Path

from policy import Denied, connect, domain, event, plan

QUEUE = '/run/mail-review/delivery.sock'


class Unconfirmed(Exception):
    pass


def prepare(raw, sender, route):
    raw = re.sub(br'\r?\n', b'\r\n', raw)
    if not route.visible and not route.external:
        return raw
    msg = BytesHeaderParser(policy=email_policy.default).parsebytes(raw)
    if route.visible:
        current = {v.lower() for _, v in getaddresses(msg.get_all('Cc', []))}
        new = sorted(route.visible - current)
        if new:
            head, sep, body = raw.partition(b'\r\n\r\n')
            if not sep:
                raise Denied('邮件缺少正文分隔行')
            # Do not reserialize MIME content, especially signed attachments.
            lines = [b'Cc: ' + b',\r\n '.join(x.encode('ascii') for x in new)]
            old_cc = re.findall(br'(?im)^cc:[^\r\n]*(?:\r\n[ \t][^\r\n]*)*', head)
            if old_cc:
                addresses = [v.partition(b':')[2].strip() for v in old_cc]
                lines[0] += b',\r\n ' + b',\r\n '.join(addresses)
                head = re.sub(br'(?im)^cc:[^\r\n]*(?:\r\n[ \t][^\r\n]*)*(?:\r\n|$)', b'', head)
            raw = head.rstrip(b'\r\n') + b'\r\n' + lines[0] + sep + body
    if route.external:
        import dkim
        authors = getaddresses(msg.get_all('From', []))
        if len(authors) != 1 or authors[0][1].lower() != sender.lower():
            raise Denied('外发邮件的 From 必须与发件邮箱一致')
        name = domain(sender)
        if not re.fullmatch(r'[a-z0-9-]+(?:\.[a-z0-9-]+)+', name):
            raise Denied('无效的签名域名')
        key = Path('/etc/opendkim/keys') / name / 'default.private'
        signature = dkim.sign(raw, b'default', name.encode('ascii'), key.read_bytes(),
                              canonicalize=(b'relaxed', b'relaxed'), signature_algorithm=b'rsa-sha256')
        raw = signature + raw
    return raw


def deliver(sender, route, raw, record_id):
    payload = prepare(raw, sender, route)
    # One SMTP transaction, no DATA until every destination has been accepted.
    smtp = smtplib.SMTP('127.0.0.1', 10026, timeout=35)
    try:
        smtp.ehlo_or_helo_if_needed()
        code, reply = smtp.mail(sender)
        if not 200 <= code < 300:
            raise smtplib.SMTPResponseException(code, reply)
        for recipient in route.recipients:
            code, reply = smtp.rcpt(recipient)
            if not 200 <= code < 300:
                raise smtplib.SMTPResponseException(code, reply)
        try:
            code, reply = smtp.data(payload)
        except (smtplib.SMTPServerDisconnected, TimeoutError, OSError) as exc:
            raise Unconfirmed from exc
        if not 200 <= code < 300:
            raise smtplib.SMTPResponseException(code, reply)
    finally:
        smtp.close()
    if route.copies:
        try:
            with connect() as db, db.cursor() as cursor:
                event(cursor, sender, ','.join(sorted(route.copies)), '已检查本地抄送地址',
                      log_id=record_id, action='规则抄送入队', status='通过')
        except Exception as exc:
            # A bookkeeping failure must not resubmit mail already accepted.
            print('Failed to log policy copy', record_id, type(exc).__name__, file=sys.stderr)


def approval(log_id, raw):
    # The admin API reserves and commits one approval before contacting us.
    with connect() as db, db.cursor() as cursor:
        cursor.execute("""SELECT r.id,r.邮件方向,a.发件人,a.收件人
            FROM 邮件审计日志 a JOIN 邮件收发记录 r ON r.id::text=a.邮件id
            JOIN 待审核邮件 p ON p.邮件id=a.邮件id
            WHERE a.id=%s AND a.操作类型='放行投递中' AND p.审核状态 IN ('待审核','待处理')
            AND a.发件人=p.发件人 AND a.收件人=p.收件人""", (log_id,))
        record = cursor.fetchone()
        if not record:
            raise Denied('审核记录不存在或已经结束')
        record_id, direction, sender, recipient = record
        sender = '' if sender == '<>' else sender
        if ',' in recipient:
            raise Denied('审核仅允许每条记录对应一个信封收件人')
        route = plan(cursor, sender, recipient, direction == '接收', include_reviews=False)
        if route.restricted:
            raise Denied('当前邮箱黑白名单限制该邮件投递')
    deliver(sender, route, raw, record_id)


class Review(socketserver.StreamRequestHandler):
    timeout = 60

    def handle(self):
        try:
            log_id, size = json.loads(self.rfile.readline(256))
            if not (isinstance(log_id, int) and isinstance(size, int) and 0 < size <= 52_428_800):
                raise ValueError
            raw = self.rfile.read(size)
            if len(raw) != size:
                raise ValueError
            approval(log_id, raw)
            answer = 'OK'
        except Denied as exc:
            answer = 'DENIED ' + str(exc)[:180].replace('\n', ' ').replace('\r', ' ')
        except Unconfirmed:
            answer = 'UNKNOWN'
        except Exception as exc:
            print('Approval error:', type(exc).__name__, file=sys.stderr, flush=True)
            answer = 'ERROR'
        self.wfile.write((answer + '\n').encode())


if __name__ == '__main__':
    os.umask(0o077)
    Path(QUEUE).unlink(missing_ok=True)
    with socketserver.ThreadingUnixStreamServer(QUEUE, Review) as server:
        server.serve_forever()
