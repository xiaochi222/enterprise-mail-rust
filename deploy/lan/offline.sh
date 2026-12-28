#!/bin/sh
# Run from the extracted LAN kit on a server with Linux containers.
set -eu
cd "$(dirname "$0")"
LAN_IP=${1:?Usage: sh offline.sh 192.168.1.20 [postfix|stalwart]}
case ${2:-postfix} in
  postfix) config=compose.yml; envfile=postfix.env; project=enterprise-mail-lan ;;
  stalwart) config=compose.stalwart.yml; envfile=stalwart.env; project=enterprise-mail-lan-stalwart ;;
  *) echo "Unknown mail engine" >&2; exit 1 ;;
esac
printf '%s\n' "$LAN_IP" | awk -F. '
  NF!=4 { exit 1 }
  { for (i=1;i<=4;i++) if ($i!~/^[0-9]+$/ || length($i)>3 || $i>255 || $i~/^0[0-9]/) exit 1
    if (!($1==10 || ($1==172 && $2>=16 && $2<=31) || ($1==192 && $2==168) || $0=="127.0.0.1")) exit 1 }
  END { if (NR!=1) exit 1 }' || { echo "Use a private IPv4 address." >&2; exit 1; }
RUST_MAIL_PROJECT=${RUST_MAIL_PROJECT:-$project}
RUST_MAIL_PORT=${RUST_MAIL_PORT:-24183}
RUST_WEBMAIL_PORT=${RUST_WEBMAIL_PORT:-28098}
STALWART_DOMAIN=${STALWART_DOMAIN:-office.test}
case "$STALWART_DOMAIN$RUST_MAIL_PROJECT" in *[!a-z0-9_.-]*) echo "Invalid domain or project." >&2; exit 1 ;; esac
for port in "$RUST_MAIL_PORT" "$RUST_WEBMAIL_PORT"; do
  case "$port" in ''|*[!0-9]*) exit 1 ;; esac
  test "$port" -gt 0 && test "$port" -le 65535 || exit 1
done
test "$RUST_MAIL_PORT" -ne "$RUST_WEBMAIL_PORT" || { echo "Choose distinct HTTPS ports." >&2; exit 1; }
export LAN_IP STALWART_DOMAIN RUST_MAIL_PROJECT RUST_MAIL_PORT RUST_WEBMAIL_PORT
sha256sum -c images.sha256
docker image load --input images.tar
printf '%s\n' "LAN_IP=$LAN_IP" "RUST_MAIL_PROJECT=$RUST_MAIL_PROJECT" "STALWART_DOMAIN=$STALWART_DOMAIN" \
    "RUST_MAIL_PORT=$RUST_MAIL_PORT" "RUST_WEBMAIL_PORT=$RUST_WEBMAIL_PORT" > "$envfile"
dc() { docker compose -p "$RUST_MAIL_PROJECT" --env-file "$envfile" -f "$config" "$@"; }
dc config --quiet
dc up -d --no-build --pull never --wait --wait-timeout 300
dc exec -T gateway nginx -s reload
dc cp gateway:/tls/ca.crt "$project-ca.crt"
printf '%s\n' "Admin: https://$LAN_IP:$RUST_MAIL_PORT" "Webmail: https://$LAN_IP:$RUST_WEBMAIL_PORT" \
  "LAN CA: $project-ca.crt" "Initial admin credential: docker compose -p $RUST_MAIL_PROJECT --env-file $envfile -f $config exec -T api cat /run/keys/admin"
