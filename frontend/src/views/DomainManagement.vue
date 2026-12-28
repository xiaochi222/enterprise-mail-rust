<template>
  <div class="domain-management">
    <el-card>
      <template #header>
        <div class="card-header">
          <span>企业域名管理</span>
          <el-button type="primary" @click="handleAdd">添加域名</el-button>
        </div>
      </template>

      <el-alert v-if="isStalwart" type="info" :closable="false" style="margin-bottom: 16px"
          title="Stalwart 在启动时加载企业域名。新增域名后请重启 mailserver 服务。账号修改无需重启。" />
      <!-- 搜索栏 -->
      <el-form :inline="true" :model="searchForm" class="search-form">
        <el-form-item label="域名类型">
          <el-select v-model="searchForm.域名类型" placeholder="全部" clearable>
            <el-option label="主域名" value="主域名" />
            <el-option label="子域名" value="子域名" />
            <el-option label="别名域名" value="别名域名" />
          </el-select>
        </el-form-item>
        <el-form-item>
          <el-button type="primary" @click="pagination.page = 1; loadData()">查询</el-button>
          <el-button @click="handleReset">重置</el-button>
        </el-form-item>
      </el-form>

      <!-- 数据表格 -->
      <el-table :data="tableData" border stripe v-loading="loading">
        <el-table-column prop="id" label="ID" width="80" />
        <el-table-column prop="域名" label="域名" width="200" />
        <el-table-column prop="域名类型" label="域名类型" width="120">
          <template #default="{ row }">
            <el-tag :type="getDomainTypeTag(row.域名类型)">{{ row.域名类型 }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column prop="MX记录" label="MX记录" width="180" show-overflow-tooltip />
        <el-table-column prop="A记录" label="A记录" width="140" />
        <el-table-column prop="SPF记录" label="SPF记录" show-overflow-tooltip />
        <el-table-column prop="是否启用" label="状态" width="80">
          <template #default="{ row }">
            <el-tag :type="row.是否启用 ? 'success' : 'danger'">
              {{ row.是否启用 ? '启用' : '禁用' }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column label="操作" width="240" fixed="right">
          <template #default="{ row }">
            <el-button type="success" size="small" @click="handleViewDns(row)">DNS配置</el-button>
            <el-button type="primary" size="small" @click="handleEdit(row)">编辑</el-button>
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
    <el-dialog
      v-model="dialogVisible"
      :title="dialogTitle"
      width="700px"
    >
      <el-form :model="formData" :rules="rules" ref="formRef" label-width="120px">
        <el-form-item label="域名" prop="域名">
          <el-input v-model.trim="formData.域名" placeholder="例如: example.com" :disabled="isEdit" />
        </el-form-item>
        <el-form-item label="域名类型" prop="域名类型">
          <el-select v-model="formData.域名类型" placeholder="请选择">
            <el-option label="主域名" value="主域名" />
            <el-option label="子域名" value="子域名" />
            <el-option label="别名域名" value="别名域名" />
          </el-select>
        </el-form-item>
        <el-form-item label="邮件主机名">
          <el-input v-model.trim="formData.主机名" :placeholder="'mail.' + (formData.域名 || 'example.com')" />
          <span class="form-tip">邮件服务器主机名，如 mail.example.com</span>
        </el-form-item>
        <el-form-item label="自动生成DNS" v-if="!isEdit">
          <el-switch v-model="formData.自动生成DNS" />
          <span class="form-tip">开启后将自动填充MX、SPF、DKIM、DMARC、A记录</span>
        </el-form-item>
        <el-form-item label="服务器公网IP" v-if="formData.自动生成DNS && !isEdit" prop="公网IP">
          <el-input v-model="formData.公网IP" placeholder="可选。留空时 A 记录待配置，不查询外网" />
          <span class="form-tip">用于生成A记录和SPF记录</span>
        </el-form-item>
        <el-divider v-if="!formData.自动生成DNS || isEdit">DNS记录配置</el-divider>
        <template v-if="!formData.自动生成DNS || isEdit">
          <el-form-item label="A记录">
            <el-input v-model="formData.A记录" placeholder="邮件服务器IP地址" />
          </el-form-item>
          <el-form-item label="MX记录">
            <el-input v-model="formData.MX记录" placeholder="例如: mail.example.com" />
          </el-form-item>
          <el-form-item label="SPF记录">
            <el-input v-model="formData.SPF记录" type="textarea" :rows="2" placeholder="例如: v=spf1 mx a ~all" />
          </el-form-item>
          <el-form-item label="DKIM记录">
            <el-input v-model="formData.DKIM记录" type="textarea" :rows="2" placeholder="DKIM公钥" />
          </el-form-item>
          <el-form-item label="DMARC记录">
            <el-input v-model="formData.DMARC记录" type="textarea" :rows="2" placeholder="例如: v=DMARC1; p=quarantine" />
          </el-form-item>
        </template>
        <el-form-item label="是否启用" v-if="isEdit">
          <el-switch v-model="formData.是否启用" :active-value="1" :inactive-value="0" />
        </el-form-item>
        <el-form-item label="描述">
          <el-input v-model="formData.描述" type="textarea" :rows="3" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="dialogVisible = false">取消</el-button>
        <el-button type="primary" :loading="submitting" @click="handleSubmit">确定</el-button>
      </template>
    </el-dialog>

    <!-- DNS配置对话框 -->
    <el-dialog
      v-model="dnsDialogVisible"
      :title="'DNS记录配置 · ' + currentDomain"
      width="1080px"
      :close-on-click-modal="false"
      @close="cancelDns"
    >
      <div class="dns-config" v-loading="dnsLoading">
        <el-alert
          title="请在您的域名DNS管理面板中添加以下记录"
          type="info"
          :closable="false"
          show-icon
          class="dns-alert"
        />

        <div class="dns-actions">
          <div>
            <el-button :disabled="regenerating || checking || dnsLoading" @click="refreshDns">刷新配置</el-button>
            <el-button type="primary" :disabled="regenerating || !dnsRecords.length || dnsLoading"
              :loading="checking" @click="checkDns">检查解析状态</el-button>
          </div>
          <span>{{ summary }}</span>
        </div>
        <el-alert v-if="dnsError" :title="dnsError" type="warning" :closable="false" style="margin: 12px 0" />
        <el-table :data="dnsRecords" border>
          <el-table-column prop="记录类型" label="记录类型" width="100" />
          <el-table-column prop="主机记录" label="主机记录" width="150" />
          <el-table-column prop="记录值" label="配置值" min-width="185" show-overflow-tooltip>
            <template #default="{ row }">
              <div class="dns-value">
                <span :class="{ 'dkim-placeholder': row.主机记录 === 'default._domainkey' && row.记录值?.includes('YOUR_DKIM') }">
                  {{ row.记录值 }}
                </span>
                <el-button type="primary" link size="small" @click="copyToClipboard(row.记录值)">复制</el-button>
              </div>
            </template>
          </el-table-column>
          <el-table-column prop="优先级" label="优先级" width="80" />
          <el-table-column label="解析状态" width="112">
            <template #default="{ row }">
              <el-tag :type="states[row.status]?.type || 'info'">{{ checking ? '检查中' : states[row.status]?.label || '未检查' }}</el-tag>
            </template>
          </el-table-column>
          <el-table-column label="实际解析值" min-width="164" show-overflow-tooltip>
            <template #default="{ row }">{{ row.actual || '—' }}</template>
          </el-table-column>
          <el-table-column prop="说明" label="说明" width="160" show-overflow-tooltip />
        </el-table>

        <div class="dns-raw" v-if="rawDnsRecords">
          <el-divider>原始记录值</el-divider>
          <el-descriptions :column="1" border>
            <el-descriptions-item label="MX记录">{{ rawDnsRecords.MX记录 }}</el-descriptions-item>
            <el-descriptions-item label="A记录">{{ rawDnsRecords.A记录 }}</el-descriptions-item>
            <el-descriptions-item label="SPF记录">{{ rawDnsRecords.SPF记录 }}</el-descriptions-item>
            <el-descriptions-item label="DKIM记录">
              <div class="dkim-record" :class="{ 'dkim-placeholder': rawDnsRecords.DKIM记录?.includes('YOUR_DKIM') }">
                {{ rawDnsRecords.DKIM记录 }}
                <el-tag v-if="!rawDnsRecords.DKIM记录 || rawDnsRecords.DKIM记录?.includes('YOUR_DKIM')" type="warning" size="small" style="margin-left: 10px;">
                  未生成
                </el-tag>
                <el-tag v-else type="success" size="small" style="margin-left: 10px;">
                  已生成
                </el-tag>
              </div>
            </el-descriptions-item>
            <el-descriptions-item label="DMARC记录">{{ rawDnsRecords.DMARC记录 }}</el-descriptions-item>
          </el-descriptions>
        </div>
      </div>
      <template #footer>
        <el-button :disabled="dnsLoading || checking" @click="handleRegenerateDns(false)" :loading="regenerating">重新生成DNS记录</el-button>
        <el-button type="warning" :disabled="dnsLoading || checking" @click="handleRegenerateDns(true)" :loading="regenerating">重新生成DKIM密钥</el-button>
        <el-button type="primary" @click="dnsDialogVisible = false">关闭</el-button>
      </template>
    </el-dialog>

    <!-- 创建成功后显示DNS记录 -->
    <el-dialog
      v-model="createSuccessDialogVisible"
      title="域名添加成功 - DNS记录配置"
      width="800px"
      :close-on-click-modal="false"
    >
      <el-result icon="success" title="域名添加成功">
        <template #sub-title>
          <p>以下DNS记录已自动生成，请在您的域名DNS管理面板中添加这些记录：</p>
          <p v-if="createdDkimStatus?.error" class="dkim-warning">
            DKIM密钥生成失败: {{ createdDkimStatus.error }}，请稍后在DNS配置中重新生成
          </p>
        </template>
        <template #extra>
          <el-descriptions :column="1" border class="success-dns-records">
            <el-descriptions-item label="A记录（邮件主机）">
              <div class="dns-value-row">
                <span>{{ createdDnsRecords.A记录 }}</span>
                <el-button type="primary" link size="small" @click="copyToClipboard(createdDnsRecords.A记录)">复制</el-button>
              </div>
            </el-descriptions-item>
            <el-descriptions-item label="MX记录 (@)">
              <div class="dns-value-row">
                <span>{{ createdDnsRecords.MX记录 }}</span>
                <el-button type="primary" link size="small" @click="copyToClipboard(createdDnsRecords.MX记录)">复制</el-button>
              </div>
            </el-descriptions-item>
            <el-descriptions-item label="SPF记录 (@)">
              <div class="dns-value-row">
                <span>{{ createdDnsRecords.SPF记录 }}</span>
                <el-button type="primary" link size="small" @click="copyToClipboard(createdDnsRecords.SPF记录)">复制</el-button>
              </div>
            </el-descriptions-item>
            <el-descriptions-item label="DKIM记录 (default._domainkey)">
              <div class="dns-value-row dkim-row">
                <span :class="{ 'dkim-placeholder': createdDnsRecords.DKIM记录?.includes('YOUR_DKIM') }">
                  {{ createdDnsRecords.DKIM记录 }}
                </span>
                <el-tag v-if="createdDkimStatus?.generated" type="success" size="small">已生成</el-tag>
                <el-tag v-else type="warning" size="small">未生成</el-tag>
                <el-button type="primary" link size="small" @click="copyToClipboard(createdDnsRecords.DKIM记录)">复制</el-button>
              </div>
            </el-descriptions-item>
            <el-descriptions-item label="DMARC记录 (_dmarc)">
              <div class="dns-value-row">
                <span>{{ createdDnsRecords.DMARC记录 }}</span>
                <el-button type="primary" link size="small" @click="copyToClipboard(createdDnsRecords.DMARC记录)">复制</el-button>
              </div>
            </el-descriptions-item>
          </el-descriptions>
        </template>
      </el-result>
      <template #footer>
        <el-button type="primary" @click="createSuccessDialogVisible = false">我知道了</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup>
import {
  ElAlert, ElCard, ElDescriptions, ElDescriptionsItem, ElDivider, ElForm,
  ElFormItem, ElInput, ElOption, ElPagination, ElResult, ElSelect,
  ElSwitch, ElTable, ElTableColumn
} from 'element-plus'
import { ref, reactive, onMounted, computed } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import { domainApi, errorMessage, statsApi } from '../api'
import { dnsState } from '../utils/lists'

const loading = ref(false)
const submitting = ref(false)
const tableData = ref([])
const dialogVisible = ref(false)
const dialogTitle = ref('')
const isEdit = ref(false)
const formRef = ref(null)

// DNS配置对话框
const dnsDialogVisible = ref(false)
const dnsLoading = ref(false)
const dnsRecords = ref([])
const rawDnsRecords = ref(null)
const regenerating = ref(false)
const currentDomainId = ref(null)

// 创建成功对话框
const createSuccessDialogVisible = ref(false)
const createdDnsRecords = ref({})
const createdDkimStatus = ref({ generated: false, error: null })

const searchForm = reactive({
  域名类型: ''
})

const pagination = reactive({
  page: 1,
  page_size: 20,
  total: 0
})

const formData = reactive({
  域名: '',
  域名类型: '主域名',
  主机名: '',
  自动生成DNS: true,
  公网IP: '',
  MX记录: '',
  SPF记录: '',
  DKIM记录: '',
  DMARC记录: '',
  A记录: '',
  是否启用: 1,
  描述: ''
})

const rules = {
  域名: [{ required: true, message: '请输入域名', trigger: 'blur' }],
  域名类型: [{ required: true, message: '请选择域名类型', trigger: 'change' }]
}

const getDomainTypeTag = (type) => {
  const map = { '主域名': 'primary', '子域名': 'success', '别名域名': 'warning' }
  return map[type] || ''
}

const copyToClipboard = async (text) => {
  try {
    await navigator.clipboard.writeText(text)
    ElMessage.success('已复制到剪贴板')
  } catch (err) {
    ElMessage.error('复制失败')
  }
}

const loadData = async () => {
  loading.value = true
  try {
    const params = {
      page: pagination.page,
      page_size: pagination.page_size,
      ...searchForm
    }
    const res = await domainApi.getList(params)
    tableData.value = res.data
    pagination.total = res.total
  } catch {
    // 接口错误已显示。
  } finally {
    loading.value = false
  }
}

const handleReset = () => {
  searchForm.域名类型 = ''
  pagination.page = 1
  loadData()
}

const handleAdd = () => {
  isEdit.value = false
  dialogTitle.value = '添加域名'
  Object.assign(formData, {
    域名: '',
    域名类型: '主域名',
    主机名: '',
    自动生成DNS: true,
    公网IP: '',
    MX记录: '',
    SPF记录: '',
    DKIM记录: '',
    DMARC记录: '',
    A记录: '',
    描述: ''
  })
  dialogVisible.value = true
}

const handleEdit = (row) => {
  isEdit.value = true
  dialogTitle.value = '编辑域名'
  Object.assign(formData, row)
  formData.自动生成DNS = false
  dialogVisible.value = true
}

const currentDomain = ref('')
const checking = ref(false)
const dnsError = ref('')
const states = {
  resolved: { label: '一致', type: 'success' },
  missing: { label: '未解析', type: 'warning' },
  mismatch: { label: '值不匹配', type: 'danger' },
  unavailable: { label: '查询失败', type: 'info' }
}
const summary = computed(() => {
  const rows = dnsRecords.value
  const count = key => rows.filter(item => item.status === key).length
  if (!rows.some(item => item.status)) return ''
  return `一致 ${count('resolved')} · 不匹配 ${count('mismatch')} · 未解析 ${count('missing')} · 查询失败 ${count('unavailable')}`
})
let dnsSequence = 0

function cancelDns() {
  ++dnsSequence
  checking.value = false
  dnsLoading.value = false
}

function handleViewDns(row) {
  currentDomainId.value = row.id
  currentDomain.value = row.域名
  dnsDialogVisible.value = true
  refreshDns()
}

async function refreshDns() {
  const sequence = ++dnsSequence
  dnsRecords.value = []
  rawDnsRecords.value = null
  dnsError.value = ''
  dnsLoading.value = true
  try {
    const { data } = await domainApi.getDnsRecords(currentDomainId.value)
    if (sequence !== dnsSequence) return
    dnsRecords.value = data.记录配置 || []
    rawDnsRecords.value = data.raw_records || null
  } catch (error) {
    if (sequence === dnsSequence) dnsError.value = errorMessage(error)
  } finally {
    if (sequence === dnsSequence) dnsLoading.value = false
  }
}

async function checkDns() {
  const sequence = ++dnsSequence
  checking.value = true
  dnsError.value = ''
  try {
    const { data } = await domainApi.checkDns(currentDomainId.value)
    if (sequence === dnsSequence) dnsRecords.value = dnsRecords.value.map(row => dnsState(data, row))
  } catch (error) {
    if (sequence !== dnsSequence) return
    dnsError.value = errorMessage(error)
    dnsRecords.value = dnsRecords.value.map(row => dnsState({}, row))
  } finally {
    if (sequence === dnsSequence) checking.value = false
  }
}

const handleRegenerateDns = async (regenerateDkim = false) => {
  if (!currentDomainId.value) return

  const confirmMsg = regenerateDkim
    ? '确定要重新生成DKIM密钥吗？这将生成新的DKIM密钥对，旧的DKIM记录将失效，您需要更新DNS记录。'
    : '确定要重新生成DNS记录吗？这将覆盖当前的DNS配置。'

  const confirmed = await ElMessageBox.confirm(confirmMsg, '提示', {
    type: 'warning', confirmButtonText: '确定', cancelButtonText: '取消'
  }).then(() => true, () => false)
  if (!confirmed) return

  const id = currentDomainId.value
  regenerating.value = true
  try {
    const res = await domainApi.regenerateDns(currentDomainId.value, regenerateDkim)
    if (res.data?.DKIM已生成) {
      ElMessage.success('DNS记录和DKIM密钥已重新生成')
    } else if (res.data?.DKIM错误) {
      ElMessage.warning(`DNS记录已重新生成，但DKIM生成失败: ${res.data.DKIM错误}`)
    } else {
      ElMessage.success('DNS记录已重新生成')
    }
    if (dnsDialogVisible.value && currentDomainId.value === id) await refreshDns()
    // 刷新列表
    loadData()
  } catch {
    // 接口错误已显示。
  } finally {
    regenerating.value = false
  }
}

const handleSubmit = async () => {
  if (!await formRef.value.validate().catch(() => false)) return
  if (submitting.value) return
  submitting.value = true
  try {
    if (isEdit.value) {
      await domainApi.update(formData.id, formData)
      ElMessage.success('更新成功')
      dialogVisible.value = false
    } else {
      const res = await domainApi.create(formData)
      ElMessage.success('添加成功')
      dialogVisible.value = false
      // 如果是自动生成DNS，显示DNS记录
      if (formData.自动生成DNS && res.data?.dns_records) {
        createdDnsRecords.value = res.data.dns_records
        createdDkimStatus.value = {
          generated: res.data.DKIM已生成 || false,
          error: res.data.DKIM错误 || null
        }
        createSuccessDialogVisible.value = true
      }
    }
    loadData()
  } catch {
    // 接口错误已显示。
  } finally {
    submitting.value = false
  }
}

const handleDelete = async (row) => {
  const confirmed = await ElMessageBox.confirm('确定要删除该域名吗?', '提示', {
    type: 'warning', confirmButtonText: '确定', cancelButtonText: '取消'
  }).then(() => true, () => false)
  if (!confirmed) return
  try {
    await domainApi.delete(row.id)
    ElMessage.success('删除成功')
    loadData()
  } catch {
    // 接口错误已显示。
  }
}

const isStalwart = ref(false)
onMounted(() => {
  statsApi.getDeployment().then(({ data }) => { isStalwart.value = data.deployment?.mail_engine === 'stalwart' }).catch(() => {})
  loadData()
})
</script>

<style scoped>
.dns-actions { display: flex; justify-content: space-between; align-items: center; flex-wrap: wrap; gap: 10px; margin: 14px 0; }
.dns-actions span { color: #55677f; font-size: 13px; }
.domain-management {
  padding: 20px;
}

.card-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.search-form {
  margin-bottom: 20px;
}

.pagination {
  margin-top: 20px;
  justify-content: flex-end;
}

.form-tip {
  margin-left: 10px;
  color: #909399;
  font-size: 12px;
}

.dns-config {
  padding: 10px;
}

.dns-alert {
  margin-bottom: 20px;
}

.dns-value {
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.dns-raw {
  margin-top: 20px;
}

.dkim-record {
  word-break: break-all;
  font-size: 12px;
  line-height: 1.5;
}

.success-dns-records {
  width: 100%;
  margin-top: 20px;
}

.dns-value-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}

.dkim-row span {
  word-break: break-all;
  font-size: 12px;
  line-height: 1.5;
}

.dkim-placeholder {
  color: #E6A23C;
  font-style: italic;
}

.dkim-warning {
  color: #E6A23C;
  font-size: 14px;
  margin-top: 10px;
}
</style>
