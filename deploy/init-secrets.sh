#!/bin/sh
# 只在首次启动时创建凭据。数据库卷和凭据卷应成套备份。
set -eu
umask 077
generate() {
    path="$1"
    if [ ! -s "$path" ]; then
        if [ -e /keys/postgres/initialized ]; then
            echo "Missing credential $path. Restore the original secret volume." >&2
            exit 1
        fi
        od -An -N "$2" -tx1 /dev/urandom | tr -d ' \n' > "$path.tmp"
        test "$(wc -c < "$path.tmp")" -eq "$(($2 * 2))"
        mv "$path.tmp" "$path"
    fi
}
for key in root app router hook web; do
    generate "/keys/postgres/$key" 24
    chown 999:999 "/keys/postgres/$key"
    chmod 0400 "/keys/postgres/$key"
done
generate /keys/api/admin 16
if [ -n "${MAIL_INITIAL_SENDER:-}" ] && [ ! -e /keys/postgres/initialized ]; then
    generate /keys/api/first-mail 24
fi
generate /keys/web/session 12
install -m 0400 /keys/postgres/app /keys/api/app
install -m 0400 /keys/postgres/router /keys/mail/router
install -m 0400 /keys/postgres/hook /keys/mail/hook
install -m 0440 -g 33 /keys/postgres/web /keys/web/web
chgrp 33 /keys/web/session
chmod 0440 /keys/web/session
touch /keys/postgres/initialized
