<template>
  <div class="dashboard">
    <div v-if="deployment" class="deployment" role="status">
      <strong>{{ modeLabel }}</strong>
      <span>{{ deployment.mail_engine === 'stalwart' ? 'Stalwart · Rust' : 'Postfix + Dovecot' }}</span>
      <span>PostgreSQL</span>
      <template v-if="scan.enabled">
        <span :class="{ alert: !scan.running }">{{ scan.running ? 'ClamAV 在线' : 'ClamAV 无响应' }}</span>
        <span :class="{ alert: !scan.rspamd_running }">
          {{ scan.rspamd_running == null ? 'Rspamd 状态未知' : scan.rspamd_running ? 'Rspamd 在线' : 'Rspamd 无响应' }}
        </span>
        <span v-if="scan.ready === false" class="alert">收信可能延迟，请检查扫描服务</span>
      </template>
      <span v-else>{{ scan.message }}</span>
    </div>
    <div v-else-if="scanError" class="deployment" role="status">
      <span class="alert">暂时无法读取部署和扫描状态，请刷新页面重试</span>
    </div>
    <!-- 统计卡片 -->
    <el-row :gutter="20">
      <el-col :xs="24" :sm="8">
        <el-card class="stat-card">
          <div class="stat-icon" style="background-color: #409EFF">
            <el-icon :size="40"><User /></el-icon>
          </div>
          <div class="stat-content">
            <div class="stat-title">用户总数</div>
            <div class="stat-value">{{ stats.用户总数 || 0 }}</div>
          </div>
        </el-card>
      </el-col>

      <el-col :xs="24" :sm="8">
        <el-card class="stat-card">
          <div class="stat-icon" style="background-color: #67C23A">
            <el-icon :size="40"><Message /></el-icon>
          </div>
          <div class="stat-content">
            <div class="stat-title">今日邮件</div>
            <div class="stat-value">{{ stats.今日邮件总数 || 0 }}</div>
          </div>
        </el-card>
      </el-col>

      <el-col :xs="24" :sm="8">
        <el-card class="stat-card" :class="{ clickable: canReview }" :role="canReview ? 'link' : undefined"
          :tabindex="canReview ? 0 : undefined" @click="openReview" @keyup.enter="openReview">
          <div class="stat-icon" style="background-color: #E6A23C">
            <el-icon :size="40"><Clock /></el-icon>
          </div>
          <div class="stat-content">
            <div class="stat-title">待审核邮件</div>
            <div class="stat-value">{{ stats.待审核邮件数 || 0 }}</div>
          </div>
        </el-card>
      </el-col>

    </el-row>

    <!-- 今日邮件统计 -->
    <el-row :gutter="20" style="margin-top: 20px">
      <el-col :xs="24" :sm="12">
        <el-card>
          <template #header>
            <div class="card-header">
              <span>今日邮件统计</span>
            </div>
          </template>
          <div class="mail-stats">
            <div class="stat-item">
              <div class="label">发送</div>
              <div class="value sent">{{ stats.今日发送 || 0 }}</div>
            </div>
            <div class="stat-item">
              <div class="label">接收</div>
              <div class="value received">{{ stats.今日接收 || 0 }}</div>
            </div>
          </div>
        </el-card>
      </el-col>

      <el-col :xs="24" :sm="12">
        <el-card>
          <template #header>
            <div class="card-header">
              <span>规则统计</span>
            </div>
          </template>
          <div class="rule-stats">
            <el-row :gutter="10">
              <el-col :span="12">
                <div class="rule-item">
                  <div class="label">敏感词</div>
                  <div class="value">{{ stats.启用敏感词数 || 0 }}</div>
                </div>
              </el-col>
              <el-col :span="12">
                <div class="rule-item">
                  <div class="label">审核规则</div>
                  <div class="value">{{ stats.启用审核规则数 || 0 }}</div>
                </div>
              </el-col>
            </el-row>
          </div>
        </el-card>
      </el-col>

    </el-row>

    <el-card class="activity">
      <template #header>
        <div class="card-header">
          <span>近 7 天邮件量</span>
          <router-link v-if="canReadMail" to="/mail-records">查看收发记录</router-link>
        </div>
      </template>
      <div v-if="daily.length" class="plot">
        <button v-for="day in daily" :key="day.date" type="button"
          :class="{ selected: day.date === selectedDay.date }"
          :aria-label="`${day.date}，共 ${day.total} 封，发送 ${day.sent} 封，接收 ${day.received} 封`"
          :aria-pressed="day.date === selectedDay.date" @click="selection = day.date"
          @focus="selection = day.date" @mouseenter="selection = day.date">
          <span class="column">
            <span class="amount">{{ day.total }}</span>
            <i :style="{ height: 76 * day.sent / maximum + '%' }" class="outgoing" />
            <i :style="{ height: 76 * day.received / maximum + '%' }" class="incoming" />
          </span>
          <span class="day">{{ day.label }}</span>
        </button>
      </div>
      <div v-if="selectedDay" class="legend" aria-live="polite">
        <span>{{ selectedDay.date }}</span>
        <span><i class="outgoing" />发送 {{ selectedDay.sent }}</span>
        <span><i class="incoming" />接收 {{ selectedDay.received }}</span>
      </div>
      <div v-if="chartError" class="chart-error" role="status">
        {{ daily.length ? '更新失败，当前显示上次的数据' : '暂时无法加载每日统计' }}
        <el-button link type="primary" @click="loadDaily">重试</el-button>
      </div>
      <p v-else-if="!daily.length">正在读取邮件统计…</p>
    </el-card>
  </div>
