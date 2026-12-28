// 管理接口每页最多 100 条。选择器必须包含所有可用的对象。
export async function allPages(fetchPage, params = {}) {
  const rows = []
  for (let page = 1; ; page++) {
    const batch = await fetchPage({ ...params, page, page_size: 100 })
    if (!Array.isArray(batch.data)) throw new Error('列表格式错误')
    if (batch.page != null && Number(batch.page) !== page) throw new Error('分页结果与请求不一致')
    rows.push(...batch.data)
    if (!batch.data.length || batch.total == null || rows.length >= Number(batch.total)) return rows
    if (!Number.isFinite(Number(batch.total))) throw new Error('列表总数格式错误')
  }
}

export function splitAddresses(text) {
  return [...new Set(text.trim().split(/[\s,;，；]+/).filter(Boolean))]
}

export function dnsState(result, record) {
  const key = record.记录类型 + '_' + record.主机记录
  const values = result.actual_values?.[key]
  const actual = Array.isArray(values) ? values.join(', ') : values
  const match = result.status?.[key]
  const status = match === true ? 'resolved' : match !== false ? 'unavailable' : actual ? 'mismatch' : 'missing'
  return { ...record, actual, status }
}

// 待处理徽标显示全局待审核数量。只有列表覆盖全部记录时才可在本地计数。
export async function pendingCount(result, filters, fetchPage) {
  const { 审核状态, ...others } = filters
  if (!Object.values(others).some(Boolean)) {
    if (审核状态 === '待审核') return result.total
    if (!审核状态 && result.total === result.data.length) {
      return result.data.filter(item => item.审核状态 === '待审核').length
    }
  }
  const pending = await fetchPage({ 审核状态: '待审核', page: 1, page_size: 1 })
  return pending.total
}
