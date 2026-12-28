"""Configure the upstream Rust server using its documented JMAP management API."""
import base64
import json
import os
from pathlib import Path
import secrets
import subprocess
import time
import urllib.request

SERVER = ['/usr/local/bin/stalwart', '--config', '/etc/stalwart/config.json']
SINGLETONS = {'Authentication', 'SystemSettings', 'MtaStageAuth', 'MtaStageData', 'MtaStageRcpt'}


class Management:
    def __init__(self, auth):
        self.auth = 'Basic ' + base64.b64encode(auth.encode()).decode()
        self.http = urllib.request.build_opener(urllib.request.ProxyHandler({}))

    def call(self, name, method, args):
        body = {
            'using': ['urn:ietf:params:jmap:core', 'urn:stalwart:jmap'],
            'methodCalls': [['x:' + name + '/' + method, args, 'conf']],
        }
        req = urllib.request.Request('http://127.0.0.1:8080/jmap/', data=json.dumps(body).encode(),
                                     headers={'Content-Type': 'application/json', 'Authorization': self.auth})
        with self.http.open(req, timeout=12) as response:
            kind, result, _ = json.load(response)['methodResponses'][0]
        if kind == 'error' or result.get('notCreated') or result.get('notUpdated'):
            # Validation errors may contain private values. Log only field names.
            problem = next(iter((result.get('notCreated') or result.get('notUpdated') or {'err': result}).values()))
            fields = list(problem.get('properties', []))
            fields.extend(e.get('property') for e in problem.get('validationErrors', []))
            raise RuntimeError(f"{name}/{method} {problem.get('type')}: {fields}")
        return result

    def put(self, name, values, key=None):
        args = {'ids': ['singleton']} if name in SINGLETONS else {}
        existing = self.call(name, 'get', args)['list']
        obj = next((v for v in existing if not key or v.get(key) == values[key]), None)
        if not obj:
            return self.call(name, 'set', {'create': {'cfg': values}})['created']['cfg']['id']
        patch = {k: v for k, v in values.items() if k != '@type' and v != obj.get(k)}
        if patch:
            self.call(name, 'set', {'update': {obj['id']: patch}})
        return obj['id']

    def certificate(self, hostname, chain, key):
        values = {
            'certificate': {'@type': 'Text', 'value': Path('/etc/mail-tls', chain).read_text()},
            'privateKey': {'@type': 'Text', 'secret': Path('/etc/mail-tls', key).read_text()},
        }
        records = self.call('Certificate', 'get', {})['list']
        for cert in records:
            if hostname in cert.get('subjectAlternativeNames', {}):
                self.call('Certificate', 'set', {'update': {cert['id']: values}})
                return cert['id']
        return self.call('Certificate', 'set', {'create': {'cfg': values}})['created']['cfg']['id']

    def setup(self, primary, domains):
        directory = self.put('Directory', {
            '@type': 'Sql', 'description': 'Enterprise Mail PostgreSQL',
            'store': {'@type': 'Default'},
            'queryLogin': """SELECT address AS name, password_hash AS secret, address AS description,
                'individual' AS type FROM public.active_mailboxes WHERE address=lower($1)""",
            'queryRecipient': """SELECT address AS name, address AS description, 'individual' AS type
                FROM public.active_mailboxes WHERE address=lower($1)
                UNION SELECT destination, destination, 'individual' FROM public.mail_aliases
                WHERE address=lower($1) AND forward_enabled=1
                UNION SELECT destination, destination, 'individual' FROM public.mail_groups
                WHERE address=lower($1)""",
            'queryMemberOf': 'SELECT address FROM public.active_mailboxes WHERE address=$1 AND false',
            'queryEmailAliases': """SELECT address FROM public.mail_aliases
                WHERE destination=lower($1) AND send_enabled=1""",
        }, 'description')
        self.put('Authentication', {'directoryId': directory})
        ids = {}
        for domain in sorted(set(domains) | {primary}):
            ids[domain] = self.put('Domain', {
                'name': domain,
                'certificateManagement': {'@type': 'Manual'},
                'dkimManagement': {'@type': 'Manual'},
                'dnsManagement': {'@type': 'Manual'},
                'subAddressing': {'@type': 'Enabled'},
            }, 'name')
        public = os.getenv('MAIL_PUBLIC') == '1'
        hostname = os.environ['MAIL_FQDN'] if public else 'mail.' + primary
        cert = self.certificate('mailserver', 'cert.pem', 'key.pem')
        if public:
            cert = self.certificate(hostname, 'fullchain.pem', 'privkey.pem')
        self.put('SystemSettings', {'defaultHostname': hostname, 'defaultDomainId': ids[primary],
                                    'defaultCertificateId': cert})
        listeners = [('submission', 'smtp', 587, False), ('imaps', 'imap', 993, True),
                     ('pop3s', 'pop3', 995, True), ('approval', 'smtp', 10026, False)]
        if public:
            listeners.append(('smtp', 'smtp', 25, False))
        # The DATA hook now obtains the Rspamd verdict directly, including
        # quarantine decisions that are invisible in a hook's original headers.
        for obj in ('NetworkListener', 'MtaMilter'):
            records = self.call(obj, 'get', {})['list']
            obsolete = [x['id'] for x in records if (not public and x.get('name') == 'smtp')
                        or x.get('host') == 'scan']
            if obsolete:
                self.call(obj, 'set', {'destroy': obsolete})
        for name, protocol, port, implicit in listeners:
            host = '127.0.0.1' if name == 'approval' else '0.0.0.0'
            self.put('NetworkListener', {
                'name': name, 'protocol': protocol, 'bind': {f'{host}:{port}': True},
                'useTls': name != 'approval', 'implicitTls': implicit,
            }, 'name')
        self.put('MtaStageAuth', {'require': {'else': 'local_port == 587'}})
        relay = 'local_port == 10026 || (local_port == 587 && !is_empty(authenticated_as))' if public else 'false'
        self.put('MtaStageRcpt', {'allowRelaying': {'else': relay}})
        self.put('MtaStageData', {
            'enableSpamFilter': {'else': 'false'}, 'dkimSignDomain': {'else': 'false'},
            'maxMessageSize': {'else': '52428800'},
        })
        self.put('MtaHook', {
            'url': 'http://127.0.0.1:18081/check',
            'enable': {'else': 'local_port != 10026'},
            'stages': {'rcpt': True, 'data': True},
            'tempFailOnError': True, 'timeout': 95000,
        }, 'url')


def configure(primary, domains):
    # Recovery has no host port. The normal server inherits no temporary administrator.
    auth = 'admin:' + secrets.token_hex(32)
    manager = Management(auth)
    env = dict(os.environ, STALWART_RECOVERY_MODE='1', STALWART_RECOVERY_MODE_BIND='127.0.0.1',
               STALWART_RECOVERY_ADMIN=auth)
    proc = subprocess.Popen(SERVER, env=env)
    try:
        for _ in range(180):
            if proc.poll() is not None:
                raise RuntimeError('Stalwart could not open its private PostgreSQL schema')
            try:
                manager.call('Domain', 'get', {})
                break
            except OSError:
                time.sleep(0.5)
        else:
            raise RuntimeError('Stalwart management service did not start in time')
        manager.setup(primary, domains)
    finally:
        proc.terminate()
        proc.wait(timeout=30)
