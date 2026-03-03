<template>
  <!--
    设置对话框组件
    需求 10.1: 提供设置界面用于配置应用程序选项
    需求 10.2: 允许用户配置 Docs_Directory 路径
    需求 10.3: 允许用户配置编辑器字体大小和字体系列
    需求 10.4: 允许用户配置自动保存间隔
    需求 10.8: 允许用户配置 VuePress_Dev_Server 的端口号
    需求 10.9: 允许用户配置 VuePress_Dev_Server 的启动命令
    需求 10.10: 提供包管理器选择选项
    需求 10.13: 在设置界面显示当前检测到的 Node.js 版本
    需求 10.14: 在设置界面显示当前可用的包管理器列表及其版本
  -->
  <n-modal
    :show="visible"
    preset="card"
    title="设置"
    :style="{ width: '800px', maxHeight: '90vh' }"
    :mask-closable="true"
    :closable="true"
    @update:show="handleClose"
    role="dialog"
    aria-label="应用设置"
  >
    <!-- 标签页导航 -->
    <n-tabs
      v-model:value="activeTab"
      class="settings-tabs"
      type="line"
      animated
      display-directive="show"
    >
      <!-- 通用设置标签页 -->
      <n-tab-pane name="general" tab="通用设置">
        <div class="tab-content">
          <n-scrollbar style="max-height: 60vh" :scrollbar-width="6">
            <n-space vertical :size="24" style="padding-right: 12px">
              <!-- ============================================================ -->
              <!-- 编辑器设置 -->
              <!-- ============================================================ -->
              <div class="settings-section">
                <div class="section-title">编辑器</div>

                <!-- 字体大小 -->
                <div class="setting-row">
                  <div class="setting-label">
                    <span>字体大小</span>
                    <span class="setting-hint">范围 10-30 像素</span>
                  </div>
                  <n-input-number
                    v-model:value="localConfig.editorFontSize"
                    :min="10"
                    :max="30"
                    :step="1"
                    size="small"
                    style="width: 120px"
                    @update:value="markDirty"
                />
              </div>

              <!-- 字体系列 -->
              <div class="setting-row">
                <div class="setting-label">
                  <span>字体系列</span>
                </div>
                <n-input
                  v-model:value="localConfig.editorFontFamily"
                  size="small"
                  placeholder="Consolas, 'Courier New', monospace"
                  style="width: 280px"
                  @update:value="markDirty"
                />
              </div>

              <!-- 自动保存 -->
              <div class="setting-row">
                <div class="setting-label">
                  <span>自动保存</span>
                  <span class="setting-hint">0 表示禁用，1-60 秒</span>
                </div>
                <n-input-number
                  v-model:value="localConfig.autoSaveInterval"
                  :min="0"
                  :max="60"
                  :step="5"
                  size="small"
                  style="width: 120px"
                  @update:value="markDirty"
                >
                  <template #suffix>秒</template>
                </n-input-number>
              </div>
            </div>

            <!-- ============================================================ -->
            <!-- 外观设置 -->
            <!-- ============================================================ -->
            <div class="settings-section">
              <div class="section-title">外观</div>

              <!-- 主题 -->
              <div class="setting-row">
                <div class="setting-label">
                  <span>主题模式</span>
                </div>
                <n-radio-group
                  v-model:value="localConfig.theme"
                  size="small"
                  @update:value="markDirty"
                >
                  <n-radio-button value="light">浅色</n-radio-button>
              <n-radio-button value="dark">深色</n-radio-button>
              <n-radio-button value="auto">跟随系统</n-radio-button>
            </n-radio-group>
          </div>
        </div>

        <!-- ============================================================ -->
        <!-- 预览设置 -->
        <!-- ============================================================ -->
        <div class="settings-section">
          <div class="section-title">预览服务器</div>

          <!-- 启动命令 -->
          <div class="setting-row">
            <div class="setting-label">
              <span>启动命令</span>
              <span class="setting-hint">npm/pnpm run 后面的命令</span>
            </div>
            <n-input
              v-model:value="localConfig.devServerCommand"
              size="small"
              placeholder="docs:dev"
              style="width: 200px"
              @update:value="markDirty"
            />
          </div>

          <!-- 端口 -->
          <div class="setting-row">
            <div class="setting-label">
              <span>端口号</span>
              <span class="setting-hint">0 表示自动检测</span>
            </div>
            <n-input-number
              v-model:value="localConfig.devServerPort"
              :min="0"
              :max="65535"
              :step="1"
              size="small"
              style="width: 120px"
              @update:value="markDirty"
            />
          </div>

          <!-- 包管理器选择 -->
          <div class="setting-row">
            <div class="setting-label">
              <span>包管理器</span>
              <span v-if="packageManagerWarning" class="setting-warning">
                {{ packageManagerWarning }}
              </span>
            </div>
            <n-radio-group
              v-model:value="localConfig.packageManager"
              size="small"
              @update:value="handlePackageManagerChange"
            >
              <n-radio-button value="npm">npm</n-radio-button>
              <n-radio-button value="pnpm">pnpm</n-radio-button>
            </n-radio-group>
          </div>
        </div>

        <!-- ============================================================ -->
        <!-- 环境信息（只读） -->
        <!-- ============================================================ -->
        <div class="settings-section">
          <div class="section-title">环境信息</div>

          <!-- Node.js 版本 -->
          <div class="setting-row">
            <div class="setting-label">
              <span>Node.js</span>
            </div>
            <span v-if="environmentStore.nodeInstalled" class="env-value">
              {{ environmentStore.nodeVersion || '已安装' }}
            </span>
            <span v-else class="env-value env-missing">未安装</span>
          </div>

          <!-- 已安装的包管理器 -->
          <div
            v-for="mgr in environmentStore.installedManagers"
            :key="mgr.name"
            class="setting-row"
          >
            <div class="setting-label">
              <span>{{ mgr.name }}</span>
            </div>
            <span class="env-value">v{{ mgr.version }}</span>
          </div>

          <!-- 没有包管理器时的提示 -->
          <div v-if="environmentStore.installedManagers.length === 0" class="setting-row">
            <div class="setting-label">
              <span>包管理器</span>
            </div>
            <span class="env-value env-missing">未检测到</span>
          </div>
        </div>

        <!-- 验证错误提示 -->
        <n-alert
          v-if="validationErrors.length > 0"
          type="error"
          title="配置验证失败"
          :bordered="false"
        >
          <ul class="error-list">
            <li v-for="(err, idx) in validationErrors" :key="idx">{{ err }}</li>
          </ul>
        </n-alert>
      </n-space>
    </n-scrollbar>
        </div>
      </n-tab-pane>

      <!-- 错误日志标签页 -->
      <n-tab-pane name="logs" tab="错误日志">
        <div class="tab-content">
          <n-scrollbar style="max-height: 60vh" :scrollbar-width="6">
            <n-space vertical :size="24" style="padding-right: 12px">
              <div class="settings-section">
                <div class="section-title">日志操作</div>

                <div class="setting-row">
                  <div class="setting-label">
                    <span>刷新日志</span>
                    <span class="setting-hint">手动重新读取最新日志内容</span>
                  </div>
                  <n-button size="small" @click="loadLogs" :loading="logsLoading" secondary>
                    <template #icon>
                      <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                        <path d="M21.5 2v6h-6M2.5 22v-6h6M2 11.5a10 10 0 0 1 18.8-4.3M22 12.5a10 10 0 0 1-18.8 4.2"/>
                      </svg>
                    </template>
                    刷新日志
                  </n-button>
                </div>

                <div class="setting-row">
                  <div class="setting-label">
                    <span>显示条数</span>
                    <span class="setting-hint">每次最多加载 10-500 条日志</span>
                  </div>
                  <n-input-number
                    v-model:value="maxLogLines"
                    :min="10"
                    :max="500"
                    :step="10"
                    size="small"
                    style="width: 150px"
                  >
                    <template #prefix>显示</template>
                    <template #suffix>条</template>
                  </n-input-number>
                </div>

                <div class="setting-row">
                  <div class="setting-label">
                    <span>日志目录</span>
                    <span class="setting-hint">打开系统日志文件夹进行排查</span>
                  </div>
                  <n-button size="small" @click="openLogFolder" secondary>
                    <template #icon>
                      <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                        <path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/>
                        <path d="M3 9h18"/>
                      </svg>
                    </template>
                    打开日志文件夹
                  </n-button>
                </div>
              </div>

              <div class="settings-section">
                <div class="section-title">日志内容</div>
                <div class="logs-content-wrapper">
                  <n-scrollbar style="max-height: 42vh" :scrollbar-width="6">
                    <div v-if="logsLoading" class="logs-loading">
                      <n-spin size="medium" />
                      <span>加载日志中...</span>
                    </div>
                    <div v-else-if="logs.length === 0" class="logs-empty">
                      <svg xmlns="http://www.w3.org/2000/svg" width="56" height="56" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
                        <path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/>
                        <polyline points="14 2 14 8 20 8"/>
                        <line x1="12" y1="18" x2="12" y2="12"/>
                        <line x1="9" y1="15" x2="15" y2="15"/>
                      </svg>
                      <p class="empty-title">暂无错误日志</p>
                      <p class="empty-hint">应用运行正常，没有记录到错误信息</p>
                    </div>
                    <div v-else class="logs-content">
                      <div
                        v-for="(log, idx) in logs"
                        :key="`${idx}-${log.slice(0, 48)}`"
                        class="log-entry"
                        :class="getLogClass(log)"
                      >
                        <div class="log-icon">
                          <svg v-if="log.includes('[error]')" xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                            <circle cx="12" cy="12" r="10"/>
                            <line x1="15" y1="9" x2="9" y2="15"/>
                            <line x1="9" y1="9" x2="15" y2="15"/>
                          </svg>
                          <svg v-else-if="log.includes('[warn]')" xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                            <path d="M10.29 3.86L1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0z"/>
                            <line x1="12" y1="9" x2="12" y2="13"/>
                            <line x1="12" y1="17" x2="12.01" y2="17"/>
                          </svg>
                          <svg v-else xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                            <circle cx="12" cy="12" r="10"/>
                            <path d="M12 16v-4"/>
                            <path d="M12 8h.01"/>
                          </svg>
                        </div>
                        <code class="log-text">{{ log }}</code>
                      </div>
                    </div>
                  </n-scrollbar>
                </div>
              </div>

              <div class="settings-section">
                <div class="section-title">日志文件位置</div>
                <div class="logs-paths">
                  <div class="path-item">
                    <code class="platform-tag">Windows</code>
                    <code class="path-code">%APPDATA%\tauri-knowledge-base\logs\</code>
                  </div>
                  <div class="path-item">
                    <code class="platform-tag">macOS</code>
                    <code class="path-code">~/Library/Application Support/tauri-knowledge-base/logs/</code>
                  </div>
                  <div class="path-item">
                    <code class="platform-tag">Linux</code>
                    <code class="path-code">~/.local/share/tauri-knowledge-base/logs/</code>
                  </div>
                </div>
              </div>
            </n-space>
          </n-scrollbar>
        </div>
      </n-tab-pane>
    </n-tabs>

    <!-- 底部操作按钮 -->
    <template #footer>
      <div v-if="activeTab === 'general'" class="dialog-footer">
        <n-button size="small" @click="handleReset" :loading="configStore.isLoading">
          恢复默认
        </n-button>
        <div class="footer-right">
          <n-button size="small" @click="handleClose(false)">取消</n-button>
          <n-button
            type="primary"
            size="small"
            :loading="configStore.isSaving"
            :disabled="!isDirty"
            @click="handleSave"
          >
            保存
          </n-button>
        </div>
      </div>
      <div v-else class="dialog-footer dialog-footer-placeholder" aria-hidden="true"></div>
    </template>
  </n-modal>
