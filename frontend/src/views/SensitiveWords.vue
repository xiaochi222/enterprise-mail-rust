<template>
  <div class="sensitive-words">
    <el-card>
      <template #header>
        <div class="card-header">
          <span>敏感词库与附件过滤管理</span>
          <el-button type="primary" @click="handleAdd">添加规则</el-button>
        </div>
      </template>

      <!-- 搜索栏 -->
      <el-form :inline="true" class="search-form">
        <el-form-item label="规则类型">
          <el-select v-model="searchForm.规则类型" placeholder="全部" clearable>
            <el-option label="敏感词" value="敏感词" />
            <el-option label="附件过滤" value="附件过滤" />
          </el-select>
        </el-form-item>
        <el-form-item label="分类">
          <el-select v-model="searchForm.分类" placeholder="全部" clearable>
            <el-option label="通用" value="通用" />
            <el-option label="机密信息" value="机密信息" />
            <el-option label="合规风险" value="合规风险" />
            <el-option label="附件管理" value="附件管理" />
            <el-option label="安全风险" value="安全风险" />
            <el-option label="数据泄露" value="数据泄露" />
            <el-option label="资源管理" value="资源管理" />
          </el-select>
        </el-form-item>
        <el-form-item label="风险级别">
          <el-select v-model="searchForm.风险级别" placeholder="全部" clearable>
            <el-option label="低" value="低" />
            <el-option label="中" value="中" />
            <el-option label="高" value="高" />
            <el-option label="严重" value="严重" />
          </el-select>
        </el-form-item>
        <el-form-item>
          <el-button type="primary" @click="pagination.page = 1; loadData()">搜索</el-button>
          <el-button @click="resetSearch">重置</el-button>
        </el-form-item>
      </el-form>

      <!-- 表格 -->
      <el-table :data="tableData" v-loading="loading" stripe>
        <el-table-column prop="id" label="ID" width="80" />
        <el-table-column prop="规则类型" label="规则类型" width="120">
          <template #default="{ row }">
            <el-tag :type="row.规则类型 === '敏感词' ? 'success' : 'primary'">
              {{ row.规则类型 }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column prop="关键词" label="规则名称" min-width="150" />
        <el-table-column prop="分类" label="分类" width="120" />
        <el-table-column prop="风险级别" label="风险级别" width="120">
          <template #default="{ row }">
            <el-tag :type="getRiskLevelType(row.风险级别)">
              {{ row.风险级别 }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column prop="处理动作" label="处理动作" width="120">
          <template #default="{ row }">
            <el-tag :type="getActionType(row.处理动作)">
              {{ row.处理动作 }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column label="过滤条件" min-width="200">
          <template #default="{ row }">
            <span v-if="row.规则类型 === '附件过滤' && row.附件过滤条件">
              {{ getFilterDescription(row.附件过滤条件) }}
            </span>
            <span v-else style="color: #999;">-</span>
          </template>
        </el-table-column>
        <el-table-column prop="状态" label="状态" width="100">
          <template #default="{ row }">
            <el-tag :type="row.状态 === 1 ? 'success' : 'danger'">
              {{ row.状态 === 1 ? '启用' : '禁用' }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column label="操作" width="180" fixed="right">
          <template #default="{ row }">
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
        @current-change="loadData"
        @size-change="loadData"
        style="margin-top: 20px; justify-content: flex-end"
      />
    </el-card>

    <!-- 添加/编辑对话框 -->
    <el-dialog
      v-model="dialogVisible"
      :title="dialogTitle"
      width="600px"
    >
      <el-form :model="form" :rules="rules" ref="formRef" label-width="100px">
        <el-form-item label="规则类型" prop="规则类型">
          <el-radio-group v-model="form.规则类型" :disabled="isEdit" @change="chooseType">
            <el-radio value="敏感词">敏感词</el-radio>
            <el-radio value="附件过滤">附件过滤</el-radio>
          </el-radio-group>
        </el-form-item>
        <el-form-item label="规则名称" prop="关键词">
          <el-input v-model.trim="form.关键词" :disabled="isEdit" placeholder="请输入规则名称" />
        </el-form-item>
        <el-form-item label="分类" prop="分类">
          <el-select v-model="form.分类" style="width: 100%">
            <el-option label="通用" value="通用" />
            <el-option label="机密信息" value="机密信息" />
            <el-option label="合规风险" value="合规风险" />
            <el-option label="附件管理" value="附件管理" />
            <el-option label="安全风险" value="安全风险" />
            <el-option label="数据泄露" value="数据泄露" />
            <el-option label="资源管理" value="资源管理" />
          </el-select>
        </el-form-item>
        <el-form-item label="风险级别" prop="风险级别">
          <el-select v-model="form.风险级别" style="width: 100%">
            <el-option label="低" value="低" />
            <el-option label="中" value="中" />
            <el-option label="高" value="高" />
            <el-option label="严重" value="严重" />
          </el-select>
        </el-form-item>
        <el-form-item label="处理动作" prop="处理动作">
          <el-select v-model="form.处理动作" style="width: 100%">
            <el-option label="告警" value="告警" />
            <el-option label="拦截" value="拦截" />
            <el-option label="审核" value="审核" />
          </el-select>
        </el-form-item>

        <!-- 附件过滤条件 -->
        <template v-if="form.规则类型 === '附件过滤'">
          <el-divider content-position="left">附件过滤条件</el-divider>
          <el-form-item label="过滤类型" prop="filter_type">
            <el-select v-model="filterConfig.filter_type" style="width: 100%" @change="onFilterTypeChange">
              <el-option label="包含附件" value="has_attachment" />
              <el-option label="文件扩展名" value="extension" />
              <el-option label="附件大小" value="size" />
              <el-option label="附件数量" value="count" />
            </el-select>
          </el-form-item>

          <el-form-item label="文件扩展名" v-if="filterConfig.filter_type === 'extension'">
            <el-select v-model="filterConfig.extensions" multiple filterable allow-create style="width: 100%" placeholder="输入扩展名后按回车">
              <el-option label="exe" value="exe" />
              <el-option label="bat" value="bat" />
              <el-option label="doc" value="doc" />
              <el-option label="docx" value="docx" />
              <el-option label="xls" value="xls" />
              <el-option label="xlsx" value="xlsx" />
              <el-option label="pdf" value="pdf" />
              <el-option label="jpg" value="jpg" />
              <el-option label="png" value="png" />
              <el-option label="zip" value="zip" />
              <el-option label="rar" value="rar" />
            </el-select>
          </el-form-item>

          <el-form-item label="最大大小(MB)" v-if="filterConfig.filter_type === 'size'">
            <el-input-number v-model="filterConfig.max_size_mb" :min="1" :max="1000" style="width: 100%" />
          </el-form-item>

          <el-form-item label="最大数量" v-if="filterConfig.filter_type === 'count'">
            <el-input-number v-model="filterConfig.max_count" :min="1" :max="100" style="width: 100%" />
          </el-form-item>

          <el-form-item label="规则描述">
            <el-input v-model="filterConfig.description" type="textarea" :rows="2" placeholder="请输入规则描述" />
          </el-form-item>
        </template>

        <el-form-item label="状态" v-if="isEdit">
          <el-radio-group v-model="form.状态">
            <el-radio :value="1">启用</el-radio>
            <el-radio :value="0">禁用</el-radio>
          </el-radio-group>
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="dialogVisible = false">取消</el-button>
        <el-button type="primary" @click="handleSubmit" :loading="submitting">确定</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup>
import {
  ElCard, ElDivider, ElForm, ElFormItem, ElInput, ElInputNumber,
  ElOption, ElPagination, ElRadio, ElRadioGroup, ElSelect, ElTable,
  ElTableColumn
} from 'element-plus'
import { ref, reactive, onMounted } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import { sensitiveWordApi } from '../api'

const loading = ref(false)
const submitting = ref(false)
const dialogVisible = ref(false)
const isEdit = ref(false)
const formRef = ref(null)

const searchForm = reactive({
  规则类型: '',
  分类: '',
  风险级别: ''
})

const pagination = reactive({
  page: 1,
  page_size: 20,
  total: 0
})

const tableData = ref([])

const form = reactive({
  id: null,
  规则类型: '敏感词',
  关键词: '',
  分类: '通用',
  风险级别: '中',
  处理动作: '告警',
  状态: 1
})

const filterConfig = reactive({
  filter_type: 'has_attachment',
  extensions: [],
  max_size_mb: 10,
  max_count: 5,
  description: ''
})

const rules = {
  关键词: [
    { required: true, message: '请输入规则名称', trigger: 'blur' }
  ],
  分类: [
    { required: true, message: '请选择分类', trigger: 'change' }
  ],
  风险级别: [
    { required: true, message: '请选择风险级别', trigger: 'change' }
  ],
  处理动作: [
    { required: true, message: '请选择处理动作', trigger: 'change' }
  ]
}

const dialogTitle = ref('添加规则')

// 只有用户主动切换类型时才设置默认分类，编辑已有规则时保留原分类。
function chooseType(type) {
  form.分类 = type === '附件过滤' ? '附件管理' : '通用'
}

// 过滤类型变化
const onFilterTypeChange = () => {
  // 重置其他字段
  filterConfig.extensions = []
  filterConfig.max_size_mb = 10
  filterConfig.max_count = 5
}

// 获取过滤条件描述
const getFilterDescription = (condition) => {
  try {
    const config = typeof condition === 'string' ? JSON.parse(condition) : condition
    if (config.filter_type === 'has_attachment') {
      return '包含任何附件'
    } else if (config.filter_type === 'extension') {
      return `扩展名: ${config.extensions?.join(', ') || ''}`
    } else if (config.filter_type === 'size') {
      return `大小 > ${config.max_size_mb}MB`
    } else if (config.filter_type === 'count') {
      return `数量 > ${config.max_count}个`
    }
    return config.description || '-'
  } catch (e) {
    return '-'
  }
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

// 获取处理动作标签类型
const getActionType = (action) => {
  const map = {
    '告警': 'warning',
    '拦截': 'danger',
    '审核': 'primary'
  }
  return map[action] || 'info'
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
    const res = await sensitiveWordApi.getList(params)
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
  searchForm.规则类型 = ''
  searchForm.分类 = ''
  searchForm.风险级别 = ''
  pagination.page = 1
  loadData()
}

// 添加
const handleAdd = () => {
  isEdit.value = false
  dialogTitle.value = '添加规则'
  Object.assign(form, {
    id: null,
    规则类型: '敏感词',
    关键词: '',
    分类: '通用',
    风险级别: '中',
    处理动作: '告警',
    状态: 1
  })
  Object.assign(filterConfig, {
    filter_type: 'has_attachment',
    extensions: [],
    max_size_mb: 10,
    max_count: 5,
    description: ''
  })
  dialogVisible.value = true
}

// 编辑
const handleEdit = (row) => {
  isEdit.value = true
  dialogTitle.value = '编辑规则'
  Object.assign(form, row)
  Object.assign(filterConfig, {
    filter_type: 'has_attachment', extensions: [], max_size_mb: 10, max_count: 5, description: ''
  })

  // 解析附件过滤条件
  if (row.规则类型 === '附件过滤' && row.附件过滤条件) {
    try {
      const config = typeof row.附件过滤条件 === 'string'
        ? JSON.parse(row.附件过滤条件)
        : row.附件过滤条件
      Object.assign(filterConfig, {
        filter_type: config.filter_type || 'has_attachment',
        extensions: [...(config.extensions || [])],
        max_size_mb: config.max_size_mb || 10,
        max_count: config.max_count || 5,
        description: config.description || ''
      })
    } catch (e) {
      return ElMessage.error('无法读取已有附件条件，请核对原配置')
    }
  }

  dialogVisible.value = true
}

// 提交
const handleSubmit = async () => {
  if (!formRef.value) return

  await formRef.value.validate(async (valid) => {
    if (!valid || submitting.value) return
    if (form.规则类型 === '附件过滤') {
      if (filterConfig.filter_type === 'extension' && !filterConfig.extensions.length) {
        return ElMessage.warning('请至少选择一种文件扩展名')
      }
      if (filterConfig.filter_type === 'size' && !filterConfig.max_size_mb) return ElMessage.warning('请输入附件大小限制')
      if (filterConfig.filter_type === 'count' && !filterConfig.max_count) return ElMessage.warning('请输入附件数量限制')
    }

    submitting.value = true
    try {
      const data = {
        分类: form.分类,
        风险级别: form.风险级别,
        处理动作: form.处理动作
      }

      // 如果是附件过滤，添加过滤条件
      if (form.规则类型 === '附件过滤') {
        const condition = {
          filter_type: filterConfig.filter_type,
          description: filterConfig.description
        }

        if (filterConfig.filter_type === 'extension') {
          condition.extensions = filterConfig.extensions
        } else if (filterConfig.filter_type === 'size') {
          condition.max_size_mb = filterConfig.max_size_mb
        } else if (filterConfig.filter_type === 'count') {
          condition.max_count = filterConfig.max_count
        }

        data.附件过滤条件 = condition
      }

      if (isEdit.value) {
        data.状态 = form.状态
        await sensitiveWordApi.update(form.id, data)
        ElMessage.success('更新成功')
      } else {
        await sensitiveWordApi.create({ ...data, 规则类型: form.规则类型, 关键词: form.关键词.trim() })
        ElMessage.success('添加成功')
      }
      dialogVisible.value = false
      loadData()
    } catch (error) {
      // 错误已在拦截器中处理
    } finally {
      submitting.value = false
    }
  })
}

// 删除
const handleDelete = async (row) => {
  try {
    await ElMessageBox.confirm(
      `确定要删除规则"${row.关键词}"吗?`,
      '确认删除',
      {
        confirmButtonText: '确定',
        cancelButtonText: '取消',
        type: 'warning'
      }
    )

    await sensitiveWordApi.delete(row.id)
    ElMessage.success('删除成功')
    loadData()
  } catch (error) {
    if (error !== 'cancel') {
      // 错误已在拦截器中处理
    }
  }
}

onMounted(() => {
  loadData()
})
</script>

<style scoped>
.sensitive-words {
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
