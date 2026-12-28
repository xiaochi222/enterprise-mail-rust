#!/bin/sh
set -eu
router_password=$(cat /run/keys/router)
case "$router_password" in
    ''|*[!0-9a-f]*) echo "Invalid database credential" >&2; exit 1 ;;
esac
install -d -m 0750 -o vmail -g vmail /var/spool/postfix/mail_hook_logs
install -d -m 0700 -o vmail -g vmail /run/mail-review
chown vmail:vmail /var/mail/vhosts /var/mail/audit-storage /var/spool/mail_audit
touch /var/log/dovecot-info.log /var/log/mail.log
chmod 0600 /var/log/dovecot-info.log /var/log/mail.log
install -d -m 0700 /etc/mail-tls
install -d -m 0755 /var/mail-ca
if [ ! -s /etc/mail-tls/key.pem ] || ! openssl x509 -in /etc/mail-tls/cert.pem -checkend 86400 -noout 2>/dev/null; then
    openssl req -x509 -newkey rsa:3072 -nodes -days 365 \
        -subj '/CN=mailserver' -addext 'subjectAltName=DNS:mailserver,DNS:mail.local.test' \
        -keyout /etc/mail-tls/key.pem -out /etc/mail-tls/cert.pem 2>/dev/null
fi
install -m 0644 /etc/mail-tls/cert.pem /var/mail-ca/cert.pem
cp /opt/mail/dovecot.conf /etc/dovecot/dovecot.conf
cp /opt/mail/main.cf /etc/postfix/main.cf
cp /opt/mail/supervisor.conf /etc/supervisor/conf.d/mail.conf

# 所有数据库配置在容器内启动时创建，凭据不进入镜像。
umask 077
install -o root -g vmail -m 0640 /run/keys/hook /run/mail-hook-password
cat > /etc/dovecot/mail-sql.conf.ext <<EOF
driver = pgsql
connect = host=postgres dbname=mail user=mailrouter password=$router_password
default_pass_scheme = CRYPT
password_query = SELECT address AS "user", password_hash AS password FROM active_mailboxes WHERE address=lower('%u')
user_query = SELECT 5000 AS uid, 5000 AS gid FROM active_mailboxes WHERE address=lower('%u')
EOF
chgrp dovecot /etc/dovecot/mail-sql.conf.ext
chmod 0640 /etc/dovecot/mail-sql.conf.ext

make_map() {
    filename="/etc/postfix/$1.cf"
    cat > "$filename" <<EOF
hosts = postgres
user = mailrouter
password = $router_password
dbname = mail
query = $2
EOF
    chgrp postfix "$filename"
    chmod 0640 "$filename"
}
make_map domains "SELECT 1 FROM mail_domains WHERE domain=lower('%s')"
make_map mailboxes "SELECT 1 FROM active_mailboxes WHERE address=lower('%s')"
make_map aliases "SELECT destination FROM mail_aliases WHERE address=lower('%s') AND forward_enabled=1"
make_map groups "SELECT destination FROM mail_groups WHERE address=lower('%s')"
make_map owners "SELECT address FROM active_mailboxes WHERE address=lower('%s') UNION SELECT destination FROM mail_aliases WHERE address=lower('%s') AND send_enabled=1"
unset router_password
umask 022

# 每次重启都以镜像自带服务表为基准，禁用默认的 25 端口。
if [ ! -f /etc/postfix/master.cf.base ]; then
    cp /etc/postfix/master.cf /etc/postfix/master.cf.base
fi
cp /etc/postfix/master.cf.base /etc/postfix/master.cf
postconf -MX smtp/inet
cat /opt/mail/services.cf >> /etc/postfix/master.cf
rm -f /run/mail-public
if [ "${MAIL_SCAN:-0}" = 1 ]; then
    postconf -e 'smtpd_milters = inet:scan:11332' 'milter_default_action = tempfail' \
        'milter_protocol = 6' 'milter_content_timeout = 90s'
fi
if [ "${MAIL_PUBLIC:-0}" = 1 ]; then
    /bin/sh /opt/mail/public.sh
fi
postfix check
exec /usr/bin/supervisord -n -c /etc/supervisor/supervisord.conf
