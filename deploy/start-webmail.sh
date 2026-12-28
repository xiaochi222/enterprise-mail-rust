#!/bin/sh
set -eu
export ROUNDCUBEMAIL_DB_PASSWORD="$(cat /run/keys/web)"
export ROUNDCUBEMAIL_DES_KEY="$(cat /run/keys/session)"
exec /docker-entrypoint.sh apache2-foreground
