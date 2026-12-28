import { createApp } from 'vue'
import {
  ElButton, ElConfigProvider, ElDialog, ElDropdown, ElDropdownItem, ElDropdownMenu,
  ElIcon, ElLoading, ElMenu, ElMenuItem, ElSubMenu, ElTag
} from 'element-plus'
import 'element-plus/dist/index.css'
import { Lock, User } from '@element-plus/icons-vue'
import App from './App.vue'
import router from './router'
import './styles.css'

const app = createApp(App)
for (const component of [
  ElButton, ElConfigProvider, ElDialog, ElDropdown, ElDropdownItem, ElDropdownMenu,
  ElIcon, ElMenu, ElMenuItem, ElSubMenu, ElTag, Lock, User
]) app.component(component.name, component)
app.use(ElLoading)
app.use(router)
router.isReady().then(() => app.mount('#app'))
