export function saveFile(blob, filename) {
  const url = URL.createObjectURL(blob)
  const link = document.createElement('a')
  link.href = url
  link.download = filename
  document.body.appendChild(link)
  link.click()
  link.remove()
  // 浏览器开始读取文件后再释放 URL，避免下载空文件。
  window.setTimeout(() => URL.revokeObjectURL(url), 30000)
}

export function saveJson(data, filename) {
  saveFile(new Blob([JSON.stringify(data, null, 2)], { type: 'application/json' }), filename)
}

// SSE 消息、中文字符以及 CRLF 都可能跨多个网络分块。
export async function readProgress(stream, onProgress) {
  if (!stream) throw new Error('没有收到备份进度')
  const reader = stream.getReader()
  const decoder = new TextDecoder()
  let pending = ''
  try {
    while (true) {
      const { value, done } = await reader.read()
      pending += decoder.decode(value, { stream: !done })
      const events = pending.split(/\r?\n\r?\n/)
      pending = done ? '' : events.pop()
      for (const event of events) {
        const data = event.split(/\r?\n/)
          .filter(line => line.startsWith('data:'))
          .map(line => line.substring(5).trimStart()).join('\n')
        if (!data) continue
        const detail = JSON.parse(data)
        if (detail.status === 'error') throw new Error(detail.message || '备份操作失败')
        onProgress(detail)
        if (detail.status === 'complete') return detail
      }
      if (done) throw new Error('进度连接已断开，请刷新列表确认结果后再操作')
    }
  } finally {
    await reader.cancel().catch(() => {})
    reader.releaseLock()
  }
}
