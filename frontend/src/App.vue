<template>
  <el-config-provider :locale="zhCn">
    <router-view v-if="route.path === '/login'" />
    <div v-else-if="currentUser" class="shell" @keydown.esc="menuOpen = false">
      <button v-if="menuOpen" class="menu-backdrop" aria-label="关闭导航" @click="menuOpen = false" />
      <aside class="sidebar" :class="{ open: menuOpen }" aria-label="管理导航">
        <div class="brand">
          <img v-if="settings.Logo地址" :src="settings.Logo地址" alt="" />
          <el-icon v-else :size="23"><Message /></el-icon>
          <span>{{ systemName }}</span>
        </div>
        <el-menu router :default-active="route.path" background-color="#243953"
          text-color="#d4deec" active-text-color="#fff" @select="menuOpen = false">
          <template v-for="item in menu" :key="item.key">
            <el-sub-menu v-if="item.children" :index="item.key">
              <template #title>
                <el-icon><component :is="icons[item.key]" /></el-icon>
                <span>{{ item.key }}</span>
              </template>
              <el-menu-item v-for="child in item.children" :key="child.path" :index="child.path">
                {{ child.meta.title }}
              </el-menu-item>
            </el-sub-menu>
            <el-menu-item v-else :index="item.key">
              <el-icon><component :is="icons[item.key]" /></el-icon>
              <span>{{ item.title }}</span>
            </el-menu-item>
          </template>
        </el-menu>
      </aside>
      <div class="workspace">
        <header class="topbar">
          <button class="menu-toggle" aria-label="切换导航" :aria-expanded="menuOpen" @click="menuOpen = !menuOpen">
            <el-icon :size="22"><Menu /></el-icon>
          </button>
          <h1>{{ route.meta.title }}</h1>
          <span class="version">Rust · {{ releaseVersion }}</span>
          <el-tag size="small" class="role-tag" :type="roleType">{{ currentUser.角色 }}</el-tag>
          <el-dropdown @command="handleCommand">
            <button class="profile">
              <el-icon><User /></el-icon>
              <span>{{ currentUser.用户名 }}</span>
              <el-icon><ArrowDown /></el-icon>
            </button>
            <template #dropdown>
              <el-dropdown-menu>
                <el-dropdown-item command="accountSecurity">
                  <el-icon><Lock /></el-icon>账户安全设置
                </el-dropdown-item>
                <el-dropdown-item command="logout" divided>
                  <el-icon><SwitchButton /></el-icon>退出登录
                </el-dropdown-item>
              </el-dropdown-menu>
            </template>
          </el-dropdown>
        </header>
        <main ref="main" class="page"><router-view /></main>
      </div>
    </div>
  </el-config-provider>
</template>

<script setup>
import { version as releaseVersion } from '../package.json'
import { computed, onUnmounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { ElMessage, ElMessageBox } from 'element-plus'
import zhCn from 'element-plus/es/locale/lang/zh-cn'
import {
  ArrowDown, DataAnalysis, Document, Files, Lock, Menu, Message, Setting, SwitchButton,
  User, UserFilled, Warning, Tools
} from '@element-plus/icons-vue'
import { authApi, settingsApi } from './api'
import { menuRoutes } from './router'
import { getToken, currentUser, clearSession } from './session'
import { canAccess, inactivityState } from './utils/access'

const router = useRouter()
const route = useRoute()
const main = ref(null)
const menuOpen = ref(false)
const settings = ref({})
const systemName = computed(() => settings.value.系统名称 || '企业邮件安全管理')
const roleType = computed(() => ({
  超级管理员: 'danger', 高级管理员: 'warning', 审计员: 'success'
}[currentUser.value?.角色] || 'info'))

const icons = {
  '/dashboard': DataAnalysis, 用户管理: User, 内容安全: Lock, 审计管理: Document,
  安全审核: Warning, 系统配置: Tools, '/admins': UserFilled, '/settings': Setting,
  '/backup': Files, '/account-security': Lock
}
const menu = computed(() => {
  const items = new Map()
  for (const page of menuRoutes) {
    if (!canAccess(currentUser.value, page.meta)) continue
    const { group, title } = page.meta
    if (!group) items.set(page.path, { key: page.path, title })
    else {
      if (!items.has(group)) items.set(group, { key: group, children: [] })
      items.get(group).children.push(page)
    }
  }
  return [...items.values()]
})

async function loadSettings() {
  const token = getToken()
  if (!token) return
  try {
    const result = await settingsApi.get()
    if (getToken() === token) settings.value = result.data || {}
  } catch {
    // 设置请求失败时继续使用默认名称与超时值。
  }
}

let lastActivity = Date.now()
let warned = false
let leaving = false
function markActive() {
  lastActivity = Date.now()
  warned = false
}
function checkInactivity() {
  if (!currentUser.value || leaving) return
  const minutes = Number(settings.value.登录超时时间) || 5
  const state = inactivityState(Date.now() - lastActivity, minutes)
  if (state === 'expired') logout(true)
  else if (state === 'warning' && !warned) {
    warned = true
    ElMessage.warning('连续无操作将在 30 秒内自动退出，操作页面可继续使用。')
  }
}

async function logout(automatic = false) {
  if (leaving) return
  leaving = true
  try {
    await authApi.logout()
  } catch {
    // 网络异常也要结束本地登录。
  } finally {
    clearSession()
    ElMessageBox.close()
    await router.replace('/login')
    leaving = false
    if (automatic) ElMessage.warning('由于长时间无操作，已自动登出')
    else ElMessage.success('已退出登录')
  }
}

async function handleCommand(command) {
  if (command === 'accountSecurity') return router.push('/account-security')
  if (command === 'logout') {
    const confirmed = await ElMessageBox.confirm('确定要退出登录吗？', '提示', {
      type: 'warning', confirmButtonText: '确定', cancelButtonText: '取消'
    }).then(() => true, () => false)
    if (confirmed) await logout()
  }
}

watch(() => route.path, () => {
  menuOpen.value = false
  main.value?.scrollTo(0, 0)
})
watch(currentUser, (user, previous, onCleanup) => {
  if (!user) {
    settings.value = {}
    return
  }
  loadSettings()
  markActive()
  const timer = window.setInterval(checkInactivity, 5000)
  const events = ['pointerdown', 'pointermove', 'keydown', 'scroll', 'touchstart']
  for (const event of events) document.addEventListener(event, markActive, { passive: true, capture: true })
  document.addEventListener('visibilitychange', checkInactivity)
  onCleanup(() => {
    clearInterval(timer)
    for (const event of events) document.removeEventListener(event, markActive, true)
    document.removeEventListener('visibilitychange', checkInactivity)
  })
}, { immediate: true })

window.addEventListener('settings-changed', loadSettings)
onUnmounted(() => window.removeEventListener('settings-changed', loadSettings))
</script>
