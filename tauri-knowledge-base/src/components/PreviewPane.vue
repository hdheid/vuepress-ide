<script setup lang="ts">
  /**
   * PreviewPane 组件
   * 嵌入 VuePress 开发服务器的实时预览窗格
   *
   * 需求 3.3: 在 Preview_Pane 中使用 WebView 嵌入 VuePress 开发服务器 URL
   * 需求 3.5: VuePress_Dev_Server 启动失败时显示错误信息
   * 需求 3.7: 显示 VuePress_Dev_Server 的启动状态
   * 需求 13.5: 服务器启动成功后在 Preview_Pane 中加载 URL
   * 需求 13.7: 服务器崩溃时显示错误信息并提供重启选项
   */
  import { ref, computed, watch, nextTick, onMounted, onBeforeUnmount } from 'vue'
  import { NButton, NSpin, NAlert, NTooltip } from 'naive-ui'
  import { usePreviewStore } from '../stores/preview'
  import { useProjectStore } from '../stores/project'

  // ============================================================
  // Store 实例
  // ============================================================

  const previewStore = usePreviewStore()
  const projectStore = useProjectStore()

  // ============================================================
  // Props & Emits
  // ============================================================

  const props = defineProps<{
    /** 是否在项目打开时自动启动预览服务器 */
    autoStart?: boolean
  }>()

  // ============================================================
  // 状态
  // ============================================================

  /** iframe 引用 */
  const iframeRef = ref<HTMLIFrameElement | null>(null)

  /** iframe 是否已加载完成 */
  const iframeLoaded = ref(false)

  /** 是否显示日志面板 */
  const showLogs = ref(false)

  // ============================================================
  // 计算属性
  // ============================================================

  /** 服务器状态文本 */
  const statusText = computed(() => {
    switch (previewStore.serverState) {
      case 'starting':
        return '正在启动 VuePress 开发服务器...'
      case 'running':
        return `运行中 - ${previewStore.previewUrl || previewStore.serverUrl || ''}`
      case 'error':
        return '服务器出错'
      case 'stopped':
      default:
        return '服务器已停止'
    }
  })

  /** 状态指示器颜色 */
  const statusColor = computed(() => {
    switch (previewStore.serverState) {
      case 'running':
        return '#52c41a'
      case 'starting':
        return '#faad14'
      case 'error':
        return '#ff4d4f'
      default:
        return '#999'
    }
  })

  /** 最近的日志（最多显示 100 条） */
  const recentLogs = computed(() => {
    return previewStore.logs.slice(-100)
  })

  // ============================================================
  // 方法
  // ============================================================

  /**
   * 启动预览服务器
   * 需求 3.2: 自动启动 VuePress_Dev_Server
   */
  const handleStart = async () => {
    if (!projectStore.projectPath) return
    await previewStore.startServer(projectStore.projectPath)
  }

  /**
   * 停止预览服务器
   * 需求 3.6: 停止 VuePress_Dev_Server
   */
  const handleStop = async () => {
    await previewStore.stopServer()
    iframeLoaded.value = false
  }

  /**
   * 重启预览服务器
   * 需求 13.9: 支持手动重启
   */
  const handleRestart = async () => {
    iframeLoaded.value = false
    await previewStore.restartServer()
  }

  /**
   * 刷新 iframe 内容
   */
  const handleRefresh = () => {
    if (iframeRef.value && previewStore.previewUrl) {
      iframeRef.value.src = previewStore.previewUrl
      iframeLoaded.value = false
    }
  }

  /**
   * iframe 加载完成回调
   */
  const handleIframeLoad = () => {
    iframeLoaded.value = true
  }

  /**
   * 切换日志面板显示
   */
  const toggleLogs = () => {
    showLogs.value = !showLogs.value
  }

  // ============================================================
  // 监听器
  // ============================================================

  /**
   * 监听预览 URL 变化（包括 serverUrl 和 currentPreviewPath 的变化），自动加载预览
   * 使用 immediate: true 确保 iframe 首次挂载时也能加载 URL
   * 需求 13.5: 服务器启动成功后在 Preview_Pane 中加载 URL
   */
  watch(
    () => previewStore.previewUrl,
    async (newUrl) => {
      if (!newUrl) return
      // 等待下一个 tick，确保 iframe DOM 元素已渲染
      await nextTick()
      if (iframeRef.value) {
        iframeLoaded.value = false
        iframeRef.value.src = newUrl
      }
    },
    { immediate: true }
  )

  /**
   * 监听项目路径变化，实现项目切换时的服务器切换
   * 需求 13.10: 切换项目时停止当前服务器并启动新的服务器
   */
  watch(
    () => projectStore.projectPath,
    async (newPath, oldPath) => {
      if (!newPath || newPath === oldPath) return

      // 如果有运行中的服务器，先停止
      if (previewStore.isRunning || previewStore.isStarting) {
        await previewStore.stopServer()
        iframeLoaded.value = false
      }

      // 如果启用了自动启动，则为新项目启动服务器
      if (props.autoStart) {
        // 等待一小段时间确保旧服务器端口释放
        await new Promise((resolve) => setTimeout(resolve, 300))
        await previewStore.startServer(newPath)
      }
    }
  )

  // ============================================================
  // 生命周期
  // ============================================================

  onMounted(async () => {
    // 设置事件监听
    await previewStore.setupListeners()

    // 需求 3.2: 自动启动逻辑
    // 如果启用了自动启动且有项目路径，自动启动服务器
    if (props.autoStart && projectStore.projectPath && previewStore.isStopped) {
      await previewStore.startServer(projectStore.projectPath)
    }
  })

  onBeforeUnmount(async () => {
    // 清理事件监听
    await previewStore.cleanupListeners()
    // 需求 3.6: 应用关闭时自动停止服务器
    // 组件卸载时停止服务器（如切换到欢迎界面）
    if (previewStore.isRunning || previewStore.isStarting) {
      await previewStore.stopServer()
    }
  })
