<template>
  <div class="page-container">
    <el-card>
      <template #header>
        <div class="card-header">
          <span>管理员账户管理</span>
          <el-button type="primary" @click="handleAdd">
            <el-icon><Plus /></el-icon>添加管理员
          </el-button>
        </div>
      </template>

      <!-- 数据表格 -->
      <el-table :data="tableData" v-loading="loading" stripe>
        <el-table-column prop="id" label="ID" width="80" />
        <el-table-column prop="用户名" label="用户名" width="150" />
        <el-table-column prop="角色" label="角色" width="120">
          <template #default="{ row }">
            <el-tag :type="getRoleType(row.角色)">{{ row.角色 }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column prop="权限" label="权限" min-width="200">
          <template #default="{ row }">
            <template v-if="row.角色 === '超级管理员'">
              <el-tag size="small" type="danger">全部权限</el-tag>
            </template>
            <template v-else-if="row.权限 && row.权限.length > 0">
              <el-tag v-for="p in row.权限.slice(0, 3)" :key="p" size="small" class="permission-tag">{{ p }}</el-tag>
              <el-tag v-if="row.权限.length > 3" size="small" type="info">+{{ row.权限.length - 3 }}</el-tag>
            </template>
            <template v-else>
              <span class="text-muted">使用角色默认权限</span>
            </template>
          </template>
        </el-table-column>
        <el-table-column prop="状态" label="状态" width="100">
          <template #default="{ row }">
            <el-switch
              v-model="row.状态"
              :active-value="1"
              :inactive-value="0"
              :disabled="row.id === currentUserId"
              @change="handleStatusChange(row)"
            />
          </template>
        </el-table-column>
        <el-table-column prop="最后登录时间" label="最后登录" width="180">
          <template #default="{ row }">
            {{ row.最后登录时间 ? formatTime(row.最后登录时间) : '从未登录' }}
          </template>
        </el-table-column>
        <el-table-column prop="创建时间" label="创建时间" width="180">
          <template #default="{ row }">
            {{ formatTime(row.创建时间) }}
          </template>
        </el-table-column>
        <el-table-column label="操作" width="200" fixed="right">
          <template #default="{ row }">
            <el-button type="primary" size="small" :disabled="row.id === currentUserId" @click="handleEdit(row)">编辑</el-button>
            <el-button type="warning" size="small" :disabled="row.id === currentUserId" @click="handleResetPassword(row)">重置密码</el-button>
            <el-button
              type="danger"
              size="small"
              @click="handleDelete(row)"
              :disabled="row.id === currentUserId"
            >删除</el-button>
          </template>
        </el-table-column>
      </el-table>
    </el-card>

    <!-- 添加/编辑对话框 -->
    <el-dialog v-model="dialogVisible" :title="dialogTitle" width="600px">
      <el-form :model="formData" :rules="formRules" ref="formRef" label-width="100px">
        <el-form-item label="用户名" prop="用户名">
          <el-input v-model="formData.用户名" :disabled="isEdit" placeholder="请输入用户名" />
        </el-form-item>
        <el-form-item label="密码" prop="密码" v-if="!isEdit">
          <el-input v-model="formData.密码" type="password" show-password placeholder="请输入密码" />
        </el-form-item>
        <el-form-item label="角色" prop="角色">
          <el-select v-model="formData.角色" placeholder="请选择角色" style="width: 100%">
            <el-option
              v-for="role in roles"
              :key="role"
              :label="role"
              :value="role"
            />
          </el-select>
        </el-form-item>
        <el-form-item label="角色权限说明">
          <div class="role-permissions-info" v-if="formData.角色 && rolePermissions[formData.角色]">
            <template v-if="formData.角色 === '超级管理员'">
              <el-tag type="danger" size="small">拥有全部权限</el-tag>
            </template>
            <template v-else>
              <el-tag
                v-for="p in rolePermissions[formData.角色]"
                :key="p"
                size="small"
                class="permission-tag"
              >{{ p }}</el-tag>
            </template>
          </div>
        </el-form-item>
        <el-form-item label="自定义权限" v-if="formData.角色 !== '超级管理员'">
          <el-checkbox-group v-model="formData.权限">
            <el-checkbox
              v-for="p in allPermissions"
              :key="p"
              :value="p"
              :disabled="formData.角色 === '超级管理员'"
            >{{ p }}</el-checkbox>
          </el-checkbox-group>
          <div class="form-tip">勾选后将覆盖角色默认权限，不勾选则使用角色默认权限</div>
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="dialogVisible = false">取消</el-button>
        <el-button type="primary" :loading="submitting" @click="handleSubmit">确定</el-button>
      </template>
    </el-dialog>

    <!-- 重置密码对话框 -->
    <el-dialog v-model="resetPasswordVisible" title="重置密码" width="400px">
      <el-alert title="重置后，该管理员需要使用新密码重新登录。" :closable="false" type="warning" style="margin-bottom: 16px" />
      <el-form :model="resetPasswordForm" :rules="resetPasswordRules" ref="resetPasswordFormRef" label-width="80px">
        <el-form-item label="新密码" prop="新密码">
          <el-input v-model="resetPasswordForm.新密码" type="password" show-password placeholder="请输入新密码" />
        </el-form-item>
        <el-form-item label="确认密码" prop="确认密码">
          <el-input v-model="resetPasswordForm.确认密码" type="password" show-password placeholder="请再次输入新密码" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="resetPasswordVisible = false">取消</el-button>
        <el-button type="primary" :loading="resettingPassword" @click="submitResetPassword">确定</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup>
import {
  ElAlert, ElCard, ElCheckbox, ElCheckboxGroup, ElForm, ElFormItem,
  ElInput, ElOption, ElSelect, ElSwitch, ElTable, ElTableColumn
} from 'element-plus'
import { ref, reactive, onMounted, computed } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import { Plus } from '@element-plus/icons-vue'
import { authApi } from '../api'

import { currentUser } from '../session'

const currentUserId = computed(() => currentUser.value?.id)

// 表格数据
const tableData = ref([])
const loading = ref(false)

// 角色和权限
const roles = ref([])
const rolePermissions = ref({})
const allPermissions = ref([])

// 对话框
const dialogVisible = ref(false)
const dialogTitle = ref('')
const isEdit = ref(false)
const submitting = ref(false)
const formRef = ref(null)
const editingId = ref(null)

const formData = reactive({
  用户名: '',
  密码: '',
  角色: '普通管理员',
  权限: []
})

const formRules = {
  用户名: [
    { required: true, message: '请输入用户名', trigger: 'blur' },
    { min: 3, max: 20, message: '用户名长度3-20个字符', trigger: 'blur' }
  ],
  密码: [
    { required: true, message: '请输入密码', trigger: 'blur' },
    { min: 6, message: '密码至少6位', trigger: 'blur' }
  ],
  角色: [
    { required: true, message: '请选择角色', trigger: 'change' }
  ]
}

// 重置密码
const resetPasswordVisible = ref(false)
const resettingPassword = ref(false)
const resetPasswordFormRef = ref(null)
const resetPasswordAdminId = ref(null)

const resetPasswordForm = reactive({
  新密码: '',
  确认密码: ''
})

const validateConfirmPassword = (rule, value, callback) => {
  if (value !== resetPasswordForm.新密码) {
    callback(new Error('两次输入的密码不一致'))
  } else {
    callback()
  }
}

const resetPasswordRules = {
  新密码: [
    { required: true, message: '请输入新密码', trigger: 'blur' },
    { min: 6, message: '密码至少6位', trigger: 'blur' }
  ],
  确认密码: [
    { required: true, message: '请确认新密码', trigger: 'blur' },
    { validator: validateConfirmPassword, trigger: 'blur' }
  ]
}

// 获取管理员列表
const fetchData = async () => {
  loading.value = true
  try {
    const res = await authApi.getAdmins()
    tableData.value = res.data
  } catch (error) {
    // 错误已在拦截器处理
  } finally {
    loading.value = false
  }
}

// 获取角色和权限定义
const fetchRoles = async () => {
  try {
    const res = await authApi.getRoles()
    roles.value = res.data.roles
    rolePermissions.value = res.data.permissions
    allPermissions.value = res.data.all_permissions
  } catch (error) {
    // 错误已在拦截器处理
  }
}

// 格式化时间
const formatTime = (timeStr) => {
  if (!timeStr) return ''
  const date = new Date(timeStr)
  return date.toLocaleString('zh-CN')
}

// 获取角色标签类型
const getRoleType = (role) => {
  const types = {
    '超级管理员': 'danger',
    '高级管理员': 'warning',
    '审计员': 'success',
    '普通管理员': 'info'
  }
  return types[role] || 'info'
}

// 添加管理员
const handleAdd = () => {
  isEdit.value = false
  dialogTitle.value = '添加管理员'
  Object.assign(formData, {
    用户名: '',
    密码: '',
    角色: '普通管理员',
    权限: []
  })
  dialogVisible.value = true
}

// 编辑管理员
const handleEdit = (row) => {
  isEdit.value = true
  dialogTitle.value = '编辑管理员'
  editingId.value = row.id
  Object.assign(formData, {
    用户名: row.用户名,
    密码: '',
    角色: row.角色,
    权限: [...(row.权限 || [])]
  })
  dialogVisible.value = true
}

// 提交表单
const handleSubmit = async () => {
  if (!await formRef.value.validate().catch(() => false)) return
  submitting.value = true

  try {
    if (isEdit.value) {
      await authApi.updateAdmin(editingId.value, {
        角色: formData.角色,
        权限: formData.角色 === '超级管理员' ? [] : formData.权限
      })
      ElMessage.success('更新成功')
    } else {
      await authApi.createAdmin({
        用户名: formData.用户名,
        密码: formData.密码,
        角色: formData.角色,
        权限: formData.角色 === '超级管理员' ? [] : formData.权限
      })
      ElMessage.success('创建成功')
    }
    dialogVisible.value = false
    fetchData()
  } catch (error) {
    // 错误已在拦截器处理
  } finally {
    submitting.value = false
  }
}

// 状态变更
const handleStatusChange = async (row) => {
  try {
    await authApi.updateAdmin(row.id, { 状态: row.状态 })
    ElMessage.success(row.状态 === 1 ? '已启用' : '已禁用')
  } catch (error) {
    row.状态 = row.状态 === 1 ? 0 : 1
  }
}

// 重置密码
const handleResetPassword = (row) => {
  resetPasswordAdminId.value = row.id
  resetPasswordForm.新密码 = ''
  resetPasswordForm.确认密码 = ''
  resetPasswordVisible.value = true
}

const submitResetPassword = async () => {
  if (!await resetPasswordFormRef.value.validate().catch(() => false)) return
  resettingPassword.value = true

  try {
    await authApi.updateAdmin(resetPasswordAdminId.value, {
      密码: resetPasswordForm.新密码,
      强制重置: true
    })
    ElMessage.success('密码重置成功')
    resetPasswordVisible.value = false
  } catch (error) {
    // 错误已在拦截器处理
  } finally {
    resettingPassword.value = false
  }
}

// 删除管理员
const handleDelete = async (row) => {
  try {
    await ElMessageBox.confirm(`确定要删除管理员 "${row.用户名}" 吗？`, '警告', {
      confirmButtonText: '确定',
      cancelButtonText: '取消',
      type: 'warning'
    })

    await authApi.deleteAdmin(row.id)
    ElMessage.success('删除成功')
    fetchData()
  } catch (error) {
    if (error !== 'cancel') {
      // 错误已在拦截器处理
    }
  }
}

onMounted(() => {
  fetchData()
  fetchRoles()
})
</script>

<style scoped>
.page-container {
  padding: 20px;
}

.card-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.permission-tag {
  margin-right: 4px;
  margin-bottom: 4px;
}

.text-muted {
  color: #909399;
  font-size: 12px;
}

.role-permissions-info {
  line-height: 2;
}

.form-tip {
  color: #909399;
  font-size: 12px;
  margin-top: 5px;
}
</style>
