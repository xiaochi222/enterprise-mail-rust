# 开源企业邮箱系统 · Enterprise Mail Rust

[项目官网](https://xiaochi222.github.io/enterprise-mail-rust/) · [原版后台演示](https://xiaochi222.github.io/enterprise-mail-rust/demo/) · [部署教程](https://xiaochi222.github.io/enterprise-mail-rust/deploy/) · [项目说明与源码](https://xiaochi222.github.io/enterprise-mail-rust/readme/) · [使用说明纯文本](https://xiaochi222.github.io/enterprise-mail-rust/llms-full.txt) · [压力测试](https://xiaochi222.github.io/enterprise-mail-rust/benchmark/) · [English site](https://xiaochi222.github.io/enterprise-mail-rust/en/)

**作者 / Author**　谢嘉鑫 · `enterprise-mail-rust` · [v2.6.1](https://github.com/xiaochi222/enterprise-mail-rust/releases) · [MIT](LICENSE) · [English](#english) · [运行截图](#screenshots) · [赞助与联系](#support)

**Enterprise Mail Rust** 是谢嘉鑫开发的自托管企业邮箱系统。采用 MIT 许可，可免费商用，支持 Docker Compose 一键部署。企业可以在断网的局域网里独立收发邮件，也可以用自有域名搭建公网邮件服务器。管理员在一个后台开通邮箱、配置分发组、审核邮件和备份数据，团队成员用浏览器收发邮件。管理服务使用 Rust 和 Axum，前端使用 Vue 3 和 Element Plus，数据存储在 PostgreSQL 16。

**Enterprise Mail Rust** is an open-source, self-hosted mail server and administration console for internal teams, offline LANs and Internet mail exchange. It combines a Rust (Axum) API, Vue 3, PostgreSQL 16 and Roundcube Webmail. Choose Postfix with Dovecot or the optional Stalwart server for SMTP, IMAP and POP3 implemented in Rust.

[![管理仪表盘，显示当天邮件、待审核邮件和近七天邮件量 / Admin dashboard](https://xiaochi222.github.io/enterprise-mail-rust/assets/dashboard.png)](https://xiaochi222.github.io/enterprise-mail-rust/assets/dashboard.png)

[![Verify mail delivery](https://github.com/xiaochi222/enterprise-mail-rust/actions/workflows/verify.yml/badge.svg?branch=main)](https://github.com/xiaochi222/enterprise-mail-rust/actions/workflows/verify.yml)

## 一键部署

安装 Git、Docker 和 Docker Compose 2.24.4 或更高版本，使用 Linux 容器。首次构建需要联网下载依赖。在 Bash、PowerShell 7 或 Windows 命令提示符中执行一行命令。

```sh
git clone https://github.com/xiaochi222/enterprise-mail-rust.git && cd enterprise-mail-rust && docker compose up -d --build --wait
```

已下载源码的用户可直接进入包含 `compose.yml` 的目录执行下方命令，Windows PowerShell 5.1 也可使用。

```sh
docker compose up -d --build --wait
```

| 入口 | 地址 | 登录方式 |
| --- | --- | --- |
| 管理后台 | [打开管理后台](http://127.0.0.1:24183/) | 用户名 `admin`，初始密码由首次部署随机生成 |
| 网页邮箱 | [打开 Webmail](http://127.0.0.1:28098/) | 完整邮箱地址和该邮箱的密码 |
| 服务状态 | [查看健康检查](http://127.0.0.1:24183/health) | 查看 Rust 服务版本和数据库连接状态 |

在项目目录的本机终端读取初始管理员密码。改密后，此命令仍只显示首次生成的密码。

```sh
docker compose exec -T api cat /run/keys/admin
```

### 发出第一封内部邮件

1. 登录管理后台，在「账户安全」修改初始密码，可按需启用动态验证码。
2. 打开「系统配置 → 域名与邮箱管理」，添加一个主域名。本机体验可用 `team.test`，公网 IP 留空。
3. 打开「系统配置 → 邮箱账号凭证」，添加两个同域邮箱并分别设置密码。新安装不会预置业务邮箱或邮件。
4. 使用一个邮箱登录 Webmail，向另一个邮箱发送邮件。切换账号查看收件箱，在后台「审计管理 → 邮件收发记录」查看记录。

## 选择部署方式

| 场景 | 启动方式 | 访问范围 |
| --- | --- | --- |
| 本机体验、原有安装 | `docker compose up -d --build --wait` | 本机管理后台和 Webmail，默认使用 Postfix 与 Dovecot |
| Rust 邮件服务 | `docker compose -f compose.yml -f compose.stalwart.yml up -d --build --wait` | 独立项目，管理端口 `34183`、Webmail `38098`，默认内部域 `office.test` |
| 无互联网的局域网 | 联网电脑执行 `python3 deploy/lan/pack.py`，解压后在目标机执行 `sh offline.sh 192.168.1.20` 或 `.\offline.ps1 192.168.1.20` | 用服务器内网 IP 访问两个 HTTPS 入口。命令末尾加 `stalwart` 可选择 Rust 邮件服务。[离线说明](deploy/lan/OFFLINE.md) |
| 自有域名公网收发 | `python3 deploy/public.py example.org "$PUBLIC_IPV4" /srv/mail-tls --sender postmaster` | 仅在指定网卡开放 SMTP 25，后台和 Webmail 仍限本机。[公网部署步骤](deploy/INTERNET.md) |

### 用自己的域名收发公网邮件

需要 Python 3.9+、可管理的域名、固定公网 IPv4、支持正反向解析和双向 TCP 25 的服务器，以及匹配 `mail.你的域名` 的受信任证书。将下方域名、IP 变量和专用证书目录改为实际值。首次准备时可先用空目录。在服务器上运行以下命令。

```sh
python3 deploy/public.py example.org "$PUBLIC_IPV4" /srv/mail-tls --sender postmaster --prepare
```

准备命令生成本域 DKIM 密钥并打印 DNS 记录，此时不开放 SMTP。按输出设置 A、MX、PTR、SPF、DKIM、DMARC，放好 `fullchain.pem` 和 `privkey.pem`。配置生效后，去掉 `--prepare` 执行同一行命令完成检查和启动。需要 Stalwart 时，两次命令都加 `--engine stalwart`。

`--sender postmaster` 仅在新建管理员的首次初始化时创建这个邮箱并授权域外发送。其他邮箱需要管理员授权。程序会输出在本机查看初始密码的命令。邮件能否到达指定外部服务还取决于线路、DNS 和对方策略，请按[验收清单](deploy/INTERNET.md)做双向实发测试。

### 使用 Stalwart

运行上表第二行后，在本机用 `docker compose -f compose.yml -f compose.stalwart.yml exec -T api cat /run/keys/admin` 读取初始口令。可以在首次启动前设定 `STALWART_DOMAIN`。新增域名后，使用相同 Compose 参数执行 `restart mailserver` 同步域名。账号和分发组沿用管理后台。

两个引擎使用独立项目和数据卷。切换引擎不会迁移已有邮件。请保留原项目，避免用 `-p` 指向另一套现有安装。SMTP、IMAP、POP3 可由 Stalwart 提供，策略适配仍使用 Python，网页邮箱使用 Roundcube。项目代码采用 MIT 许可，各独立服务遵循自身许可。

## 功能

| 模块 | 可执行的操作 |
| --- | --- |
| 仪表盘与审计 | 查看当天与近七天邮件量、待审数量，按时间、地址和主题检索邮件，查看原文与附件。 |
| 组织与邮箱 | 管理部门、用户、用户组、域名、别名和邮箱凭证。维护分发组成员，启用或暂停组投递。 |
| 网页邮箱 | 在 Roundcube 撰写、回复、转发邮件和上传下载附件。协议服务可选 Postfix + Dovecot 或 Stalwart。 |
| 内容与审核 | 按敏感词、附件和邮箱黑白名单检查邮件。对待审核邮件查看内容、填写意见、放行或拒绝。 |
| 管理权限 | 分配管理员角色和自定义权限，设置会话超时、双因素认证、系统名称及标志。 |
| 域名与备份 | 生成和核对 DNS 记录建议，创建、下载、导入和恢复本版的备份。 |

### 邮件如何投递

- **收件人检查**。两套引擎都按 SMTP 信封检查域名控制、用户组隔离和域外发送权限，解析别名以及分发组成员。仅本地活动邮箱可作为强制抄送或密送目标。域外授权优先级数值大者优先，同级禁止优先。
- **审核与放行**。邮箱黑白名单、敏感词、附件、分发组和邮件审核规则决定是否暂存。放行时复核权限。规则可设置到期处理，命中额外内容拦截的邮件不会因为审核超时自动放行。
- **公网防护**。外发在审核和抄送处理后进行 DKIM 签名。收信使用 Rspamd 做 SPF、DKIM、DMARC 和垃圾邮件检查，ClamAV 扫描病毒。DMARC 拒绝策略会退回 SMTP 拒绝响应，隔离标记进入后台待审核。仪表盘分别显示 Rspamd 与 ClamAV 的在线状态。扫描不可用时暂缓投递。局域网模式无需公网 DNS 和在线病毒库。
- **验收依据**。[双引擎持续集成](https://github.com/xiaochi222/enterprise-mail-rust/actions/workflows/verify.yml) · [版本与验证记录](https://xiaochi222.github.io/enterprise-mail-rust/changelog/) · [600 封内网投递实测](https://xiaochi222.github.io/enterprise-mail-rust/benchmark/)。跨域测试使用隔离的 DNS、SMTP 对端和测试证书。欢迎[提交获授权的匿名企业案例](https://github.com/xiaochi222/enterprise-mail-rust/issues/new?template=deployment.yml)。

**数据保留**　使用 `docker compose stop` 停止服务，保留凭据和数据卷。升级前暂停写入并备份整个项目。后台导出的归档包含管理数据、Webmail 数据、审核原件和 Postfix 方案的 Maildir。Stalwart 的邮件存储在独立 PostgreSQL 架构中，需要另行备份。两种模式都需单独保管密钥和运行配置。导入后需再次确认恢复，恢复会替换数据库记录并合并归档邮件。[备份与升级](deploy/INTERNET.md#backup)

**运维与开发**　用 `docker compose ps -a` 检查服务，`init` 成功退出属于正常现象。可通过 `RUST_MAIL_PORT` 和 `RUST_WEBMAIL_PORT` 修改宿主机端口。Rust 源码在 [src](src)，Vue 源码和开发命令在 [frontend](frontend)，邮件服务与 PostgreSQL 初始化文件在 [deploy](deploy)。

## English

[Online demo](https://xiaochi222.github.io/enterprise-mail-rust/demo/) · [English deployment guide](https://xiaochi222.github.io/enterprise-mail-rust/en/#deploy) · [Plain text and source index](https://xiaochi222.github.io/enterprise-mail-rust/readme/#source)

### Deploy in one command

Install Git and Docker with Linux containers and a Compose version that supports `up --wait`. The first build downloads images and dependencies. Run this in Bash, PowerShell 7 or Command Prompt.

```sh
git clone https://github.com/xiaochi222/enterprise-mail-rust.git && cd enterprise-mail-rust && docker compose up -d --build --wait
```

From an existing checkout, run `docker compose up -d --build --wait`. Read the randomly generated initial password in a private terminal.

```sh
docker compose exec -T api cat /run/keys/admin
```

1. Sign in as `admin` at [the admin console](http://127.0.0.1:24183/). Change the password under **账户安全** (Account security). The command above always returns the initial password.
2. Under **系统配置** (System configuration), open **域名与邮箱管理** (Domains) and add a primary domain. For local use, enter `team.test` and leave the public IP blank.
3. Create two mailboxes under **邮箱账号凭证** (Mailbox credentials). Sign in to [Webmail](http://127.0.0.1:28098/) with a full email address and its mailbox password. Send a message to the second account, then open its inbox.

### Features and scope

- **People and delivery** — Manage departments, users, groups, domains, aliases and mailboxes. Enable group delivery and maintain member lists.
- **Mail and review** — Compose and reply in Roundcube, download attachments, inspect message records, and approve or reject held messages. The mail filter checks keywords, attachments and mailbox allowlists or blocklists.
- **Administration** — Track message volume and audit activity, assign roles and permissions, enable TOTP, adjust session timeouts and customize branding.
- **Operations** — Check DNS suggestions and export or restore backups. The Rust API uses Axum and PostgreSQL 16. Vue 3 powers the Chinese-language console. Postfix and Dovecot handle mail transport and access.

### Other deployments

Use Docker Compose 2.24.4 or newer. The default project keeps web interfaces on loopback and email within hosted domains. Each deployment uses its own project and volumes.

| Option | Run from the repository root |
| --- | --- |
| Rust protocol server | `docker compose -f compose.yml -f compose.stalwart.yml up -d --build --wait` |
| Offline LAN | Run `python3 deploy/lan/pack.py` on a connected machine. On the offline host, extract the kit and run `sh offline.sh 192.168.1.20` with your server's private IP. See [Windows and Linux instructions](deploy/lan/OFFLINE.md). |
| Internet MX | Run `python3 deploy/public.py example.org "$PUBLIC_IPV4" /srv/mail-tls --sender postmaster --prepare` with your own values. Publish the printed records and install a trusted certificate, then repeat without `--prepare`. See the [English operator guide](deploy/INTERNET.md#english). |

Stalwart provides SMTP, IMAP and POP3 in Rust. It uses the same Vue console, Python policy integration and Roundcube. Its local defaults are `office.test` and ports `34183` and `38098`. Use the same two `-f` arguments to retrieve the initial admin password or to restart the mail server after adding domains. Pass `--engine stalwart` to both Internet deployment commands to use Stalwart as the public MX.

Both engines enforce domain controls, explicit outbound permissions, group isolation, mandatory local Cc/Bcc and review rules. Public mode enables per-domain DKIM signing, inbound SPF/DKIM/DMARC checks, Rspamd filtering and ClamAV. The dashboard checks the two scanning services independently every minute. Delivery checks used an isolated SMTP peer and DNS zone. Test your real TCP/25 path and external mailbox separately.

Stop writes and [back up all volumes](deploy/INTERNET.md#backup) before upgrading. The console archive excludes keys, credentials and the Stalwart mail store. Keep the original project intact when trying another engine. Third-party services have their own licenses. You can [submit an authorized deployment story](https://github.com/xiaochi222/enterprise-mail-rust/issues/new?template=deployment.yml).

## Screenshots

实际运行界面，使用虚构的演示数据。点击图片可查看原图。

These screenshots show a running instance with fictional data. Select an image to open it at full size.

| 邮箱账号 · Mailboxes | 过滤规则 · Content filters |
| :---: | :---: |
| [![邮箱账号管理 / Mailbox administration](https://xiaochi222.github.io/enterprise-mail-rust/assets/accounts.png)](https://xiaochi222.github.io/enterprise-mail-rust/assets/accounts.png) | [![敏感词与附件过滤 / Keyword and attachment filters](https://xiaochi222.github.io/enterprise-mail-rust/assets/filters.png)](https://xiaochi222.github.io/enterprise-mail-rust/assets/filters.png) |
| **邮件审核 · Message review** | **网页邮箱 · Webmail** |
| [![待审核邮件 / Pending messages](https://xiaochi222.github.io/enterprise-mail-rust/assets/review.png)](https://xiaochi222.github.io/enterprise-mail-rust/assets/review.png) | [![网页邮箱收件箱 / Roundcube inbox](https://xiaochi222.github.io/enterprise-mail-rust/assets/webmail.png)](https://xiaochi222.github.io/enterprise-mail-rust/assets/webmail.png) |

## Support

**作者 / Author**　谢嘉鑫　·　**联系微信 / WeChat**　`xcw201608`

如果这个项目帮到了你，欢迎自愿赞助。感谢支持！

If this project helps your team, you can support its development with a voluntary donation.

| 微信支付 · WeChat Pay | 支付宝 · Alipay |
| :---: | :---: |
| <img src="https://xiaochi222.github.io/enterprise-mail-rust/assets/wechat-pay.jpg" width="220" alt="微信赞助码 / WeChat Pay"> | <img src="https://xiaochi222.github.io/enterprise-mail-rust/assets/alipay.jpg" width="199" alt="支付宝赞助码 / Alipay"> |

Copyright © 2026 谢嘉鑫 · [MIT License](LICENSE)