</script>

<template>
  <div class="preview-pane">
    <!-- 预览工具栏 -->
    <div class="preview-toolbar">
      <div class="preview-toolbar-left">
        <!-- 状态指示器 -->
        <span class="status-dot" :style="{ backgroundColor: statusColor }" />
        <span class="status-text">{{ statusText }}</span>
      </div>

      <div class="preview-toolbar-right">
        <!-- 刷新按钮 -->
        <n-tooltip trigger="hover" :delay="500">
          <template #trigger>
            <button
              class="preview-action-btn"
              :disabled="!previewStore.isRunning"
              @click="handleRefresh"
            >
              <!-- 刷新图标 -->
              <svg
                xmlns="http://www.w3.org/2000/svg"
                width="14"
                height="14"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
                stroke-linejoin="round"
              >
                <polyline points="23 4 23 10 17 10" />
                <path d="M20.49 15a9 9 0 1 1-2.13-9.36L23 10" />
              </svg>
            </button>
          </template>
          刷新预览
        </n-tooltip>

        <!-- 日志按钮 -->
        <n-tooltip trigger="hover" :delay="500">
          <template #trigger>
            <button
              class="preview-action-btn"
              :class="{ active: showLogs }"
              @click="toggleLogs"
            >
              <!-- 终端图标 -->
              <svg
                xmlns="http://www.w3.org/2000/svg"
                width="14"
                height="14"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
                stroke-linejoin="round"
              >
                <polyline points="4 17 10 11 4 5" />
                <line x1="12" y1="19" x2="20" y2="19" />
              </svg>
            </button>
          </template>
          {{ showLogs ? '隐藏日志' : '显示日志' }}
        </n-tooltip>

        <!-- 启动/停止/重启按钮 -->
        <template v-if="previewStore.isStopped || previewStore.isError">
          <n-button
            size="tiny"
            type="primary"
            :loading="previewStore.isOperating"
            @click="handleStart"
          >
            启动
          </n-button>
        </template>
        <template v-else>
          <n-button
            size="tiny"
            quaternary
            :loading="previewStore.isOperating"
            @click="handleRestart"
          >
            重启
          </n-button>
          <n-button
            size="tiny"
            quaternary
            type="error"
            :disabled="previewStore.isOperating"
            @click="handleStop"
          >
            停止
          </n-button>
        </template>
      </div>
    </div>

    <!-- 预览内容区域 -->
    <div class="preview-content">
      <!-- 已停止状态：显示启动提示 -->
      <div v-if="previewStore.isStopped" class="preview-placeholder">
        <div class="placeholder-icon">
          <!-- 浏览器图标 -->
          <svg
            xmlns="http://www.w3.org/2000/svg"
            width="48"
            height="48"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.5"
            stroke-linecap="round"
            stroke-linejoin="round"
          >
            <rect x="2" y="3" width="20" height="14" rx="2" ry="2" />
            <line x1="8" y1="21" x2="16" y2="21" />
            <line x1="12" y1="17" x2="12" y2="21" />
          </svg>
        </div>
        <p class="placeholder-text">点击"启动"按钮开始预览</p>
        <n-button type="primary" @click="handleStart" :loading="previewStore.isOperating">
          启动预览服务器
        </n-button>
      </div>

      <!-- 启动中状态：显示加载动画 -->
      <div v-else-if="previewStore.isStarting" class="preview-placeholder">
        <n-spin size="large" />
        <p class="placeholder-text">正在启动 VuePress 开发服务器...</p>
        <p class="placeholder-hint">首次启动可能需要较长时间</p>
      </div>

      <!-- 错误状态：显示错误信息和重试选项 -->
      <!-- 需求 3.5: 启动失败时显示错误信息 -->
      <!-- 需求 13.7: 崩溃时显示错误信息并提供重启选项 -->
      <div v-else-if="previewStore.isError" class="preview-placeholder">
        <n-alert type="error" title="服务器出错" style="max-width: 400px">
          <p>{{ previewStore.error || '开发服务器异常退出' }}</p>
        </n-alert>
        <div class="error-actions">
          <n-button type="primary" @click="handleRestart" :loading="previewStore.isOperating">
            重新启动
          </n-button>
          <n-button quaternary @click="toggleLogs">
            查看日志
          </n-button>
        </div>
      </div>

      <!-- 运行中状态：显示 iframe 预览 -->
      <!-- 需求 3.3: 使用 WebView 嵌入 VuePress 开发服务器 URL -->
      <template v-else-if="previewStore.isRunning && previewStore.previewUrl">
        <!-- iframe 加载中的遮罩 -->
        <div v-if="!iframeLoaded" class="iframe-loading-overlay">
          <n-spin size="medium" />
          <p>正在加载预览页面...</p>
        </div>
        <iframe
          ref="iframeRef"
          class="preview-iframe"
          title="VuePress 实时预览"
          sandbox="allow-scripts allow-same-origin allow-forms allow-popups"
          @load="handleIframeLoad"
        />
      </template>

      <!-- 日志面板 -->
      <div v-if="showLogs" class="logs-panel">
        <div class="logs-header">
          <span>服务器日志</span>
          <div class="logs-actions">
            <button class="preview-action-btn" @click="previewStore.clearLogs" title="清除日志">
              <!-- 清除图标 -->
              <svg
                xmlns="http://www.w3.org/2000/svg"
                width="14"
                height="14"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
                stroke-linejoin="round"
              >
                <polyline points="3 6 5 6 21 6" />
                <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2" />
              </svg>
            </button>
            <button class="preview-action-btn" @click="showLogs = false" title="关闭日志">
              <!-- 关闭图标 -->
              <svg
                xmlns="http://www.w3.org/2000/svg"
                width="14"
                height="14"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
                stroke-linejoin="round"
              >
                <line x1="18" y1="6" x2="6" y2="18" />
                <line x1="6" y1="6" x2="18" y2="18" />
              </svg>
            </button>
          </div>
        </div>
        <div class="logs-content">
          <div
            v-for="(log, index) in recentLogs"
            :key="index"
            class="log-entry"
            :class="{ 'log-stderr': log.source === 'stderr' }"
          >
            <span class="log-time">{{ new Date(log.timestamp).toLocaleTimeString() }}</span>
            <span class="log-message">{{ log.message }}</span>
          </div>
          <div v-if="recentLogs.length === 0" class="logs-empty">
            暂无日志
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
  .preview-pane {
    display: flex;
    flex-direction: column;
    flex: 1;
    overflow: hidden;
    min-width: 0;
  }

  /* 预览工具栏 */
  .preview-toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 32px;
    padding: 0 8px;
    background-color: #f3f3f3;
    border-bottom: 1px solid #e0e0e0;
    font-size: 12px;
    user-select: none;
    flex-shrink: 0;
  }

  .preview-toolbar-left {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    overflow: hidden;
  }

  .preview-toolbar-right {
    display: flex;
    align-items: center;
    gap: 4px;
    flex-shrink: 0;
  }

  /* 状态指示圆点 */
  .status-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    flex-shrink: 0;
  }

  .status-text {
    color: #666;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  /* 操作按钮 */
  .preview-action-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 26px;
    height: 22px;
    border: none;
    border-radius: 4px;
    background: transparent;
    color: #616161;
    cursor: pointer;
    transition: background-color 0.15s, color 0.15s;
  }

  .preview-action-btn:hover:not(:disabled) {
    background-color: rgba(0, 0, 0, 0.08);
    color: #333;
  }

  .preview-action-btn:disabled {
    opacity: 0.35;
    cursor: default;
  }

  .preview-action-btn.active {
    background-color: rgba(0, 0, 0, 0.1);
    color: #1890ff;
  }

  /* 预览内容区域 */
  .preview-content {
    flex: 1;
    position: relative;
    overflow: hidden;
    display: flex;
    flex-direction: column;
  }

  /* 占位符（停止/启动中/错误状态） */
  .preview-placeholder {
    flex: 1;
    display: flex;
    flex-direction: column;
    justify-content: center;
    align-items: center;
    gap: 16px;
    padding: 2rem;
    color: #999;
  }

  .placeholder-icon {
    color: #ccc;
  }

  .placeholder-text {
    font-size: 14px;
    color: #666;
    margin: 0;
  }

  .placeholder-hint {
    font-size: 12px;
    color: #999;
    margin: 0;
  }

  /* 错误状态操作按钮 */
  .error-actions {
    display: flex;
    gap: 8px;
    margin-top: 8px;
  }

  /* iframe 预览 */
  .preview-iframe {
    flex: 1;
    width: 100%;
    border: none;
    background-color: #fff;
  }

  /* iframe 加载遮罩 */
  .iframe-loading-overlay {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    bottom: 0;
    display: flex;
    flex-direction: column;
    justify-content: center;
    align-items: center;
    gap: 12px;
    background-color: rgba(255, 255, 255, 0.9);
    z-index: 10;
    color: #666;
    font-size: 13px;
  }

  /* 日志面板 */
  .logs-panel {
    position: absolute;
    bottom: 0;
    left: 0;
    right: 0;
    height: 200px;
    display: flex;
    flex-direction: column;
    background-color: #1e1e1e;
    border-top: 1px solid #333;
    z-index: 20;
  }

  .logs-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 28px;
    padding: 0 8px;
    background-color: #252526;
    color: #ccc;
    font-size: 12px;
    flex-shrink: 0;
  }

  .logs-actions {
    display: flex;
    gap: 2px;
  }

  .logs-header .preview-action-btn {
    color: #aaa;
  }

  .logs-header .preview-action-btn:hover {
    background-color: rgba(255, 255, 255, 0.1);
    color: #e0e0e0;
  }

  .logs-content {
    flex: 1;
    overflow-y: auto;
    padding: 4px 8px;
    font-family: 'Cascadia Code', 'Fira Code', 'Consolas', monospace;
    font-size: 12px;
    line-height: 1.6;
  }

  .log-entry {
    display: flex;
    gap: 8px;
    color: #d4d4d4;
  }

  .log-entry.log-stderr {
    color: #f48771;
  }

  .log-time {
    color: #6a9955;
    flex-shrink: 0;
  }

  .log-message {
    white-space: pre-wrap;
    word-break: break-all;
  }

  .logs-empty {
    color: #666;
    text-align: center;
    padding: 16px;
  }

  /* 深色模式适配 */
  @media (prefers-color-scheme: dark) {
    .preview-toolbar {
      background-color: #252526;
      border-bottom-color: #3c3c3c;
    }

    .status-text {
      color: #aaa;
    }

    .preview-action-btn {
      color: #aaa;
    }

    .preview-action-btn:hover:not(:disabled) {
      background-color: rgba(255, 255, 255, 0.1);
      color: #e0e0e0;
    }

    .preview-action-btn.active {
      background-color: rgba(255, 255, 255, 0.15);
      color: #4fc3f7;
    }

    .preview-placeholder {
      color: #666;
    }

    .placeholder-icon {
      color: #555;
    }

    .placeholder-text {
      color: #aaa;
    }

    .placeholder-hint {
      color: #666;
    }

    .preview-iframe {
      background-color: #1e1e1e;
    }

    .iframe-loading-overlay {
      background-color: rgba(30, 30, 30, 0.9);
      color: #aaa;
    }
  }
</style>
