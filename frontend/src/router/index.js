import { createRouter, createWebHistory } from 'vue-router'
import { authApi } from '../api'
import { currentUser, getToken, clearSession, setUser } from '../session'
import { canAccess } from '../utils/access'

const pages = import.meta.glob('../views/*.vue')

// 菜单和直达路由共用权限定义。服务端对每次接口请求再次校验。
function page(path, name, title, group, permission, superAdmin = false) {
  return { path, name, component: pages[`../views/${name}.vue`], meta: { title, group, permission, superAdmin } }
}

export const menuRoutes = [
  page('/dashboard', 'Dashboard', '仪表盘'),
  page('/users', 'UserList', '用户列表', '用户管理', '用户管理'),
  page('/user-groups', 'UserGroups', '用户组', '用户管理', '用户组管理'),
  page('/departments', 'DepartmentManagement', '部门管理', '用户管理', '部门管理'),
  page('/sensitive-words', 'SensitiveWords', '敏感词库', '内容安全', '敏感词管理'),
  page('/rules', 'RuleManagement', '规则管理', '内容安全', '规则管理'),
  page('/audit-logs', 'AuditLogs', '审计日志', '审计管理', '审计日志'),
  page('/mail-records', 'MailRecordsManagement', '邮件收发记录', '审计管理', '邮件收发记录'),
  page('/pending-emails', 'PendingEmails', '待审核邮件', '安全审核', '待审核邮件'),
  page('/domains', 'DomainManagement', '域名与邮箱管理', '系统配置', '域名管理'),
  page('/distribution-groups', 'DistributionGroups', '邮件分发组', '系统配置', '域名管理'),
  page('/email-accounts', 'EmailAccountManagement', '邮箱账号凭证', '系统配置', '邮箱账号'),
  page('/admins', 'AdminManagement', '管理员管理', null, null, true),
  page('/settings', 'SystemSettings', '系统设置', null, null, true),
  page('/backup', 'BackupManagement', '数据库备份', null, null, true),
  page('/account-security', 'AccountSecurity', '账户安全')
]

const router = createRouter({
  history: createWebHistory(),
  routes: [
    { path: '/', redirect: '/dashboard' },
    page('/login', 'Login', '管理登录'),
    ...menuRoutes,
    { path: '/:pathMatch(.*)*', redirect: '/dashboard' }
  ]
})

router.beforeEach(async to => {
  // 登录响应不含管理员 id。首次登录及刷新时使用 /me 校验并补齐身份。
  if (getToken() && !currentUser.value) {
    try {
      const { data } = await authApi.getMe()
      setUser(data)
    } catch {
      clearSession()
    }
  }
  if (to.path === '/login') return getToken() ? '/dashboard' : true
  if (!getToken()) return '/login'
  if (!canAccess(currentUser.value, to.meta)) return '/dashboard'
  return true
})

router.afterEach(to => { document.title = to.meta.title + ' · 企业邮箱管理' })
export default router
