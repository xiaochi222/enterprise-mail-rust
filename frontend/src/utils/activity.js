// 与 2.5.5 版 Compose 中的数据库和 API 时区保持一致。
const dateFormat = new Intl.DateTimeFormat('sv-SE', {
  timeZone: 'Asia/Shanghai', year: 'numeric', month: '2-digit', day: '2-digit'
})

export function recentActivity(rows, now = new Date()) {
  const byDate = new Map(rows.map(row => [row.日期, row]))
  return Array.from({ length: 7 }, (_, i) => {
    const date = dateFormat.format(now.getTime() - (6 - i) * 86400000)
    const row = byDate.get(date)
    return {
      date, label: date.slice(5).replace('-', '/'),
      sent: Number(row?.发送数) || 0,
      received: Number(row?.接收数) || 0,
      total: Number(row?.邮件总数) || 0
    }
  })
}

// PostgreSQL 按上海时区的日历日期计算天数，不受查看后台的电脑时区影响。
export function getPasswordExpireInfo(row, now = new Date()) {
  const limit = Number(row.密码过期天数)
  if (limit === 0) return '永不过期'
  if (!Number.isFinite(limit) || limit < 0) return '未设置有效期'
  let age = row.密码使用天数
  if (!Number.isInteger(age)) {
    const changed = String(row.密码修改时间 || '').match(/^\d{4}-\d{2}-\d{2}/)?.[0]
    const start = Date.parse(changed + 'T00:00:00Z')
    if (!Number.isFinite(start)) return '暂无修改时间'
    age = (Date.parse(dateFormat.format(now) + 'T00:00:00Z') - start) / 86400000
  }
  const days = limit - Math.max(0, age)
  return days < 0 ? `已过期${-days}天` : `还有${days}天过期`
}
