<template>
  <div style="padding: 20px;">
    <el-card>
      <template #header>
        <span>系统设置</span>
      </template>
      <el-form label-width="120px" style="max-width: 600px;">
        <el-divider content-position="left">系统外观</el-divider>
        <el-form-item label="系统名称">
          <el-input v-model="form.系统名称" placeholder="请输入系统名称" />
        </el-form-item>
        <el-form-item label="系统Logo">
          <div>
            <img v-if="form.Logo地址" :src="form.Logo地址" style="max-height: 60px; margin-bottom: 10px; display: block;" />
            <el-upload :show-file-list="false" :http-request="uploadLogo" accept="image/png,image/jpeg,image/gif,image/webp">
              <el-button type="primary">上传Logo</el-button>
            </el-upload>
            <el-button v-if="form.Logo地址" type="danger" text @click="form.Logo地址 = ''" style="margin-top: 5px;">移除Logo</el-button>
          </div>
        </el-form-item>
        <el-form-item>
          <el-button type="primary" :loading="saving" @click="saveSettings">保存设置</el-button>
        </el-form-item>

        <el-divider content-position="left">Roundcube邮件客户端</el-divider>
        <el-form-item label="Roundcube名称">
          <el-input v-model="form.Roundcube名称" placeholder="请输入Roundcube显示名称" />
        </el-form-item>
        <el-form-item label="Roundcube Logo">
          <div>
            <img v-if="form.Roundcube_Logo" :src="form.Roundcube_Logo" style="max-height: 60px; margin-bottom: 10px; display: block;" />
            <el-upload :show-file-list="false" :http-request="uploadRoundcubeLogo" accept="image/png,image/jpeg,image/gif,image/webp">
              <el-button type="primary">上传Logo</el-button>
            </el-upload>
            <el-button v-if="form.Roundcube_Logo" type="danger" text @click="form.Roundcube_Logo = ''" style="margin-top: 5px;">移除Logo</el-button>
          </div>
        </el-form-item>
        <el-form-item>
          <el-button type="primary" :loading="savingRc" @click="saveRoundcubeSettings">保存Roundcube设置</el-button>
        </el-form-item>

        <el-divider content-position="left">配置备份管理</el-divider>
        <el-alert type="warning" :closable="false" show-icon style="margin-bottom: 16px"
          title="配置备份含账号和邮件等敏感信息，请妥善保管。还原邮件文件和标志图片请使用数据库备份。" />
        <el-form-item label="快速备份">
          <el-button type="success" @click="backupData">立即下载备份</el-button>
          <div style="color: #909399; font-size: 12px; margin-top: 5px;">导出配置、日志和邮件记录 JSON，可能含归档原文。邮箱文件请使用“数据库备份”。</div>
        </el-form-item>
        <el-form-item label="创建备份">
          <el-button type="primary" @click="showBackupDialog = true">创建历史备份</el-button>
          <div style="color: #909399; font-size: 12px; margin-top: 5px;">创建备份并保存到历史记录，可随时恢复</div>
        </el-form-item>
        <el-form-item label="备份历史">
          <el-button @click="openHistoryDialog">查看备份历史</el-button>
          <div style="color: #909399; font-size: 12px; margin-top: 5px;">查看、下载、恢复或删除历史备份</div>
        </el-form-item>
        <el-form-item label="导入备份">
          <el-upload
            :show-file-list="false"
            :before-upload="handleRestore"
            accept=".json"
          >
            <el-button type="warning">从文件恢复</el-button>
          </el-upload>
          <div style="color: #909399; font-size: 12px; margin-top: 5px;">从备份文件恢复配置（会覆盖现有数据）</div>
        </el-form-item>
        <el-form-item label="清空数据">
          <el-button type="danger" @click="showClearDialog = true">删除全部数据</el-button>
          <div style="color: #909399; font-size: 12px; margin-top: 5px;">清空业务表和 Webmail 联系人。保留管理员、系统设置、备份及独立邮件文件。</div>
        </el-form-item>
      </el-form>
    </el-card>

    <!-- 创建备份对话框 -->
    <el-dialog v-model="showBackupDialog" title="创建配置备份" width="500px">
      <el-form :model="backupForm" label-width="100px">
        <el-form-item label="备份名称" required>
          <el-input v-model.trim="backupForm.备份名称" :maxlength="200" placeholder="例如：系统升级前备份" />
        </el-form-item>
        <el-form-item label="备份说明">
          <el-input v-model="backupForm.备份说明" type="textarea" :rows="3" placeholder="备份说明（可选）" />
        </el-form-item>
        <el-form-item label="备份类型">
          <el-select v-model="backupForm.备份类型" style="width: 100%">
            <el-option label="手动备份" value="手动备份" />
            <el-option label="系统快照" value="系统快照" />
            <el-option label="自动备份" value="自动备份" />
          </el-select>
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="showBackupDialog = false">取消</el-button>
        <el-button type="primary" :loading="creatingBackup" @click="createBackup">创建备份</el-button>
      </template>
    </el-dialog>

    <!-- 备份历史对话框 -->
    <el-dialog v-model="showHistoryDialog" title="配置备份历史" width="900px">
      <el-table :data="backupHistory" v-loading="loadingHistory" stripe>
        <el-table-column prop="id" label="ID" width="60" />
        <el-table-column prop="备份名称" label="备份名称" min-width="150" />
        <el-table-column prop="备份说明" label="说明" min-width="150" show-overflow-tooltip />
        <el-table-column prop="备份类型" label="类型" width="100">
          <template #default="{ row }">
            <el-tag :type="getBackupTypeTag(row.备份类型)" size="small">{{ row.备份类型 }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column prop="备份大小_格式化" label="大小" width="100" />
        <el-table-column prop="创建人" label="创建人" width="100" />
        <el-table-column prop="创建时间" label="创建时间" width="160">
          <template #default="{ row }">
            {{ formatTime(row.创建时间) }}
          </template>
        </el-table-column>
        <el-table-column label="操作" width="220" fixed="right">
          <template #default="{ row }">
            <el-button type="primary" size="small" @click="restoreFromHistory(row.id)">恢复</el-button>
            <el-button type="success" size="small" @click="downloadHistoryBackup(row.id)">下载</el-button>
            <el-button type="danger" size="small" @click="deleteBackupHistory(row.id)">删除</el-button>
          </template>
        </el-table-column>
      </el-table>
      <template #footer>
        <el-button @click="showHistoryDialog = false">关闭</el-button>
        <el-button type="primary" @click="loadBackupHistory">刷新列表</el-button>
      </template>
    </el-dialog>

    <el-dialog v-model="showClearDialog" title="确认删除" width="440px" @closed="clearConfirmation = ''">
      <p>将清空用户、邮箱账号、域名、邮件记录、审核记录和 Webmail 数据。管理员、系统设置、配置备份历史、完整备份和独立邮件文件会保留。</p>
      <p style="color: var(--el-color-danger)">此操作无法撤销。请输入“删除全部数据”确认。</p>
      <el-input v-model="clearConfirmation" placeholder="删除全部数据" />
      <template #footer>
        <el-button @click="showClearDialog = false">取消</el-button>
        <el-button type="danger" :disabled="clearConfirmation !== '删除全部数据'" :loading="clearing" @click="clearAllData">确认删除</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup>
import {
  ElAlert, ElCard, ElDivider, ElForm, ElFormItem, ElInput,
  ElOption, ElSelect, ElTable, ElTableColumn, ElUpload
} from 'element-plus'
import { saveJson } from '../utils/transfer'
import { clearSession } from '../session'
import { ref, onMounted } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import { settingsApi } from '../api'

const form = ref({ 系统名称: '', Logo地址: '', Roundcube名称: '', Roundcube_Logo: '' })
const saving = ref(false)
const savingRc = ref(false)
const showClearDialog = ref(false)
const clearing = ref(false)
const clearConfirmation = ref('')

// 备份管理相关
const showBackupDialog = ref(false)
const showHistoryDialog = ref(false)
const creatingBackup = ref(false)
const loadingHistory = ref(false)
const backupHistory = ref([])

const backupForm = ref({
  备份名称: '',
  备份说明: '',
  备份类型: '手动备份'
})

const loadSettings = async () => {
  try {
    const res = await settingsApi.get()
    if (res.data) {
      form.value.系统名称 = res.data.系统名称 || ''
      form.value.Logo地址 = res.data.Logo地址 || ''
      form.value.Roundcube名称 = res.data.Roundcube名称 || ''
      form.value.Roundcube_Logo = res.data.Roundcube_Logo || ''
    }
  } catch {}
}

const uploadLogo = async ({ file }) => {
  const res = await settingsApi.uploadLogo(file)
  form.value.Logo地址 = res.data.url
  ElMessage.success('图片已上传，保存设置后生效')
}

const uploadRoundcubeLogo = async ({ file }) => {
  const res = await settingsApi.uploadRoundcubeLogo(file)
  form.value.Roundcube_Logo = res.data.url
  ElMessage.success('图片已上传，保存 Roundcube 设置后生效')
}

const saveSettings = async () => {
  saving.value = true
  try {
    await settingsApi.update({ 系统名称: form.value.系统名称, Logo地址: form.value.Logo地址 })
    window.dispatchEvent(new Event('settings-changed'))
    ElMessage.success('保存成功')
  } catch {
    // 接口错误已显示。
  } finally {
    saving.value = false
  }
}

const saveRoundcubeSettings = async () => {
  savingRc.value = true
  try {
    await settingsApi.update({ Roundcube名称: form.value.Roundcube名称, Roundcube_Logo: form.value.Roundcube_Logo })
    ElMessage.success('Roundcube设置已保存')
  } catch {
    // 接口错误已显示。
  } finally {
    savingRc.value = false
  }
}

onMounted(loadSettings)

const clearAllData = async () => {
  if (clearing.value || clearConfirmation.value !== '删除全部数据') return
  clearing.value = true
  try {
    await settingsApi.clearAllData(clearConfirmation.value)
    ElMessage.success('业务数据已清空，管理员、设置、备份和邮件文件已保留')
    showClearDialog.value = false
  } catch {
    // 接口错误已显示。
  } finally {
    clearing.value = false
  }
}

async function backupData() {
  try {
    const { data } = await settingsApi.backup()
    saveJson(data, `backup_${new Date().toISOString().slice(0, 10)}.json`)
    ElMessage.success('备份下载成功')
  } catch {
    // 接口错误已显示。
  }
}

function showRestoreResult(result) {
  const failed = result.data?.恢复失败 || result.data?.failed || []
  if (failed.length) {
    return ElMessage.error('以下表恢复失败，请检查数据：' + failed.map(entry => entry.table).join('、'))
  }
  if (result.data?.requires_relogin) {
    clearSession()
    window.location.replace('/login')
    return
  }
  ElMessage.success(result.message || '配置已恢复')
  loadSettings()
  window.dispatchEvent(new Event('settings-changed'))
}

async function handleRestore(file) {
  let data
  try {
    data = JSON.parse(await file.text())
    const payload = data?.code === 200 ? data.data : data
    const tables = payload?.data || payload
    if (!tables || Array.isArray(tables) || typeof tables !== 'object' ||
        !Object.keys(tables).length || !Object.values(tables).every(Array.isArray)) throw new Error()
  } catch {
    ElMessage.error('文件格式错误，请选择系统导出的配置 JSON')
    return false
  }
  try {
    await ElMessageBox.confirm('恢复会覆盖备份中包含的配置数据，请先创建当前数据的完整备份。确定继续？', '确认恢复', {
      confirmButtonText: '确认恢复', cancelButtonText: '取消', type: 'warning'
    })
    showRestoreResult(await settingsApi.restore(data))
  } catch {
    // 取消或请求失败时不再提示文件格式错误。
  }
  return false
}

// 创建备份
const createBackup = async () => {
  if (!backupForm.value.备份名称) {
    ElMessage.warning('请输入备份名称')
    return
  }

  creatingBackup.value = true
  try {
    await settingsApi.createBackup(backupForm.value)
    ElMessage.success('备份创建成功')
    showBackupDialog.value = false

    // 重置表单
    backupForm.value = {
      备份名称: '',
      备份说明: '',
      备份类型: '手动备份'
    }

    // 如果历史对话框打开，刷新列表
    if (showHistoryDialog.value) {
      loadBackupHistory()
    }
  } catch (error) {
    // 错误已在拦截器处理
  } finally {
    creatingBackup.value = false
  }
}

// 加载备份历史
const loadBackupHistory = async () => {
  loadingHistory.value = true
  try {
    const res = await settingsApi.getBackupHistory()
    backupHistory.value = res.data || []
  } catch (error) {
    // 错误已在拦截器处理
  } finally {
    loadingHistory.value = false
  }
}

// 从历史恢复
const restoreFromHistory = async (id) => {
  try {
    await ElMessageBox.confirm(
      '确定要从此备份恢复配置吗？这将覆盖当前的所有配置数据。',
      '确认恢复',
      {
        confirmButtonText: '确定恢复',
        cancelButtonText: '取消',
        type: 'warning'
      }
    )

    const res = await settingsApi.restoreFromHistory(id)
    showRestoreResult(res)
    showHistoryDialog.value = false
  } catch (error) {
    if (error !== 'cancel') {
      // 错误已在拦截器处理
    }
  }
}

// 用备份详情生成支持中文名称的下载文件。
async function downloadHistoryBackup(id) {
  try {
    const { data } = await settingsApi.getBackupDetail(id)
    if (!data?.备份内容?.data) return ElMessage.error('备份内容不完整')
    const name = data.备份名称.replace(/[\\/:*?"<>|\u0000-\u001f]/g, '_').slice(0, 60)
    saveJson(data.备份内容, `backup_${name}_${id}.json`)
    ElMessage.success('备份下载成功')
  } catch {
    // 接口错误已显示。
  }
}

// 删除备份历史
const deleteBackupHistory = async (id) => {
  try {
    await ElMessageBox.confirm(
      '确定要删除此备份吗？删除后无法恢复。',
      '确认删除',
      {
        confirmButtonText: '确定',
        cancelButtonText: '取消',
        type: 'warning'
      }
    )

    await settingsApi.deleteBackup(id)
    ElMessage.success('备份已删除')
    loadBackupHistory()
  } catch (error) {
    if (error !== 'cancel') {
      // 错误已在拦截器处理
    }
  }
}

// 格式化时间
const formatTime = (timeStr) => {
  if (!timeStr) return '-'
  return timeStr.replace('T', ' ').slice(0, 19)
}

// 获取备份类型标签
const getBackupTypeTag = (type) => {
  const map = {
    '手动备份': 'primary',
    '自动备份': 'success',
    '系统快照': 'warning'
  }
  return map[type] || 'info'
}

// 打开历史对话框时加载数据
const openHistoryDialog = () => {
  backupHistory.value = []
  showHistoryDialog.value = true
  loadBackupHistory()
}
</script>
