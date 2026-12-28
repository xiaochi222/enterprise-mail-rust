// /auth/me 提供自定义权限，未自定义时使用与后端相同的角色权限。
const roles = {
  高级管理员: ['用户管理', '用户组管理', '部门管理', '敏感词管理', '规则管理',
    '审计日志', '邮件归档', '邮件收发记录', '待审核邮件', '域名管理', '邮箱账号'],
  审计员: ['审计日志', '邮件归档', '邮件收发记录', '待审核邮件'],
  普通管理员: ['用户管理', '用户组管理', '部门管理']
}

export function canAccess(user, meta = {}) {
  if (!user) return false
  if (user.角色 === '超级管理员') return true
  if (meta.superAdmin) return false
  if (!meta.permission) return true
  const defaults = Object.hasOwn(roles, user.角色) ? roles[user.角色] : []
  const permissions = Array.isArray(user.权限) && user.权限.length ? user.权限 : defaults
  return permissions.includes(meta.permission)
}

export function inactivityState(elapsedMs, minutes) {
  const remaining = minutes * 60000 - elapsedMs
  return remaining <= 0 ? 'expired' : remaining <= 30000 ? 'warning' : 'active'
}
