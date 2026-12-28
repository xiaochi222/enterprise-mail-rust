<template>
  <div class="pending-emails">
    <el-card>
      <template #header>
        <div class="card-header">
          <span>待审核邮件工作台</span>
          <el-tag :type="pendingTotal ? 'danger' : 'info'" size="large" role="status">
            待处理 {{ pendingTotal ?? '—' }} 封
          </el-tag>
        </div>
      </template>

      <!-- 搜索栏 -->
      <el-form :inline="true" class="search-form">
        <el-form-item label="发件人">
          <el-input v-model="searchForm.发件人" placeholder="发件人邮箱" clearable style="width: 200px" />
        </el-form-item>
        <el-form-item label="收件人">
          <el-input v-model="searchForm.收件人" placeholder="收件人邮箱" clearable style="width: 200px" />
        </el-form-item>
        <el-form-item label="主题">
          <el-input v-model="searchForm.主题关键词" placeholder="主题关键词" clearable style="width: 200px" />
        </el-form-item>
        <el-form-item label="风险级别">
          <el-select v-model="searchForm.风险级别" placeholder="全部" clearable style="width: 120px">
            <el-option label="低" value="低" />
            <el-option label="中" value="中" />
            <el-option label="高" value="高" />
            <el-option label="严重" value="严重" />
          </el-select>
        </el-form-item>
        <el-form-item label="审核状态">
          <el-select v-model="searchForm.审核状态" placeholder="全部" clearable style="width: 120px">
            <el-option label="待审核" value="待审核" />
            <el-option label="已放行" value="已放行" />
            <el-option label="已拒绝" value="已拒绝" />
          </el-select>
        </el-form-item>
        <el-form-item>
          <el-button type="primary" @click="pagination.page = 1; loadData()">搜索</el-button>
          <el-button @click="resetSearch">重置</el-button>
        </el-form-item>
      </el-form>

      <!-- 快捷筛选 -->
      <div style="margin-bottom: 15px;">
        <el-radio-group :model-value="quickFilter" @update:model-value="handleQuickFilter">
          <el-radio-button value="all">全部</el-radio-button>
          <el-radio-button value="pending">待审核</el-radio-button>
          <el-radio-button value="high">高风险</el-radio-button>
          <el-radio-button value="serious">严重风险</el-radio-button>
        </el-radio-group>
      </div>

      <!-- 表格 -->
      <el-table :data="tableData" v-loading="loading" stripe>
        <el-table-column prop="id" label="ID" width="62" />
        <el-table-column prop="审核状态" label="状态" width="90">
          <template #default="{ row }">
            <el-tag :type="getStatusType(row.审核状态)">
              {{ row.审核状态 }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column prop="发件人" label="发件人" min-width="164" show-overflow-tooltip />
        <el-table-column prop="收件人" label="收件人" min-width="168" show-overflow-tooltip />
        <el-table-column prop="主题" label="主题" min-width="178" show-overflow-tooltip />
        <el-table-column prop="提交时间" label="提交时间" width="168">
          <template #default="{ row }">{{ row.提交时间?.replace('T', ' ').slice(0, 19) || '—' }}</template>
        </el-table-column>
        <el-table-column prop="风险级别" label="风险级别" width="100">
          <template #default="{ row }">
            <el-tag :type="getRiskLevelType(row.风险级别)">
              {{ row.风险级别 }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column prop="触发规则" label="触发规则" width="134" show-overflow-tooltip />
        <el-table-column label="操作" :width="hasPendingRows ? 204 : 90" fixed="right">
          <template #default="{ row }">
            <el-button type="primary" size="small" @click="handleView(row)">查看</el-button>
            <el-button
              v-if="row.审核状态 === '待审核'"
              type="success"
              size="small"
              @click="handleApprove(row)"
            >
              放行
            </el-button>
            <el-button
              v-if="row.审核状态 === '待审核'"
              type="danger"
              size="small"
              @click="handleReject(row)"
            >
              拒绝
            </el-button>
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
        @current-change="loadData"
        @size-change="loadData"
        style="margin-top: 20px; justify-content: flex-end"
      />
    </el-card>

    <!-- 详情对话框 -->
    <el-dialog
      v-model="dialogVisible"
      title="邮件详情"
      width="1000px"
      :close-on-click-modal="false"
    >
      <el-descriptions :column="2" border>
        <el-descriptions-item label="邮件ID" :span="2">{{ detail.id }}</el-descriptions-item>
        <el-descriptions-item label="发件人">{{ detail.发件人 }}</el-descriptions-item>
        <el-descriptions-item label="提交时间">{{ detail.提交时间 }}</el-descriptions-item>
        <el-descriptions-item label="收件人" :span="2">{{ detail.收件人 }}</el-descriptions-item>
        <el-descriptions-item label="抄送" :span="2">{{ detail.抄送 || '-' }}</el-descriptions-item>
        <el-descriptions-item label="密送" :span="2">{{ detail.密送 || '-' }}</el-descriptions-item>
        <el-descriptions-item label="主题" :span="2">{{ detail.主题 }}</el-descriptions-item>
        <el-descriptions-item label="风险级别">
          <el-tag :type="getRiskLevelType(detail.风险级别)">
            {{ detail.风险级别 }}
          </el-tag>
        </el-descriptions-item>
        <el-descriptions-item label="审核状态">
          <el-tag :type="getStatusType(detail.审核状态)">
            {{ detail.审核状态 }}
          </el-tag>
        </el-descriptions-item>
        <el-descriptions-item label="触发规则" :span="2">{{ detail.触发规则 }}</el-descriptions-item>
        <el-descriptions-item label="审核人">{{ detail.审核人 || '-' }}</el-descriptions-item>
        <el-descriptions-item label="审核时间">{{ detail.审核时间 || '-' }}</el-descriptions-item>
        <el-descriptions-item label="审核意见" :span="2" v-if="detail.审核意见">
          <pre style="margin: 0; white-space: pre-wrap;">{{ detail.审核意见 }}</pre>
        </el-descriptions-item>
      </el-descriptions>

      <el-divider>邮件正文</el-divider>
      <div style="max-height: 400px; overflow-y: auto; border: 1px solid #EBEEF5; padding: 15px; background-color: #F5F7FA; border-radius: 4px;">
        <pre style="margin: 0; white-space: pre-wrap; word-wrap: break-word; font-family: 'Courier New', monospace;">{{ decodeMailContent(detail.正文摘要) }}</pre>
      </div>

      <el-divider>附件列表</el-divider>
      <el-table :data="detail.附件列表 || []" border style="width: 100%">
        <el-table-column prop="附件名称" label="文件名" min-width="200" show-overflow-tooltip />
        <el-table-column prop="附件类型" label="类型" width="200" show-overflow-tooltip />
        <el-table-column prop="附件大小" label="大小" width="120">
          <template #default="{ row }">
            {{ formatSize(row.附件大小) }}
          </template>
        </el-table-column>
        <el-table-column label="操作" width="200" fixed="right">
          <template #default="{ row, $index }">
            <el-button type="primary" size="small" @click="handlePreview(detail.id, $index, row)">
              预览
            </el-button>
            <el-button type="success" size="small" @click="handleDownload(detail.id, $index, row.附件名称)">
              下载
            </el-button>
          </template>
        </el-table-column>
      </el-table>
      <div v-if="!detail.附件列表 || detail.附件列表.length === 0" style="text-align: center; padding: 20px; color: #909399;">
        无附件
      </div>

      <template #footer v-if="detail.审核状态 === '待审核'">
        <el-button @click="dialogVisible = false">关闭</el-button>
        <el-button type="success" @click="handleApprove(detail)">放行</el-button>
        <el-button type="danger" @click="handleReject(detail)">拒绝</el-button>
      </template>
    </el-dialog>

    <!-- 审核对话框 -->
    <el-dialog
      v-model="auditDialogVisible"
      :title="auditType === 'approve' ? '放行邮件' : '拒绝邮件'"
      width="600px"
      :show-close="!auditing"
      :close-on-press-escape="!auditing"
      :close-on-click-modal="false"
    >
      <el-form :model="auditForm" label-width="100px">
        <el-form-item label="审核意见">
          <el-input
            v-model="auditForm.审核意见"
            type="textarea"
            :rows="4"
            :placeholder="auditType === 'approve' ? '可选填放行原因' : '请说明拒绝原因'"
          />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button :disabled="auditing" @click="auditDialogVisible = false">取消</el-button>
        <el-button
          :type="auditType === 'approve' ? 'success' : 'danger'"
          @click="confirmAudit"
          :loading="auditing"
        >
          确定{{ auditType === 'approve' ? '放行' : '拒绝' }}
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup>
import {
  ElCard, ElDescriptions, ElDescriptionsItem, ElDivider, ElForm, ElFormItem,
  ElInput, ElOption, ElPagination, ElRadioButton, ElRadioGroup, ElSelect,
  ElTable, ElTableColumn
} from 'element-plus'
import { attachmentActions } from '../api/attachments'
import { ref, reactive, onMounted, computed } from 'vue'
import { ElMessage } from 'element-plus'
import { pendingEmailApi } from '../api'
import { pendingCount } from '../utils/lists'

const loading = ref(false)
const auditing = ref(false)
const dialogVisible = ref(false)
const auditDialogVisible = ref(false)
const pendingTotal = ref(null)

const searchForm = reactive({
  发件人: '',
  收件人: '',
  主题关键词: '',
  风险级别: '',
  审核状态: ''
})

const pagination = reactive({
  page: 1,
  page_size: 20,
  total: 0
})

const tableData = ref([])
const detail = ref({})
const hasPendingRows = computed(() => tableData.value.some(row => row.审核状态 === '待审核'))
const quickFilter = computed(() => {
  const { 风险级别, 审核状态 } = searchForm
  if (!审核状态 && !风险级别) return 'all'
  if (审核状态 !== '待审核') return ''
  if (!风险级别) return 'pending'
  return { 高: 'high', 严重: 'serious' }[风险级别] || ''
})

const auditForm = reactive({
  审核意见: ''
})

const auditType = ref('approve') // 'approve' or 'reject'
const currentAuditId = ref(null)

// 格式化文件大小
const formatSize = (bytes) => {
  if (!bytes || bytes === 0) return '0 B'
  const k = 1024
  const sizes = ['B', 'KB', 'MB', 'GB']
  const i = Math.floor(Math.log(bytes) / Math.log(k))
  return Math.round(bytes / Math.pow(k, i) * 100) / 100 + ' ' + sizes[i]
}

// 解码邮件正文（处理Base64编码的HTML）
const decodeMailContent = (content) => {
  if (!content) return '(无正文)'

  // 检查是否是Base64编码
  const base64Regex = /^[A-Za-z0-9+/]+={0,2}$/
  const cleanContent = content.replace(/\s/g, '')

  if (base64Regex.test(cleanContent) && cleanContent.length > 50) {
    try {
      // 尝试Base64解码并正确处理UTF-8编码
      const binaryString = atob(cleanContent)
      const bytes = Uint8Array.from(binaryString, c => c.charCodeAt(0))
      const decoded = new TextDecoder('utf-8', { fatal: true }).decode(bytes)

      // 如果解码后是HTML，移除HTML标签
      if (decoded.includes('<') && decoded.includes('>')) {
        const template = document.createElement('template')
        template.innerHTML = decoded
        return template.content.textContent || decoded
      }

      return decoded
    } catch (e) {
      // 解码失败，返回原内容
      return content
    }
  }

  return content
}

// 获取风险级别标签类型
const getRiskLevelType = (level) => {
  const map = {
    '低': 'info',
    '中': 'warning',
    '高': 'danger',
    '严重': 'danger'
  }
  return map[level] || 'info'
}

// 获取状态标签类型
const getStatusType = (status) => {
  const map = {
    '待审核': 'warning',
    '已放行': 'success',
    '已拒绝': 'danger'
  }
  return map[status] || 'info'
}

let requestId = 0
async function loadData() {
  const id = ++requestId
  const filters = { ...searchForm }
  loading.value = true
  pendingTotal.value = null
  try {
    const { page, page_size } = pagination
    const res = await pendingEmailApi.getList({ page, page_size, ...filters })
    if (id !== requestId) return
    pagination.total = res.total
    const last = Math.max(1, Math.ceil(res.total / page_size))
    if (page > last) {
      pagination.page = last
      return loadData()
    }
    tableData.value = res.data
    const count = await pendingCount(res, filters, pendingEmailApi.getList)
    if (id === requestId) pendingTotal.value = count
  } catch {
    // 请求失败时不把历史记录总数当成待处理数。
  } finally {
    if (id === requestId) loading.value = false
  }
}

// 重置搜索
const resetSearch = () => {
  searchForm.发件人 = ''
  searchForm.收件人 = ''
  searchForm.主题关键词 = ''
  searchForm.风险级别 = ''
  searchForm.审核状态 = ''
  pagination.page = 1
  loadData()
}

// 快捷筛选
const handleQuickFilter = (value) => {
  switch (value) {
    case 'all':
      searchForm.审核状态 = ''
      searchForm.风险级别 = ''
      break
    case 'pending':
      searchForm.审核状态 = '待审核'
      searchForm.风险级别 = ''
      break
    case 'high':
      searchForm.审核状态 = '待审核'
      searchForm.风险级别 = '高'
      break
    case 'serious':
      searchForm.审核状态 = '待审核'
      searchForm.风险级别 = '严重'
      break
  }
  pagination.page = 1
  loadData()
}

// 查看详情
const handleView = async (row) => {
  try {
    const res = await pendingEmailApi.getDetail(row.id)
    detail.value = res.data
    dialogVisible.value = true
  } catch {
    // 接口错误已显示。
  }
}

// 放行邮件
const handleApprove = (row) => {
  currentAuditId.value = row.id
  auditType.value = 'approve'
  auditForm.审核意见 = ''
  dialogVisible.value = false
  auditDialogVisible.value = true
}

// 拒绝邮件
const handleReject = (row) => {
  currentAuditId.value = row.id
  auditType.value = 'reject'
  auditForm.审核意见 = ''
  dialogVisible.value = false
  auditDialogVisible.value = true
}

// 确认审核
const confirmAudit = async () => {
  if (auditing.value) return
  const reason = auditForm.审核意见.trim()
  if (auditType.value === 'reject' && !reason) {
    ElMessage.warning('拒绝时必须填写拒绝原因')
    return
  }

  auditing.value = true
  try {
    await pendingEmailApi.audit(currentAuditId.value, {
      操作: auditType.value === 'approve' ? '放行' : '拒绝',
      审核意见: reason
    })

    ElMessage.success(auditType.value === 'approve' ? '放行成功，邮件已发送' : '拒绝成功，邮件未发送')
    auditDialogVisible.value = false
    loadData()
  } catch {
    // 接口错误已显示。
  } finally {
    auditing.value = false
  }
}

const { download: handleDownload, preview: handlePreview } = attachmentActions('pending-emails')

onMounted(() => {
  loadData()
})
</script>

<style scoped>
.pending-emails {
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
</style>
