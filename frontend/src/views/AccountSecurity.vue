<template>
  <div class="page-container">
    <el-row :gutter="20">
      <!-- 登录超时设置卡片 -->
      <el-col v-if="isSuperAdmin" :span="24" style="margin-bottom: 20px;">
        <el-card>
          <template #header>
            <div class="card-header">
              <span>登录超时设置</span>
            </div>
          </template>
          <div class="timeout-setting-content">
            <el-alert type="info" :closable="false" show-icon style="margin-bottom: 20px;">
              <template #title>
                <div style="line-height: 1.6;">
                  设置Web登录后台的超时时间，超过设定时间没有操作将自动登出<br/>
                  提高账户安全性，防止长时间离开导致的安全风险
                </div>
              </template>
            </el-alert>

            <el-form label-width="120px" style="max-width: 600px;">
              <el-form-item label="超时时间">
                <el-select v-model="timeoutSettings.登录超时时间" placeholder="请选择超时时间" style="width: 200px;">
                  <el-option label="1分钟" :value="1" />
                  <el-option label="3分钟" :value="3" />
                  <el-option label="5分钟" :value="5" />
                  <el-option label="10分钟" :value="10" />
                  <el-option label="15分钟" :value="15" />
                  <el-option label="30分钟" :value="30" />
                  <el-option label="60分钟" :value="60" />
                </el-select>
                <div style="color: #909399; font-size: 12px; margin-top: 5px;">
                  当前设置：{{ timeoutSettings.登录超时时间 }}分钟无操作后自动登出
                </div>
              </el-form-item>
              <el-form-item>
                <el-button type="primary" :loading="savingTimeout" @click="saveTimeoutSettings">
                  保存设置
                </el-button>
              </el-form-item>
            </el-form>
          </div>
        </el-card>
      </el-col>

      <!-- 修改密码卡片 -->
      <el-col :xs="24" :sm="12" style="margin-bottom: 16px">
        <el-card>
          <template #header>
            <div class="card-header">
              <span>修改密码</span>
            </div>
          </template>
          <el-form :model="passwordForm" :rules="passwordRules" ref="passwordFormRef" label-width="100px">
            <el-form-item label="旧密码" prop="旧密码">
              <el-input
                v-model="passwordForm.旧密码"
                type="password"
                show-password
                placeholder="请输入旧密码"
              />
            </el-form-item>
            <el-form-item label="新密码" prop="新密码">
              <el-input
                v-model="passwordForm.新密码"
                type="password"
                show-password
                placeholder="请输入新密码（至少6位）"
              />
            </el-form-item>
            <el-form-item label="确认密码" prop="确认密码">
              <el-input
                v-model="passwordForm.确认密码"
                type="password"
                show-password
                placeholder="请再次输入新密码"
              />
            </el-form-item>
            <el-form-item>
              <el-button type="primary" :loading="changingPassword" @click="handleChangePassword">
                修改密码
              </el-button>
            </el-form-item>
          </el-form>
        </el-card>
      </el-col>

      <!-- 谷歌验证卡片 -->
      <el-col :xs="24" :sm="12" style="margin-bottom: 16px">
        <el-card>
          <template #header>
            <div class="card-header">
              <span>谷歌验证（双因素认证）</span>
              <el-tag :type="googleAuthEnabled ? 'success' : 'info'">
                {{ googleAuthEnabled ? '已启用' : '未启用' }}
              </el-tag>
            </div>
          </template>

          <div class="google-auth-content" v-loading="loadingGoogleAuth">
            <template v-if="!googleAuthEnabled">
              <!-- 未启用状态 -->
              <div class="info-section">
                <el-alert type="info" :closable="false" show-icon>
                  <template #title>
                    <div style="line-height: 1.6;">
                      谷歌验证可以为您的账户提供额外的安全保护<br/>
                      启用后登录时需要输入手机谷歌验证器中的动态验证码
                    </div>
                  </template>
                </el-alert>
              </div>

              <template v-if="!qrcodeUrl">
                <!-- 显示启用按钮 -->
                <div class="action-section">
                  <el-button type="primary" @click="handleGenerateQR" :loading="generatingQR">
                    开始绑定谷歌验证
                  </el-button>
                </div>
              </template>

              <template v-else>
                <!-- 显示二维码和绑定步骤 -->
                <div class="qrcode-section">
                  <el-steps :active="1" align-center>
                    <el-step title="扫描二维码" />
                    <el-step title="输入验证码" />
                    <el-step title="完成绑定" />
                  </el-steps>

                  <div class="qrcode-container">
                    <img :src="qrcodeUrl" alt="谷歌验证二维码" class="qrcode-img" />
                    <div class="qrcode-tip">
                      <p><strong>步骤1：</strong>下载并安装谷歌验证器APP</p>
                      <p>• Android：Google Authenticator</p>
                      <p>• iOS：Google Authenticator</p>
                      <p><strong>步骤2：</strong>打开APP扫描上方二维码</p>
                      <p><strong>步骤3：</strong>输入APP中显示的6位验证码</p>
                    </div>
                  </div>

                  <el-form :model="bindForm" ref="bindFormRef" label-width="100px">
                    <el-form-item label="验证码" prop="验证码">
                      <el-input
                        v-model="bindForm.验证码"
                        placeholder="请输入6位验证码"
                        maxlength="6"
                        style="width: 200px;"
                      />
                    </el-form-item>
                    <el-form-item>
                      <el-button type="primary" :loading="binding" @click="handleBind">
                        确认绑定
                      </el-button>
                      <el-button @click="handleCancelBind">取消</el-button>
                    </el-form-item>
                  </el-form>

                  <div class="secret-backup">
                    <el-alert type="warning" :closable="false">
                      <template #title>
                        <div>
                          <strong>密钥备份（请妥善保存）：</strong>{{ secret }}<br/>
                          <small>如果无法扫描二维码，可以手动输入此密钥到谷歌验证器</small>
                        </div>
                      </template>
                    </el-alert>
                  </div>
                </div>
              </template>
            </template>

            <template v-else>
              <!-- 已启用状态 -->
              <div class="info-section">
                <el-alert type="success" :closable="false" show-icon>
                  <template #title>
                    <div>
                      您的账户已启用谷歌验证保护<br/>
                      登录时需要输入谷歌验证器中的动态验证码
                    </div>
                  </template>
                </el-alert>
              </div>

              <div class="action-section">
                <el-button type="danger" @click="showDisableDialog = true">
                  关闭谷歌验证
                </el-button>
              </div>
            </template>
          </div>
        </el-card>
      </el-col>
    </el-row>

    <!-- 关闭谷歌验证对话框 -->
    <el-dialog v-model="showDisableDialog" title="关闭谷歌验证" width="400px">
      <el-alert type="warning" :closable="false" show-icon style="margin-bottom: 20px;">
        关闭谷歌验证后，您的账户将失去双因素认证保护
      </el-alert>
      <el-form :model="disableForm" ref="disableFormRef" label-width="100px">
        <el-form-item label="验证码" prop="验证码">
          <el-input
            v-model="disableForm.验证码"
            placeholder="请输入当前验证码"
            maxlength="6"
          />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="showDisableDialog = false">取消</el-button>
        <el-button type="danger" :loading="disabling" @click="handleDisable">
          确认关闭
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup>
import {
  ElAlert, ElCard, ElForm, ElFormItem, ElInput, ElOption,
  ElRow, ElCol, ElSelect, ElStep, ElSteps
} from 'element-plus'
import { currentUser, clearSession } from '../session'
import { ref, reactive, onMounted } from 'vue'
import { ElMessage } from 'element-plus'
import { authApi, settingsApi } from '../api'

