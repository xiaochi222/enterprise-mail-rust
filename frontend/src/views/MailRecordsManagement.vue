<template>
  <div class="mail-records-management">
    <el-card>
      <template #header>
        <div class="card-header">
          <span>邮件收发记录管理</span>
          <div>
            <el-button type="primary" @click="handleAdd">添加记录</el-button>
          </div>
        </div>
      </template>

      <!-- 统计卡片 -->
      <el-row :gutter="20" class="stats-row">
        <el-col :xs="12" :sm="8" :md="4">
          <el-statistic title="总邮件数" :value="stats.总邮件数 || 0" />
        </el-col>
        <el-col :xs="12" :sm="8" :md="4">
          <el-statistic title="今日邮件" :value="stats.今日邮件数 || 0" />
        </el-col>
        <el-col :xs="12" :sm="8" :md="4">
          <el-statistic title="今日发送" :value="stats.今日发送数 || 0" />
        </el-col>
        <el-col :xs="12" :sm="8" :md="4">
          <el-statistic title="今日接收" :value="stats.今日接收数 || 0" />
        </el-col>
        <el-col :xs="12" :sm="8" :md="4">
          <el-statistic title="今日失败" :value="stats.今日失败数 || 0">
            <template #suffix>
              <el-tag type="danger" size="small" v-if="stats.今日失败数 > 0">需处理</el-tag>
            </template>
          </el-statistic>
        </el-col>
        <el-col :xs="12" :sm="8" :md="4">
          <el-statistic title="包含附件" :value="stats.包含附件邮件数 || 0" />
        </el-col>
      </el-row>

      <el-divider />

      <!-- 搜索栏 -->
      <el-form :inline="true" :model="searchForm" class="search-form">
        <el-form-item label="发件人">
          <el-input v-model="searchForm.发件人" placeholder="搜索发件人" clearable style="width: 150px" />
        </el-form-item>
        <el-form-item label="收件人">
          <el-input v-model="searchForm.收件人" placeholder="搜索收件人" clearable style="width: 150px" />
        </el-form-item>
        <el-form-item label="邮件主题">
          <el-input v-model="searchForm.邮件主题" placeholder="搜索主题" clearable style="width: 150px" />
        </el-form-item>
        <el-form-item label="邮件方向">
          <el-select v-model="searchForm.邮件方向" placeholder="全部" clearable style="width: 110px">
            <el-option label="发送" value="发送" />
            <el-option label="接收" value="接收" />
          </el-select>
        </el-form-item>
        <el-form-item label="发送状态">
          <el-select v-model="searchForm.发送状态" placeholder="全部" clearable style="width: 110px">
            <el-option label="成功" value="成功" />
            <el-option label="失败" value="失败" />
            <el-option label="待发送" value="待发送" />
          </el-select>
        </el-form-item>
        <el-form-item label="风险等级">
          <el-select v-model="searchForm.风险等级" placeholder="全部" clearable style="width: 110px">
            <el-option label="无风险" value="无" />
            <el-option label="低风险" value="低" />
            <el-option label="中风险" value="中" />
            <el-option label="高风险" value="高" />
          </el-select>
        </el-form-item>
        <el-form-item>
          <el-button type="primary" @click="pagination.page = 1; loadData()">查询</el-button>
          <el-button @click="handleReset">重置</el-button>
          <el-button type="success" @click="showStats">统计分析</el-button>
        </el-form-item>
      </el-form>

      <!-- 数据表格 -->
      <el-table :data="tableData" border stripe v-loading="loading">
        <el-table-column prop="id" label="ID" width="60" />
        <el-table-column prop="发送时间" label="发送时间" width="160" />
        <el-table-column label="方向" width="80">
          <template #default="{ row }">
            <el-tag :type="row.邮件方向 === '发送' ? 'primary' : 'success'">
              {{ row.邮件方向 }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column prop="发件人" label="发件人" width="200" show-overflow-tooltip />
        <el-table-column prop="收件人" label="收件人" width="200" show-overflow-tooltip />
        <el-table-column prop="邮件主题" label="邮件主题" min-width="250" show-overflow-tooltip />
        <el-table-column label="大小" width="100">
          <template #default="{ row }">
            {{ formatFileSize(row.邮件大小) }}
          </template>
        </el-table-column>
        <el-table-column label="附件" width="80" align="center">
          <template #default="{ row }">
            <el-tag v-if="row.是否包含附件" type="warning" size="small">
              {{ row.附件数量 }}个
            </el-tag>
            <span v-else style="color: #909399">无</span>
          </template>
        </el-table-column>
        <el-table-column label="状态" width="100">
          <template #default="{ row }">
            <el-tag :type="getStatusType(row.发送状态)">{{ row.发送状态 }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column prop="传输协议" label="协议" width="80" />
        <el-table-column label="风险等级" width="100">
          <template #default="{ row }">
            <el-tag :type="getRiskLevelTag(row.风险等级)" size="small">{{ row.风险等级 }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column label="审计" width="80" align="center">
          <template #default="{ row }">
            <el-tag :type="row.是否已审计 ? 'success' : 'info'" size="small">
              {{ row.是否已审计 ? '已审计' : '未审计' }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column label="已读" width="80" align="center">
          <template #default="{ row }">
            <el-tag v-if="row.邮件方向 === '接收'" :type="row.是否已读 ? 'success' : 'info'" size="small">
              {{ row.是否已读 ? '已读' : '未读' }}
            </el-tag>
            <span v-else style="color: #909399">-</span>
          </template>
        </el-table-column>
        <el-table-column label="操作" width="250" fixed="right">
          <template #default="{ row }">
            <el-button type="primary" size="small" @click="handleView(row)">查看内容</el-button>
            <el-button type="warning" size="small" @click="handleEdit(row)">编辑</el-button>
            <el-button type="danger" size="small" @click="handleDelete(row)">删除</el-button>
          </template>
        </el-table-column>
      </el-table>

      <!-- 分页 -->
      <el-pagination
        v-model:current-page="pagination.page"
        v-model:page-size="pagination.page_size"
        :total="pagination.total"
        :page-sizes="[20, 50, 100, 200]"
        layout="total, sizes, prev, pager, next, jumper"
        @size-change="loadData"
        @current-change="loadData"
        class="pagination"
      />
    </el-card>

    <!-- 添加/编辑对话框 -->
    <el-dialog v-model="dialogVisible" destroy-on-close :title="dialogTitle" width="700px">
      <el-alert v-if="isEdit" title="仅可修改发送状态、失败原因、已读状态及备注。" :closable="false" style="margin-bottom: 12px" />
      <el-form :model="formData"  :rules="rules" ref="formRef" label-width="120px">
        <el-row :gutter="20">
          <el-col :xs="24" :sm="12">
            <el-form-item label="发件人" prop="发件人">
              <el-input :disabled="isEdit" v-model="formData.发件人" placeholder="sender@example.com" />
            </el-form-item>
          </el-col>
          <el-col :xs="24" :sm="12">
            <el-form-item label="收件人" prop="收件人">
              <el-input :disabled="isEdit" v-model="formData.收件人" placeholder="receiver@example.com" />
            </el-form-item>
          </el-col>
        </el-row>

        <el-row :gutter="20">
          <el-col :xs="24" :sm="12">
            <el-form-item label="抄送人">
              <el-input :disabled="isEdit" v-model="formData.抄送人" placeholder="可选,多个用逗号分隔" />
            </el-form-item>
          </el-col>
          <el-col :xs="24" :sm="12">
            <el-form-item label="密送人">
              <el-input :disabled="isEdit" v-model="formData.密送人" placeholder="可选,多个用逗号分隔" />
            </el-form-item>
          </el-col>
        </el-row>

        <el-form-item label="邮件主题" prop="邮件主题">
          <el-input :disabled="isEdit" v-model="formData.邮件主题" placeholder="邮件主题" />
        </el-form-item>

        <el-form-item label="邮件内容摘要">
          <el-input :disabled="isEdit" v-model="formData.邮件内容摘要" type="textarea" :rows="3" placeholder="邮件内容前200字" />
        </el-form-item>

        <el-row :gutter="20">
          <el-col :xs="24" :sm="8">
            <el-form-item label="邮件方向" prop="邮件方向">
              <el-select :disabled="isEdit" v-model="formData.邮件方向" style="width: 100%">
                <el-option label="发送" value="发送" />
                <el-option label="接收" value="接收" />
              </el-select>
            </el-form-item>
          </el-col>
          <el-col :xs="24" :sm="8">
            <el-form-item label="传输协议">
              <el-select :disabled="isEdit" v-model="formData.传输协议" style="width: 100%">
                <el-option label="SMTP" value="SMTP" />
                <el-option label="POP3" value="POP3" />
                <el-option label="IMAP" value="IMAP" />
              </el-select>
            </el-form-item>
          </el-col>
          <el-col :xs="24" :sm="8">
            <el-form-item label="发送状态">
              <el-select v-model="formData.发送状态" style="width: 100%">
                <el-option label="成功" value="成功" />
                <el-option label="失败" value="失败" />
                <el-option label="待发送" value="待发送" />
              </el-select>
            </el-form-item>
          </el-col>
        </el-row>

        <el-row :gutter="20">
          <el-col :xs="24" :sm="8">
            <el-form-item label="邮件大小(字节)">
              <el-input-number :disabled="isEdit" v-model="formData.邮件大小" :min="0" :step="1024" style="width: 100%" />
            </el-form-item>
          </el-col>
          <el-col :xs="24" :sm="8">
            <el-form-item label="附件数量">
              <el-input-number :disabled="isEdit" v-model="formData.附件数量" :min="0" style="width: 100%" />
            </el-form-item>
          </el-col>
          <el-col :xs="24" :sm="8">
            <el-form-item label="是否包含附件">
              <el-switch :disabled="isEdit" v-model="formData.是否包含附件" :active-value="1" :inactive-value="0" />
            </el-form-item>
          </el-col>
        </el-row>

        <el-row :gutter="20" v-if="formData.邮件方向 === '接收'">
          <el-col :xs="24" :sm="12">
            <el-form-item label="是否已读">
              <el-switch v-model="formData.是否已读" :active-value="1" :inactive-value="0" />
            </el-form-item>
          </el-col>
        </el-row>

        <el-row :gutter="20">
          <el-col :xs="24" :sm="12">
            <el-form-item label="服务器IP">
              <el-input :disabled="isEdit" v-model="formData.服务器IP" placeholder="192.168.1.10" />
            </el-form-item>
          </el-col>
          <el-col :xs="24" :sm="12">
            <el-form-item label="客户端IP">
              <el-input :disabled="isEdit" v-model="formData.客户端IP" placeholder="192.168.1.100" />
            </el-form-item>
          </el-col>
        </el-row>

        <el-form-item label="失败原因" v-if="formData.发送状态 === '失败'">
          <el-input v-model="formData.失败原因" type="textarea" :rows="2" />
        </el-form-item>

        <el-form-item label="备注">
          <el-input v-model="formData.备注" type="textarea" :rows="2" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="dialogVisible = false">取消</el-button>
        <el-button type="primary" :loading="submitting" @click="handleSubmit">确定</el-button>
      </template>
    </el-dialog>

    <!-- 详情对话框 -->
    <el-dialog v-model="detailDialogVisible" title="邮件记录详情" width="800px">
      <el-descriptions :column="2" border v-if="currentRecord">
        <el-descriptions-item label="记录ID">{{ currentRecord.id }}</el-descriptions-item>
        <el-descriptions-item label="发送时间">{{ currentRecord.发送时间 }}</el-descriptions-item>
        <el-descriptions-item label="发件人">{{ currentRecord.发件人 }}</el-descriptions-item>
        <el-descriptions-item label="收件人">{{ currentRecord.收件人 }}</el-descriptions-item>
        <el-descriptions-item label="抄送人" v-if="currentRecord.抄送人">{{ currentRecord.抄送人 }}</el-descriptions-item>
        <el-descriptions-item label="密送人" v-if="currentRecord.密送人">{{ currentRecord.密送人 }}</el-descriptions-item>
        <el-descriptions-item label="邮件主题" :span="2">{{ currentRecord.邮件主题 }}</el-descriptions-item>
        <el-descriptions-item label="邮件方向">
          <el-tag :type="currentRecord.邮件方向 === '发送' ? 'primary' : 'success'">
            {{ currentRecord.邮件方向 }}
          </el-tag>
        </el-descriptions-item>
        <el-descriptions-item label="发送状态">
          <el-tag :type="getStatusType(currentRecord.发送状态)">{{ currentRecord.发送状态 }}</el-tag>
        </el-descriptions-item>
        <el-descriptions-item label="传输协议">{{ currentRecord.传输协议 }}</el-descriptions-item>
        <el-descriptions-item label="邮件大小">{{ formatFileSize(currentRecord.邮件大小) }}</el-descriptions-item>
        <el-descriptions-item label="附件数量">{{ currentRecord.附件数量 || 0 }}个</el-descriptions-item>
        <el-descriptions-item label="是否包含附件">
          {{ currentRecord.是否包含附件 ? '是' : '否' }}
        </el-descriptions-item>
        <el-descriptions-item label="是否已读" v-if="currentRecord.邮件方向 === '接收'">
          {{ currentRecord.是否已读 ? '已读' : '未读' }}
        </el-descriptions-item>
        <el-descriptions-item label="服务器IP" v-if="currentRecord.服务器IP">
          {{ currentRecord.服务器IP }}
        </el-descriptions-item>
        <el-descriptions-item label="客户端IP" v-if="currentRecord.客户端IP">
          {{ currentRecord.客户端IP }}
        </el-descriptions-item>
        <el-descriptions-item label="关联邮箱" v-if="currentRecord.关联邮箱">
          {{ currentRecord.关联邮箱 }}
        </el-descriptions-item>
        <el-descriptions-item label="部门/职位" v-if="currentRecord.部门 || currentRecord.职位">
          {{ currentRecord.部门 || '-' }} / {{ currentRecord.职位 || '-' }}
        </el-descriptions-item>
        <el-descriptions-item label="失败原因" :span="2" v-if="currentRecord.失败原因">
          <el-text type="danger">{{ currentRecord.失败原因 }}</el-text>
        </el-descriptions-item>
        <el-descriptions-item label="风险等级" v-if="currentRecord.风险等级">
          <el-tag :type="getRiskLevelTag(currentRecord.风险等级)">{{ currentRecord.风险等级 }}</el-tag>
        </el-descriptions-item>
        <el-descriptions-item label="审计状态">
          <el-tag :type="currentRecord.是否已审计 ? 'success' : 'warning'">
            {{ currentRecord.是否已审计 ? '已审计' : '未审计' }}
          </el-tag>
        </el-descriptions-item>
        <el-descriptions-item label="审计人" v-if="currentRecord.审计人">{{ currentRecord.审计人 }}</el-descriptions-item>
        <el-descriptions-item label="审计时间" v-if="currentRecord.审计时间">{{ currentRecord.审计时间 }}</el-descriptions-item>
        <el-descriptions-item label="审计备注" :span="2" v-if="currentRecord.审计备注">
          {{ currentRecord.审计备注 }}
        </el-descriptions-item>
        <el-descriptions-item label="邮件内容摘要" :span="2" v-if="currentRecord.邮件内容摘要">
          {{ currentRecord.邮件内容摘要 }}
        </el-descriptions-item>
        <el-descriptions-item label="备注" :span="2" v-if="currentRecord.备注">
          {{ currentRecord.备注 }}
        </el-descriptions-item>
        <el-descriptions-item label="创建时间">{{ currentRecord.创建时间 }}</el-descriptions-item>
        <el-descriptions-item label="更新时间">{{ currentRecord.更新时间 }}</el-descriptions-item>
      </el-descriptions>

      <!-- 邮件正文 -->
      <el-divider>邮件正文</el-divider>
      <el-card v-if="currentRecord && currentRecord.邮件正文" shadow="never" style="background-color: #f5f7fa;">
        <iframe v-if="currentRecord.邮件正文类型 === 'html'" title="邮件正文" sandbox=""
          referrerpolicy="no-referrer" :srcdoc="mailDocument(currentRecord.邮件正文)"
          style="width:100%; height: 340px; background:#fff; border:0" />
        <pre v-else style="white-space: pre-wrap; word-wrap: break-word; font-family: inherit; margin: 0; padding: 10px; background: white; border-radius: 4px;">{{ currentRecord.邮件正文 }}</pre>
      </el-card>
      <el-empty v-else description="无邮件正文内容" />

      <!-- 附件列表 -->
      <el-divider>附件列表</el-divider>
      <el-table :data="currentRecord?.附件列表 || []" border style="width: 100%">
        <el-table-column prop="附件名称" label="文件名" min-width="200" show-overflow-tooltip />
        <el-table-column prop="附件类型" label="类型" width="200" show-overflow-tooltip />
        <el-table-column prop="附件大小" label="大小" width="120">
          <template #default="{ row }">
            {{ formatFileSize(row.附件大小) }}
          </template>
        </el-table-column>
        <el-table-column label="操作" width="200" fixed="right">
          <template #default="{ row, $index }">
            <el-button type="primary" size="small" @click="handlePreviewAttachment(currentRecord.id, $index, row)">
              预览
            </el-button>
            <el-button type="success" size="small" @click="handleDownloadAttachment(currentRecord.id, $index, row.附件名称)">
              下载
            </el-button>
          </template>
        </el-table-column>
      </el-table>
      <div v-if="!currentRecord?.附件列表 || currentRecord.附件列表.length === 0" style="text-align: center; padding: 20px; color: #909399;">
        无附件
      </div>
    </el-dialog>

    <!-- 统计分析对话框 -->
    <el-dialog v-model="statsDialogVisible" title="统计分析" width="900px">
      <el-tabs v-model="activeStatsTab">
        <el-tab-pane label="近七天趋势" name="trend">
          <div style="padding: 10px">
            <el-empty v-if="!stats.近7天趋势 || stats.近7天趋势.length === 0" description="暂无数据" />
            <div v-else>
              <h4>近7天邮件趋势</h4>
              <el-table :data="stats.近7天趋势" border>
                <el-table-column prop="日期" label="日期" />
                <el-table-column prop="数量" label="邮件数量" />
              </el-table>
            </div>
          </div>
        </el-tab-pane>
        <el-tab-pane label="按账号统计" name="account">
          <el-table :data="accountStats" border stripe v-loading="statsLoading">
            <el-table-column prop="邮箱地址" label="邮箱地址" width="200" />
            <el-table-column prop="部门" label="部门" width="100" />
            <el-table-column prop="总数" label="总邮件数" width="100" />
            <el-table-column prop="发送数" label="发送数" width="100" />
            <el-table-column prop="接收数" label="接收数" width="100" />
            <el-table-column prop="失败数" label="失败数" width="100" />
            <el-table-column prop="总大小MB" label="总大小(MB)" width="120" />
            <el-table-column prop="最后活动时间" label="最后活动" width="160" />
          </el-table>
        </el-tab-pane>
      </el-tabs>
    </el-dialog>
  </div>
</template>

<script setup>
import {
  ElAlert, ElCard, ElDescriptions, ElDescriptionsItem, ElDivider, ElEmpty,
  ElForm, ElFormItem, ElInput, ElInputNumber, ElOption, ElPagination,
  ElRow, ElCol, ElSelect, ElStatistic, ElSwitch, ElTabPane,
  ElTable, ElTableColumn, ElTabs, ElText
} from 'element-plus'
import { attachmentActions } from '../api/attachments'
import { mailDocument } from '../utils/mail'
import { ref, reactive, onMounted } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import request from '../api'
import { allPages } from '../utils/lists'

const loading = ref(false)
const submitting = ref(false)
const statsLoading = ref(false)
const tableData = ref([])
const stats = ref({})
const accountStats = ref([])
const dialogVisible = ref(false)
const detailDialogVisible = ref(false)
const statsDialogVisible = ref(false)
const dialogTitle = ref('')
const isEdit = ref(false)
const formRef = ref(null)
const currentRecord = ref(null)
const activeStatsTab = ref('trend')

const searchForm = reactive({
  发件人: '',
  收件人: '',
  邮件主题: '',
  邮件方向: '',
  发送状态: '',
  风险等级: ''
})

const pagination = reactive({
  page: 1,
  page_size: 20,
  total: 0
})

const emptyRecord = () => ({
  账号id: null,
  发件人: '',
  收件人: '',
  抄送人: '',
  密送人: '',
  邮件主题: '',
  邮件大小: 0,
  附件数量: 0,
  邮件方向: '发送',
  传输协议: 'SMTP',
  服务器IP: '',
  客户端IP: '',
  发送状态: '成功',
  失败原因: '',
  是否包含附件: 0,
  是否已读: 0,
  邮件内容摘要: '',
  备注: ''
})

const formData = reactive(emptyRecord())
const rules = {
  发件人: [{ required: true, message: '请输入发件人', trigger: 'blur' }],
  收件人: [{ required: true, message: '请输入收件人', trigger: 'blur' }],
  邮件主题: [{ required: true, message: '请输入邮件主题', trigger: 'blur' }],
  邮件方向: [{ required: true, message: '请选择邮件方向', trigger: 'change' }]
}

const formatFileSize = (bytes) => {
  if (!bytes || bytes === 0) return '0 B'
  const k = 1024
  const sizes = ['B', 'KB', 'MB', 'GB']
  const i = Math.floor(Math.log(bytes) / Math.log(k))
  return (bytes / Math.pow(k, i)).toFixed(2) + ' ' + sizes[i]
}

const getStatusType = (status) => {
  const map = { '成功': 'success', '失败': 'danger', '待发送': 'warning' }
  return map[status] || ''
}

const getRiskLevelTag = (level) => {
  const map = { '无': 'info', '低': 'success', '中': 'warning', '高': 'danger' }
  return map[level] || 'info'
}

const loadStats = async () => {
  try {
    const res = await request.get(`/mail-records/stats/overview`)
    stats.value = res.data
  } catch {
    // 接口错误已显示。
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
    const res = await request.get(`/mail-records`, { params })
    tableData.value = res.data
    pagination.total = res.total
  } catch {
    // 接口错误已显示。
  } finally {
    loading.value = false
  }
}

const loadAccountStats = async () => {
  statsLoading.value = true
  try {
    accountStats.value = await allPages(params => request.get('/mail-records/stats/by-account', { params }))
  } catch {
    // 接口错误已显示。
  } finally {
    statsLoading.value = false
  }
}

const handleReset = () => {
  searchForm.发件人 = ''
  searchForm.收件人 = ''
  searchForm.邮件主题 = ''
  searchForm.邮件方向 = ''
  searchForm.发送状态 = ''
  searchForm.风险等级 = ''
  pagination.page = 1
  loadData()
}

const handleAdd = () => {
  isEdit.value = false
  dialogTitle.value = '添加邮件记录'
  Object.assign(formData, emptyRecord())
  dialogVisible.value = true
}

const handleEdit = (row) => {
  isEdit.value = true
  dialogTitle.value = '编辑邮件记录'
  Object.assign(formData, emptyRecord(), { id: row.id })
  for (const field of Object.keys(emptyRecord())) formData[field] = row[field] ?? formData[field]
  dialogVisible.value = true
}

const handleView = async (row) => {
  try {
    const res = await request.get(`/mail-records/${row.id}`)
    currentRecord.value = res.data
    detailDialogVisible.value = true
  } catch {
    // 接口错误已显示。
  }
}

const handleSubmit = async () => {
  if (!await formRef.value.validate().catch(() => false)) return
  if (submitting.value) return
  submitting.value = true
  try {
    if (isEdit.value) {
      await request.put(`/mail-records/${formData.id}`, {
        发送状态: formData.发送状态, 是否已读: formData.是否已读,
        失败原因: formData.发送状态 === '失败' ? formData.失败原因 : '', 备注: formData.备注
      })
      ElMessage.success('更新成功')
    } else {
      await request.post('/mail-records', Object.fromEntries(Object.keys(emptyRecord()).map(key => [key, formData[key]])))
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

const handleDelete = async (row) => {
  const confirmed = await ElMessageBox.confirm('确定要删除该邮件记录吗?', '提示', {
    type: 'warning', confirmButtonText: '确定', cancelButtonText: '取消'
  }).then(() => true, () => false)
  if (!confirmed) return
  try {
    await request.delete(`/mail-records/${row.id}`)
    ElMessage.success('删除成功')
    loadData()
    loadStats()
  } catch {
    // 接口错误已显示。
  }
}

const showStats = () => {
  loadAccountStats()
  statsDialogVisible.value = true
}

const { download: handleDownloadAttachment, preview: handlePreviewAttachment } = attachmentActions('mail-records')

onMounted(() => {
  loadStats()
  loadData()
})
</script>

<style scoped>
.mail-records-management {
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
