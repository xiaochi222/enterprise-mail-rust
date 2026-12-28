<template>
  <div class="user-list">
    <el-card>
      <template #header>
        <div class="card-header">
          <span>用户管理</span>
          <el-button type="primary" @click="handleAdd">添加用户</el-button>
        </div>
      </template>

      <!-- 搜索栏 -->
      <el-form :inline="true" class="search-form">
        <el-form-item label="关键词">
          <el-input v-model="searchForm.keyword" placeholder="邮箱或用户名" clearable />
        </el-form-item>
        <el-form-item label="部门">
          <el-select v-model="searchForm.部门id" placeholder="全部" clearable filterable>
            <el-option
              v-for="dept in departmentList"
              :key="dept.id"
              :label="dept.部门名称"
              :value="dept.id"
            />
          </el-select>
        </el-form-item>
        <el-form-item label="状态">
          <el-select v-model="searchForm.状态" placeholder="全部" clearable>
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
        <el-table-column prop="邮箱地址" label="邮箱地址" min-width="200" />
        <el-table-column prop="用户名" label="用户名" width="120" />
        <el-table-column prop="部门id" label="部门" width="120">
          <template #default="{ row }">
            {{ getDepartmentName(row.部门id) }}
          </template>
        </el-table-column>
        <el-table-column prop="职位" label="职位" width="120" />
        <el-table-column prop="状态" label="状态" width="100">
          <template #default="{ row }">
            <el-tag :type="row.状态 === 1 ? 'success' : 'danger'">
              {{ row.状态 === 1 ? '启用' : '禁用' }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column prop="创建时间" label="创建时间" width="180" />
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
        <el-form-item label="邮箱账号" prop="邮箱地址">
          <el-select
            v-model="form.邮箱地址"
            placeholder="请选择邮箱账号"
            :loading="accountsLoading"
            :disabled="isEdit"
            filterable
            style="width: 100%"
          >
            <el-option
              v-for="account in availableEmailAccounts"
              :key="account.id"
              :label="account.邮箱地址"
              :value="account.邮箱地址"
            >
              <span>{{ account.邮箱地址 }}</span>
              <span v-if="account.部门" style="color: #909399; margin-left: 10px; font-size: 12px">
                {{ account.部门 }}
              </span>
            </el-option>
          </el-select>
          <el-button v-if="!isEdit && accountsError" type="primary" link @click="loadEmailAccounts">重新读取邮箱列表</el-button>
          <div v-if="!isEdit && !accountsLoading && !accountsError && availableEmailAccounts.length === 0" style="color: #E6A23C; font-size: 12px; margin-top: 5px">
            暂无可用邮箱账号，请先在「邮箱账号凭证管理」中创建
          </div>
        </el-form-item>
        <el-form-item label="用户名" prop="用户名">
          <el-input v-model="form.用户名" />
        </el-form-item>
        <el-form-item label="部门">
          <el-select v-model="form.部门id" placeholder="请选择部门" clearable filterable style="width: 100%">
            <el-option
              v-for="dept in departmentList"
              :key="dept.id"
              :label="dept.部门名称"
              :value="dept.id"
            />
          </el-select>
        </el-form-item>
        <el-form-item label="职位">
          <el-input v-model="form.职位" />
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
  </div>
</template>

<script setup>
import {
  ElCard, ElForm, ElFormItem, ElInput, ElOption, ElPagination,
  ElRadio, ElRadioGroup, ElSelect, ElTable, ElTableColumn
} from 'element-plus'
import { ref, reactive, onMounted, computed } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import { userApi, emailAccountApi } from '../api'
import request from '../api'
import { allPages } from '../utils/lists'

const loading = ref(false)
const submitting = ref(false)
const dialogVisible = ref(false)
const isEdit = ref(false)
const formRef = ref(null)

// 部门列表（从部门管理获取）
const departmentList = ref([])

// 邮箱账号列表（从邮箱账号凭证管理获取）
const emailAccountList = ref([])

// 后端的用户列表和账号列表分别分页，不能只按当前页排除已绑定地址。
const usedEmails = ref(new Set())
const availableEmailAccounts = computed(() => emailAccountList.value.filter(account =>
  (isEdit.value && account.邮箱地址 === form.邮箱地址) ||
  (!account.用户id && !usedEmails.value.has(account.邮箱地址.toLowerCase()))
))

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

const form = reactive({
  id: null,
  邮箱地址: '',
  用户名: '',
  部门id: null,
  职位: '',
  状态: 1
})

const rules = {
  邮箱地址: [
    { required: true, message: '请选择邮箱账号', trigger: 'change' }
  ],
  用户名: [
    { required: true, message: '请输入用户名', trigger: 'blur' }
  ]
}

const dialogTitle = ref('添加用户')

// 加载数据
const loadData = async () => {
  loading.value = true
  try {
    const params = {
      page: pagination.page,
      page_size: pagination.page_size,
      ...searchForm
    }
    const res = await userApi.getList(params)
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
  loadEmailAccounts()
  isEdit.value = false
  dialogTitle.value = '添加用户'
  Object.assign(form, {
    id: null,
    邮箱地址: '',
    用户名: '',
    部门id: null,
    职位: '',
    状态: 1
  })
  dialogVisible.value = true
}

// 编辑
const handleEdit = (row) => {
  isEdit.value = true
  dialogTitle.value = '编辑用户'
  Object.assign(form, { ...row })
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
        await userApi.update(form.id, {
          用户名: form.用户名,
          部门id: form.部门id ?? null,
          职位: form.职位,
          状态: form.状态
        })
        ElMessage.success('更新成功')
      } else {
        await userApi.create({
          邮箱地址: form.邮箱地址,
          用户名: form.用户名,
          部门id: form.部门id ?? null,
          职位: form.职位
        })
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
      `确定要删除用户 ${row.用户名} (${row.邮箱地址}) 吗?`,
      '确认删除',
      {
        confirmButtonText: '确定',
        cancelButtonText: '取消',
        type: 'warning'
      }
    )

    await userApi.delete(row.id)
    ElMessage.success('删除成功')
    loadData()
  } catch (error) {
    if (error !== 'cancel') {
      // 错误已在拦截器中处理
    }
  }
}

// 加载部门列表
const loadDepartments = async () => {
  try {
    const res = await request.get('/departments', { params: { status: '启用' } })
    departmentList.value = res.data || []
  } catch (error) {
    console.error('加载部门列表失败', error)
  }
}

// 打开新增表单时刷新选择器，避免在浏览列表时下载全部用户。
const accountsLoading = ref(false)
const accountsError = ref(false)
let accountRequest = 0
async function loadEmailAccounts() {
  const sequence = ++accountRequest
  accountsLoading.value = true
  accountsError.value = false
  emailAccountList.value = []
  try {
    const [accounts, users] = await Promise.all([
      allPages(emailAccountApi.getList, { 是否启用: 1 }),
      allPages(userApi.getList)
    ])
    if (sequence !== accountRequest) return
    usedEmails.value = new Set(users.map(u => u.邮箱地址.toLowerCase()))
    emailAccountList.value = accounts
  } catch {
    if (sequence === accountRequest) accountsError.value = true
  } finally {
    if (sequence === accountRequest) accountsLoading.value = false
  }
}

// 根据部门id获取部门名称
const getDepartmentName = (deptId) => {
  if (!deptId) return '-'
  const dept = departmentList.value.find(d => d.id === deptId)
  return dept ? dept.部门名称 : '-'
}

onMounted(() => {
  loadDepartments()
  loadData()
})
</script>

<style scoped>
.user-list {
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