// 登录超时设置相关
const isSuperAdmin = currentUser.value?.角色 === '超级管理员'
const timeoutSettings = reactive({
  登录超时时间: 5
})
const savingTimeout = ref(false)

const loadTimeoutSettings = async () => {
  try {
    const res = await settingsApi.get()
    if (res.data && res.data.登录超时时间) {
      timeoutSettings.登录超时时间 = res.data.登录超时时间
    }
  } catch (error) {
    // 错误已在拦截器处理
  }
}

const saveTimeoutSettings = async () => {
  savingTimeout.value = true
  try {
    await settingsApi.update({ 登录超时时间: timeoutSettings.登录超时时间 })
    ElMessage.success('登录超时设置已保存')
    // 触发全局更新超时时间
    window.dispatchEvent(new Event('settings-changed'))
  } catch (error) {
    // 错误已在拦截器处理
  } finally {
    savingTimeout.value = false
  }
}

// 修改密码相关
const passwordFormRef = ref(null)
const changingPassword = ref(false)

const passwordForm = reactive({
  旧密码: '',
  新密码: '',
  确认密码: ''
})

const validateConfirmPassword = (rule, value, callback) => {
  if (value !== passwordForm.新密码) {
    callback(new Error('两次输入的密码不一致'))
  } else {
    callback()
  }
}

const passwordRules = {
  旧密码: [
    { required: true, message: '请输入旧密码', trigger: 'blur' }
  ],
  新密码: [
    { required: true, message: '请输入新密码', trigger: 'blur' },
    { min: 6, message: '密码至少6位', trigger: 'blur' }
  ],
  确认密码: [
    { required: true, message: '请确认新密码', trigger: 'blur' },
    { validator: validateConfirmPassword, trigger: 'blur' }
  ]
}

