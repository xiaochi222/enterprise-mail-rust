"""Build a portable Linux container kit. Only images and listed launch files are exported."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[2]
VERSION = '2.6.0'
RUNTIME = ('deploy/init-secrets.sh', 'deploy/start-webmail.sh', 'deploy/roundcube.inc.php',
           'deploy/lan/issue.sh', 'deploy/lan/web.conf.template')
LAUNCH = ('offline.sh', 'offline.ps1', 'OFFLINE.md')


def run(*cmd, env=None, output=False):
    r = subprocess.run(cmd, check=True, cwd=ROOT, env=env,
                       stdout=subprocess.PIPE if output else None)
    return r.stdout.decode('utf-8').strip() if output else None


def digest(path):
    h = hashlib.sha256()
    with path.open('rb') as fp:
        for chunk in iter(lambda: fp.read(4 << 20), b''):
            h.update(chunk)
    return h.hexdigest()


def compose(native, saved):
    env = dict(os.environ, LAN_IP='127.0.0.1', STALWART_DOMAIN='office.test')
    env['LAN_MAIL_IMAGE'] = f"enterprise-mail-{'stalwart' if native else 'server'}:{VERSION}"
    cmd = ['docker', 'compose', '-p', 'enterprise-mail-pack', '-f', 'compose.yml']
    if native:
        cmd.extend(['-f', 'compose.stalwart.yml'])
    cmd.extend(['-f', 'compose.lan.yml'])
    run(*cmd, 'build', 'postgres', 'api', 'mailserver', env=env)
    cfg = json.loads(run(*cmd, 'config', '--no-path-resolution', '--format', 'json', env=env, output=True))
    cfg['name'] = '${RUST_MAIL_PROJECT:-enterprise-mail-lan' + ('-stalwart' if native else '') + '}'
    for item in (*cfg['networks'].values(), *cfg['volumes'].values()):
        item.pop('name', None)
    for name, service in cfg['services'].items():
        service.pop('build', None)
        service['pull_policy'] = 'never'
        if name != 'gateway' and service.get('ports'):
            raise ValueError('Unexpected public port in LAN configuration')
        for mount in service.get('volumes', []):
            if mount['type'] == 'bind' and mount['source'].removeprefix('./') not in RUNTIME:
                raise ValueError('Unexpected bind mount')
        variables = service.get('environment', {})
        if 'LAN_IP' in variables:
            variables['LAN_IP'] = '${LAN_IP:?LAN_IP required}'
        if 'STALWART_DOMAIN' in variables:
            variables['STALWART_DOMAIN'] = '${STALWART_DOMAIN:-office.test}'
        if name == 'gateway':
            for binding in service['ports']:
                binding['host_ip'] = '${LAN_IP:?LAN_IP required}'
                binding['published'] = ('${RUST_MAIL_PORT:-24183}' if binding['target'] == 8443
                                        else '${RUST_WEBMAIL_PORT:-28098}')
        original = service['image']
        if original not in saved:
            if subprocess.run(['docker', 'image', 'inspect', original],
                              stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).returncode:
                run('docker', 'pull', original)
            ident = run('docker', 'image', 'inspect', '--format', '{{.Id}}', original, output=True)
            # The kit must not replace an unrelated nginx, Debian or Roundcube tag at the destination.
            tag = 'enterprise-mail-offline/' + name + ':' + VERSION + '-' + ident.split(':')[1][:12]
            run('docker', 'image', 'tag', original, tag)
            saved[original] = tag
        service['image'] = saved[original]
    return json.dumps(cfg, ensure_ascii=False, indent=2) + '\n'


def main():
    p = argparse.ArgumentParser()
    p.add_argument('--output', type=Path, help='Destination ZIP outside the source tree')
    args = p.parse_args()
    arch = run('docker', 'version', '--format', '{{.Server.Os}}-{{.Server.Arch}}', output=True)
    if not arch.startswith('linux-'):
        raise SystemExit('Select Linux containers first.')
    file = (args.output or ROOT.parent / f'enterprise-mail-rust-{VERSION}-offline-{arch}.zip').resolve()
    if file.is_relative_to(ROOT) or file.suffix.lower() != '.zip':
        raise SystemExit('Choose a .zip outside the repository.')
    file.parent.mkdir(parents=True, exist_ok=True)
    saved = {}
    configs = {'compose.yml': compose(False, saved), 'compose.stalwart.yml': compose(True, saved)}
    with tempfile.TemporaryDirectory(dir=file.parent) as scratch:
        tmp = Path(scratch)
        tar = tmp / 'images.tar'
        run('docker', 'image', 'save', '-o', str(tar), *sorted(set(saved.values())))
        bundle = tmp / 'kit.zip'
        with zipfile.ZipFile(bundle, 'w', zipfile.ZIP_DEFLATED, compresslevel=2, allowZip64=True) as z:
            for name, content in configs.items():
                z.writestr(name, content)
            for name in RUNTIME + ('LICENSE',):
                z.write(ROOT / name, name)
            for name in LAUNCH:
                z.write(ROOT / 'deploy/lan' / name, name)
            z.writestr('images.sha256', digest(tar) + '  images.tar\n')
            z.write(tar, 'images.tar')
        bundle.replace(file)
    checksum = digest(file)
    file.with_suffix('.zip.sha256').write_text(checksum + '  ' + file.name + '\n', encoding='utf-8')
    print(arch, file, checksum)


if __name__ == '__main__':
    main()
