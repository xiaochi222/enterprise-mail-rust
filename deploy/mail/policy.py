"""Envelope policy shared by SMTP RCPT, the content filter and approved releases."""
from dataclasses import dataclass, field
from pathlib import Path
import re
import socket
import sys

import psycopg2


PUBLIC = Path('/run/mail-public').is_file()


class Denied(Exception):
    """A permanent decision. Never return a rule name or address in an SMTP reply."""


@dataclass
class Route:
    recipients: list = field(default_factory=list)
    visible: set = field(default_factory=set)
    copies: set = field(default_factory=set)
    reviews: list = field(default_factory=list)
    restricted: list = field(default_factory=list)
    external: bool = False


def connect():
    return psycopg2.connect(
        host='postgres', port=5432, user='mailhook', dbname='mail',
        password=Path('/run/mail-hook-password').read_text(encoding='ascii').strip(),
        connect_timeout=6, application_name='delivery-policy', options='-c statement_timeout=12000',
    )


def domain(address):
    return address.rpartition('@')[2].lower()


def base(address):
    return re.sub(r'\+[^@]*@', '@', address, count=1).lower()


def applicable(kind, target, account):
    if not account:
        return False
    return (kind == '全部用户' or kind == '用户' and account[0] == target
            or kind == '用户组' and target in account[2])


def matches(pattern, name):
    pattern = pattern.lower()
    if pattern.startswith('*.'):
        return name.endswith(pattern[1:])
    return name == pattern


def applies_to_address(kind, target, account):
    return (kind == '全部邮箱' or kind == '域名' and account[1] == target
            or kind == '邮箱账号' and account[0] == target)


