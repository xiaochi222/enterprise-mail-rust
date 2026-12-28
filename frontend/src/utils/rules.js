import { splitAddresses } from './lists.js'

const asList = value => value == null ? [] : [value]

export function editRule(kind, row = {}) {
  const type = row.应用对象类型 || row.监管对象类型 || (kind === 'mailbox' ? '全部邮箱' : '用户')
  return {
    id: row.id, name: row.规则名称 || row.权限名称 || '', state: row.状态 ?? 1,
    type, ids: asList(row.应用对象id ?? row.监管对象id),
    mode: row.控制模式 || '白名单', direction: row.控制方向 || row.监管类型 || (kind === 'cc' ? '发送' : '双向'),
    domains: row.域名列表?.join('\n') || '',
    addresses: row.邮箱账号列表?.map(r => r.邮箱地址).join('\n') || '',
    entries: row.邮箱账号列表 || [],
    permission: row.权限类型 || '允许', priority: row.优先级 ?? 0,
    sources: asList(row.源用户组id), targets: asList(row.目标用户组id), isolation: row.隔离方向 || '双向',
    auditor: row.审核人邮箱 ?? '', hours: row.审核超时小时 ?? 24, expire: row.超时处理 ?? '自动拒绝',
    cc: splitAddresses(row.监管邮箱 || ''), visible: row.是否显示抄送 ?? 1
  }
}

export function ruleRequests(kind, form) {
  if (!form.name.trim()) throw new Error(kind === 'external' ? '请输入权限名称' : '请输入规则名称')
  const common = form.id ? { 状态: form.state } : {}
  if (kind === 'external') common.权限名称 = form.name.trim()
  else common.规则名称 = form.name.trim()

  if (kind === 'isolation') {
    if (!form.sources.length || !form.targets.length) throw new Error('请同时选择源用户组和目标用户组')
    const pairs = form.sources.flatMap(source => form.targets.filter(target => target !== source)
      .map(target => ({ ...common, 源用户组id: source, 目标用户组id: target, 隔离方向: form.isolation })))
    if (!pairs.length) throw new Error('源组和目标组必须不同')
    if (form.id && pairs.length !== 1) throw new Error('编辑时只可选择一对用户组')
    return pairs
  }

  const ids = ['全部用户', '全部邮箱', '全部域外'].includes(form.type) ? [null] : form.ids
  if (!ids.length) throw new Error('请选择' + form.type)
  if (form.id && ids.length !== 1) throw new Error('编辑时只可选择一个对象')
  if (kind === 'cc') {
    if (!form.cc.length) throw new Error('请选择抄送人邮箱')
    return ids.map(id => ({
      ...common, 监管对象类型: form.type, 监管对象id: id, 监管邮箱: form.cc.join(','),
      监管类型: form.direction, 是否显示抄送: form.visible
    }))
  }
  const fields = { ...common, 应用对象类型: form.type }
  if (kind === 'review') {
    if (!/^[^@\s<>]+@[^@\s<>]+$/.test(form.auditor)) throw new Error('请填写审核人邮箱')
    if (!Number.isInteger(form.hours) || form.hours < 1 || form.hours > 8760) throw new Error('请填写审核时限')
    Object.assign(fields, { 审核人邮箱: form.auditor, 审核超时小时: form.hours, 超时处理: form.expire })
  } else if (kind === 'external') {
    fields.权限类型 = form.permission
    fields.优先级 = form.priority ?? 0
  } else {
    fields.控制模式 = form.mode
    fields.控制方向 = form.direction
    if (kind === 'domain') {
      fields.域名列表 = splitAddresses(form.domains)
      if (!fields.域名列表.length) throw new Error('请输入域名列表')
    } else if (kind === 'mailbox') {
      const addresses = splitAddresses(form.addresses)
      if (!addresses.length) throw new Error('请输入邮箱地址列表')
      const invalid = addresses.find(address => !/^[^@\s<>]+@[^@\s<>]+$/.test(address))
      if (invalid) throw new Error('邮箱地址格式有误 ' + invalid)
      const notes = new Map(form.entries.map(entry => [entry.邮箱地址, entry.描述]))
      fields.邮箱账号列表 = addresses.map(邮箱地址 => ({ 邮箱地址, 描述: notes.get(邮箱地址) ?? null }))
    } else throw new Error('未知规则类型')
  }
  return ids.map(id => ({ ...fields, 应用对象id: id }))
}
