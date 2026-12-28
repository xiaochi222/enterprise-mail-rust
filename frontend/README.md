# 企业邮箱管理后台 · Rust 版

作者 **谢嘉鑫** · [MIT 许可证](../LICENSE)

管理端使用 Vue 3、Vue Router、Element Plus、Axios 和 Vite。登录后有 16 个业务页面，视图在 `src/views`，页面权限集中在 `src/utils/access.js`，API 封装在 `src/api`。

## 开发与构建

先按 [上级说明](../README.md) 启动服务。已用 Node.js 22、npm 10 验证以下命令，在本目录执行。

```powershell
npm.cmd ci
npm.cmd run dev
```

开发入口为 [127.0.0.1:25173](http://127.0.0.1:25173/)。默认把 `/api` 和 `/uploads` 转发到本机 24183 端口。如需改用其他开发服务，复制 `.env.example` 为 `.env.local` 并修改 `MAIL_API_TARGET`。不要把数据库密码或后台令牌放进前端环境变量。

```powershell
npm.cmd run build
npm.cmd run preview
```

构建结果在 `dist`。更新部署时回到仓库根目录执行 `docker compose up -d --build api`。Vite 预览默认使用 [127.0.0.1:24174](http://127.0.0.1:24174/)。
