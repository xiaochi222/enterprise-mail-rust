import { defineConfig, loadEnv } from 'vite'
import vue from '@vitejs/plugin-vue'

export default defineConfig(({ mode }) => {
  // 代理地址只在开发服务器上使用，部署的静态文件始终请求同源路径。
  const { MAIL_API_TARGET = 'http://127.0.0.1:24183' } = loadEnv(mode, process.cwd(), 'MAIL_')
  const upstream = { target: MAIL_API_TARGET, changeOrigin: true, timeout: 3600000 }
  const proxy = { '/api': upstream, '/uploads': upstream }
  return {
    plugins: [vue()],
    server: { host: '127.0.0.1', port: 25173, strictPort: true, proxy },
    preview: { host: '127.0.0.1', port: 24174, strictPort: true, proxy },
    build: {
      rollupOptions: {
        output: {
          manualChunks(id) {
            if (!id.includes('node_modules/')) return
            // 业务视图和专用组件由其动态 import 自动拆分，避免手动拆分跨组件依赖。
            if (id.includes('/@vue/') || id.includes('/vue/') || id.includes('/vue-router/')) return 'vue'
          }
        }
      }
    }
  }
})
