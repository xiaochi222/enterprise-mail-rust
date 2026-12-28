#!/bin/sh
set -eu
export APP_KEY="$(cat /run/keys/app)" WEB_KEY="$(cat /run/keys/web)"
export ROUTER_KEY="$(cat /run/keys/router)" HOOK_KEY="$(cat /run/keys/hook)"
native=false
if [ "${MAIL_ENGINE:-}" = stalwart ]; then native=true; fi
psql -X -v native="$native" -v ON_ERROR_STOP=1 --username "$POSTGRES_USER" --dbname "$POSTGRES_DB" <<'SQL'
\getenv app_key APP_KEY
\getenv web_key WEB_KEY
\getenv router_key ROUTER_KEY
\getenv hook_key HOOK_KEY
BEGIN;
CREATE ROLE mail LOGIN PASSWORD :'app_key';
CREATE ROLE webmail LOGIN PASSWORD :'web_key';
CREATE ROLE mailrouter LOGIN PASSWORD :'router_key';
CREATE ROLE mailhook LOGIN PASSWORD :'hook_key';
REVOKE CREATE ON SCHEMA public FROM PUBLIC;
GRANT CREATE ON SCHEMA public TO mail;
\if :native
-- Native mail data and authentication use different schemas in this instance.
CREATE SCHEMA mailstore AUTHORIZATION mailrouter;
ALTER ROLE mailrouter IN DATABASE mail SET search_path = mailstore, public;
\endif
SET ROLE mail;
-- 使用与运行镜像同版本的 Webmail 表结构，不发布外部软件的源文件。
\i /opt/mail/roundcube.sql
GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO webmail;
GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA public TO webmail;
\i /opt/mail/schema.sql
COMMIT;
SQL
