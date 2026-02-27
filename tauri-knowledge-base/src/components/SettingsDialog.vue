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
    :style="{ width: '560px', maxHeight: '80vh' }"
    :mask-closable="true"
    :closable="true"
    @update:show="handleClose"
    role="dialog"
    aria-label="应用设置"
  >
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

    <!-- 底部操作按钮 -->
    <template #footer>
      <div class="dialog-footer">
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
    useMessage,
  } from 'naive-ui'
  import { useConfigStore, type AppConfig } from '../stores/config'
  import { useEnvironmentStore } from '../stores/environment'
  import { useThemeStore } from '../stores/theme'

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

  /** 本地配置副本，用于编辑 */
  const localConfig = ref<AppConfig>({ ...configStore.config })

  /** 是否有未保存的修改 */
  const isDirty = ref(false)

  /** 验证错误列表 */
  const validationErrors = ref<string[]>([])

  /** 包管理器验证警告 */
  const packageManagerWarning = ref<string | null>(null)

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
  }

  .footer-right {
    display: flex;
    gap: 8px;
  }

  /* 滚动条细化 */
  :deep(.n-scrollbar-rail) {
    width: 6px !important;
  }

  :deep(.n-scrollbar-rail__scrollbar) {
    width: 6px !important;
    border-radius: 3px;
  }
</style>