</template>

<script setup lang="ts">
  import { ref, watch } from 'vue'
  import {
    NModal,
    NSpace,
    NInput,
    NInputNumber,
    NRadioGroup,
    NRadioButton,
    NButton,
    NAlert,
    NScrollbar,
    NTabs,
    NTabPane,
    NSpin,
    useMessage,
  } from 'naive-ui'
  import { useConfigStore, type AppConfig } from '../stores/config'
  import { useEnvironmentStore } from '../stores/environment'
  import { useThemeStore } from '../stores/theme'
  import { ErrorLogService } from '../services/error-log'
  import { openPath } from '@tauri-apps/plugin-opener'

  // ============================================================
  // Props & Emits
  // ============================================================

  const props = defineProps<{
    /** 对话框是否可见 */
    visible: boolean
  }>()

  const emit = defineEmits<{
    /** 更新可见状态 */
    (e: 'update:visible', value: boolean): void
    /** 配置保存成功 */
    (e: 'saved'): void
  }>()

  // ============================================================
  // Store 实例
  // ============================================================

  const configStore = useConfigStore()
  const environmentStore = useEnvironmentStore()
  const themeStore = useThemeStore()
  const message = useMessage()

  // ============================================================
  // 本地状态（编辑中的配置副本）
  // ============================================================

  /** 当前激活的标签页 */
  const activeTab = ref<'general' | 'logs'>('general')

  /** 本地配置副本，用于编辑 */
  const localConfig = ref<AppConfig>({ ...configStore.config })

  /** 是否有未保存的修改 */
  const isDirty = ref(false)

  /** 验证错误列表 */
  const validationErrors = ref<string[]>([])

  /** 包管理器验证警告 */
  const packageManagerWarning = ref<string | null>(null)

  // ============================================================
  // 错误日志相关状态
  // ============================================================

  /** 日志列表 */
  const logs = ref<string[]>([])

  /** 日志加载中 */
  const logsLoading = ref(false)

  /** 最大日志行数 */
  const maxLogLines = ref(100)

  // ============================================================
  // 监听对话框打开，同步配置
  // ============================================================

  watch(
    () => props.visible,
    async (newVal) => {
      if (newVal) {
        // 对话框打开时，从 store 同步最新配置
        localConfig.value = { ...configStore.config }
        isDirty.value = false
        validationErrors.value = []
        packageManagerWarning.value = null
      }
    },
  )

  // ============================================================
  // 方法
  // ============================================================

  /** 标记为已修改 */
  const markDirty = () => {
    isDirty.value = true
    validationErrors.value = []
  }

  /**
   * 处理包管理器切换
   * 需求 10.11: 验证选择的包管理器是否已安装
   * 需求 10.12: 未安装时显示警告并提供安装指南
   */
  const handlePackageManagerChange = async (value: string) => {
    markDirty()
    packageManagerWarning.value = null

    // 检查选择的包管理器是否已安装
    const mgr = environmentStore.installedManagers.find((m) => m.name === value)
    if (!mgr || !mgr.installed) {
      packageManagerWarning.value = `${value} 未安装。请先运行 npm install -g ${value} 安装。`
    }
  }

  /**
   * 保存配置
   * 需求 10.6: 将所有配置保存到本地配置文件
   */
  const handleSave = async () => {
    // 先验证
    const validation = await configStore.validateConfig()
    if (!validation.isValid) {
      validationErrors.value = validation.errors
      return
    }

    // 更新 store 中的配置
    configStore.updateConfig(localConfig.value)

    // 保存到文件
    const success = await configStore.saveConfig()
    if (success) {
      // 同步主题设置到 themeStore
      if (localConfig.value.theme === 'light' || localConfig.value.theme === 'dark' || localConfig.value.theme === 'auto') {
        themeStore.setMode(localConfig.value.theme)
      }

      isDirty.value = false
      message.success('设置已保存')
      emit('saved')
      emit('update:visible', false)
    } else {
      message.error(configStore.error || '保存设置失败')
    }
  }

  /**
   * 恢复默认配置
   */
  const handleReset = async () => {
    const success = await configStore.resetConfig()
    if (success) {
      localConfig.value = { ...configStore.config }
      isDirty.value = false
      validationErrors.value = []
      packageManagerWarning.value = null
      message.success('已恢复默认设置')
    } else {
      message.error('恢复默认设置失败')
    }
  }

  /**
   * 关闭对话框
   */
  const handleClose = (show: boolean) => {
    if (!show) {
      emit('update:visible', false)
    }
  }

  // ============================================================
  // 错误日志相关方法
  // ============================================================

  /**
   * 加载错误日志
   */
  const loadLogs = async () => {
    logsLoading.value = true
    try {
      const result = await ErrorLogService.getRecentLogs(maxLogLines.value)
      logs.value = result
    } catch (err) {
      message.error('加载日志失败')
      console.error('加载日志失败:', err)
    } finally {
      logsLoading.value = false
    }
  }

  /**
   * 获取日志行的 CSS 类名
   */
  const getLogClass = (log: string): string => {
    if (log.includes('[error]')) return 'log-error'
    if (log.includes('[warn]')) return 'log-warn'
    if (log.includes('[info]')) return 'log-info'
    return ''
  }

  /**
   * 打开日志文件夹
   */
  const openLogFolder = async () => {
    try {
      // 从后端获取真实日志目录绝对路径，避免环境变量/波浪线展开失败
      const logDir = await ErrorLogService.getLogDirectory()
      await openPath(logDir)
    } catch (err) {
      message.error('打开日志文件夹失败')
      console.error('打开日志文件夹失败:', err)
    }
  }

  // 监听标签页切换，自动加载日志
  watch(activeTab, (newTab) => {
    if (newTab === 'logs' && logs.value.length === 0) {
      loadLogs()
    }
  })

  // 监听最大日志行数变化，自动重新加载
  watch(maxLogLines, () => {
    if (activeTab.value === 'logs') {
      loadLogs()
    }
  })
