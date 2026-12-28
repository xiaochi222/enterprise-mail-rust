#!/bin/sh
# Keep the CA private key exclusively in the offline certificate volume.
set -eu
umask 077
if ! printf '%s\n' "${LAN_IP:-}" | awk -F. '
  NF!=4 { exit 1 }
  {for(i=1;i<=4;i++) if ($i!~/^[0-9]+$/ || length($i)>3 || $i>255 || $i~/^0[0-9]/) exit 1
   if (!($1==10 || ($1==172 && $2>=16 && $2<=31) || ($1==192 && $2==168) || $0=="127.0.0.1")) exit 1}
  END {if(NR!=1)exit 1}
'; then
    echo "Use a private IPv4 address (10/8, 172.16/12, 192.168/16) or 127.0.0.1." >&2
    exit 1
fi
if [ ! -s /ca/issuer.key ] && [ ! -s /ca/issuer.crt ]; then
    if [ -f /tls/ca.crt ]; then
        echo "Restore the original lan_ca volume before renewing the certificate." >&2
        exit 1
    fi
    openssl req -new -x509 -nodes -newkey rsa:3072 -days 3650 -sha256 \
        -subj '/CN=Enterprise Mail Rust LAN CA' \
        -addext 'basicConstraints=critical,CA:TRUE,pathlen:0' \
        -addext 'keyUsage=critical,keyCertSign,cRLSign' \
        -keyout /ca/issuer.key -out /ca/issuer.crt 2>/dev/null
fi
test -s /ca/issuer.key
openssl x509 -in /ca/issuer.crt -checkend 34560000 -noout
if [ -s /tls/host.key ] && [ -s /tls/host.crt ] && cmp -s /ca/issuer.crt /tls/ca.crt \
    && openssl x509 -in /tls/host.crt -noout -checkend 2592000 \
    && openssl verify -CAfile /ca/issuer.crt -verify_ip "$LAN_IP" /tls/host.crt >/dev/null 2>&1; then
    exit 0
fi
tmp=$(mktemp -d /tls/new.XXXXXX)
trap 'rm -f "$tmp/host.csr" "$tmp/host.key" "$tmp/host.crt" "$tmp/ext"; rmdir "$tmp"' EXIT
openssl req -new -nodes -newkey rsa:3072 -subj "/CN=$LAN_IP" \
    -keyout "$tmp/host.key" -out "$tmp/host.csr" 2>/dev/null
cat > "$tmp/ext" <<EOF
subjectAltName=IP:$LAN_IP
basicConstraints=critical,CA:FALSE
keyUsage=critical,digitalSignature,keyEncipherment
extendedKeyUsage=serverAuth
EOF
openssl x509 -req -sha256 -days 365 -in "$tmp/host.csr" -CA /ca/issuer.crt -CAkey /ca/issuer.key \
    -CAcreateserial -extfile "$tmp/ext" -out "$tmp/host.crt"
openssl verify -CAfile /ca/issuer.crt -verify_ip "$LAN_IP" "$tmp/host.crt"
mv "$tmp/host.key" /tls/host.key
mv "$tmp/host.crt" /tls/host.crt
install -m 0644 /ca/issuer.crt /tls/ca.crt
