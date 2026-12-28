import axios from 'axios'
import { ElMessage } from 'element-plus'
import { expireSession, getToken } from '../session'

const request = axios.create({ baseURL: '/api', timeout: 30000 })

export function errorMessage(error) {
  const data = error.response?.data
  const detail = data?.detail ?? data?.message
  if (Array.isArray(detail)) {
    return detail.map(item => {
      const name = item.loc?.slice(1).join(' / ')
      return name ? name + ' 格式有误' : item.msg
    }).join('、')
  }
  if (typeof detail === 'string' && detail) return detail
  if (error.code === 'ECONNABORTED') return '请求超时，请稍后重试'
  if (error.code === 'ERR_NETWORK') return '无法连接管理服务，请检查网络和代理设置'
  if (error.response?.status >= 500) return '后台服务暂时不可用，请稍后重试'
  return error.message || '请求失败'
}

request.interceptors.request.use(config => {
  const token = getToken()
  if (token && !config.url.startsWith('/auth/login')) {
    config.headers.Authorization = 'Bearer ' + token
  }
  return config
})

function fail(error) {
  if (axios.isCancel(error)) return Promise.reject(error)
  const config = error.config || {}
  const status = error.response?.status
  if (status === 401 || error.response?.data?.code === 401) {
    expireSession(config.headers?.Authorization?.slice(7))
  }
  if (!config.silent) {
    ElMessage({ type: 'error', message: errorMessage(error), grouping: true })
  }
  return Promise.reject(error)
}

request.interceptors.response.use(response => {
  const { data, config } = response
  // 文件、备份列表及进度相关接口没有统一的 code/data 包装。
  if (config.responseType === 'blob') return data
  if (data?.code !== undefined && data.code !== 200) {
    return fail(Object.assign(new Error(data.message || '请求失败'), { config, response }))
  }
  if (data?.code === 200 || (config.rawResponse && data && typeof data === 'object')) return data
  return fail(Object.assign(new Error('管理接口返回了非预期内容，请检查代理地址'), { config, response }))
}, fail)

export default request

// ==================== 认证管理 ====================
export const authApi = {
  login: (data) => request.post('/auth/login', data),
  loginWithGoogleAuth: (data) => request.post('/auth/login/google-auth', data),
  logout: () => request.post('/auth/logout'),
  getMe: () => request.get('/auth/me'),
  changePassword: (data) => request.post('/auth/change-password', data),
  // 管理员管理
  getAdmins: () => request.get('/auth/admins'),
  getRoles: () => request.get('/auth/roles'),
  createAdmin: (data) => request.post('/auth/admins', data),
  updateAdmin: (id, data) => request.put(`/auth/admins/${id}`, data),
  deleteAdmin: (id) => request.delete(`/auth/admins/${id}`),
  // 谷歌验证
  getGoogleAuthStatus: () => request.get('/auth/google-auth/status'),
  generateGoogleAuthQR: () => request.post('/auth/google-auth/generate'),
  bindGoogleAuth: (data) => request.post('/auth/google-auth/bind', data),
  disableGoogleAuth: (data) => request.post('/auth/google-auth/disable', data)
}

// ==================== 用户管理 ====================
export const userApi = {
  getList: (params) => request.get('/users', { params }),
  create: (data) => request.post('/users', data),
  update: (id, data) => request.put(`/users/${id}`, data),
  delete: (id) => request.delete(`/users/${id}`)
}

// ==================== 用户组管理 ====================
export const userGroupApi = {
  getList: (params) => request.get('/user-groups', { params }),
  create: (data) => request.post('/user-groups', data),
  update: (id, data) => request.put(`/user-groups/${id}`, data),
  delete: (id) => request.delete(`/user-groups/${id}`),
  getMembers: (id) => request.get(`/user-groups/${id}/members`),
  addMembers: (id, data) => request.post(`/user-groups/${id}/members`, data),
  removeMember: (groupId, userId) => request.delete(`/user-groups/${groupId}/members/${userId}`),
  batchRemoveMembers: (groupId, data) => request.post(`/user-groups/${groupId}/members/batch-remove`, data)
}

// ==================== 域名控制规则 ====================
export const domainRuleApi = {
  getList: (params) => request.get('/domain-rules', { params }),
  create: (data) => request.post('/domain-rules', data),
  update: (id, data) => request.put(`/domain-rules/${id}`, data),
  delete: (id) => request.delete(`/domain-rules/${id}`)
}

// ==================== 域外发送权限 ====================
export const externalPermissionApi = {
  getList: (params) => request.get('/external-permissions', { params }),
  create: (data) => request.post('/external-permissions', data),
  update: (id, data) => request.put(`/external-permissions/${id}`, data),
  delete: (id) => request.delete(`/external-permissions/${id}`)
}

// ==================== 用户组隔离规则 ====================
export const isolationRuleApi = {
  getList: (params) => request.get('/group-isolation-rules', { params }),
  create: (data) => request.post('/group-isolation-rules', data),
  update: (id, data) => request.put(`/group-isolation-rules/${id}`, data),
  delete: (id) => request.delete(`/group-isolation-rules/${id}`)
}

// ==================== 强制抄送规则 ====================
export const ccRuleApi = {
  getList: (params) => request.get('/cc-rules', { params }),
  create: (data) => request.post('/cc-rules', data),
  update: (id, data) => request.put(`/cc-rules/${id}`, data),
  delete: (id) => request.delete(`/cc-rules/${id}`)
}

