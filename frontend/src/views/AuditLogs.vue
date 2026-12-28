<template>
  <div class="audit-logs">
    <el-card>
      <template #header>
        <div class="card-header">
          <span>邮件审计日志</span>
        </div>
      </template>

      <!-- 搜索栏 -->
      <el-form :inline="true" class="search-form">
        <el-form-item label="操作类型">
          <el-select v-model="searchForm.操作类型" placeholder="全部" clearable style="width: 150px">
            <el-option v-for="item in options.操作类型" :key="item" :label="item" :value="item" />
          </el-select>
        </el-form-item>
        <el-form-item label="操作人">
          <el-select v-model="searchForm.操作人" placeholder="全部" clearable style="width: 120px">
            <el-option v-for="item in options.操作人" :key="item" :label="item" :value="item" />
          </el-select>
        </el-form-item>
        <el-form-item label="发件人">
          <el-input v-model="searchForm.发件人" placeholder="发件人" clearable style="width: 150px" />
        </el-form-item>
        <el-form-item label="风险级别">
          <el-select v-model="searchForm.风险级别" placeholder="全部" clearable style="width: 100px">
            <el-option v-for="item in options.风险级别" :key="item" :label="item" :value="item" />
          </el-select>
        </el-form-item>
        <el-form-item label="时间范围">
          <el-date-picker
            v-model="dateRange"
            type="datetimerange"
            range-separator="-"
            start-placeholder="开始时间"
            end-placeholder="结束时间"
            value-format="YYYY-MM-DD HH:mm:ss"
          />
        </el-form-item>
        <el-form-item>
          <el-button type="primary" @click="pagination.page = 1; loadData()">搜索</el-button>
          <el-button @click="resetSearch">重置</el-button>
        </el-form-item>
      </el-form>

      <!-- 表格 -->
      <el-table :data="tableData" v-loading="loading" stripe>
        <el-table-column prop="id" label="ID" width="80" />
        <el-table-column prop="操作类型" label="操作类型" width="120" />
        <el-table-column prop="操作人" label="操作人" width="150" />
        <el-table-column prop="发件人" label="发件人" width="150" />
        <el-table-column prop="收件人" label="收件人" min-width="150" show-overflow-tooltip />
        <el-table-column prop="主题" label="主题" min-width="200" show-overflow-tooltip />
        <el-table-column prop="操作时间" label="操作时间" width="180" />
        <el-table-column prop="触发规则" label="触发规则" width="150" />
        <el-table-column prop="处理结果" label="处理结果" width="100" />
        <el-table-column prop="风险级别" label="风险级别" width="120">
          <template #default="{ row }">
            <el-tag :type="getRiskLevelType(row.风险级别)">
              {{ row.风险级别 }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column label="操作" width="100" fixed="right">
          <template #default="{ row }">
            <el-button type="primary" size="small" @click="handleView(row)">详情</el-button>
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
      title="日志详情"
      width="700px"
    >
      <el-descriptions :column="2" border>
        <el-descriptions-item label="ID">{{ detail.id }}</el-descriptions-item>
        <el-descriptions-item label="邮件ID">{{ detail.邮件id }}</el-descriptions-item>
        <el-descriptions-item label="操作类型">{{ detail.操作类型 }}</el-descriptions-item>
        <el-descriptions-item label="操作人">{{ detail.操作人 }}</el-descriptions-item>
        <el-descriptions-item label="发件人">{{ detail.发件人 }}</el-descriptions-item>
        <el-descriptions-item label="收件人">{{ detail.收件人 }}</el-descriptions-item>
        <el-descriptions-item label="主题" :span="2">{{ detail.主题 }}</el-descriptions-item>
        <el-descriptions-item label="操作时间">{{ detail.操作时间 }}</el-descriptions-item>
        <el-descriptions-item label="操作IP">{{ detail.操作ip }}</el-descriptions-item>
        <el-descriptions-item label="触发规则">{{ detail.触发规则 }}</el-descriptions-item>
        <el-descriptions-item label="处理结果">{{ detail.处理结果 }}</el-descriptions-item>
        <el-descriptions-item label="风险级别">
          <el-tag :type="getRiskLevelType(detail.风险级别)">
            {{ detail.风险级别 }}
          </el-tag>
        </el-descriptions-item>
        <el-descriptions-item label="详细信息" :span="2">
          <pre style="margin: 0; white-space: pre-wrap; word-wrap: break-word;">{{ detail.详细信息 }}</pre>
        </el-descriptions-item>
      </el-descriptions>
    </el-dialog>
  </div>
</template>

<script setup>
import {
  ElCard, ElDatePicker, ElDescriptions, ElDescriptionsItem, ElForm, ElFormItem,
  ElInput, ElOption, ElPagination, ElSelect, ElTable, ElTableColumn
} from 'element-plus'
import { ref, reactive, onMounted } from 'vue'
import { ElMessage } from 'element-plus'
import { auditLogApi } from '../api'

const loading = ref(false)
const dialogVisible = ref(false)
const dateRange = ref([])

const searchForm = reactive({
  操作类型: '',
  操作人: '',
  发件人: '',
  风险级别: ''
})

const options = reactive({
  操作类型: [],
  操作人: [],
  风险级别: []
})

const pagination = reactive({
  page: 1,
  page_size: 20,
  total: 0
})

const tableData = ref([])
const detail = ref({})

// 获取风险级别标签类型
const getRiskLevelType = (level) => {
  const map = {
    '正常': 'success',
    '低': 'info',
    '中': 'warning',
    '高': 'danger',
    '严重': 'danger'
  }
  return map[level] || 'info'
}

// 加载数据
const loadData = async () => {
  loading.value = true
  try {
    const params = {
      page: pagination.page,
      page_size: pagination.page_size,
      ...searchForm
    }

    if (dateRange.value && dateRange.value.length === 2) {
      params.开始日期 = dateRange.value[0]
      params.结束日期 = dateRange.value[1]
    }

    const res = await auditLogApi.getList(params)
    tableData.value = res.data
    pagination.total = res.total
  } catch (error) {
    ElMessage.error('加载数据失败')
  } finally {
    loading.value = false
  }
}

// 重置搜索
const resetSearch = () => {
  searchForm.操作类型 = ''
  searchForm.操作人 = ''
  searchForm.发件人 = ''
  searchForm.风险级别 = ''
  dateRange.value = []
  pagination.page = 1
  loadData()
}

// 查看详情
const handleView = (row) => {
  detail.value = { ...row }
  dialogVisible.value = true
}

// 加载筛选选项
const loadOptions = async () => {
  try {
    const res = await auditLogApi.getOptions()
    options.操作类型 = res.data.操作类型 || []
    options.操作人 = res.data.操作人 || []
    options.风险级别 = res.data.风险级别 || []
  } catch (error) {
    console.error('加载选项失败', error)
  }
}

onMounted(() => {
  loadOptions()
  loadData()
})
</script>

<style scoped>
.audit-logs {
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