const handleChangePassword = async () => {
  if (!await passwordFormRef.value.validate().catch(() => false)) return
  changingPassword.value = true

  try {
    await authApi.changePassword({
      旧密码: passwordForm.旧密码,
      新密码: passwordForm.新密码
    })
    ElMessage.success('密码修改成功，请重新登录')

    // 清空表单
    passwordForm.旧密码 = ''
    passwordForm.新密码 = ''
    passwordForm.确认密码 = ''

    clearSession()
    window.location.replace('/login')
  } catch (error) {
    // 错误已在拦截器处理
  } finally {
    changingPassword.value = false
  }
}

// 谷歌验证相关
const loadingGoogleAuth = ref(false)
const googleAuthEnabled = ref(false)
const qrcodeUrl = ref('')
const secret = ref('')
const generatingQR = ref(false)
const binding = ref(false)
const bindFormRef = ref(null)

const bindForm = reactive({
  验证码: ''
})

// 关闭谷歌验证
const showDisableDialog = ref(false)
const disabling = ref(false)
const disableFormRef = ref(null)

const disableForm = reactive({
  验证码: ''
})

// 获取谷歌验证状态
const fetchGoogleAuthStatus = async () => {
  loadingGoogleAuth.value = true
  try {
    const res = await authApi.getGoogleAuthStatus()
    googleAuthEnabled.value = res.data.enabled
  } catch (error) {
    // 错误已在拦截器处理
  } finally {
    loadingGoogleAuth.value = false
  }
}

// 生成二维码
const handleGenerateQR = async () => {
  generatingQR.value = true
  try {
    const res = await authApi.generateGoogleAuthQR()
    qrcodeUrl.value = res.data.qrcode
    secret.value = res.data.secret
    ElMessage.success('二维码生成成功，请使用谷歌验证器扫描')
  } catch (error) {
    // 错误已在拦截器处理
  } finally {
    generatingQR.value = false
  }
}

// 取消绑定
const handleCancelBind = () => {
  qrcodeUrl.value = ''
  secret.value = ''
  bindForm.验证码 = ''
}

// 确认绑定
const handleBind = async () => {
  if (!/^\d{6}$/.test(bindForm.验证码)) {
    ElMessage.error('请输入6位验证码')
    return
  }

  binding.value = true
  try {
    await authApi.bindGoogleAuth({ 验证码: bindForm.验证码 })
    ElMessage.success('谷歌验证绑定成功')

    // 重置状态
    qrcodeUrl.value = ''
    secret.value = ''
    bindForm.验证码 = ''

    // 刷新状态
    fetchGoogleAuthStatus()
  } catch (error) {
    // 错误已在拦截器处理
  } finally {
    binding.value = false
  }
}

// 关闭谷歌验证
const handleDisable = async () => {
  if (!/^\d{6}$/.test(disableForm.验证码)) {
    ElMessage.error('请输入6位验证码')
    return
  }

  disabling.value = true
  try {
    await authApi.disableGoogleAuth({ 验证码: disableForm.验证码 })
    ElMessage.success('谷歌验证已关闭')

    // 重置状态
    showDisableDialog.value = false
    disableForm.验证码 = ''

    // 刷新状态
    fetchGoogleAuthStatus()
  } catch (error) {
    // 错误已在拦截器处理
  } finally {
    disabling.value = false
  }
}

onMounted(() => {
  if (isSuperAdmin) loadTimeoutSettings()
  fetchGoogleAuthStatus()
})
</script>

<style scoped>
.page-container {
  padding: 20px;
}

.card-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.google-auth-content {
  min-height: 200px;
}

.info-section {
  margin-bottom: 20px;
}

.action-section {
  text-align: center;
  padding: 20px 0;
}

.qrcode-section {
  margin-top: 20px;
}

.qrcode-container {
  display: flex;
  margin: 30px 0;
  align-items: flex-start;
}

.qrcode-img {
  width: 200px;
  height: 200px;
  border: 1px solid #dcdfe6;
  border-radius: 4px;
  padding: 10px;
  background: white;
}

.qrcode-tip {
  flex: 1;
  margin-left: 30px;
  padding: 10px 0;
  line-height: 1.8;
  color: #606266;
}

.qrcode-tip p {
  margin: 8px 0;
}

.qrcode-tip strong {
  color: #303133;
}

.secret-backup {
  margin-top: 20px;
}

.timeout-setting-content {
  min-height: 150px;
}
</style>