def plan(cursor, sender, recipient, incoming=False, login=None, *, include_reviews=True):
    """Validate a single envelope recipient and all of its effective destinations.

    Account IDs, including explicit user-group memberships, are the IDs the rule
    editor submits. Department labels alone do not grant group membership.
    """
    if not recipient or not re.fullmatch(r'[^@\s<>]+@[^@\s<>]+', recipient):
        raise Denied('无效的信封收件人')
    if sender and not re.fullmatch(r'[^@\s<>]+@[^@\s<>]+', sender):
        raise Denied('无效的信封发件人')
    route = Route()

    def rows(sql, args=()):
        cursor.execute(sql, args)
        return cursor.fetchall()

    domains = {d for d, in rows('SELECT domain FROM mail_domains')}
    hosted = {d for d, in rows('SELECT lower(域名) FROM 企业域名')}
    target = base(recipient)
    origin = sender.lower()
    if incoming:
        if not PUBLIC or domain(recipient) not in domains or (sender and domain(sender) in hosted):
            raise Denied('不允许的外部来源或目标域')
    elif not sender or domain(sender) not in domains:
        raise Denied('仅允许从已启用的本域账号发送')

    groups = rows('SELECT 是否允许外部发送, 需要审核, 管理员邮箱 FROM 邮件分发组 '
                  'WHERE lower(组邮箱)=%s AND 状态=1 AND 投递启用=1', (target,))
    if groups:
        allow_external, needs_review, auditor = groups[0]
        if incoming and not allow_external:
            raise Denied('分发组已禁用外部来信')
        if needs_review:
            route.reviews.append(dict(keyword=target, type='group', auditor=auditor))
        addresses = [r for r, in rows('SELECT destination FROM mail_groups WHERE address=%s', (target,))]
        if not addresses:
            raise Denied('分发组没有可投递成员')
    else:
        addresses = [recipient]

    def mapping(addresses):
        keys = {x.lower() for x in addresses}
        keys.update(base(x) for x in addresses)
        return list(keys)

    # Resolve aliases once and send to exactly the local recipients we checked.
    # An external address in a distribution group must never become a relay.
    aliases = {k: (to, send, forward) for k, to, send, forward in rows(
        'SELECT address,destination,send_enabled,forward_enabled FROM mail_aliases '
        'WHERE address=ANY(%s)', (mapping([origin, *addresses]),))}
    def resolve(address, sending=False):
        address = address.lower()
        for name in (address, base(address)):
            if name in aliases:
                to, send, forward = aliases[name]
                if not (send if sending else forward):
                    raise Denied('邮箱别名未启用该方向的投递')
                return to
        return address

    source = '' if incoming else resolve(origin, True)
    destinations = [resolve(r) if domain(r) in domains else r for r in addresses]
    cc = rows('SELECT 规则名称,监管对象类型,监管对象id,监管邮箱,监管类型,是否显示抄送 '
              'FROM 强制抄送规则 WHERE 状态=1 ORDER BY id')
    copies = {x.strip().lower() for rule in cc for x in rule[3].split(',') if x.strip()}
    accounts = {address: (n, did, members) for n, address, did, members in rows(
        'SELECT id,address,domain_id,groups FROM delivery_accounts WHERE address=ANY(%s)',
        (mapping([source, *destinations, *copies]),))}

    def account(address):
        return accounts.get(address.lower()) or accounts.get(base(address))

    local = account(source) if not incoming else None
    if not incoming and (not local or login is not None and login.lower() != source):
        raise Denied('发件人和登录邮箱不匹配')
    receiving = {account(r)[0]: account(r) for r in destinations if account(r) and domain(r) in domains}
    for name, kind, obj, mailboxes, direction, visible in cc:
        send_match = direction in ('发送', '双向') and applicable(kind, obj, local)
        recv_match = direction in ('接收', '双向') and any(
            applicable(kind, obj, a) for a in receiving.values())
        if not send_match and not recv_match:
            continue
        for x in mailboxes.split(','):
            addr = x.strip().lower()
            if addr not in accounts or domain(addr) not in domains:
                raise Denied('强制抄送仅支持已启用的本地邮箱')
            if addr in (source, origin):
                continue
            route.copies.add(addr)
            if visible:
                route.visible.add(addr)

    domain_rules = rows('SELECT r.规则名称,r.应用对象类型,r.应用对象id,r.控制方向,r.控制模式,'
                        'ARRAY(SELECT lower(域名) FROM 域名列表 WHERE 规则id=r.id) '
                        'FROM 域名控制规则 r WHERE r.状态=1')
    isolation = rows('SELECT 规则名称,源用户组id,目标用户组id,隔离方向 FROM 用户组隔离规则 WHERE 状态=1')
    address_rules = rows('SELECT r.规则名称,r.应用对象类型,r.应用对象id,r.控制方向,r.控制模式,'
                         'ARRAY(SELECT lower(邮箱地址) FROM 邮箱账号列表 WHERE 规则id=r.id) '
                         'FROM 邮箱账号黑白名单规则 r WHERE r.状态=1')

    def check_direction(owner, direction, peers):
        if owner is None:
            return
        for remote in set(peers):
            if not remote:
                continue
            for name, kind, obj, side, mode, values in domain_rules:
                if side not in (direction, '双向') or not applicable(kind, obj, owner):
                    continue
                hit = any(matches(v, domain(remote)) for v in values)
                if hit == (mode == '黑名单'):
                    raise Denied('域名控制 · ' + name)
            for name, kind, obj, side, mode, values in address_rules:
                if side not in (direction, '双向') or not applies_to_address(kind, obj, owner):
                    continue
                hit = remote.lower() in values or base(remote) in values
                if hit == (mode == '黑名单') and name not in route.restricted:
                    route.restricted.append(name)

    check_direction(local, '发送', [recipient])
    for original, dest in [*zip(addresses, destinations), *((c, c) for c in sorted(route.copies))]:
        is_local = domain(dest) in domains
        if not is_local:
            if incoming or not PUBLIC or domain(dest) in hosted or groups:
                raise Denied('禁止中继或向外部组成员转发')
            grants = rows('SELECT 应用对象类型,应用对象id,权限类型 FROM 域外发送权限 '
                          'WHERE 状态=1 ORDER BY COALESCE(优先级,0) DESC,(权限类型=\'禁止\') DESC,id')
            choice = next((rule for kind, obj, rule in grants if applicable(kind, obj, local)), None)
            if choice != '允许':
                raise Denied('未取得域外发送权限')
            name = domain(origin)
            if not re.fullmatch(r'[a-z0-9-]+(?:\.[a-z0-9-]+)+', name):
                raise Denied('签名域名不可用')
            if not (Path('/etc/opendkim/keys') / name / 'default.private').is_file():
                raise Denied('缺少发件域的 DKIM 密钥')
            route.external = True
        remote = account(dest) if is_local else None
        if is_local and not remote:
            raise Denied('收件邮箱不存在或已停用')
        check_direction(local, '发送', [original, dest])
        check_direction(remote, '接收', [origin, source])
        if local and remote:
            for name, a, b, side in isolation:
                if (a in local[2] and b in remote[2]) or (
                        side == '双向' and b in local[2] and a in remote[2]):
                    raise Denied('用户组隔离 · ' + name)
        if dest not in route.recipients:
            route.recipients.append(dest)
    if include_reviews and local:
        for name, kind, obj, auditor, hours, expired in rows(
                'SELECT 规则名称,应用对象类型,应用对象id,审核人邮箱,审核超时小时,超时处理 '
                'FROM 邮件审核规则 WHERE 状态=1 ORDER BY id'):
            if (kind == '全部域外' and route.external) or applicable(kind, obj, local):
                route.reviews.append(dict(keyword=name, type='review', auditor=auditor, hours=hours, expired=expired))
    return route


