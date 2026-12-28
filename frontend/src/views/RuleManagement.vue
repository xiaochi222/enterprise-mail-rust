<template>
  <section class="page-container">
    <el-alert title="邮件服务器执行已启用的邮箱黑白名单规则。域名控制、域外发送、用户组隔离和强制抄送目前仅保存配置。"
      type="info" show-icon :closable="false" style="margin-bottom: 14px" />
    <el-card>
      <el-tabs v-model="kind">
        <el-tab-pane v-for="(tab, key) in tabs" :key="key" :label="tab.title" :name="key" />
      </el-tabs>
      <el-button type="primary" style="margin: 0 0 16px" @click="open()">
        {{ kind === 'external' ? '添加权限' : '添加规则' }}
      </el-button>
      <el-table :key="kind" :data="rows" v-loading="loading" stripe>
        <el-table-column prop="id" label="ID" width="72" />
        <el-table-column :prop="kind === 'external' ? '权限名称' : '规则名称'"
          :label="kind === 'external' ? '权限名称' : '规则名称'" min-width="140" />
        <template v-if="kind === 'isolation'">
          <el-table-column prop="源组名" label="源用户组" min-width="150" />
          <el-table-column prop="目标组名" label="目标用户组" min-width="150" />
          <el-table-column prop="隔离方向" label="隔离方向" width="110" />
        </template>
        <template v-else>
          <el-table-column :prop="kind === 'cc' ? '监管对象类型' : '应用对象类型'" label="对象类型" width="110" />
          <el-table-column label="对象" min-width="155" show-overflow-tooltip>
            <template #default="{ row }">{{ objectName(row) }}</template>
          </el-table-column>
        </template>
        <template v-if="kind === 'domain' || kind === 'mailbox'">
          <el-table-column :label="kind === 'domain' ? '域名列表' : '邮箱地址列表'" min-width="200" show-overflow-tooltip>
            <template #default="{ row }">
              {{ (row.域名列表 || row.邮箱账号列表?.map(item => item.邮箱地址) || []).join('，') }}
            </template>
          </el-table-column>
          <el-table-column label="控制模式" width="106">
            <template #default="{ row }">
              <el-tag :type="row.控制模式 === '白名单' ? 'success' : 'danger'">{{ row.控制模式 }}</el-tag>
            </template>
          </el-table-column>
          <el-table-column prop="控制方向" label="控制方向" width="95" />
        </template>
        <template v-else-if="kind === 'external'">
          <el-table-column prop="权限类型" label="权限类型" width="105" />
          <el-table-column prop="优先级" label="优先级" width="90" />
        </template>
        <template v-else-if="kind === 'cc'">
          <el-table-column prop="监管邮箱" label="抄送人邮箱" min-width="160" show-overflow-tooltip />
          <el-table-column prop="监管类型" label="监管类型" width="100" />
          <el-table-column label="抄送方式" width="100">
            <template #default="{ row }">{{ row.是否显示抄送 ? '明抄' : '密送' }}</template>
          </el-table-column>
        </template>
        <el-table-column label="状态" width="90">
          <template #default="{ row }">
            <el-tag :type="row.状态 ? 'success' : 'info'">{{ row.状态 ? '启用' : '禁用' }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column label="操作" width="144" fixed="right">
          <template #default="{ row }">
            <el-button size="small" type="primary" @click="open(row)">编辑</el-button>
            <el-button size="small" type="danger" @click="remove(row)">删除</el-button>
          </template>
        </el-table-column>
      </el-table>
      <el-pagination v-if="total > 20" v-model:current-page="page" :page-size="20" :total="total"
        style="margin-top: 16px" layout="total, prev, pager, next" @current-change="load" />
    </el-card>

    <el-dialog v-model="visible" :title="(form.id ? '编辑' : '添加') + tabs[kind].title" width="620px"
      :close-on-click-modal="false" :show-close="!busy" :close-on-press-escape="!busy" destroy-on-close>
      <el-form label-width="120px" @submit.prevent>
        <el-form-item :label="kind === 'external' ? '权限名称' : '规则名称'" required>
          <el-input v-model.trim="form.name" maxlength="100" :placeholder="kind === 'external' ? '请输入权限名称' : '请输入规则名称'" />
        </el-form-item>
        <template v-if="kind === 'isolation'">
          <el-form-item v-for="target in groupFields" :key="target.key" :label="target.label" required>
            <el-select v-model="form[target.key]" multiple filterable :multiple-limit="form.id ? 1 : 0"
              :placeholder="'请选择' + target.label">
              <el-option v-for="g in groups" :key="g.id" :value="g.id" :label="g.组名" />
            </el-select>
          </el-form-item>
          <el-form-item label="隔离方向">
            <el-radio-group v-model="form.isolation">
              <el-radio value="单向">单向</el-radio>
              <el-radio value="双向">双向</el-radio>
            </el-radio-group>
          </el-form-item>
        </template>
        <template v-else>
          <el-form-item :label="kind === 'cc' ? '监管对象类型' : '对象类型'" required>
            <el-select v-model="form.type" @change="form.ids = []">
              <el-option v-for="type in types" :key="type" :value="type" :label="type" />
            </el-select>
          </el-form-item>
          <el-form-item v-if="!form.type.startsWith('全部')" :label="'选择' + form.type" required>
            <el-select v-model="form.ids" filterable multiple :multiple-limit="form.id ? 1 : 0"
              :placeholder="'请选择' + form.type">
              <el-option v-for="item in options(form.type)" :key="item.id" :value="item.id" :label="item.邮箱地址 || item.域名 || item.组名" />
            </el-select>
          </el-form-item>
        </template>
        <template v-if="kind === 'domain' || kind === 'mailbox'">
          <el-form-item v-if="kind === 'domain'" label="域名列表" required>
            <el-input v-model="form.domains" type="textarea" :rows="4" placeholder="每行一个域名" />
          </el-form-item>
          <el-form-item v-else label="邮箱地址列表" required>
            <el-input v-model="form.addresses" type="textarea" :rows="4" placeholder="每行一个邮箱地址" />
          </el-form-item>
          <el-form-item label="控制模式">
            <el-radio-group v-model="form.mode">
              <el-radio value="白名单">白名单（只允许列表中的地址）</el-radio>
              <el-radio value="黑名单">黑名单（禁止列表中的地址）</el-radio>
            </el-radio-group>
          </el-form-item>
        </template>
        <template v-if="kind === 'external'">
          <el-form-item label="权限类型">
            <el-radio-group v-model="form.permission">
              <el-radio value="允许">允许</el-radio>
              <el-radio value="禁止">禁止</el-radio>
            </el-radio-group>
          </el-form-item>
          <el-form-item label="优先级"><el-input-number v-model="form.priority" :min="0" /></el-form-item>
        </template>
        <template v-if="kind === 'cc'">
          <el-form-item label="抄送人邮箱" required>
            <el-select v-model="form.cc" multiple filterable allow-create placeholder="选择或输入邮箱地址">
              <el-option v-for="a in accounts" :key="a.id" :value="a.邮箱地址" :label="a.邮箱地址" />
            </el-select>
          </el-form-item>
          <el-form-item label="抄送方式">
            <el-radio-group v-model="form.visible">
              <el-radio :value="1">明抄 (CC)</el-radio>
              <el-radio :value="0">密送 (BCC)</el-radio>
            </el-radio-group>
          </el-form-item>
        </template>
        <el-form-item v-if="['domain', 'mailbox', 'cc'].includes(kind)" :label="kind === 'cc' ? '监管类型' : '控制方向'">
          <el-radio-group v-model="form.direction">
            <el-radio value="发送">仅发送</el-radio>
            <el-radio value="接收">仅接收</el-radio>
            <el-radio value="双向">双向</el-radio>
          </el-radio-group>
        </el-form-item>
        <el-form-item v-if="form.id" label="状态">
          <el-radio-group v-model="form.state">
            <el-radio :value="1">启用</el-radio>
            <el-radio :value="0">禁用</el-radio>
          </el-radio-group>
        </el-form-item>
        <el-alert v-if="kind === 'mailbox' && !form.id" type="warning" :closable="false"
          title="新建的邮箱黑白名单规则会立即启用，请核对对象、模式和控制方向。" />
      </el-form>
      <template #footer>
        <el-button :disabled="busy" @click="visible = false">取消</el-button>
        <el-button type="primary" :loading="busy" @click="submit">确定</el-button>
      </template>
    </el-dialog>
  </section>
</template>

<script setup>
import {
  ElAlert, ElCard, ElForm, ElFormItem, ElInput, ElInputNumber,
  ElOption, ElPagination, ElRadio, ElRadioGroup, ElSelect, ElTabPane,
  ElTable, ElTableColumn, ElTabs
} from 'element-plus'
import { computed, onMounted, ref, watch } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import {
  domainRuleApi, externalPermissionApi, isolationRuleApi, ccRuleApi, mailboxRuleApi,
  domainApi, userGroupApi, emailAccountApi
} from '../api'
import { allPages } from '../utils/lists'
import { editRule, ruleRequests } from '../utils/rules'

const tabs = {
  domain: { title: '域名控制规则', api: domainRuleApi },
  external: { title: '域外发送权限', api: externalPermissionApi },
  isolation: { title: '用户组隔离规则', api: isolationRuleApi },
  cc: { title: '强制抄送规则', api: ccRuleApi },
  mailbox: { title: '邮箱账号黑白名单', api: mailboxRuleApi }
}
const groupFields = [{ label: '源用户组', key: 'sources' }, { label: '目标用户组', key: 'targets' }]
const kind = ref('domain')
const types = computed(() => kind.value === 'mailbox' ? ['全部邮箱', '邮箱账号', '域名'] : ['用户', '用户组', '全部用户'])
const groups = ref([])
const accounts = ref([])
const domains = ref([])
const rows = ref([])
const page = ref(1)
const total = ref(0)
const loading = ref(false)
const visible = ref(false)
const busy = ref(false)
const form = ref(editRule('domain'))

function options(type) {
  return type === '域名' ? domains.value : type === '用户组' ? groups.value : accounts.value
}

function objectName(row) {
  const type = row.监管对象类型 || row.应用对象类型
  if (type?.startsWith('全部')) return type
  const id = row.监管对象id ?? row.应用对象id
  const item = options(type).find(o => o.id === id)
  return item?.邮箱地址 || item?.组名 || item?.域名 || row.应用对象名称 || type + ' #' + id
}

let sequence = 0
async function load() {
  const request = ++sequence
  loading.value = true
  try {
    const result = await tabs[kind.value].api.getList({ page: page.value, page_size: 20 })
    if (request !== sequence) return
    total.value = result.total
    const last = Math.max(1, Math.ceil(total.value / 20))
    if (page.value > last) {
      page.value = last
      return load()
    }
    rows.value = result.data
  } catch {
    // 拦截器显示错误。
  } finally {
    if (request === sequence) loading.value = false
  }
}

function open(row) {
  form.value = editRule(kind.value, row)
  visible.value = true
}

async function submit() {
  if (busy.value) return
  let requests
  try {
    requests = ruleRequests(kind.value, form.value)
  } catch (error) {
    return ElMessage.warning(error.message)
  }
  const api = tabs[kind.value].api
  busy.value = true
  let created = 0
  try {
    if (form.value.id) await api.update(form.value.id, requests[0])
    else {
      for (const data of requests) {
        await api.create(data)
        created++
      }
      page.value = 1
    }
    visible.value = false
    ElMessage.success(form.value.id ? '更新成功' : '创建成功')
    await load()
  } catch {
    if (created) {
      visible.value = false
      ElMessage.warning(`已创建 ${created} 条，其余未完成，请核对列表后再添加。`)
      await load()
    }
  } finally {
    busy.value = false
  }
}

async function remove(row) {
  try {
    await ElMessageBox.confirm('确定要删除“' + (row.规则名称 || row.权限名称) + '”吗？', '确认删除', {
      type: 'warning', confirmButtonText: '确定', cancelButtonText: '取消'
    })
    await tabs[kind.value].api.delete(row.id)
    ElMessage.success('删除成功')
    await load()
  } catch {
    // 用户取消或请求失败。
  }
}

watch(kind, () => {
  rows.value = []
  total.value = 0
  page.value = 1
  load()
})
onMounted(() => {
  load()
  // 各下拉框独立加载，一个接口失败不影响其余选择器。
  Promise.allSettled([
    allPages(emailAccountApi.getList, { 是否启用: 1 }).then(data => { accounts.value = data }),
    allPages(userGroupApi.getList, { 状态: 1 }).then(data => { groups.value = data }),
    allPages(domainApi.getList).then(data => { domains.value = data })
  ])
})
</script>
