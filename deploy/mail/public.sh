#!/bin/sh
# The base image has no listener on 25. Start it only after the checks below.
set -eu
test "$MAIL_SCAN" = 1 || { echo 'Public SMTP requires the scanner.' >&2; exit 1; }
/bin/sh /opt/mail/verify-tls.sh
postconf -e "myhostname = $MAIL_FQDN" \
    'default_transport = smtp' 'smtp_tls_security_level = may' \
    'smtp_tls_CAfile = /etc/ssl/certs/ca-certificates.crt' \
    'smtpd_relay_restrictions = permit_sasl_authenticated, reject_unauth_destination' \
    'mailin_destination_recipient_limit = 1' 'relay_domains =' \
    'disable_vrfy_command = yes' 'smtpd_helo_required = yes' \
    'smtpd_client_connection_count_limit = 20' 'smtpd_client_connection_rate_limit = 120'
postconf -F 'smtp/unix/chroot=n'
cat /opt/mail/public.cf >> /etc/postfix/master.cf
touch /run/mail-public
