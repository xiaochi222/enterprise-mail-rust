<template>
  <div class="email-account-management">
    <el-card>
      <template #header>
        <div class="card-header">
          <span>邮箱账号凭证管理</span>
          <el-button type="primary" @click="handleAdd">添加账号</el-button>
        </div>
      </template>

      <!-- 统计卡片 -->
      <el-row :gutter="20" class="stats-row">
        <el-col :xs="12" :sm="6">
          <el-statistic title="总账号数" :value="stats.总账号数 || 0" />
        </el-col>
        <el-col :xs="12" :sm="6">
          <el-statistic title="启用账号" :value="stats.启用账号数 || 0" />
        </el-col>
        <el-col :xs="12" :sm="6">
          <el-statistic title="密码即将过期" :value="stats.密码即将过期 || 0">
            <template #suffix>
              <el-tag type="warning" size="small" v-if="stats.密码即将过期 > 0">需关注</el-tag>
            </template>
          </el-statistic>
        </el-col>
        <el-col :xs="12" :sm="6">
          <el-statistic title="密码已过期" :value="stats.密码已过期 || 0">
            <template #suffix>
              <el-tag type="danger" size="small" v-if="stats.密码已过期 > 0">需处理</el-tag>
            </template>
          </el-statistic>
        </el-col>
      </el-row>

      <el-divider />

      <!-- 搜索栏 -->
      <el-form :inline="true" :model="searchForm" class="search-form">
        <el-form-item label="邮箱地址">
          <el-input v-model="searchForm.邮箱地址" placeholder="搜索邮箱" clearable style="width: 200px" />
        </el-form-item>
        <el-form-item label="账号状态">
          <el-select v-model="searchForm.账号状态" placeholder="全部" clearable style="width: 150px">
            <el-option label="正常" value="正常" />
            <el-option label="已锁定" value="已锁定" />
            <el-option label="密码过期" value="密码过期" />
            <el-option label="待激活" value="待激活" />
          </el-select>
        </el-form-item>
        <el-form-item>
          <el-button type="primary" @click="pagination.page = 1; loadData()">查询</el-button>
          <el-button @click="handleReset">重置</el-button>
        </el-form-item>
      </el-form>

      <!-- 数据表格 -->
      <el-table :data="tableData" border stripe v-loading="loading">
        <el-table-column prop="id" label="ID" width="60" />
        <el-table-column prop="邮箱地址" label="邮箱地址" width="200" />
        <el-table-column label="部门/职位" width="150">
          <template #default="{ row }">
            <div v-if="row.部门 || row.职位">
              <div v-if="row.部门">{{ row.部门 }}</div>
              <div v-if="row.职位" style="font-size: 12px; color: #909399">{{ row.职位 }}</div>
            </div>
            <span v-else style="color: #909399">-</span>
          </template>
        </el-table-column>
        <el-table-column prop="用户名" label="关联用户" width="100">
          <template #default="{ row }">
            <span v-if="row.用户名">{{ row.用户名 }}</span>
            <span v-else style="color: #909399">未关联</span>
          </template>
        </el-table-column>
        <el-table-column label="SMTP配置" width="200">
          <template #default="{ row }">
            <span v-if="row.SMTP服务器">
              {{ row.SMTP服务器 }}:{{ row.SMTP端口 }}
              <el-tag size="small" style="margin-left: 5px">{{ row.SMTP加密方式 || '无' }}</el-tag>
            </span>
            <span v-else style="color: #909399">未配置</span>
          </template>
        </el-table-column>
        <el-table-column prop="账号状态" label="账号状态" width="100">
          <template #default="{ row }">
            <el-tag :type="getStatusTag(row.账号状态)">{{ row.账号状态 }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column prop="密码强度" label="密码强度" width="100">
          <template #default="{ row }">
            <el-tag :type="getPasswordStrengthTag(row.密码强度)">{{ row.密码强度 }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column label="密码状态" width="120">
          <template #default="{ row }">
            <el-tag v-if="row.密码已过期" type="danger">已过期</el-tag>
            <el-tag v-else type="success">正常</el-tag>
            <div style="font-size: 12px; color: #909399; margin-top: 5px">
              {{ getPasswordExpireInfo(row) }}
            </div>
          </template>
        </el-table-column>
        <el-table-column prop="最后登录时间" label="最后登录" width="160">
          <template #default="{ row }">
            <div v-if="row.最后登录时间">
              {{ row.最后登录时间.replace('T', ' ').slice(0, 16) }}
              <div style="font-size: 12px; color: #909399">{{ row.最后登录IP }}</div>
            </div>
            <span v-else style="color: #909399">从未登录</span>
          </template>
        </el-table-column>
        <el-table-column prop="登录失败次数" label="失败次数" width="90" />
        <el-table-column prop="是否启用" label="状态" width="80">
          <template #default="{ row }">
            <el-tag :type="row.是否启用 ? 'success' : 'danger'">
              {{ row.是否启用 ? '启用' : '禁用' }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column label="操作" width="280" fixed="right">
          <template #default="{ row }">
            <el-button type="primary" size="small" @click="handleEdit(row)">编辑</el-button>
            <el-button type="warning" size="small" @click="handleChangePassword(row)">改密码</el-button>
            <el-button type="info" size="small" @click="handleViewLogs(row)">日志</el-button>
            <el-button type="danger" size="small" @click="handleDelete(row)">删除</el-button>
          </template>
        </el-table-column>
      </el-table>

      <!-- 分页 -->
      <el-pagination
        v-model:current-page="pagination.page"
        v-model:page-size="pagination.page_size"
        :total="pagination.total"
        :page-sizes="[10, 20, 50, 100]"
        layout="total, sizes, prev, pager, next, jumper"
        @size-change="loadData"
        @current-change="loadData"
        class="pagination"
      />
    </el-card>

    <!-- 添加/编辑对话框 -->
    <el-dialog v-model="dialogVisible" destroy-on-close :title="dialogTitle" width="600px">
      <el-form :model="formData" :rules="rules" ref="formRef" label-width="120px">
        <el-form-item label="邮箱账号" v-if="!isEdit" prop="邮箱地址">
          <el-input v-model.trim="emailLocalPart" placeholder="例如: zhangsan" style="width: 200px">
            <template #append>@</template>
          </el-input>
        </el-form-item>
        <el-form-item label="企业域名" prop="domainId" v-if="!isEdit">
          <el-select v-model="selectedDomainId" placeholder="选择企业域名" @change="updateEmailAddress" style="width: 100%">
            <el-option
              v-for="domain in domains"
              :key="domain.id"
              :label="`${domain.域名} (${domain.域名类型})`"
              :value="domain.id"
            >
              <span>{{ domain.域名 }}</span>
              <el-tag size="small" style="margin-left: 10px">{{ domain.域名类型 }}</el-tag>
            </el-option>
          </el-select>
          <div style="color: #909399; font-size: 12px; margin-top: 5px">
            完整邮箱: <span style="color: #409eff">{{ previewEmail }}</span>
          </div>
        </el-form-item>
        <el-form-item label="邮箱地址" v-if="isEdit">
          <el-input v-model="formData.邮箱地址" disabled />
        </el-form-item>
        <el-form-item label="邮箱密码" prop="邮箱密码" v-if="!isEdit">
          <el-input v-model="formData.邮箱密码" type="password" show-password placeholder="至少8位,包含大小写字母、数字" />
        </el-form-item>
        <el-divider>基本信息</el-divider>
        <el-form-item label="部门">
          <el-select v-model="formData.部门" :value-on-clear="() => ''" placeholder="请选择部门" clearable filterable allow-create style="width: 100%">
            <el-option
              v-for="dept in departments"
              :key="dept.id"
              :label="dept.部门名称"
              :value="dept.部门名称"
            />
          </el-select>
        </el-form-item>
        <el-form-item label="职位">
          <el-input v-model="formData.职位" placeholder="例如: 高级工程师, 或填写'无'" clearable />
        </el-form-item>
        <el-form-item label="备注" v-if="!isEdit">
          <el-input v-model="formData.备注" type="textarea" :rows="2" placeholder="可选，账号备注信息" />
        </el-form-item>
        <el-divider>SMTP配置</el-divider>
        <el-form-item label="SMTP服务器">
          <el-input v-model="formData.SMTP服务器" />
        </el-form-item>
        <el-form-item label="SMTP端口">
          <el-input-number v-model="formData.SMTP端口" :min="1" :max="65535" />
        </el-form-item>
        <el-form-item label="SMTP加密">
          <el-select v-model="formData.SMTP加密方式">
            <el-option label="无" value="无" />
            <el-option label="SSL" value="SSL" />
            <el-option label="TLS" value="TLS" />
            <el-option label="STARTTLS" value="STARTTLS" />
          </el-select>
        </el-form-item>
        <el-divider>POP3/IMAP配置</el-divider>
        <el-form-item label="POP3服务器">
          <el-input v-model="formData.POP3服务器" />
        </el-form-item>
        <el-form-item label="POP3端口">
          <el-input-number v-model="formData.POP3端口" :min="1" :max="65535" />
        </el-form-item>
        <el-form-item label="IMAP服务器">
          <el-input v-model="formData.IMAP服务器" />
        </el-form-item>
        <el-form-item label="IMAP端口">
          <el-input-number v-model="formData.IMAP端口" :min="1" :max="65535" />
        </el-form-item>
        <el-divider>其他设置</el-divider>
        <el-form-item label="密码过期天数">
          <el-input-number v-model="formData.密码过期天数" :min="0" :max="365" />
          <span style="margin-left: 10px; color: #909399">0表示永不过期</span>
        </el-form-item>
        <el-form-item label="账号状态" v-if="isEdit">
          <el-select v-model="formData.账号状态">
            <el-option label="正常" value="正常" />
            <el-option label="已锁定" value="已锁定" />
            <el-option label="密码过期" value="密码过期" />
            <el-option label="待激活" value="待激活" />
          </el-select>
        </el-form-item>
        <el-form-item label="是否启用" v-if="isEdit">
          <el-switch v-model="formData.是否启用" :active-value="1" :inactive-value="0" />
        </el-form-item>
        <el-form-item label="备注" v-if="isEdit">
          <el-input v-model="formData.备注" type="textarea" :rows="2" placeholder="账号备注信息" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="dialogVisible = false">取消</el-button>
        <el-button type="primary" :loading="submitting" @click="handleSubmit">确定</el-button>
      </template>
    </el-dialog>

    <!-- 修改密码对话框 -->
    <el-dialog v-model="passwordDialogVisible" destroy-on-close title="修改密码" width="500px">
      <el-form :model="passwordForm" :rules="passwordRules" ref="passwordFormRef" label-width="120px">
        <el-alert title="密码要求" type="info" :closable="false" style="margin-bottom: 20px">
          密码应包含大小写字母、数字和特殊字符,长度不少于8位
        </el-alert>
        <el-form-item label="原邮箱密码" prop="旧密码">
          <el-input v-model="passwordForm.旧密码" placeholder="请输入原邮箱密码" type="password" show-password />
        </el-form-item>
        <el-form-item label="新密码" prop="新密码">
          <el-input v-model="passwordForm.新密码" type="password" show-password />
        </el-form-item>
        <el-form-item label="确认密码" prop="确认密码">
          <el-input v-model="passwordForm.确认密码" type="password" show-password />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="passwordDialogVisible = false">取消</el-button>
        <el-button type="primary" :loading="changingPassword" @click="handlePasswordSubmit">确定</el-button>
      </template>
    </el-dialog>

    <!-- 登录日志对话框 -->
    <el-dialog v-model="logsDialogVisible" title="登录日志" width="900px">
      <el-table :data="loginLogs" border stripe v-loading="logsLoading">
        <el-table-column prop="登录时间" label="登录时间" width="160" />
        <el-table-column prop="登录IP" label="登录IP" width="140" />
        <el-table-column prop="登录地点" label="登录地点" width="120" />
        <el-table-column prop="登录设备" label="登录设备" show-overflow-tooltip />
        <el-table-column prop="登录协议" label="协议" width="80" />
        <el-table-column prop="登录结果" label="结果" width="80">
          <template #default="{ row }">
            <el-tag :type="row.登录结果 === '成功' ? 'success' : 'danger'">
              {{ row.登录结果 }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column prop="失败原因" label="失败原因" show-overflow-tooltip />
      </el-table>
      <el-pagination
        v-model:current-page="logsPagination.page"
        v-model:page-size="logsPagination.page_size"
        :total="logsPagination.total"
        :page-sizes="[10, 20, 50]"
        layout="total, sizes, prev, pager, next"
        @size-change="loadLogs"
        @current-change="loadLogs"
        class="pagination"
      />
    </el-dialog>
  </div>
</template>

<script setup>
import {
  ElAlert, ElCard, ElDivider, ElForm, ElFormItem, ElInput,
  ElInputNumber, ElOption, ElPagination, ElRow, ElCol, ElSelect,
  ElStatistic, ElSwitch, ElTable, ElTableColumn
} from 'element-plus'
import { ref, reactive, onMounted, computed, watch } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import request, { domainApi } from '../api'
import { allPages } from '../utils/lists'
import { getPasswordExpireInfo } from '../utils/activity'

const loading = ref(false)
const submitting = ref(false)
const logsLoading = ref(false)
const tableData = ref([])
const loginLogs = ref([])
const domains = ref([])
const departments = ref([])  // 部门列表
const stats = ref({})
const dialogVisible = ref(false)
const passwordDialogVisible = ref(false)
const logsDialogVisible = ref(false)
const dialogTitle = ref('')
const isEdit = ref(false)
const formRef = ref(null)
const passwordFormRef = ref(null)
const currentAccount = ref(null)
const emailLocalPart = ref('')
const selectedDomainId = ref(null)

// 计算完整邮箱地址预览
const previewEmail = computed(() => {
  if (!emailLocalPart.value) return '请输入账号名'
  if (!selectedDomainId.value) return emailLocalPart.value + '@...'
  const domain = domains.value.find(d => d.id === selectedDomainId.value)
  return domain ? `${emailLocalPart.value}@${domain.域名}` : ''
})

function mailHost(id) {
  const domain = domains.value.find(d => d.id === id)
  return domain ? domain.主机名 || 'mail.' + domain.域名 : ''
}

// 切换域名时跟随默认值，保留手工填写的服务器地址。
watch(selectedDomainId, (id, previous) => {
  formData.domainId = id
  if (isEdit.value) return
  for (const key of ['SMTP服务器', 'IMAP服务器', 'POP3服务器']) {
    if (!formData[key] || formData[key] === mailHost(previous)) formData[key] = mailHost(id)
  }
  updateEmailAddress()
}, { flush: 'sync' })
watch(emailLocalPart, updateEmailAddress, { flush: 'sync' })

const searchForm = reactive({
  邮箱地址: '',
  账号状态: ''
})

const pagination = reactive({
  page: 1,
  page_size: 20,
  total: 0
})

const logsPagination = reactive({
  page: 1,
  page_size: 10,
  total: 0
})

const emptyAccount = () => ({
  id: null,
  邮箱地址: '',
  邮箱密码: '',
  部门: '',
  职位: '',
  domainId: null,
  SMTP服务器: '',
  SMTP端口: 587,
  SMTP加密方式: 'STARTTLS',
  POP3服务器: '',
  POP3端口: 995,
  IMAP服务器: '',
  IMAP端口: 993,
  密码过期天数: 90,
  账号状态: '正常',
  是否启用: 1,
  备注: ''
})

const formData = reactive(emptyAccount())
const passwordForm = reactive({
  旧密码: '',
  新密码: '',
  确认密码: ''
})

const rules = {
  邮箱地址: [
    { required: true, message: '请输入完整邮箱地址', trigger: 'blur' },
    { type: 'email', message: '邮箱格式不正确', trigger: 'blur' }
  ],
  domainId: [
    { required: true, message: '请选择企业域名', trigger: 'change' }
  ],
  邮箱密码: [
    { required: true, message: '请输入密码', trigger: 'blur' },
    { min: 8, message: '密码长度不能少于8位', trigger: 'blur' }
  ]
}

const passwordRules = {
  旧密码: [{ required: true, message: '请输入原邮箱密码', trigger: 'blur' }],
  新密码: [
    { required: true, message: '请输入新密码', trigger: 'blur' },
    { min: 8, message: '密码长度不能少于8位', trigger: 'blur' }
  ],
  确认密码: [
    { required: true, message: '请确认新密码', trigger: 'blur' },
    {
      validator: (rule, value, callback) => {
        if (value !== passwordForm.新密码) {
          callback(new Error('两次输入的密码不一致'))
        } else {
          callback()
        }
      },
      trigger: 'blur'
    }
  ]
}

const getStatusTag = (status) => {
  const map = { '正常': 'success', '已锁定': 'danger', '密码过期': 'warning', '待激活': 'info' }
  return map[status] || ''
}

const getPasswordStrengthTag = (strength) => {
  const map = { '强': 'success', '中': 'warning', '弱': 'danger' }
  return map[strength] || ''
}

const loadStats = async () => {
  try {
    const res = await request.get(`/email-accounts/stats/overview`)
    stats.value = res.data
  } catch {
    // 接口错误已显示。
  }
}

const loadDomains = async () => {
  try {
    domains.value = await allPages(domainApi.getList, { 是否启用: 1 })
  } catch {
    // 接口错误已显示。
  }
}

// 加载部门列表
const loadDepartments = async () => {
  try {
    const res = await request.get(`/departments?status=启用`)
    departments.value = res.data || []
  } catch {
    // 接口错误已显示。
  }
}

function updateEmailAddress() {
  if (isEdit.value) return
  const domain = domains.value.find(d => d.id === selectedDomainId.value)
  formData.邮箱地址 = emailLocalPart.value && domain ? `${emailLocalPart.value}@${domain.域名}` : ''
}

const loadData = async () => {
  loading.value = true
  try {
    const params = {
      page: pagination.page,
      page_size: pagination.page_size,
      ...searchForm
    }
    const res = await request.get(`/email-accounts`, { params })
    tableData.value = res.data
    pagination.total = res.total
  } catch {
    // 接口错误已显示。
  } finally {
    loading.value = false
  }
}

const loadLogs = async () => {
  if (!currentAccount.value) return
  logsLoading.value = true
  try {
    const params = {
      page: logsPagination.page,
      page_size: logsPagination.page_size
    }
    const res = await request.get(`/email-accounts/${currentAccount.value.id}/login-logs`, { params })
    loginLogs.value = res.data
    logsPagination.total = res.total
  } catch {
    // 接口错误已显示。
  } finally {
    logsLoading.value = false
  }
}

const handleReset = () => {
  searchForm.邮箱地址 = ''
  searchForm.账号状态 = ''
  pagination.page = 1
  loadData()
}

const handleAdd = () => {
  isEdit.value = false
  dialogTitle.value = '添加邮箱账号'

  // 重置邮箱输入
  emailLocalPart.value = ''
  selectedDomainId.value = null

  Object.assign(formData, emptyAccount())
  dialogVisible.value = true
}

const handleEdit = (row) => {
  isEdit.value = true
  dialogTitle.value = '编辑邮箱账号'
  const defaults = emptyAccount()
  for (const key of Object.keys(defaults)) formData[key] = row[key] ?? defaults[key]
  dialogVisible.value = true
}

const handleSubmit = async () => {
  if (!await formRef.value.validate().catch(() => false)) return

  // 如果是新建,确保邮箱地址已组装
  if (!isEdit.value) {
    if (!emailLocalPart.value || !selectedDomainId.value) {
      ElMessage.error('请输入账号名并选择企业域名')
      return
    }
    updateEmailAddress()
  }

  if (submitting.value) return
  submitting.value = true
  try {
    if (isEdit.value) {
      const { id, 邮箱地址, 邮箱密码, domainId, ...fields } = formData
      fields.部门 ??= ''
      await request.put(`/email-accounts/${id}`, fields)
      ElMessage.success('更新成功')
    } else {
      const { id, domainId, 是否启用, 账号状态, ...fields } = formData
      for (const key of ['SMTP服务器', 'IMAP服务器', 'POP3服务器']) {
        if (!fields[key]?.trim()) delete fields[key]
      }
      await request.post('/email-accounts', fields)
      formData.邮箱密码 = ''
      ElMessage.success('添加成功')
    }
    dialogVisible.value = false
    loadData()
    loadStats()
  } catch {
    // 接口错误已显示。
  } finally {
    submitting.value = false
  }
}

const changingPassword = ref(false)
watch(passwordDialogVisible, open => {
  if (!open) Object.assign(passwordForm, { 旧密码: '', 新密码: '', 确认密码: '' })
})
watch(dialogVisible, open => { if (!open) formData.邮箱密码 = '' })

const handleChangePassword = (row) => {
  currentAccount.value = row
  passwordForm.旧密码 = ''
  passwordForm.新密码 = ''
  passwordForm.确认密码 = ''
  passwordDialogVisible.value = true
}

const handlePasswordSubmit = async () => {
  if (!await passwordFormRef.value.validate().catch(() => false)) return
  try {
    changingPassword.value = true
    await request.post(`/email-accounts/${currentAccount.value.id}/change-password`, {
      旧密码: passwordForm.旧密码,
      新密码: passwordForm.新密码
    })
    ElMessage.success('密码修改成功')
    passwordDialogVisible.value = false
    loadData()
    loadStats()
  } catch {
    // 接口错误已显示。
  } finally {
    changingPassword.value = false
  }
}

const handleViewLogs = (row) => {
  currentAccount.value = row
  logsPagination.page = 1
  logsPagination.page_size = 10
  logsDialogVisible.value = true
  loadLogs()
}

const handleDelete = async (row) => {
  const confirmed = await ElMessageBox.confirm('确定要删除该邮箱账号吗?', '提示', {
    type: 'warning', confirmButtonText: '确定', cancelButtonText: '取消'
  }).then(() => true, () => false)
  if (!confirmed) return
  try {
    await request.delete(`/email-accounts/${row.id}`)
    ElMessage.success('删除成功')
    loadData()
    loadStats()
  } catch {
    // 接口错误已显示。
  }
}

onMounted(() => {
  loadStats()
  loadDomains()
  loadDepartments()
  loadData()
})
</script>

<style scoped>
.email-account-management {
  padding: 20px;
}

.card-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.stats-row {
  margin-bottom: 20px;
}

.search-form {
  margin-bottom: 20px;
}

.pagination {
  margin-top: 20px;
  justify-content: flex-end;
}
</style>
