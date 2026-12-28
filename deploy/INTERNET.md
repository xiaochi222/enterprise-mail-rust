# 公网收发与运维 · Internet MX operations

[English](#english) · [本机部署](../README.md) · [离线局域网](lan/OFFLINE.md) · [版本记录](https://xiaochi222.github.io/enterprise-mail-rust/changelog/)

## 首次上线

本模式让邮件服务器与外部域直接交换 SMTP 邮件。用户仍通过 Roundcube 收发，管理员仍通过 Vue 后台管理。建议新建一个独立项目验证域名，再决定是否切换生产 MX。

### 1. 核对基础条件

- 一台支持 Linux 容器的服务器，安装 Python 3.9+、Docker Engine 和 Docker Compose 2.24.4+。首次启动会构建镜像和初始化病毒库，请为 ClamAV 留足内存、磁盘和更新时间。
- 一个由你管理的域名、固定的公网 IPv4 和指向邮件主机名的 PTR。确认运营商允许双向 TCP 25。入站 25 提供 STARTTLS，只接收本地有效目标，不提供账号登录或第三方中继。出站直接连接收件域 MX。
- 一个专用目录，包含受信任的 `fullchain.pem` 和配对的无口令 `privkey.pem`。完整链从服务器证书开始，需匹配邮件主机名。将文件复制到目录内，限制私钥读取权限，不要挂载整个证书管理目录或使用指向目录外的符号链接。
- 在独立终端设置 `PUBLIC_IPV4` 为服务器真实公网 IPv4。将下方的 `example.org` 和 `/srv/mail-tls` 换成实际值。示例默认主机名为 `mail.example.org`。不要对示例域名发布记录。

### 2. 生成密钥并查看 DNS 记录

在源码根目录执行。准备阶段证书目录可以为空，脚本启动数据库与仅本机可见的管理服务，初始化 DKIM 并打印 DNS 记录。此时不对主机发布 SMTP 端口。

```sh
python3 deploy/public.py example.org "$PUBLIC_IPV4" /srv/mail-tls --sender postmaster --prepare
```

首次启动前确定以下参数。准备、启动和续期使用同一组参数。

| 选项 | 用途 |
| --- | --- |
| `--engine stalwart` | 使用 Rust 实现的 SMTP、IMAP、POP3。省略则使用 Postfix 与 Dovecot。 |
| `--sender postmaster` | 仅首次创建管理员时开通 `postmaster@example.org` 并授权域外发送。省略时由管理员手动开通并授权。重启不会恢复已撤销的授权。 |
| `--host mx.example.org` | 指定该域下的邮件主机名，默认使用 `mail` 子域。证书和 PTR 必须一致。 |
| `--bind 192.168.1.20` | NAT 场景绑定本机实际地址，网关另行转发 TCP 25 并确保出口使用指定公网 IP。 |
| `--admin-port 24184 --webmail-port 28099` | 避开本机版使用的 `24183` 和 `28098`。 |
| `--project mail-production` | 选择独立项目名。请勿复用已有内网安装的项目名。 |

| 类型 | 发布位置与检查方式 |
| --- | --- |
| A | `mail.example.org` 指向公网 IPv4。 |
| MX | 在根域添加优先级 10、目标为该邮件主机的记录。已有邮件业务请先规划切换，避免影响收信。 |
| PTR | 由 IP 提供商设置反向解析，目标为同一邮件主机。 |
| SPF | 根域只能有一条 SPF 策略。合并现有来源。部署检查识别直接授权的 `mx` 或 `ip4`，复杂策略需另行核对。 |
| DKIM | 在 `default._domainkey` 发布脚本输出的完整公钥，多段引号内的内容同属一条 TXT。私钥保存在 `dkim` 卷中。 |
| DMARC | 在 `_dmarc` 发布一条策略。根据现有发信源先核对对齐结果，再选择 `none`、`quarantine` 或 `reject`。 |

### 3. 用一条命令上线

DNS 传播后，在原目录执行同一命令并去掉 `--prepare`。如需使用 Stalwart，请在两次命令中都加 `--engine stalwart`。

```sh
python3 deploy/public.py example.org "$PUBLIC_IPV4" /srv/mail-tls --sender postmaster
```

脚本会检查证书链、主机名、有效期、私钥和六类 DNS 记录。新部署检查通过后启动扫描器、邮件服务和 Webmail，仅将 TCP 25 绑定到指定网卡。检查失败请按输出修复并重试。配置写入 `.local/<项目名>.env`，初始口令只存储在 Docker 卷内。使用脚本输出的命令在本机私密终端查看初始密码，登录后立即修改。

默认项目名为 `enterprise-mail-public` 或 `enterprise-mail-public-stalwart`。后台和 Webmail 仍绑定 `127.0.0.1`。异地管理可通过受控的 SSH 隧道或有访问控制的 HTTPS 网关。不要把数据库、扫描器、内部投递端口或明文后台映射到公网。

### 4. 验收与维护

1. 用管理后台检查域名、账号和「域外发送权限」。未授权账号不能外发，优先级数值越高越优先，同级禁止优先。分发组需要单独允许接收外部来信。强制抄送和密送仅允许有效本地邮箱，使用前应取得组织授权。
2. 从你控制的外部邮箱向本域测试邮箱发信，确认收件、附件、审计记录和审核队列。再从已授权邮箱回复，检查外部收件方的原始邮件头、SPF、DKIM 和 DMARC 结果，核对回信和退信。分别测试双向 TCP 25。DNS 检查不能替代外部邮箱验收。
3. 入站通过 Rspamd 和 ClamAV 检查。拒绝策略或病毒命中可在 SMTP 阶段返回 5xx，隔离标记进入待审核，扫描暂不可用时返回 4xx 等待对端重试。仪表盘每分钟分别检查 ClamAV 和 Rspamd 的响应。服务在线只表示探测成功，仍需监控病毒库更新时间、可用内存和队列。使用 `docker compose` 时沿用脚本输出中的项目名、环境文件与 `-f` 参数，追加 `ps -a` 或 `logs --tail 80 scan clamav mailserver`。日志可能含隐私，请勿直接公开。
4. 证书续签后更新专用目录并重新执行上线命令。Stalwart 会重新加载证书，Postfix 会重载配置。Stalwart 新增域名后使用相同 Compose 参数执行 `restart mailserver`。额外域名需要各自的 DNS 记录和签名密钥。
5. 部署工具不会替你注册域名、改 DNS 或 PTR、申请证书、解除运营商端口限制或保障收件箱排名。发布前的跨域验证使用独立的模拟 DNS 和 SMTP 对端，未向真实客户发信。

<a id="backup"></a>

## 备份与升级 · Backup and upgrade

**应用备份**　在后台生成归档，下载后将它当作含有邮件和密码散列的敏感数据保存。上传和恢复是两个步骤。恢复会重写业务记录，合并可识别的独立邮件文件，并结束现有登录会话。恢复前暂停写入并保留完整冷备份。v2.5.5 归档可用于 Postfix 方案。v2.6 系列归档会校验引擎。Stalwart 的邮件、索引和队列使用 PostgreSQL 的独立 `mailstore` 架构，后台归档不含这部分。

**整机备份**　记录当前版本、架构、项目名、启动命令和镜像版本。停掉同一项目的服务，确认没有其他容器写入这些卷。使用存储快照或备份工具同时保存该项目的全部 Docker 卷、受保护的环境文件、外部 TLS 目录和部署目录。包含数据库、Maildir 或 Stalwart 存储、审核原件、凭据、DKIM 密钥和局域网 CA。备份应加密并在隔离环境中演练恢复。不要使用 `down -v` 清理正式实例。

**升级**　保留原始卷，先在隔离副本上测试同一引擎和配置，再用新版本执行原部署命令。升级到本版会让原来只保存在后台的规则开始影响投递，务必先核对隔离组、强制抄送、审核到期动作和邮箱名单。发现异常时，用旧版本和同一时间点的完整快照恢复。切换协议服务请建立新实例并单独规划邮箱迁移。

**Backup** — The console archive includes application tables, Webmail data, review files and Postfix Maildir messages. It excludes runtime secrets, private keys and Stalwart’s PostgreSQL mail store. Importing an archive is separate from restoring it. Restore replaces business records, merges recognized files and ends existing admin sessions. Pause writes first. Archives are engine-specific. Version 2.5.5 archives belong to the Postfix deployment.

**Full recovery** — Record the release, CPU architecture, project name, container images and startup options. Stop the project and snapshot all its Docker volumes together with the environment, deployment files and externally managed TLS directory. Encrypt backups and rehearse recovery on an isolated host. Restore using a matching release and engine. Review previously configured delivery rules before upgrading. Keep the old volumes and plan a separate migration if you change engines.

## English

### Send and receive Internet mail

Use a Linux container host with Python 3.9+, Docker Compose 2.24.4+, a domain you control, a fixed public IPv4 with reverse DNS, inbound and outbound TCP 25, and a certificate trusted for the MX host. This mode delivers directly to remote MX servers. Account access remains on Roundcube.

Set `PUBLIC_IPV4` to your actual public IPv4 and replace the example domain and dedicated certificate directory. Use an empty directory for preparation if the certificate is pending. Run these commands from the source root, completing the DNS and TLS steps between them.

```sh
python3 deploy/public.py example.org "$PUBLIC_IPV4" /srv/mail-tls --sender postmaster --prepare
```

1. Preparation starts the local admin service and PostgreSQL. It prints the A, MX, PTR, SPF, DKIM and DMARC records without publishing SMTP. Have your IP provider configure PTR. Merge existing SPF sources into one record. The preflight checks explicit `ip4` or `mx` authorization. Publish a single DKIM TXT record at `default._domainkey`. Never publish the private key.
2. Put `fullchain.pem` (leaf first) and the matching, unencrypted `privkey.pem` in that dedicated directory with restrictive file permissions. The certificate must cover `mail.example.org` or the hostname you chose with `--host`. Files must resolve inside that directory.
3. For Stalwart add `--engine stalwart` to both commands. Use `--bind` for the server's local IP behind NAT. Forward TCP 25 and confirm that outbound mail exits on the advertised IP. Set `--admin-port` and `--webmail-port` if local ports are occupied. Use a dedicated project and repeat with the original parameters.

```sh
python3 deploy/public.py example.org "$PUBLIC_IPV4" /srv/mail-tls --sender postmaster
```

The launcher validates DNS, TLS and key matching before publishing a new MX. It activates Rspamd, ClamAV and outbound DKIM signing. A DMARC quarantine verdict goes to manual review. A scanner outage defers delivery. The dashboard checks ClamAV and Rspamd independently every minute. A ping confirms reachability only. Check antivirus updates, logs and queue depth regularly. Renew certificates externally and repeat the launch command to reload them.

The optional `--sender` flag creates and authorizes one mailbox on first initialization only. Retrieve credentials using the printed commands in a private terminal and change them immediately. Explicitly authorize any other senders in the console. External recipients are denied by default. A deny rule wins at equal priority. Mandatory copies require a local mailbox.

Keep the admin console and Webmail on loopback. Use an authenticated HTTPS gateway or a protected tunnel for remote access. Verify both directions with an external mailbox you control. Inspect the received headers for SPF, DKIM and DMARC alignment and verify attachments, bounces and message review. Isolated lab checks cannot establish public routing, IP reputation or inbox placement. See [backup and upgrade](#backup) before migrating.
