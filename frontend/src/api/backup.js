import request from './index'
import { getToken, expireSession } from '../session'
import { readProgress } from '../utils/transfer'

async function runBackup(path, onProgress) {
  const token = getToken()
  const response = await fetch('/api/backup/' + path, {
    method: 'POST',
    headers: { Authorization: 'Bearer ' + token, Accept: 'text/event-stream' }
  })
  if (!response.ok) {
    if (response.status === 401) expireSession(token)
    const data = await response.json().catch(() => ({}))
    throw new Error(data.detail || '备份操作失败，HTTP ' + response.status)
  }
  if (!response.headers.get('content-type')?.includes('text/event-stream')) {
    throw new Error('服务未返回进度流，请检查后端和反向代理')
  }
  return readProgress(response.body, onProgress)
}

const transfer = { rawResponse: true, timeout: 0, silent: true }
export const backupApi = {
  list: () => request.get('/backup/list', { rawResponse: true }),
  create: onProgress => runBackup('create-with-progress', onProgress),
  restore: (name, onProgress) => runBackup('restore-with-progress/' + encodeURIComponent(name), onProgress),
  remove: name => request.delete('/backup/delete/' + encodeURIComponent(name), { rawResponse: true }),
  upload(file, onUploadProgress) {
    const form = new FormData()
    form.append('file', file)
    return request.post('/backup/upload', form, { ...transfer, onUploadProgress })
  },
  async download(name, onDownloadProgress) {
    try {
      return await request.get('/backup/download/' + encodeURIComponent(name), {
        ...transfer, responseType: 'blob', onDownloadProgress
      })
    } catch (error) {
      const body = error.response?.data
      if (body instanceof Blob) {
        error.response.data = await body.text().then(JSON.parse).catch(() => ({}))
      }
      throw error
    }
  }
}