def event(cursor, sender, recipient, reason, *, log_id=None, action='策略拒绝', status='拒绝'):
    cursor.execute('INSERT INTO 邮件审计日志(邮件id,操作类型,操作人,发件人,收件人,触发规则,处理结果,风险级别) '
                   'VALUES (%s,%s,%s,%s,%s,%s,%s,%s)',
                   (str(log_id) if log_id else None, action, '邮件服务', sender[:255], recipient,
                    reason[:255], status, '正常' if status == '通过' else '高'))


def scanner_ready():
    """Fail closed even when the antivirus worker is absent at DNS lookup time."""
    try:
        with socket.create_connection(('clamav', 3310), timeout=3) as service:
            service.sendall(b'zPING\0')
            return service.recv(5, socket.MSG_WAITALL) == b'PONG\0'
    except OSError:
        return False


def rcpt(request):
    sender, dest = request.get('sender', ''), request.get('recipient', '')
    login = request.get('sasl_username', '')
    incoming = request.get('policy_context') == 'inbound'
    if not login and not incoming:
        return '530 5.7.0 Authentication required'
    with connect() as db, db.cursor() as cursor:
        try:
            plan(cursor, sender, dest, incoming, None if incoming else login, include_reviews=False)
        except Denied as err:
            if login:  # avoid unbounded log writes from anonymous internet peers
                event(cursor, sender, dest, str(err))
            return '550 5.7.1 Delivery prohibited by domain or account policy'
    if PUBLIC and not scanner_ready():
        return '451 4.7.1 Antivirus temporarily unavailable'
    return 'DUNNO'


def serve():
    # Postfix delegates one RCPT decision at a time over a private Unix socket.
    request = {}
    for raw in sys.stdin.buffer:
        if raw.strip():
            key, _, value = raw.rstrip(b'\r\n').partition(b'=')
            request[key.decode('ascii', 'ignore')] = value.decode('utf-8', 'replace')
            continue
        try:
            result = rcpt(request)
        except Exception as exc:
            print('Policy temporarily unavailable:', type(exc).__name__, file=sys.stderr, flush=True)
            result = '451 4.3.0 Temporary policy failure'
        print('action=' + result + '\n', flush=True)
        request = {}


if __name__ == '__main__':
    serve()
