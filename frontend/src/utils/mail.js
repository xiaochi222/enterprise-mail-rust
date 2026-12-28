// HTML 邮件在独立的无权限 iframe 中显示，阻止正文加载远程资源。
export function mailDocument(html) {
  const policy = "default-src 'none'; img-src data:; style-src 'unsafe-inline'; form-action 'none'; base-uri 'none'"
  return `<!doctype html><html><head><meta http-equiv="Content-Security-Policy" content="${policy}">
    <style>body{overflow-wrap:anywhere;font:14px/1.6 sans-serif}img{max-width:100%}</style></head>
    <body>${html}</body></html>`
}