// ==================== 敏感词库 ====================
export const sensitiveWordApi = {
  getList: (params) => request.get('/sensitive-words', { params }),
  create: (data) => request.post('/sensitive-words', data),
  update: (id, data) => request.put(`/sensitive-words/${id}`, data),
  delete: (id) => request.delete(`/sensitive-words/${id}`)
}

// ==================== 附件规则 ====================
export const attachmentRuleApi = {
  getList: (params) => request.get('/attachment-rules', { params }),
  create: (data) => request.post('/attachment-rules', data),
  delete: (id) => request.delete(`/attachment-rules/${id}`)
}

// ==================== 邮件审核规则 ====================
export const auditRuleApi = {
  getList: (params) => request.get('/audit-rules', { params }),
  create: (data) => request.post('/audit-rules', data),
  update: (id, data) => request.put(`/audit-rules/${id}`, data),
  delete: (id) => request.delete(`/audit-rules/${id}`)
}

// ==================== 待审核邮件 ====================
export const pendingEmailApi = {
  getList: (params) => request.get('/pending-emails', { params }),
  getDetail: (id) => request.get(`/pending-emails/${id}`),
  audit: (id, data) => request.post(`/pending-emails/${id}/audit`, data)
}

// ==================== 审计日志 ====================
export const auditLogApi = {
  getList: (params) => request.get('/audit-logs', { params }),
  getOptions: () => request.get('/audit-logs/options')
}

// ==================== 统计数据 ====================
export const statsApi = {
  getStats: () => request.get('/stats'),
  getDeployment: () => request.get('/clamav/stats', { silent: true }),
  getDailyStats: (days) => request.get('/stats/daily', { params: { days } })
}

// ==================== 企业域名管理 ====================
export const domainApi = {
  getList: (params) => request.get('/domains', { params }),
  create: (data) => request.post('/domains', data),
  update: (id, data) => request.put(`/domains/${id}`, data),
  delete: (id) => request.delete(`/domains/${id}`),
  checkDns: (id) => request.get(`/domains/${id}/check-dns`, { silent: true }),
  getDnsRecords: (id) => request.get(`/domains/${id}/dns-records`),
  regenerateDns: (id, regenerateDkim = false) => request.post(`/domains/${id}/regenerate-dns`, null, { params: { regenerate_dkim: regenerateDkim } })
}

// ==================== 邮箱别名管理 ====================
export const emailAliasApi = {
  getList: (params) => request.get('/email-aliases', { params }),
  create: (data) => request.post('/email-aliases', data),
  update: (id, data) => request.put(`/email-aliases/${id}`, data),
  delete: (id) => request.delete(`/email-aliases/${id}`)
}

// ==================== 邮件分发组管理 ====================
export const distributionGroupApi = {
  getList: (params) => request.get('/distribution-groups', { params }),
  create: (data) => request.post('/distribution-groups', data),
  update: (id, data, params) => request.put(`/distribution-groups/${id}`, data, { params }),
  delete: (id) => request.delete(`/distribution-groups/${id}`),
  getMembers: (id) => request.get(`/distribution-groups/${id}/members`),
  addMembers: (id, data) => request.post(`/distribution-groups/${id}/members`, data),
  removeMember: (groupId, memberId) => request.delete(`/distribution-groups/${groupId}/members/${memberId}`),
  batchRemoveMembers: (groupId, data) => request.post(`/distribution-groups/${groupId}/members/batch-remove`, data)
}

export const mailboxRuleApi = {
  getList: (params) => request.get('/mailbox-blackwhitelist-rules', { params }),
  create: (data) => request.post('/mailbox-blackwhitelist-rules', data),
  update: (id, data) => request.put(`/mailbox-blackwhitelist-rules/${id}`, data),
  delete: (id) => request.delete(`/mailbox-blackwhitelist-rules/${id}`)
}

// ==================== 邮箱账号凭证管理 ====================
export const emailAccountApi = {
  getList: (params) => request.get('/email-accounts', { params })
}

// ==================== 系统设置 ====================
export const settingsApi = {
  get: () => request.get('/settings'),
  update: (data) => request.put('/settings', data),
  uploadLogo: (file, logoType = 'admin') => {
    const formData = new FormData()
    formData.append('file', file)
    return request.post(`/settings/upload-logo?logo_type=${logoType}`, formData)
  },
  uploadRoundcubeLogo: (file) => {
    const formData = new FormData()
    formData.append('file', file)
    return request.post('/settings/upload-roundcube-logo', formData)
  },
  syncRoundcubeLogo: () => request.post('/settings/sync-roundcube-logo'),
  backup: () => request.get('/settings/backup'),
  restore: (data) => request.post('/settings/restore', data),
  clearAllData: confirmation => request.delete('/settings/clear-all-data', { data: { 确认: confirmation } }),

  // 配置备份历史管理
  createBackup: (data) => request.post('/settings/backup-history', data),
  getBackupHistory: () => request.get('/settings/backup-history'),
  getBackupDetail: (id) => request.get(`/settings/backup-history/${id}`),
  restoreFromHistory: (id) => request.post(`/settings/restore-from-history/${id}`),
  deleteBackup: (id) => request.delete(`/settings/backup-history/${id}`)
}
