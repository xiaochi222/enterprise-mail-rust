"""Start Stalwart in a dedicated PostgreSQL-backed Compose project."""
import json
import os
from pathlib import Path
import pwd
import shutil
import signal
import socket
import ssl
import subprocess
import sys
import threading

import psycopg2

from provision import SERVER, configure


def health():
    if not Path('/run/mail-review/delivery.sock').is_socket():
        return 1
    ctx = ssl.create_default_context(cafile='/var/mail-ca/cert.pem')
    ports = (25, 587, 993, 995) if os.getenv('MAIL_PUBLIC') == '1' else (587, 993, 995)
    for port in ports:
        with socket.create_connection(('127.0.0.1', port), 2) as conn:
            if port in (587, 25):
                if not conn.recv(1024).startswith(b'220'):
                    return 1
            else:
                with ctx.wrap_socket(conn, server_hostname='mailserver') as session:
                    if not session.recv(1024).startswith((b'* OK', b'+OK')):
                        return 1
    return 0


def initialize():
    os.umask(0o077)
    user = pwd.getpwnam('stalwart')

    def own(name, mode):
        os.chown(name, user.pw_uid, user.pw_gid)
        os.chmod(name, mode)

    for name in ['/etc/stalwart', '/etc/mail-tls', '/var/lib/stalwart', '/run/mail-review',
                 '/var/spool/mail_audit', '/run/mail-policy']:
        Path(name).mkdir(parents=True, exist_ok=True)
        own(name, 0o700)
    hook = '/run/mail-hook-password'
    shutil.copyfile('/run/keys/hook', hook)
    own(hook, 0o400)
    credential = Path('/run/mail-store-password')
    router = Path('/run/keys/router').read_text().strip()
    if credential.is_symlink():
        raise RuntimeError('Invalid mail store credential path')
    credential.write_text(router)
    own(credential, 0o400)
    with psycopg2.connect(host='postgres', user='mailrouter', dbname='mail', password=router,
                          connect_timeout=5) as db, db.cursor() as cursor:
        cursor.execute('SELECT current_schema()')
        if cursor.fetchone()[0] != 'mailstore':
            raise RuntimeError('This database does not belong to the Stalwart project')
        cursor.execute('SELECT domain FROM public.mail_domains')
        domains = [domain for domain, in cursor.fetchall()]
    db.close()
    store = {'@type': 'PostgreSql', 'host': 'postgres', 'database': 'mail', 'authUsername': 'mailrouter',
             'authSecret': {'@type': 'File', 'filePath': str(credential)}, 'poolMaxConnections': 16}
    conf = Path(SERVER[-1])
    conf.write_text(json.dumps(store))
    own(conf, 0o600)

    cert, key = '/etc/mail-tls/cert.pem', '/etc/mail-tls/key.pem'
    if not Path(key).is_file() or not Path(cert).is_file() or subprocess.call(
            ['openssl', 'x509', '-in', cert, '-checkend', '86400', '-noout'], stdout=subprocess.DEVNULL):
        subprocess.run(['openssl', 'req', '-x509', '-newkey', 'rsa:3072', '-nodes', '-days', '365',
                        '-subj', '/CN=mailserver', '-addext', 'subjectAltName=DNS:mailserver,DNS:mail.local.test',
                        '-keyout', key, '-out', cert], check=True, stderr=subprocess.DEVNULL)
    own(cert, 0o644)
    own(key, 0o600)
    shutil.copyfile(cert, '/var/mail-ca/cert.pem')
    os.chmod('/var/mail-ca/cert.pem', 0o644)
    marker = Path('/run/mail-public')
    marker.unlink(missing_ok=True)
    if os.getenv('MAIL_PUBLIC') == '1':
        if os.getenv('MAIL_SCAN') != '1':
            raise RuntimeError('The public deployment requires a scanner')
        subprocess.run(['/bin/sh', '/opt/mail/verify-tls.sh'], check=True)
        for name in ['fullchain.pem', 'privkey.pem']:
            private = '/etc/mail-tls/' + name
            shutil.copyfile('/run/public-tls/' + name, private)
            own(private, 0o600)
        marker.touch(mode=0o644)
    os.environ['MAIL_LOG_FILE'] = '/run/mail-policy/debug.log'
    os.setgroups([])
    os.setgid(user.pw_gid)
    os.setuid(user.pw_uid)
    configure(os.environ['STALWART_DOMAIN'].lower(), domains)


def main():
    initialize()
    from delivery import QUEUE, Review, socketserver
    from hook import PolicyHTTP
    Path(QUEUE).unlink(missing_ok=True)
    with socketserver.ThreadingUnixStreamServer(QUEUE, Review) as review, PolicyHTTP() as policy:
        for server in (review, policy):
            threading.Thread(target=server.serve_forever, daemon=True).start()
        mail = subprocess.Popen(SERVER)
        signal.signal(signal.SIGTERM, lambda *_: mail.terminate())
        signal.signal(signal.SIGINT, lambda *_: mail.terminate())
        print('Stalwart protocol service · PostgreSQL · delivery policies ready')
        return mail.wait()


if __name__ == '__main__':
    sys.exit(health() if sys.argv[1:] == ['check'] else main())
