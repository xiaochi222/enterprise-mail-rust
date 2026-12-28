"""One-command deployment of a dedicated Internet MX with DNS and TLS checks."""
import argparse
import ipaddress
import os
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('domain', help='Hosted domain, e.g. example.org')
    parser.add_argument('ip', type=ipaddress.IPv4Address, help='Public sending and receiving IPv4')
    parser.add_argument('tls', type=Path, help='Dedicated directory with fullchain.pem and privkey.pem')
    parser.add_argument('--host', help='MX hostname, default mail.<domain>')
    parser.add_argument('--bind', type=ipaddress.IPv4Address, help='Specific local IPv4 if behind a NAT')
    parser.add_argument('--sender', help='Create this local part with permission to send externally on a NEW installation')
    parser.add_argument('--prepare', action='store_true', help='Prepare keys and print DNS only. Publish no SMTP port.')
    parser.add_argument('--engine', choices=['postfix', 'stalwart'], default='postfix')
    parser.add_argument('--project', help='Dedicated deployment name, defaults to a new project per engine')
    parser.add_argument('--admin-port', type=int, default=24183)
    parser.add_argument('--webmail-port', type=int, default=28098)
    args = parser.parse_args()
    native = args.engine == 'stalwart'
    if not args.project:
        args.project = 'enterprise-mail-public-stalwart' if native else 'enterprise-mail-public'
    domain = args.domain.lower().rstrip('.')
    host = (args.host or 'mail.' + domain).lower().rstrip('.')
    bind = args.bind or args.ip
    if not re.fullmatch(r'[a-z0-9][a-z0-9_-]{0,53}', args.project):
        parser.error('Invalid Compose project name.')
    if not (args.ip.is_global and not args.ip.is_multicast):
        parser.error('Use your real public IPv4. For private LAN mail, use compose.lan.yml.')
    if bind.is_unspecified or bind.is_multicast or bind.is_loopback or bind.is_link_local:
        parser.error('Bind port 25 to a specific server interface.')
    if (len(host) > 253 or not host.endswith('.' + domain) or '.' not in domain or
            not all(re.fullmatch('[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?', s) for s in host.split('.'))):
        parser.error('Invalid domain or mail host. Use lowercase ASCII or punycode.')
    if args.sender and (not re.fullmatch('[a-z0-9][a-z0-9_.-]{0,63}', args.sender) or
                        args.sender.endswith('.') or '..' in args.sender):
        parser.error('Pass only the lowercase local part, e.g. --sender postmaster')
    if not (0 < args.admin_port <= 65535 and 0 < args.webmail_port <= 65535 and
            args.admin_port != args.webmail_port):
        parser.error('Choose two distinct TCP ports.')
    tls = args.tls.resolve()
    if not tls.is_dir() or any(c in tls.as_posix() for c in "'$\n\r"):
        parser.error('Use an existing dedicated TLS directory without quotes, newlines or dollar signs.')
    for f in ('fullchain.pem', 'privkey.pem'):
        if not args.prepare and (not (tls / f).is_file() or not (tls / f).resolve().is_relative_to(tls)):
            parser.error(f'Copy {f} into the TLS directory, including the full certificate chain.')
    values = dict(RUST_MAIL_PROJECT=args.project, MAIL_DOMAIN=domain, MAIL_FQDN=host,
                  MAIL_PUBLIC_IP=str(args.ip), MAIL_BIND_IP=str(bind), MAIL_TLS_DIR=tls.as_posix(),
                  MAIL_INITIAL_SENDER=f'{args.sender}@{domain}' if args.sender else '',
                  RUST_MAIL_PORT=str(args.admin_port), RUST_WEBMAIL_PORT=str(args.webmail_port))
    if native:
        values.update(RUST_NATIVE_PROJECT=args.project, STALWART_DOMAIN=domain,
                      RUST_NATIVE_PORT=str(args.admin_port), RUST_NATIVE_WEBMAIL_PORT=str(args.webmail_port))
    cfg = ROOT / '.local' / (args.project + '.env')
    cfg.parent.mkdir(mode=0o700, exist_ok=True)
    settings = ''.join(f"{k}='{v}'\n" for k, v in values.items())
    if not cfg.exists():
        for cmd in (['docker', 'ps', '-aq'], ['docker', 'volume', 'ls', '-q']):
            used = subprocess.check_output([*cmd, '--filter', f'label=com.docker.compose.project={args.project}'])
            if used.strip():
                parser.error('This project already has data. Restore its matching .local file or use a new --project.')
    if cfg.exists() and cfg.read_text(encoding='utf-8') != settings:
        parser.error(f'Parameters differ from {cfg.name}. Check the original project, IP and domain first.')
    cfg.write_text(settings, encoding='utf-8')
    files = ['-f', 'compose.yml']
    if native:
        files += ['-f', 'compose.stalwart.yml']
    files += ['-f', 'compose.public.yml']
    base = ['docker', 'compose', '-p', args.project, '--env-file', str(cfg), *files]

    def dc(*cmd):
        subprocess.run([*base, *cmd], cwd=ROOT, env=dict(os.environ, **values), check=True)

    dc('config', '--quiet')
    dc('build', 'api', 'postgres', 'mailserver', 'scan')
    dc('up', '-d', '--no-build', '--wait', '--wait-timeout', '240', 'api')
    # Compose run does not publish service ports. Check externally managed
    # prerequisites first, without opening a listener or sending a message.
    probe = ('run', '--rm', '--no-deps', '-T', '--entrypoint')
    if args.prepare:
        dc(*probe, 'python3', 'mailserver', '/opt/mail/verify_dns.py', '--print')
        print('Publish these DNS records, then repeat without --prepare.')
        return
    dc(*probe, '/bin/sh', 'mailserver', '/opt/mail/verify-tls.sh')
    dc(*probe, 'python3', 'mailserver', '/opt/mail/verify_dns.py')
    if native:
        # A fresh container imports a renewed chain before starting its listeners.
        dc('up', '-d', '--no-build', '--wait', '--wait-timeout', '520', 'scan')
        dc('up', '-d', '--no-deps', '--no-build', '--force-recreate', '--wait', '--wait-timeout', '220', 'mailserver')
    dc('up', '-d', '--no-build', '--wait', '--wait-timeout', '520')
    if not native:
        dc('exec', '-T', 'mailserver', 'postfix', 'reload')
    print(f'SMTP {bind}:25 · admin http://127.0.0.1:{args.admin_port} · Webmail http://127.0.0.1:{args.webmail_port}')
    prefix = f'docker compose -p {args.project} --env-file .local/{cfg.name} ' + ' '.join(files)
    print(f'Initial admin password: {prefix} exec -T api cat /run/keys/admin')
    if args.sender:
        print(f'First-install mailbox {args.sender}@{domain}: {prefix} exec -T api cat /run/keys/first-mail')
    print('Change initial passwords. Verify inbound and outbound TCP/25 and delivery from an independent mailbox.')


if __name__ == '__main__':
    try:
        main()
    except subprocess.CalledProcessError as error:
        sys.exit(error.returncode)
