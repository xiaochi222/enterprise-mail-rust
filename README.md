# 开源企业邮箱系统 · Enterprise Mail Rust

[项目官网](https://xiaochi222.github.io/enterprise-mail-rust/) · [原版后台演示](https://xiaochi222.github.io/enterprise-mail-rust/demo/) · [部署教程](https://xiaochi222.github.io/enterprise-mail-rust/deploy/) · [项目说明与源码](https://xiaochi222.github.io/enterprise-mail-rust/readme/) · [使用说明纯文本](https://xiaochi222.github.io/enterprise-mail-rust/llms-full.txt) · [压力测试](https://xiaochi222.github.io/enterprise-mail-rust/benchmark/) · [English site](https://xiaochi222.github.io/enterprise-mail-rust/en/)

**作者 / Author**　谢嘉鑫 · `enterprise-mail-rust` · v2.5.5 · [MIT](LICENSE) · [English](#english) · [运行截图](#screenshots) · [赞助与联系](#support)

**Enterprise Mail Rust** 是谢嘉鑫开发的自托管企业邮箱系统。采用 MIT 许可，可免费商用，支持 Docker Compose 一键部署。管理员在一个后台开通邮箱、配置分发组、审核邮件和备份数据，团队成员用浏览器收发邮件。管理服务使用 Rust 和 Axum，前端使用 Vue 3 和 Element Plus，数据存储在 PostgreSQL 16。

**Enterprise Mail Rust** is an open-source, self-hosted mail server and administration console for internal teams. One Docker Compose command starts the Rust (Axum) API, Vue 3 console, PostgreSQL 16, Postfix, Dovecot and Roundcube Webmail. It supports distribution groups, message review, attachment filtering and backup restoration.

[![管理仪表盘，显示当天邮件、待审核邮件和近七天邮件量 / Admin dashboard](https://xiaochi222.github.io/enterprise-mail-rust/assets/dashboard.png)](https://xiaochi222.github.io/enterprise-mail-rust/assets/dashboard.png)

[![Verify mail delivery](https://github.com/xiaochi222/enterprise-mail-rust/actions/workflows/verify.yml/badge.svg?branch=main)](https://github.com/xiaochi222/enterprise-mail-rust/actions/workflows/verify.yml)

## 一键部署

安装 Git 和支持 `docker compose up --wait` 的 Docker，使用 Linux 容器。首次构建需要联网下载依赖。在 Bash、PowerShell 7 或 Windows 命令提示符中执行一行命令。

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

## 功能

| 模块 | 可执行的操作 |
| --- | --- |
| 仪表盘与审计 | 查看当天与近七天邮件量、待审数量，按时间、地址和主题检索邮件，查看原文与附件。 |
| 组织与邮箱 | 管理部门、用户、用户组、域名、别名和邮箱凭证。维护分发组成员，启用或暂停组投递。 |
| 网页邮箱 | 在 Roundcube 撰写、回复、转发邮件和上传下载附件。Postfix 负责投递，Dovecot 提供邮箱访问。 |
| 内容与审核 | 按敏感词、附件和邮箱黑白名单检查邮件。对待审核邮件查看内容、填写意见、放行或拒绝。 |
| 管理权限 | 分配管理员角色和自定义权限，设置会话超时、双因素认证、系统名称及标志。 |
| 域名与备份 | 生成和核对 DNS 记录建议，创建、下载、导入和恢复本版的备份。 |

**部署范围**　默认只在本机开放管理后台和 Webmail。邮件在已配置的内部域之间投递，数据库与邮件协议端口保留在容器网络内。默认未开启公网收发、DKIM 签名或病毒扫描。DNS 建议需要自行发布。域名控制、域外权限、用户组隔离和强制抄送提供规则配置，默认投递流程未执行这些规则。

**数据保留**　使用 `docker compose stop` 停止服务，再运行部署命令即可启动。请保留数据库、邮件和凭据卷。后台的 `.tar.gz` 备份包含业务数据、Webmail 数据、邮件和审核原件，不含容器凭据、私钥和临时会话。导入后要单独确认恢复。恢复会替换数据库记录并合并邮件，请事先备份并暂停写入。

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

The default installation binds both web interfaces to localhost and confines delivery to hosted domains. Public mail exchange, DKIM signing and antivirus scanning are disabled. The console can store domain control, external sending, group isolation and forced-copy rules. The default delivery path does not enforce those four rule types.

Run `docker compose ps -a` to inspect services. The one-time `init` container should exit successfully. Use `docker compose stop` to stop the stack and keep the volumes, including the generated credentials. Backups contain business records, Webmail data, messages and review files. Keep private keys and deployment credentials separately. Import and restore are separate actions. Pause writes and take a backup before restoring, as the restore replaces database records and merges mail files.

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
