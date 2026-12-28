#!/bin/sh
set -eu
python3 - "$MAIL_FQDN" <<'PY'
import re, sys
name = sys.argv[1]
if len(name) > 253 or '.' not in name or not all(
    re.fullmatch('[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?', label) for label in name.split('.')
):
    sys.exit('Set MAIL_FQDN to a lowercase mail host name.')
PY
cert=/run/public-tls/fullchain.pem
key=/run/public-tls/privkey.pem
test -s "$cert" && test -s "$key" || { echo 'Missing fullchain.pem or privkey.pem.' >&2; exit 1; }
openssl verify -purpose sslserver -verify_hostname "$MAIL_FQDN" -untrusted "$cert" "$cert"
openssl x509 -in "$cert" -noout -checkend 86400
cert_pub=$(openssl x509 -in "$cert" -noout -pubkey)
key_pub=$(openssl pkey -in "$key" -passin pass: -pubout)
test "$cert_pub" = "$key_pub" || { echo 'TLS key mismatch.' >&2; exit 1; }
