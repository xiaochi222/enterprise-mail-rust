<template>
  <div class="login-container">
    <div class="login-box">
      <h2 class="login-title">企业邮件安全管理系统</h2>

      <!-- 第一步：输入用户名密码 -->
      <el-form @submit.prevent="handleLogin" v-if="!needGoogleAuth" :model="loginForm" :rules="rules" ref="loginFormRef" label-width="0">
        <el-form-item prop="用户名">
          <el-input
            v-model.trim="loginForm.用户名"
            autocomplete="username"
            prefix-icon="User"
            placeholder="请输入用户名"
            size="large"
          />
        </el-form-item>
        <el-form-item prop="密码">
          <el-input
            v-model="loginForm.密码"
            autocomplete="current-password"
            prefix-icon="Lock"
            type="password"
            placeholder="请输入密码"
            size="large"
            show-password
          />
        </el-form-item>
        <el-form-item>
          <el-button
            type="primary"
            size="large"
            style="width: 100%"
            :loading="loading"
            native-type="submit"
          >
            登 录
          </el-button>
        </el-form-item>
      </el-form>

      <!-- 第二步：输入谷歌验证码 -->
      <el-form @submit.prevent="handleGoogleAuthLogin" v-else :model="googleAuthForm" ref="googleAuthFormRef" label-width="0">
        <el-alert
          type="info"
          :closable="false"
          show-icon
          style="margin-bottom: 20px;"
        >
          <template #title>
            <div>账户已启用谷歌验证保护<br/>请输入谷歌验证器中的6位动态验证码</div>
          </template>
        </el-alert>

        <el-form-item prop="验证码">
          <el-input
            v-model.trim="googleAuthForm.验证码"
            inputmode="numeric"
            autocomplete="one-time-code"
            prefix-icon="Lock"
            placeholder="请输入6位验证码"
            size="large"
            maxlength="6"
          />
        </el-form-item>
        <el-form-item>
          <el-button
            type="primary"
            size="large"
            style="width: 100%"
            :loading="loading"
            native-type="submit"
          >
            验证并登录
          </el-button>
        </el-form-item>
        <el-form-item>
          <el-button
            size="large"
            style="width: 100%"
            :disabled="loading"
            @click="handleBack"
          >
            返回
          </el-button>
        </el-form-item>
      </el-form>

      <div class="login-footer">Rust 版 · {{ releaseVersion }}</div>
    </div>
  </div>
</template>

<script setup>
import { version as releaseVersion } from '../../package.json'
import {
  ElAlert, ElForm, ElFormItem, ElInput
} from 'element-plus'
import { ref, reactive } from 'vue'
import { useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import { authApi } from '../api'

const router = useRouter()
const loginFormRef = ref(null)
const googleAuthFormRef = ref(null)
const loading = ref(false)
const needGoogleAuth = ref(false)

const loginForm = reactive({
  用户名: '',
  密码: ''
})

const googleAuthForm = reactive({
  验证码: ''
})

const rules = {
  用户名: [{ required: true, message: '请输入用户名', trigger: 'blur' }],
  密码: [{ required: true, message: '请输入密码', trigger: 'blur' }]
}

async function authenticate(verifyCode = false) {
  if (loading.value) return
  loading.value = true
  try {
    const { data } = verifyCode
      ? await authApi.loginWithGoogleAuth({ ...loginForm, 验证码: googleAuthForm.验证码 })
      : await authApi.login(loginForm)
    if (data.need_google_auth) {
      needGoogleAuth.value = true
      return
    }
    if (!data.token) return ElMessage.error('登录信息不完整')
    localStorage.setItem('token', data.token)
    await router.replace('/dashboard')
    if (router.currentRoute.value.path === '/dashboard') ElMessage.success('登录成功')
  } catch {
    // 请求错误由统一拦截器显示。
  } finally {
    loading.value = false
  }
}

async function handleLogin() {
  if (!await loginFormRef.value.validate().catch(() => false)) return
  await authenticate()
}

function handleGoogleAuthLogin() {
  if (!/^\d{6}$/.test(googleAuthForm.验证码)) return ElMessage.error('请输入6位数字验证码')
  return authenticate(true)
}

// 返回第一步
const handleBack = () => {
  needGoogleAuth.value = false
  googleAuthForm.验证码 = ''
}
</script>

<style scoped>
.login-container {
  min-height: 100vh;
  display: flex;
  align-items: center;
  justify-content: center;
  background: linear-gradient(135deg, #667eea 0%, #764ba2 100%);
}

.login-box {
  width: min(400px, calc(100% - 32px));
  padding: clamp(24px, 6vw, 40px);
  background: white;
  border-radius: 10px;
  box-shadow: 0 15px 35px rgba(0, 0, 0, 0.2);
}

.login-title {
  text-align: center;
  margin-bottom: 30px;
  color: #333;
  font-size: clamp(19px, 5.4vw, 24px);
}

.login-footer {
  text-align: center;
  margin-top: 20px;
  color: #999;
  font-size: 12px;
}
</style>
