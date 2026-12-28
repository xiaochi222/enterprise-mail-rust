<template>
  <div class="user-groups">
    <el-card>
      <template #header>
        <div class="card-header">
          <span>用户组管理</span>
          <el-button type="primary" @click="handleAdd">创建用户组</el-button>
        </div>
      </template>

      <!-- 搜索栏 -->
      <el-form :inline="true" class="search-form">
        <el-form-item label="组名">
          <el-input v-model="searchForm.keyword" placeholder="用户组名称" clearable style="width: 200px" />
        </el-form-item>
        <el-form-item label="部门">
          <el-select v-model="searchForm.部门id" placeholder="全部" clearable filterable style="width: 150px">
            <el-option
              v-for="dept in departmentList"
              :key="dept.id"
              :label="dept.部门名称"
              :value="dept.id"
            />
          </el-select>
        </el-form-item>
        <el-form-item label="状态">
          <el-select v-model="searchForm.状态" placeholder="全部" clearable style="width: 120px">
            <el-option label="启用" :value="1" />
            <el-option label="禁用" :value="0" />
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
        <el-table-column prop="组名" label="组名" min-width="200" />
        <el-table-column prop="部门" label="部门" min-width="200" show-overflow-tooltip />
        <el-table-column prop="成员数量" label="成员数" width="100" />
        <el-table-column prop="描述" label="描述" min-width="200" show-overflow-tooltip />
        <el-table-column prop="状态" label="状态" width="100">
          <template #default="{ row }">
            <el-tag :type="row.状态 === 1 ? 'success' : 'danger'">
              {{ row.状态 === 1 ? '启用' : '禁用' }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column prop="创建时间" label="创建时间" width="180" />
        <el-table-column label="操作" width="280" fixed="right">
          <template #default="{ row }">
            <el-button type="primary" size="small" @click="handleViewMembers(row)">成员</el-button>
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
      :close-on-click-modal="false"
    >
      <el-form :model="form" :rules="rules" ref="formRef" label-width="100px">
        <el-form-item label="组名" prop="组名">
          <el-input v-model="form.组名" placeholder="请输入用户组名称" />
        </el-form-item>
        <el-form-item label="部门" prop="部门id列表">
          <el-select
            v-model="form.部门id列表"
            multiple
            placeholder="请选择部门（可多选）"
            filterable
            style="width: 100%"
          >
            <el-option
              v-for="dept in departmentList"
              :key="dept.id"
              :label="dept.部门名称"
              :value="dept.id"
            />
          </el-select>
        </el-form-item>
        <el-form-item label="描述">
          <el-input v-model="form.描述" type="textarea" :rows="3" placeholder="请输入用户组描述" />
        </el-form-item>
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

    <!-- 成员管理对话框 -->
    <el-dialog
      v-model="memberDialogVisible"
      title="用户组成员管理"
      width="900px"
      :close-on-click-modal="false"
    >
      <div style="margin-bottom: 15px;">
        <el-button type="primary" @click="handleAddMember">添加成员</el-button>
        <el-button
          type="danger"
          :disabled="selectedMembers.length === 0"
          @click="handleBatchRemoveMember"
        >
          批量移除 ({{ selectedMembers.length }})
        </el-button>
      </div>

      <el-table
        :data="memberList"
        v-loading="memberLoading"
        stripe
        @selection-change="handleMemberSelectionChange"
      >
        <el-table-column type="selection" width="55" />
        <el-table-column prop="用户邮箱" label="邮箱地址" min-width="200">
          <template #default="{ row }">
            {{ row.用户邮箱 }}
            <el-tag v-if="row.是否启用 === 0" size="small" type="info">已停用</el-tag>
          </template>
        </el-table-column>
        <el-table-column prop="用户名" label="用户名" width="150" />
        <el-table-column prop="部门" label="部门" width="150" />
        <el-table-column prop="加入时间" label="加入时间" width="180" />
        <el-table-column label="操作" width="100">
          <template #default="{ row }">
            <el-button type="danger" size="small" @click="handleRemoveMember(row)">移除</el-button>
          </template>
        </el-table-column>
      </el-table>
    </el-dialog>

    <!-- 添加成员对话框 -->
    <el-dialog
      v-model="addMemberDialogVisible"
      title="添加成员"
      width="800px"
      :close-on-click-modal="false"
    >
      <el-form :inline="true" style="margin-bottom: 15px;">
        <el-form-item label="搜索邮箱">
          <el-input v-model="emailSearchKeyword" placeholder="输入邮箱地址搜索" clearable style="width: 300px" />
        </el-form-item>
        <el-form-item>
          <el-button type="primary" @click="searchEmailAccounts">搜索</el-button>
          <el-button @click="loadAllEmailAccounts">显示全部</el-button>
        </el-form-item>
      </el-form>

      <el-table
        :data="availableEmailAccounts"
        v-loading="emailSearchLoading"
        stripe
        @selection-change="handleEmailSelectionChange"
        max-height="400"
      >
        <el-table-column type="selection" width="55" />
        <el-table-column prop="邮箱地址" label="邮箱地址" min-width="200" />
        <el-table-column prop="部门" label="部门" width="150" />
        <el-table-column prop="职位" label="职位" width="120" />
        <el-table-column prop="账号状态" label="状态" width="100">
          <template #default="{ row }">
            <el-tag :type="row.是否启用 === 1 ? 'success' : 'info'" size="small">
              {{ row.是否启用 === 1 ? '启用' : '禁用' }}
            </el-tag>
          </template>
        </el-table-column>
      </el-table>

      <template #footer>
        <el-button @click="addMemberDialogVisible = false">取消</el-button>
        <el-button
          type="primary"
          :disabled="selectedEmailAccounts.length === 0"
          @click="confirmAddMembers"
          :loading="addingMembers"
        >
          添加选中账号 ({{ selectedEmailAccounts.length }})
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup>
import {
  ElCard, ElForm, ElFormItem, ElInput, ElOption, ElPagination,
  ElRadio, ElRadioGroup, ElSelect, ElTable, ElTableColumn
} from 'element-plus'
import { ref, reactive, onMounted } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import { userGroupApi, emailAccountApi } from '../api'
import request from '../api'
import { allPages } from '../utils/lists'

const loading = ref(false)
const submitting = ref(false)
const memberLoading = ref(false)
const emailSearchLoading = ref(false)
const addingMembers = ref(false)
const dialogVisible = ref(false)
const memberDialogVisible = ref(false)
const addMemberDialogVisible = ref(false)
const isEdit = ref(false)
const formRef = ref(null)

// 部门列表
const departmentList = ref([])

const searchForm = reactive({
  keyword: '',
  部门id: null,
  状态: null
})

const pagination = reactive({
  page: 1,
  page_size: 20,
  total: 0
})

const tableData = ref([])
const memberList = ref([])
const availableEmailAccounts = ref([])
const selectedMembers = ref([])
const selectedEmailAccounts = ref([])
const currentGroupId = ref(null)
const emailSearchKeyword = ref('')

const form = reactive({
  id: null,
  组名: '',
  部门id列表: [],
  描述: '',
  状态: 1
})

const rules = {
  组名: [
    { required: true, message: '请输入用户组名称', trigger: 'blur' }
  ]
}

const dialogTitle = ref('创建用户组')

// 加载部门列表
const loadDepartments = async () => {
  try {
    const res = await request.get('/departments', { params: { status: '启用' } })
    departmentList.value = res.data || []
  } catch (error) {
    console.error('加载部门列表失败', error)
  }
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
    const res = await userGroupApi.getList(params)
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
  searchForm.keyword = ''
  searchForm.部门id = null
  searchForm.状态 = null
  pagination.page = 1
  loadData()
}

// 添加
const handleAdd = () => {
  isEdit.value = false
  dialogTitle.value = '创建用户组'
  Object.assign(form, {
    id: null,
    组名: '',
    部门id列表: [],
    描述: '',
    状态: 1
  })
  dialogVisible.value = true
}

// 编辑
const handleEdit = (row) => {
  isEdit.value = true
  dialogTitle.value = '编辑用户组'
  Object.assign(form, {
    id: row.id,
    组名: row.组名,
    部门id列表: row.部门列表 ? row.部门列表.map(d => d.id) : [],
    描述: row.描述,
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
      if (isEdit.value) {
        await userGroupApi.update(form.id, {
          组名: form.组名,
          部门id列表: form.部门id列表,
          描述: form.描述,
          状态: form.状态
        })
        ElMessage.success('更新成功')
      } else {
        await userGroupApi.create({
          组名: form.组名,
          部门id列表: form.部门id列表,
          描述: form.描述
        })
        ElMessage.success('创建成功')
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
      `确定要删除用户组"${row.组名}"吗?`,
      '确认删除',
      {
        confirmButtonText: '确定',
        cancelButtonText: '取消',
        type: 'warning'
      }
    )

    await userGroupApi.delete(row.id)
    ElMessage.success('删除成功')
    loadData()
  } catch (error) {
    if (error !== 'cancel') {
      // 错误已在拦截器中处理
    }
  }
}

// 查看成员
const handleViewMembers = async (row) => {
  currentGroupId.value = row.id
  memberDialogVisible.value = true
  await loadMembers()
}

// 加载成员列表
const loadMembers = async () => {
  memberLoading.value = true
  try {
    const res = await userGroupApi.getMembers(currentGroupId.value)
    memberList.value = res.data
  } catch (error) {
    ElMessage.error('加载成员列表失败')
  } finally {
    memberLoading.value = false
  }
}

// 成员选择变更
const handleMemberSelectionChange = (rows) => {
  selectedMembers.value = rows
}

// 邮箱账号选择变更
const handleEmailSelectionChange = (rows) => {
  selectedEmailAccounts.value = rows
}

// 添加成员
const handleAddMember = () => {
  emailSearchKeyword.value = ''
  availableEmailAccounts.value = []
  selectedEmailAccounts.value = []
  addMemberDialogVisible.value = true
  // 自动加载可用的邮箱账号
  loadAllEmailAccounts()
}

function loadAllEmailAccounts() {
  emailSearchKeyword.value = ''
  return searchEmailAccounts()
}

let searchSequence = 0
async function searchEmailAccounts() {
  const sequence = ++searchSequence
  emailSearchLoading.value = true
  try {
    const accounts = await allPages(emailAccountApi.getList, {
      是否启用: 1, 邮箱地址: emailSearchKeyword.value.trim() || undefined
    })
    if (sequence !== searchSequence) return
    const existing = new Set(memberList.value.map(m => m.id))
    availableEmailAccounts.value = accounts.filter(account => !existing.has(account.id))
    selectedEmailAccounts.value = []
  } catch {
    // 接口错误已显示。
  } finally {
    if (sequence === searchSequence) emailSearchLoading.value = false
  }
}

// 确认添加成员
const confirmAddMembers = async () => {
  addingMembers.value = true
  try {
    const ids = selectedEmailAccounts.value.map(e => e.id)
    await userGroupApi.addMembers(currentGroupId.value, { 邮箱账号id列表: ids })
    ElMessage.success('添加成员成功')
    addMemberDialogVisible.value = false
    await loadMembers()
    // 刷新主列表以更新成员数量
    loadData()
  } catch (error) {
    ElMessage.error('添加成员失败')
  } finally {
    addingMembers.value = false
  }
}

// 移除成员
const handleRemoveMember = async (row) => {
  try {
    await ElMessageBox.confirm(
      `确定要移除成员"${row.用户邮箱}"吗?`,
      '确认移除',
      {
        confirmButtonText: '确定',
        cancelButtonText: '取消',
        type: 'warning'
      }
    )

    await userGroupApi.removeMember(currentGroupId.value, row.id)
    ElMessage.success('移除成功')
    await loadMembers()
    // 刷新主列表以更新成员数量
    loadData()
  } catch (error) {
    if (error !== 'cancel') {
      ElMessage.error('移除失败')
    }
  }
}

// 批量移除成员
const handleBatchRemoveMember = async () => {
  try {
    await ElMessageBox.confirm(
      `确定要批量移除 ${selectedMembers.value.length} 个成员吗?`,
      '批量移除',
      {
        confirmButtonText: '确定',
        cancelButtonText: '取消',
        type: 'warning'
      }
    )

    const ids = selectedMembers.value.map(m => m.id)
    await userGroupApi.batchRemoveMembers(currentGroupId.value, { 邮箱账号id列表: ids })
    ElMessage.success('批量移除成功')
    await loadMembers()
    // 刷新主列表以更新成员数量
    loadData()
  } catch (error) {
    if (error !== 'cancel') {
      ElMessage.error('批量移除失败')
    }
  }
}

onMounted(() => {
  loadDepartments()
  loadData()
})
</script>

<style scoped>
.user-groups {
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