</template>

<script setup>
import {
  ElCard, ElRow, ElCol
} from 'element-plus'
import { ref, onMounted, onUnmounted, computed } from 'vue'
import { useRouter } from 'vue-router'
import { User, Message, Clock } from '@element-plus/icons-vue'
import { statsApi } from '../api'
import { recentActivity } from '../utils/activity'
import { currentUser } from '../session'
import { canAccess } from '../utils/access'

const router = useRouter()
const stats = ref({})
const scan = ref({})
const scanError = ref(false)
const deployment = computed(() => scan.value.deployment)
const modeLabel = computed(() => ({ public: '公网邮件', lan: '离线局域网', local: '本机部署' })[deployment.value?.mode])
const canReview = computed(() => canAccess(currentUser.value, { permission: '待审核邮件' }))
const openReview = () => { if (canReview.value) router.push('/pending-emails') }

const canReadMail = computed(() => canAccess(currentUser.value, { permission: '邮件收发记录' }))
const daily = ref([])
const selection = ref('')
const selectedDay = computed(() => daily.value.find(d => d.date === selection.value) || daily.value.at(-1))
const maximum = computed(() => Math.max(1, ...daily.value.map(d => d.sent + d.received)))
const chartError = ref(false)

async function loadDaily() {
  try {
    const { data } = await statsApi.getDailyStats(7)
    daily.value = recentActivity(data)
    chartError.value = false
  } catch {
    chartError.value = true
  }
}

async function loadStats() {
  loadDaily()
  statsApi.getDeployment().then(({ data }) => {
    scan.value = data ?? {}
    scanError.value = !data?.deployment
  }).catch(() => {
    scan.value = {}
    scanError.value = true
  })
  try {
    const res = await statsApi.getStats()
    stats.value = res.data
  } catch {
    // 保留上一次成功请求的数据。
  }
}
let timer
onMounted(() => {
  loadStats()
  timer = window.setInterval(loadStats, 60000)
})
onUnmounted(() => clearInterval(timer))
</script>

<style scoped>
.dashboard {
  padding: 20px;
}

.deployment {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px 14px;
  margin: 0 0 14px;
  font-size: 13px;
  color: #546478;
}
.deployment strong { font-weight: 600; color: #22354b; }
.deployment .alert { color: #b42318; font-weight: 600; }
.dashboard > .el-row { row-gap: 16px; }
.stat-card :deep(.el-card__body) { display: flex; align-items: center; }
.clickable { cursor: pointer; transition: box-shadow .2s; }
.clickable:hover { box-shadow: 0 4px 14px #1734511a; }
.stat-icon {
  width: 58px;
  height: 58px;
  border-radius: 16px;
  display: grid;
  place-items: center;
  color: white;
  margin-right: 16px;
}
.stat-icon .el-icon { font-size: 30px !important; }
.stat-content {
  flex: 1;
}

.stat-title {
  font-size: 14px;
  color: #909399;
  margin-bottom: 10px;
}

.stat-value {
  font-size: 28px;
  font-weight: bold;
  color: #303133;
}

.card-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  font-weight: bold;
}

.mail-stats {
  display: flex;
  justify-content: space-around;
  padding: 20px 0;
}

.mail-stats .stat-item {
  text-align: center;
}

.mail-stats .label {
  font-size: 14px;
  color: #909399;
  margin-bottom: 10px;
}

.mail-stats .value {
  font-size: 32px;
  font-weight: bold;
}

.mail-stats .value.sent {
  color: #67C23A;
}

.mail-stats .value.received {
  color: #409EFF;
}

.rule-stats {
  padding: 20px 0;
}

.rule-item {
  text-align: center;
  padding: 10px;
  border: 1px solid #EBEEF5;
  border-radius: 4px;
}

.rule-item .label {
  font-size: 12px;
  color: #909399;
  margin-bottom: 8px;
}

.rule-item .value {
  font-size: 24px;
  font-weight: bold;
  color: #303133;
}
.activity { margin-top: 20px; }
.card-header a { font-weight: 500; font-size: 14px; text-decoration: none; color: var(--el-color-primary); }
.card-header a:hover { text-decoration: underline; }
.plot { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); }
.plot button {
  color: #657189;
  padding: 0;
  border: none;
  border-radius: 6px;
  background: transparent;
  cursor: pointer;
  font-size: 13px;
}
.plot button.selected { background: #f0f6ff; color: #2457ae; }
.column { display: flex; height: 138px; flex-direction: column; align-items: center; justify-content: flex-end; border-bottom: 1px solid #dbe3ef; }
.amount { font-weight: 600; margin-bottom: 5px; }
.column i { width: min(42%, 38px); }
.outgoing { background: #58b83f; }
.incoming { background: #3d8efa; }
.day { display: block; padding: 8px 0; }
.legend { display: flex; justify-content: center; align-items: center; flex-wrap: wrap; gap: 8px 22px; font-size: 13px; color: #526279; margin-top: 14px; }
.legend i { width: 9px; height: 9px; border-radius: 2px; display: inline-block; margin-right: 6px; }
.chart-error { font-size: 14px; color: #745514; text-align: center; }
@media (max-width: 640px) {
  .plot button { font-size: 11px; }
  .legend { gap: 8px 12px; }
  .column { height: 114px; }
}
</style>
