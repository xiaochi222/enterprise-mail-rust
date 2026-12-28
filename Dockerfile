FROM roundcube/roundcubemail:1.6.x-apache AS webmail-source
FROM postgres:16-bookworm AS database
COPY --from=webmail-source /usr/src/roundcubemail/SQL/postgres.initial.sql /opt/mail/roundcube.sql
COPY deploy/postgres/schema.sql /opt/mail/schema.sql
COPY --chmod=0755 deploy/postgres/init.sh /docker-entrypoint-initdb.d/01-mail.sh

FROM rust:1.90-slim-bookworm AS rust-build
WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY src/ src/
COPY deploy/postgres/delivery.sql deploy/postgres/delivery.sql
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/build/target \
    cargo build --release --locked && \
    cp target/release/mail-admin /usr/local/bin/mail-admin

FROM node:22-bookworm-slim AS ui-build
WORKDIR /web
COPY frontend/package*.json ./
RUN --mount=type=cache,target=/root/.npm npm ci --no-audit --no-fund
COPY frontend/ ./
RUN npm run build

FROM debian:bookworm-slim AS runtime
RUN apt-get -o Acquire::Retries=3 update && \
    DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    ca-certificates curl openssl tzdata && rm -rf /var/lib/apt/lists/*

FROM runtime AS mail-deps
RUN apt-get -o Acquire::Retries=3 update && \
    DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    postfix postfix-pgsql dovecot-core dovecot-imapd dovecot-pop3d dovecot-lmtpd dovecot-pgsql \
    python3 python3-psycopg2 python3-dkim python3-dnspython supervisor procps && \
    rm -rf /var/lib/apt/lists/* && groupadd -g 5000 vmail && \
    useradd -u 5000 -g vmail -d /var/mail/vhosts -s /usr/sbin/nologin vmail

FROM mail-deps AS mailserver
COPY --from=rust-build /usr/local/bin/mail-admin /usr/local/bin/mail-activity
COPY deploy/mail_hook.py /usr/local/bin/mail_hook.py
COPY deploy/mail/ /opt/mail/
COPY deploy/login-log.conf /etc/supervisor/conf.d/mail-activity.conf
ENTRYPOINT ["/bin/sh", "/opt/mail/entrypoint.sh"]

FROM runtime AS api
WORKDIR /srv/mail
COPY --from=rust-build /usr/local/bin/mail-admin /usr/local/bin/mail-admin
COPY --from=ui-build /web/dist ./dist
EXPOSE 8000
ENTRYPOINT ["/usr/local/bin/mail-admin"]
