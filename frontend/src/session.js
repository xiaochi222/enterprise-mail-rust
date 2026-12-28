import { shallowRef } from 'vue'

export const currentUser = shallowRef(null)
export const getToken = () => localStorage.getItem('token')

export function setUser(profile) {
  if (!profile?.用户名 || !profile.角色) throw new Error('管理员信息不完整，请重新登录')
  const { id, 用户名, 角色, 权限 } = profile
  currentUser.value = { id, 用户名, 角色, 权限: Array.isArray(权限) ? 权限 : [] }
  localStorage.setItem('user', JSON.stringify(currentUser.value))
}

export function clearSession() {
  currentUser.value = null
  localStorage.removeItem('token')
  localStorage.removeItem('user')
}

// 过期的并发请求可能晚于新登录返回，不能清除另一会话。
export function expireSession(token) {
  if (token && token === getToken()) {
    clearSession()
    if (location.pathname !== '/login') location.replace('/login')
  }
}

window.addEventListener('storage', event => {
  if (event.key === 'token' || event.key === null) location.reload()
})
