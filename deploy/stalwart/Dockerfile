# Keep the upstream Rust protocol server separate from the Postfix image.
FROM stalwartlabs/stalwart:v1.3.2 AS native-deps
USER root
RUN apt-get -o Acquire::Retries=3 update && \
    DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
      python3 python3-psycopg2 python3-dkim python3-dnspython tzdata && rm -rf /var/lib/apt/lists/*
FROM native-deps AS native
COPY deploy/mail/policy.py deploy/mail/delivery.py deploy/mail_hook.py /opt/mail/
COPY deploy/mail/verify-tls.sh deploy/mail/verify_dns.py /opt/mail/
COPY deploy/stalwart/*.py /opt/mail/
ENTRYPOINT ["python3", "-u", "/opt/mail/native.py"]
CMD []
