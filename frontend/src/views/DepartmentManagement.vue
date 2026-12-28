<template>
  <div class="department-management">
    <el-card>
      <template #header>
        <div class="card-header">
          <span>部门管理</span>
          <el-button type="primary" @click="handleAdd">添加部门</el-button>
        </div>
      </template>

      <!-- 搜索栏 -->
      <el-form :inline="true" class="search-form">
        <el-form-item label="关键词">
          <el-input v-model="searchForm.keyword" placeholder="部门名称或代码" clearable @keyup.enter="loadData" />
        </el-form-item>
        <el-form-item label="状态">
          <el-select v-model="searchForm.status" placeholder="全部" clearable>
            <el-option label="启用" value="启用" />
            <el-option label="禁用" value="禁用" />
          </el-select>
        </el-form-item>
        <el-form-item>
          <el-button type="primary" @click="loadData">搜索</el-button>
          <el-button @click="resetSearch">重置</el-button>
        </el-form-item>
      </el-form>

      <!-- 表格 -->
      <el-table :data="tableData" v-loading="loading" stripe row-key="id" border>
        <el-table-column prop="id" label="ID" width="80" />
        <el-table-column prop="部门名称" label="部门名称" min-width="150">
          <template #default="{ row }">
            <span class="dept-name">{{ row.部门名称 }}</span>
          </template>
        </el-table-column>
        <el-table-column prop="部门代码" label="部门代码" width="120" />
        <el-table-column prop="上级部门名称" label="上级部门" width="120">
          <template #default="{ row }">
            {{ row.上级部门名称 || '-' }}
          </template>
        </el-table-column>
        <el-table-column prop="负责人" label="负责人" width="120">
          <template #default="{ row }">
            {{ row.负责人 || '-' }}
          </template>
        </el-table-column>
        <el-table-column prop="员工数量" label="员工数量" width="100" align="center">
          <template #default="{ row }">
            <el-tag :type="row.员工数量 > 0 ? 'primary' : 'info'" size="small">
              {{ row.员工数量 }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column prop="排序" label="排序" width="80" align="center" />
        <el-table-column prop="状态" label="状态" width="100" align="center">
          <template #default="{ row }">
            <el-tag :type="row.状态 === '启用' ? 'success' : 'danger'">
              {{ row.状态 }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column prop="创建时间" label="创建时间" width="170">
          <template #default="{ row }">
            {{ formatTime(row.创建时间) }}
          </template>
        </el-table-column>
        <el-table-column label="操作" width="180" fixed="right">
          <template #default="{ row }">
            <el-button type="primary" size="small" @click="handleEdit(row)">编辑</el-button>
            <el-button
              type="danger"
              size="small"
              @click="handleDelete(row)"
              :disabled="row.员工数量 > 0"
            >删除</el-button>
          </template>
        </el-table-column>
      </el-table>
    </el-card>

    <!-- 添加/编辑对话框 -->
    <el-dialog
      v-model="dialogVisible"
      :title="dialogTitle"
      width="600px"
      @close="resetForm"
    >
      <el-form :model="form" :rules="rules" ref="formRef" label-width="100px">
        <el-form-item label="部门名称" prop="部门名称">
          <el-input v-model="form.部门名称" placeholder="请输入部门名称" maxlength="100" show-word-limit />
        </el-form-item>
        <el-form-item label="部门代码" prop="部门代码">
          <el-input v-model="form.部门代码" placeholder="可选，如JSB、SCB等" maxlength="50" show-word-limit />
        </el-form-item>
        <el-form-item label="上级部门">
          <el-select v-model="form.上级部门id" placeholder="无（顶级部门）" clearable filterable style="width: 100%">
            <el-option
              v-for="dept in parentDeptOptions"
              :key="dept.id"
              :label="dept.部门名称"
              :value="dept.id"
              :disabled="isEdit && dept.id === form.id"
            />
          </el-select>
        </el-form-item>
        <el-form-item label="负责人">
          <el-input v-model="form.负责人" placeholder="可选，部门负责人姓名" maxlength="100" />
        </el-form-item>
        <el-form-item label="部门描述">
          <el-input
            v-model="form.部门描述"
            type="textarea"
            :rows="3"
            placeholder="可选，部门职能描述"
            maxlength="500"
            show-word-limit
          />
        </el-form-item>
        <el-form-item label="排序">
          <el-input-number v-model="form.排序" :min="0" :max="9999" />
          <span class="form-tip">数字越小越靠前</span>
        </el-form-item>
        <el-form-item label="状态" v-if="isEdit">
          <el-radio-group v-model="form.状态">
            <el-radio value="启用">启用</el-radio>
            <el-radio value="禁用">禁用</el-radio>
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
  ElCard, ElForm, ElFormItem, ElInput, ElInputNumber, ElOption,
  ElRadio, ElRadioGroup, ElSelect, ElTable, ElTableColumn
} from 'element-plus'
import { ref, reactive, onMounted, computed } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import request from '../api'

const loading = ref(false)
const submitting = ref(false)
const dialogVisible = ref(false)
const isEdit = ref(false)
const formRef = ref(null)

const searchForm = reactive({
  keyword: '',
  status: null
})

const tableData = ref([])

const form = reactive({
  id: null,
  部门名称: '',
  部门代码: '',
  上级部门id: null,
  部门描述: '',
  负责人: '',
  排序: 0,
  状态: '启用'
})

const rules = {
  部门名称: [
    { required: true, message: '请输入部门名称', trigger: 'blur' },
    { min: 1, max: 100, message: '部门名称长度不能超过100个字符', trigger: 'blur' }
  ]
}

const dialogTitle = computed(() => isEdit.value ? '编辑部门' : '添加部门')

// 可选的上级部门（排除自身）
const parentDeptOptions = computed(() => {
  if (isEdit.value) {
    return tableData.value.filter(d => d.id !== form.id)
  }
  return tableData.value
})

// 格式化时间
const formatTime = (time) => {
  if (!time) return '-'
  return time.replace('T', ' ').substring(0, 19)
}

// 加载数据
const loadData = async () => {
  loading.value = true
  try {
    const params = new URLSearchParams()
    if (searchForm.keyword) params.append('keyword', searchForm.keyword)
    if (searchForm.status) params.append('status', searchForm.status)

    const res = await request.get(`/departments?${params.toString()}`)
    tableData.value = res.data || []
  } catch (error) {
    ElMessage.error('加载数据失败: ' + (error.message || '未知错误'))
  } finally {
    loading.value = false
  }
}

// 重置搜索
const resetSearch = () => {
  searchForm.keyword = ''
  searchForm.status = null
  loadData()
}

// 重置表单
const resetForm = () => {
  Object.assign(form, {
    id: null,
    部门名称: '',
    部门代码: '',
    上级部门id: null,
    部门描述: '',
    负责人: '',
    排序: 0,
    状态: '启用'
  })
  formRef.value?.clearValidate()
}

// 添加
const handleAdd = () => {
  isEdit.value = false
  resetForm()
  dialogVisible.value = true
}

// 编辑
const handleEdit = (row) => {
  isEdit.value = true
  Object.assign(form, {
    id: row.id,
    部门名称: row.部门名称,
    部门代码: row.部门代码 || '',
    上级部门id: row.上级部门id,
    部门描述: row.部门描述 || '',
    负责人: row.负责人 || '',
    排序: row.排序 || 0,
    状态: row.状态
  })
  dialogVisible.value = true
}

// 提交
const handleSubmit = async () => {
  if (!formRef.value) return

  await formRef.value.validate(async (valid) => {
    if (!valid) return

    submitting.value = true
    try {
      const data = {
        部门名称: form.部门名称,
        部门代码: form.部门代码 || null,
        上级部门id: form.上级部门id || null,
        部门描述: form.部门描述 || null,
        负责人: form.负责人 || null,
        排序: form.排序,
        状态: form.状态
      }

      if (isEdit.value) {
        await request.put(`/departments/${form.id}`, data)
        ElMessage.success('更新成功')
      } else {
        await request.post('/departments', data)
        ElMessage.success('添加成功')
      }
      dialogVisible.value = false
      loadData()
    } catch (error) {
      ElMessage.error(error.response?.data?.detail || error.message || '操作失败')
    } finally {
      submitting.value = false
    }
  })
}

// 删除
const handleDelete = async (row) => {
  if (row.员工数量 > 0) {
    ElMessage.warning(`该部门下有${row.员工数量}名员工，请先将员工转移到其他部门`)
    return
  }

  try {
    await ElMessageBox.confirm(
      `确定要删除部门「${row.部门名称}」吗？此操作不可恢复。`,
      '确认删除',
      {
        confirmButtonText: '确定',
        cancelButtonText: '取消',
        type: 'warning'
      }
    )

    await request.delete(`/departments/${row.id}`)
    ElMessage.success('删除成功')
    loadData()
  } catch (error) {
    if (error !== 'cancel') {
      ElMessage.error(error.response?.data?.detail || error.message || '删除失败')
    }
  }
}

onMounted(() => {
  loadData()
})
</script>

<style scoped>
.department-management {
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

.dept-name {
  font-weight: 500;
}

.form-tip {
  margin-left: 10px;
  color: #909399;
  font-size: 12px;
}
</style>
