"""Print or check an MX zone using the same resolver as outbound SMTP."""
import ipaddress
import os
from pathlib import Path
import re
import sys

import dns.resolver


def lookup(name, kind):
    try:
        answers = dns.resolver.resolve(name.rstrip('.') + '.', kind, lifetime=7)
        if kind == 'TXT':
            return [b''.join(rr.strings).decode('ascii', errors='replace') for rr in answers]
        if kind == 'MX':
            return [str(rr.exchange).rstrip('.').lower() for rr in answers]
        return [str(rr).rstrip('.').lower() for rr in answers]
    except (dns.exception.DNSException, OSError) as err:
        print(f'{name} {kind}: {type(err).__name__}')
        return []


def main():
    domain = os.environ['MAIL_DOMAIN']
    host = os.environ['MAIL_FQDN']
    address = ipaddress.IPv4Address(os.environ['MAIL_PUBLIC_IP'])
    if not re.fullmatch(r'[a-z0-9-]+(?:\.[a-z0-9-]+)+', domain) or not host.endswith('.' + domain):
        sys.exit('Invalid mail domain or MX host.')
    directory = Path('/etc/opendkim/keys') / domain
    if not (directory / 'default.private').is_file() or not (directory / 'default.txt').is_file():
        sys.exit('No DKIM key for this domain. Check the domain in the administration panel.')
    txt = (directory / 'default.txt').read_text(encoding='ascii')
    record = ''.join(re.findall(r'"([^"]+)"', txt))
    if not record.startswith('v=DKIM1; k=rsa; p='):
        sys.exit('Invalid DKIM public record.')
    selector = 'default._domainkey.' + domain
    policy = '_dmarc.' + domain
    key = ' '.join('"' + record[i:i+220] + '"' for i in range(0, len(record), 220))
    print(f'\n{host}. IN A {address}\n{domain}. IN MX 10 {host}.')
    print(f'{domain}. IN TXT "v=spf1 mx a ip4:{address} ~all"')
    print(f'{selector}. IN TXT ( {key} )')
    print(f'{policy}. IN TXT "v=DMARC1; p=quarantine"')
    print(f'; Request from IP provider: {address.reverse_pointer}. IN PTR {host}.\n')
    if '--print' in sys.argv:
        return
    a = lookup(host, 'A')
    mx = lookup(domain, 'MX')
    ptr = lookup(address.reverse_pointer, 'PTR')
    spf = [v.lower().split() for v in lookup(domain, 'TXT') if v.lower().startswith('v=spf1 ')]
    dkim = [v for v in lookup(selector, 'TXT') if 'p=' in v]
    dmarc = [v for v in lookup(policy, 'TXT') if v.lower().startswith('v=dmarc1;')]
    # Conservative check for the direct-sending setup generated above.
    # More complex SPF mechanisms need a review by the domain administrator.
    authorized = False
    if len(spf) == 1:
        for mechanism in spf[0][1:]:
            if mechanism.lstrip('+-~?') == 'all':
                break
            if mechanism.lstrip('+') == 'mx' and host in mx and str(address) in a:
                authorized = True
            if mechanism.lstrip('+').startswith('ip4:'):
                try:
                    authorized |= address in ipaddress.IPv4Network(mechanism.split(':', 1)[1], strict=False)
                except ValueError:
                    pass
    checks = {
        'A': str(address) in a, 'MX': host in mx, 'PTR': host in ptr,
        'SPF (direct MX or ip4)': authorized,
        'DKIM (default)': len(dkim) == 1 and ''.join(record.split()) == ''.join(dkim[0].split()),
        'DMARC': len(dmarc) == 1 and bool(re.search(r';\s*p=(none|quarantine|reject)\s*(;|$)', dmarc[0], re.I)),
    }
    for name, passed in checks.items():
        print(('OK     ' if passed else 'CHECK  ') + name)
    if not all(checks.values()):
        sys.exit('Publish or correct the records above, allow for DNS propagation, then run the same command again.')


if __name__ == '__main__':
    main()
