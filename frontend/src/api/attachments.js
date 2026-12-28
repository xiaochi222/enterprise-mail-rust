import request, { errorMessage } from './index'
import { ElMessage } from 'element-plus'
import { saveFile } from '../utils/transfer'

const inlineTypes = new Set([
  'text/plain', 'text/csv', 'application/pdf', 'image/jpeg', 'image/png', 'image/gif', 'image/webp'
])

export function attachmentActions(resource) {
  const url = (id, index) => `/${resource}/${id}/attachments/${index}`
  async function download(id, index, filename) {
    try {
      const data = await request.get(url(id, index), {
        responseType: 'blob', params: { preview: false }, timeout: 0, silent: true
      })
      saveFile(data, filename || 'attachment')
    } catch (error) {
      const body = error.response?.data
      if (body instanceof Blob) error.response.data = await body.text().then(JSON.parse).catch(() => ({}))
      ElMessage.error(errorMessage(error))
    }
  }
  function preview(id, index, attachment) {
    if (!inlineTypes.has(attachment.附件类型)) {
      ElMessage.info('此类型不支持在线预览，已改为下载')
      return download(id, index, attachment.附件名称)
    }
    // 同源 GET 使用后端的 HttpOnly 会话 Cookie。让浏览器直接渲染并保留服务端响应头。
    window.open('/api' + url(id, index) + '?preview=true', '_blank', 'noopener,noreferrer')
  }
  return { download, preview }
}
