FROM debian:trixie-slim
RUN apt-get -o Acquire::Retries=3 update && \
    DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    ca-certificates rspamd curl && rm -rf /var/lib/apt/lists/* && \
    install -d -o _rspamd -g _rspamd -m 0750 /run/rspamd /var/log/rspamd /var/lib/rspamd
COPY local.d/ /etc/rspamd/local.d/
USER _rspamd
ENTRYPOINT ["rspamd", "-f"]
