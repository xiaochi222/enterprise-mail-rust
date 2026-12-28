<template>
  <section class="page-container">
    <el-card>
      <template #header>
        <div class="card-header">
          <span>数据备份管理</span>
          <div class="actions">
            <el-button :disabled="busy" @click="refresh">刷新</el-button>
            <el-upload accept=".tar.gz" :disabled="busy" :show-file-list="false" :before-upload="upload">
              <el-button :disabled="busy">导入备份</el-button>
            </el-upload>
            <el-button type="primary" :disabled="busy" @click="create">创建备份</el-button>
          </div>
        </div>
      </template>
      <el-alert :closable="false" type="info" show-icon class="note"
        :title="backupInfo" />
      <el-table v-loading="loading" :data="rows" row-key="name" empty-text="暂无备份记录" stripe>
        <el-table-column prop="name" label="备份名称" min-width="225" />
        <el-table-column prop="backup_time" label="创建时间" min-width="170" />
        <el-table-column prop="database_size" label="数据库大小" min-width="106" />
        <el-table-column prop="file_size" label="邮件大小" min-width="100" />
        <el-table-column prop="total_size" label="文件大小" min-width="106" />
        <el-table-column label="操作" width="210" fixed="right">
          <template #default="{ row }">
            <el-button link type="primary" :disabled="busy" @click="download(row)">下载</el-button>
            <el-button link type="warning" :disabled="busy" @click="restore(row)">恢复</el-button>
            <el-button link type="danger" :disabled="busy" @click="remove(row)">删除</el-button>
          </template>
        </el-table-column>
      </el-table>
    </el-card>

    <el-dialog v-model="visible" :title="operation" width="480px" :show-close="!busy"
      :close-on-click-modal="false" :close-on-press-escape="!busy">
      <el-progress :percentage="percent" :status="status" :stroke-width="12" />
      <p role="status">{{ message }}</p>
      <template #footer>
        <el-button v-if="!busy" type="primary" @click="visible = false">关闭</el-button>
      </template>
    </el-dialog>
  </section>
</template>

<script setup>
import {
  ElAlert, ElCard, ElProgress, ElTable, ElTableColumn, ElUpload
} from 'element-plus'
import { onMounted, ref } from 'vue'
import { onBeforeRouteLeave } from 'vue-router'
import { ElMessage, ElMessageBox } from 'element-plus'
import { backupApi } from '../api/backup'
import { errorMessage, statsApi } from '../api'
import { saveFile } from '../utils/transfer'
import { clearSession } from '../session'

const rows = ref([])
const loading = ref(false)
const visible = ref(false)
const busy = ref(false)
const percent = ref(0)
const status = ref('')
const message = ref('')
const operation = ref('')

let lastRefresh = 0
async function refresh() {
  const id = ++lastRefresh
  loading.value = true
  try {
    const result = await backupApi.list()
    if (id === lastRefresh) rows.value = Array.isArray(result) ? result : result.data || []
  } catch {
    // 拦截器显示错误，保留可见的备份记录。
  } finally {
    if (id === lastRefresh) loading.value = false
  }
}

function progress(event) {
  percent.value = Math.max(0, Math.min(99, Math.floor(Number(event.progress) || 0)))
  message.value = event.message || operation.value + '中…'
}

function transferProgress({ loaded, total }) {
  const mb = bytes => (bytes / 1048576).toFixed(1) + ' MB'
  percent.value = total ? Math.min(99, Math.floor(loaded / total * 100)) : 0
  message.value = operation.value + '  ' + mb(loaded) + (total ? ' / ' + mb(total) : '')
  if (operation.value === '导入备份' && loaded === total) message.value = '文件已上传，正在解压并导入…'
}

async function run(name, action) {
  if (busy.value) return
  busy.value = true
  visible.value = true
  operation.value = name
  percent.value = 0
  status.value = ''
  message.value = '正在准备…'
  try {
    const result = await action()
    status.value = 'success'
    percent.value = 100
    message.value = result.message || name + '成功'
    if (result.requires_relogin) {
      clearSession()
      await ElMessageBox.alert('数据库已恢复，请重新登录管理后台。', '恢复成功', {
        confirmButtonText: '重新登录', showClose: false, closeOnClickModal: false, closeOnPressEscape: false
      })
      window.location.replace('/login')
    } else {
      await refresh()
    }
  } catch (error) {
    status.value = 'exception'
    message.value = errorMessage(error)
  } finally {
    busy.value = false
  }
}

const create = () => run('创建备份', () => backupApi.create(progress))
function upload(file) {
  if (!file.name.endsWith('.tar.gz') || !file.size) ElMessage.error('请选择非空的 .tar.gz 备份文件')
  else run('导入备份', () => backupApi.upload(file, transferProgress))
  return false
}

function download(row) {
  return run('下载备份', async () => {
    const file = await backupApi.download(row.name, transferProgress)
    saveFile(file, row.name + '.tar.gz')
    return { message: '下载完成' }
  })
}

async function restore(row) {
  const details = [
    row.database_file && '数据库中的业务表会被覆盖，Webmail 会话和缓存将清空。请暂停投递和 Webmail 操作，完成后重新登录。',
    row.mail_file && '备份中的邮件将合并到邮箱，并还原所含待审核邮件原件。'
  ].filter(Boolean).join('')
  const confirmed = await ElMessageBox.confirm(
    '确定恢复 ' + row.name + '（' + row.backup_time + '）？' + details + '请先备份当前数据。',
    '确认恢复备份', { type: 'warning', confirmButtonText: '确认恢复', cancelButtonText: '取消' }
  ).then(() => true, () => false)
  if (confirmed) await run('恢复备份', () => backupApi.restore(row.name, progress))
}

async function remove(row) {
  try {
    await ElMessageBox.confirm('确定删除备份 ' + row.name + '？删除后无法撤销。', '确认删除备份', {
      type: 'warning', confirmButtonText: '确认删除', cancelButtonText: '取消'
    })
    busy.value = true
    await backupApi.remove(row.name)
    ElMessage.success('删除成功')
    await refresh()
  } catch {
    // 取消操作或由拦截器显示错误。
  } finally {
    busy.value = false
  }
}

const backupInfo = ref('应用备份包含业务表、Webmail 数据和审核原件。迁移时请另行备份各数据卷、证书和密钥。')
onMounted(() => {
  refresh()
  statsApi.getDeployment().then(({ data }) => {
    backupInfo.value = data.deployment?.mail_engine === 'stalwart'
      ? '本页备份业务表、Webmail 数据和审核原件。Stalwart 信件保存在独立数据库架构中，完整迁移请备份所有数据卷。'
      : '本页备份业务表、Webmail 数据、邮件文件和审核原件。支持 2.5.5 和 2.6 系列的 .tar.gz。请另行备份证书、密钥和凭据卷。'
  }).catch(() => {})
})
onBeforeRouteLeave(to => !busy.value || to.path === '/login')
</script>

<style scoped>
.actions { display: flex; flex-wrap: wrap; gap: 10px; }
.note { margin-bottom: 18px; }
p { margin: 16px 0 0; }
</style>