</script>

<style scoped>
  /* 设置分区 - 卡片式分组 */
  .settings-section {
    background-color: var(--panel-bg-elevated);
    border: 1px solid var(--border-color-light);
    border-radius: 8px;
    padding: 16px;
  }

  /* 分区标题 */
  .section-title {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-muted);
    text-transform: uppercase;
    letter-spacing: 0.5px;
    margin-bottom: 12px;
    padding-bottom: 8px;
    border-bottom: 1px solid var(--border-color-light);
  }

  /* 设置行 */
  .setting-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 8px 0;
    min-height: 40px;
  }

  /* 行之间的分隔线（除最后一行） */
  .setting-row + .setting-row {
    border-top: 1px solid var(--border-color-light);
  }

  /* 设置标签 */
  .setting-label {
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 13px;
    color: var(--text-primary);
    flex-shrink: 0;
    min-width: 100px;
  }

  /* 设置提示文字 */
  .setting-hint {
    font-size: 11px;
    color: var(--text-muted);
  }

  /* 包管理器警告 */
  .setting-warning {
    font-size: 11px;
    color: #d03050;
  }

  /* 环境信息值 */
  .env-value {
    font-size: 13px;
    color: var(--text-secondary);
    font-family: 'Consolas', 'Courier New', monospace;
    flex-shrink: 0;
  }

  .env-missing {
    color: var(--text-muted);
    font-style: italic;
  }

  /* 错误列表 */
  .error-list {
    margin: 0;
    padding-left: 16px;
    font-size: 12px;
  }

  .error-list li {
    margin-bottom: 4px;
  }

  /* 底部按钮区域 */
  .dialog-footer {
    display: flex;
    justify-content: space-between;
    align-items: center;
    min-height: 32px;
  }

  .footer-right {
    display: flex;
    gap: 8px;
  }

  .dialog-footer-placeholder {
    visibility: hidden;
    pointer-events: none;
  }

  /* 滚动条细化 */
  :deep(.n-scrollbar-rail) {
    width: 6px !important;
  }

  :deep(.n-scrollbar-rail__scrollbar) {
    width: 6px !important;
    border-radius: 3px;
  }

  /* 设置标签页切换动效：统一节奏，避免突兀 */
  .settings-tabs {
    --settings-tab-motion-duration: 220ms;
    --settings-tab-motion-ease: cubic-bezier(0.22, 0.61, 0.36, 1);
  }

  :deep(.settings-tabs .n-tabs-pane-wrapper) {
    transition: max-height var(--settings-tab-motion-duration) var(--settings-tab-motion-ease) !important;
  }

  :deep(.settings-tabs .n-tab-pane) {
    transition:
      color .3s var(--n-bezier),
      background-color .3s var(--n-bezier),
      opacity var(--settings-tab-motion-duration) var(--settings-tab-motion-ease) !important;
  }

  :deep(.settings-tabs .n-tab-pane.next-transition-leave-active),
  :deep(.settings-tabs .n-tab-pane.prev-transition-leave-active),
  :deep(.settings-tabs .n-tab-pane.next-transition-enter-active),
  :deep(.settings-tabs .n-tab-pane.prev-transition-enter-active) {
    transition:
      color .3s var(--n-bezier),
      background-color .3s var(--n-bezier),
      transform var(--settings-tab-motion-duration) var(--settings-tab-motion-ease),
      opacity var(--settings-tab-motion-duration) var(--settings-tab-motion-ease) !important;
  }

  /* ============================================================ */
  /* 错误日志样式 */
  /* ============================================================ */

  /* 标签页内容容器 - 固定高度防止跳动 */
  .tab-content {
    min-height: 60vh;
    display: flex;
    flex-direction: column;
  }

  .logs-content-wrapper {
    background-color: var(--panel-bg);
    border-radius: 8px;
    border: 1px solid var(--border-color-light);
    overflow: hidden;
  }

  .logs-content {
    font-family: 'Consolas', 'Monaco', 'Courier New', monospace;
    font-size: 12px;
    line-height: 1.6;
    padding: 12px;
  }

  .log-entry {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 10px 12px;
    border-radius: 6px;
    word-break: break-word;
    white-space: pre-wrap;
    transition: background-color 0.2s ease;
  }

  .log-entry + .log-entry {
    margin-top: 6px;
  }

  .log-entry:hover {
    background-color: rgba(128, 128, 128, 0.08);
  }

  .log-icon {
    flex-shrink: 0;
    margin-top: 2px;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .log-text {
    flex: 1;
    font-family: inherit;
    font-size: inherit;
    line-height: inherit;
  }

  .log-error {
    background-color: rgba(208, 48, 80, 0.08);
    border-left: 3px solid #d03050;
  }

  .log-error .log-icon {
    color: #d03050;
  }

  .log-warn {
    background-color: rgba(240, 160, 32, 0.08);
    border-left: 3px solid #f0a020;
  }

  .log-warn .log-icon {
    color: #f0a020;
  }

  .log-info {
    background-color: rgba(42, 148, 125, 0.08);
    border-left: 3px solid #2a947d;
  }

  .log-info .log-icon {
    color: #2a947d;
  }

  .logs-loading {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    min-height: 280px;
    padding: 48px 24px;
    color: var(--text-muted);
  }

  .logs-loading span {
    font-size: 13px;
  }

  .logs-empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    min-height: 280px;
    padding: 48px 24px;
    color: var(--text-muted);
  }

  .logs-empty svg {
    opacity: 0.45;
  }

  .empty-title {
    margin: 0;
    font-size: 15px;
    font-weight: 500;
    color: var(--text-primary);
  }

  .empty-hint {
    margin: 0;
    font-size: 13px;
    color: var(--text-secondary);
  }

  .logs-paths {
    display: flex;
    flex-direction: column;
  }

  .path-item {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 0;
    flex-wrap: wrap;
  }

  .path-item + .path-item {
    border-top: 1px solid var(--border-color-light);
  }

  .platform-tag {
    min-width: 72px;
    text-align: center;
    padding: 2px 8px;
    background-color: var(--panel-bg);
    border: 1px solid var(--border-color-light);
    border-radius: 4px;
    font-size: 12px;
    color: var(--text-secondary);
  }

  .path-code {
    flex: 1;
    min-width: 280px;
    padding: 4px 8px;
    border-radius: 4px;
    background-color: var(--panel-bg);
    border: 1px solid var(--border-color-light);
    font-size: 12px;
    color: var(--text-primary);
    word-break: break-all;
  }

  @media (max-width: 640px) {
    .path-item {
      align-items: flex-start;
      flex-direction: column;
      gap: 6px;
    }

    .path-code {
      width: 100%;
      min-width: auto;
    }
  }
</style>
