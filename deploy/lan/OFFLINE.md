# 企业邮箱离线安装 · Enterprise Mail Rust

在联网电脑生成安装包后，将 ZIP 和 SHA-256 校验文件用可信介质带入内网。目标机需预装同架构的 Linux 容器引擎和 Docker Compose 2.24.4 或更高版本。Windows 使用 Docker Desktop 的 Linux 容器模式。请先核对压缩包校验值，再解压到独立目录。

## 选择一个命令

将示例 IP 换成服务器的固定内网 IPv4 地址。只在本机体验可使用 `127.0.0.1`。

| 邮件服务 | Linux | Windows PowerShell |
| --- | --- | --- |
| Postfix + Dovecot | `sh offline.sh 192.168.1.20` | `.\offline.ps1 192.168.1.20` |
| Stalwart | `sh offline.sh 192.168.1.20 stalwart` | `.\offline.ps1 192.168.1.20 stalwart` |

两种服务的项目名与数据库卷独立。默认使用相同端口，同时运行前先设置不同的 `RUST_MAIL_PORT` 与 `RUST_WEBMAIL_PORT`。Stalwart 默认主域为 `office.test`，第一次启动前可设置 `STALWART_DOMAIN`。重跑安装命令请使用相同的项目名、主域和端口。

脚本校验镜像并从本地导入，禁止拉取和构建。首次启动随机生成口令和局域网证书。请保存本目录、生成的环境文件和 Docker 数据卷，勿将它们作为空白安装包重新分发。

1. 在服务器核对生成的 `*-ca.crt` 的 SHA-256 指纹。通过可信渠道发放这份**公有证书**，仅在授权的内网客户端信任该 CA。私钥留在服务器。不要关闭浏览器证书验证。
2. 打开 `https://192.168.1.20:24183`，用 `admin` 和脚本末尾指令读取的初始口令登录，立即改密。创建或检查企业内部域名，再添加邮箱账号。
3. 打开 `https://192.168.1.20:28098`，用完整地址登录。局域网各终端通过浏览器收发内部邮件，无需公网 DNS。服务器防火墙仅对受信任子网开放这两个端口。
4. 更换服务器 IP 或续签局域网证书时，用同样的参数重新运行安装指令。应用级备份不包含全部邮件存储，迁移前须停机并备份整个项目的全部 Docker 卷及环境文件，包括 CA 和凭据卷。禁止使用 `down -v` 清理正式实例。

## Offline installation

Verify the archive and extract it on an offline host with Docker running Linux containers on the same CPU architecture and Compose 2.24.4 or later. Pick one command above, replacing the example address with the server’s private IPv4. The installer verifies and imports the local images, disables builds and pulls, then prints the HTTPS URLs and the command for retrieving the initial admin password.

Distribute only the verified public LAN CA certificate to authorized clients. Sign in as `admin`, change the password, configure your internal domain and add accounts. Use the full address in Webmail. No external DNS, mail relay or Internet access is needed. Keep all volumes, including credentials, mail, the database and the CA, together when backing up or moving the installation. Choose distinct ports when running both engines. Running the installer again requires the original environment values.

The application source is MIT licensed. The bundled Docker images and their dependencies retain their respective upstream licenses. Stalwart is a separate service. Review those licenses before redistributing an installation kit.
