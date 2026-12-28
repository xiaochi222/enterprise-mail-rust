<template>
  <section class="page-container">
    <el-card>
      <template #header>
        <div class="card-header">
          <span>邮件分发组</span>
          <el-button type="primary" :disabled="busy" @click="open('form')">新建分发组</el-button>
        </div>
      </template>
      <el-table :data="groups" row-key="id" v-loading="loading" stripe empty-text="暂无分发组">
        <el-table-column label="组名称" prop="组名称" min-width="150" />
        <el-table-column label="组邮箱" prop="组邮箱" min-width="210" />
        <el-table-column label="组类型" prop="组类型" width="100" />
        <el-table-column label="成员数" prop="成员数量" width="85" />
        <el-table-column label="投递状态" width="110">
          <template #default="{ row }">
            <el-tag :type="enabled(row) ? 'success' : 'info'">{{ enabled(row) ? '已启用' : '未启用' }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column label="操作" fixed="right" width="268">
          <template #default="{ row }">
            <el-button type="primary" link :disabled="busy" @click="open('members', row)">管理成员</el-button>
            <el-button type="primary" link :disabled="busy" @click="open('form', row)">编辑</el-button>
            <el-button v-if="enabled(row)" type="warning" link :disabled="busy" @click="disable(row)">停用投递</el-button>
            <el-button v-else type="primary" link :disabled="busy" @click="open('enable', row)">启用投递</el-button>
            <el-button type="danger" link :disabled="busy || enabled(row)" @click="removeGroup(row)">删除</el-button>
          </template>
        </el-table-column>
      </el-table>
      <el-pagination v-if="total > 20" v-model:current-page="page" :total="total" :page-size="20"
        layout="total, prev, pager, next" style="margin-top: 16px" @current-change="refresh" />
    </el-card>

    <el-dialog :model-value="!!dialog" :title="title" width="560px" destroy-on-close
      :close-on-click-modal="false" :close-on-press-escape="!busy" :show-close="!busy" @close="close">
      <el-form v-if="dialog === 'form'" label-position="top" @submit.prevent>
        <el-form-item label="组名称" required>
          <el-input v-model.trim="form.组名称" maxlength="100" placeholder="例如 项目通知组" />
        </el-form-item>
        <el-form-item label="组邮箱" required>
          <el-input v-model.trim="form.组邮箱" :disabled="!!selected" maxlength="255" placeholder="team@example.com" />
        </el-form-item>
        <el-form-item label="组类型">
          <el-select v-model="form.组类型">
            <el-option v-for="type in ['部门组', '项目组', '通知组']" :key="type" :label="type" :value="type" />
          </el-select>
        </el-form-item>
        <el-form-item v-if="!selected" label="成员邮箱">
          <el-input v-model="memberText" type="textarea" :rows="3" placeholder="每行一个邮箱地址" />
        </el-form-item>
        <el-checkbox v-model="form.是否允许外部发送" :true-value="1" :false-value="0">允许接收外域来信（组成员限本地邮箱）</el-checkbox>
        <el-checkbox v-model="form.需要审核" :true-value="1" :false-value="0">需要审核</el-checkbox>
      </el-form>
      <template v-else-if="selected">
        <strong>{{ selected.组邮箱 }}</strong>
        <div v-if="dialog === 'members'" class="member-actions">
          <el-input v-model="memberText" aria-label="成员邮箱" type="textarea" :rows="3" placeholder="每行一个邮箱地址" />
          <el-button type="primary" :disabled="busy || !ready || !addresses.length" @click="addMembers">添加成员</el-button>
        </div>
        <p v-if="loadingMembers" role="status">正在读取成员…</p>
        <el-button v-else-if="!ready" @click="loadMembers">重新读取成员</el-button>
        <p v-else-if="!members.length">暂无成员，请先添加成员。</p>
        <template v-else>
          <p v-if="dialog === 'enable'">启用后，发到组邮箱的邮件将投递给以下 {{ members.length }} 位成员。请核对名单。</p>
          <ul>
            <li v-for="member in members" :key="member.id">
              <span>{{ member.成员邮箱 }}</span>
              <el-button v-if="dialog === 'members'" type="danger" link :disabled="busy"
                @click="removeMember(member)">移除</el-button>
            </li>
          </ul>
        </template>
      </template>
      <p v-if="error" role="alert" class="error">{{ error }}</p>
      <template #footer>
        <el-button :disabled="busy" @click="close">{{ dialog === 'members' ? '关闭' : '取消' }}</el-button>
        <el-button v-if="dialog === 'form'" type="primary" :loading="busy" @click="saveForm">保存</el-button>
        <el-button v-if="dialog === 'enable'" type="primary" :loading="busy" :disabled="!ready || !members.length"
          @click="enable">确认启用</el-button>
      </template>
    </el-dialog>
  </section>
</template>

<script setup>
import {
  ElCard, ElCheckbox, ElForm, ElFormItem, ElInput, ElOption,
  ElPagination, ElSelect, ElTable, ElTableColumn
} from 'element-plus'
import { ref, computed, onMounted } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import { distributionGroupApi as api, errorMessage } from '../api'
import { splitAddresses } from '../utils/lists'

const groups = ref([])
const loading = ref(false)
const busy = ref(false)
const page = ref(1)
const total = ref(0)
const dialog = ref('')
const selected = ref(null)
const form = ref({})
const error = ref('')
const memberText = ref('')
const members = ref([])
const version = ref('')
const ready = ref(false)
const loadingMembers = ref(false)
const addresses = computed(() => splitAddresses(memberText.value))
const enabled = row => Boolean(row.状态 && row.投递启用)
const title = computed(() => ({
  form: selected.value ? '编辑分发组' : '新建分发组', members: '管理成员', enable: '启用投递'
}[dialog.value] || ''))

let listSequence = 0
let memberSequence = 0
async function refresh() {
  const sequence = ++listSequence
  loading.value = true
  try {
    const result = await api.getList({ page: page.value, page_size: 20 })
    if (sequence !== listSequence) return
    total.value = result.total
    const last = Math.max(1, Math.ceil(total.value / 20))
    if (page.value > last) {
      page.value = last
      return refresh()
    }
    groups.value = result.data
  } catch {
    // 接口错误已显示。
  } finally {
    if (sequence === listSequence) loading.value = false
  }
}

async function loadMembers() {
  const sequence = ++memberSequence
  loadingMembers.value = true
  ready.value = false
  version.value = ''
  error.value = ''
  try {
    const result = await api.getMembers(selected.value.id)
    if (sequence !== memberSequence) return
    if (dialog.value === 'enable' && !/^[a-f0-9]{64}$/.test(result.成员版本 || '')) {
      throw new Error('无法核对成员版本，请确认后台已更新。')
    }
    members.value = result.data
    version.value = result.成员版本
    ready.value = true
  } catch (err) {
    if (sequence === memberSequence) error.value = errorMessage(err)
  } finally {
    if (sequence === memberSequence) loadingMembers.value = false
  }
}

function open(kind, row = null) {
  selected.value = row
  form.value = row ? { ...row } : { 组名称: '', 组邮箱: '', 组类型: '部门组', 是否允许外部发送: 0, 需要审核: 0 }
  memberText.value = ''
  members.value = []
  error.value = ''
  dialog.value = kind
  if (kind !== 'form') loadMembers()
}

function close() {
  if (busy.value) return
  ++memberSequence
  dialog.value = ''
  error.value = ''
}

async function save(action, keepOpen = false) {
  if (busy.value) return
  busy.value = true
  error.value = ''
  try {
    const result = await action()
    ElMessage.success(result.message || '已保存')
    if (keepOpen) {
      memberText.value = ''
      await loadMembers()
    } else {
      ++memberSequence
      dialog.value = ''
    }
    await refresh()
  } catch (err) {
    // 其他管理员可能刚刚修改了成员，须让操作者重新核对。
    if (dialog.value === 'enable' && err.response?.status === 409) await loadMembers()
    if (!error.value) error.value = errorMessage(err)
  } finally {
    busy.value = false
  }
}

function saveForm() {
  const { 组名称, 组邮箱, 组类型, 是否允许外部发送, 需要审核 } = form.value
  if (!组名称 || !组邮箱) {
    error.value = '请填写组名称和组邮箱'
    return
  }
  const data = { 组名称, 组类型, 是否允许外部发送, 需要审核 }
  if (selected.value) return save(() => api.update(selected.value.id, data))
  return save(() => api.create({ ...data, 组邮箱, 成员列表: addresses.value }))
}

function addMembers() {
  return save(() => api.addMembers(selected.value.id, { 成员邮箱列表: addresses.value }), true)
}

function enable() {
  if (ready.value && members.value.length) {
    return save(() => api.update(selected.value.id, { 状态: 1, 投递启用: 1 }, { 成员版本: version.value }))
  }
}

async function confirm(text, title) {
  return ElMessageBox.confirm(text, title, {
    type: 'warning', confirmButtonText: title, cancelButtonText: '取消'
  }).then(() => true, () => false)
}
async function disable(row) {
  if (await confirm(`停止接收发往 ${row.组邮箱} 的新邮件？`, '停用投递')) {
    await save(() => api.update(row.id, { 投递启用: 0 }))
  }
}
async function removeMember(member) {
  if (await confirm(`从 ${selected.value.组邮箱} 移除 ${member.成员邮箱}？`, '移除成员')) {
    await save(() => api.removeMember(selected.value.id, member.id), true)
  }
}
async function removeGroup(row) {
  if (await confirm(`确认删除 ${row.组邮箱} 和它的成员名单？`, '删除分发组')) await save(() => api.delete(row.id))
}
onMounted(refresh)
</script>

<style scoped>
.member-actions { display: grid; gap: 8px; justify-items: start; margin: 12px 0; }
ul { max-height: 35vh; overflow-y: auto; padding: 0; list-style: none; }
li { display: flex; align-items: center; justify-content: space-between; gap: 10px; padding: 8px 0; border-bottom: 1px solid #e8edf4; }
.error { color: var(--el-color-danger); }
</style>
