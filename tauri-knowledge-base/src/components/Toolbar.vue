<template>
  <!--
    工具栏组件
    需求 8.2: 工具栏显示在应用程序顶部并包含常用操作按钮
    需求 8.3: 鼠标悬停在按钮上时显示工具提示
    需求 6.1: 保存所有已修改的文件到磁盘
    需求 6.2: 暂存所有更改并创建 Git 提交
    需求 6.3: 提示用户输入提交消息
    需求 6.4: 将本地提交推送到远程仓库
    需求 6.6: 显示当前 Git 状态（分支名称、未提交更改数量）
  -->
  <div class="toolbar" role="toolbar" aria-label="主工具栏">
    <!-- 左侧：项目名称 -->
    <div class="toolbar-left">
      <span class="project-name" :title="projectStore.projectPath">
        {{ projectStore.projectName }}
      </span>
    </div>

    <!-- 中间：Git 状态信息 -->
    <div class="toolbar-center">
      <template v-if="gitStore.isRepo">
        <!-- 分支名称 -->
        <n-tooltip trigger="hover" :delay="500">
          <template #trigger>
            <div class="git-info">
              <!-- Git 分支图标 -->
              <svg
                class="icon"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
                stroke-linejoin="round"
                aria-hidden="true"
              >
                <line x1="6" y1="3" x2="6" y2="15" />
                <circle cx="18" cy="6" r="3" />
                <circle cx="6" cy="18" r="3" />
                <path d="M18 9a9 9 0 0 1-9 9" />
              </svg>
              <span class="branch-name">{{ gitStore.branch }}</span>
            </div>
          </template>
          当前分支: {{ gitStore.branch }}
        </n-tooltip>

        <!-- 变更数量徽标 -->
        <n-tooltip v-if="gitStore.hasChanges" trigger="hover" :delay="500">
          <template #trigger>
            <div class="git-info changes-badge">
              <span class="change-count">{{ gitStore.totalChanges }} 个变更</span>
            </div>
          </template>
          {{ gitStore.modifiedCount }} 个已修改, {{ gitStore.untrackedCount }} 个未跟踪
        </n-tooltip>
      </template>

      <!-- 非 Git 仓库提示 -->
      <template v-else-if="projectStore.hasProject">
        <div class="git-info no-repo">
          <span>非 Git 仓库</span>
          <n-button
            text
            type="primary"
            size="tiny"
            :loading="gitStore.isInitializing"
            @click="handleInitRepo"
          >
            初始化
          </n-button>
        </div>
      </template>
    </div>

    <!-- 右侧：操作按钮 -->
    <div class="toolbar-right">
      <!-- 保存按钮 -->
      <n-tooltip trigger="hover" :delay="500">
        <template #trigger>
          <n-button
            quaternary
            size="small"
            :disabled="!editorStore.hasFile || !editorStore.isDirty"
            :loading="editorStore.isSaving"
            @click="handleSave"
            aria-label="保存文件"
          >
            <template #icon>
              <!-- 保存图标 (floppy disk) -->
              <svg
                class="icon"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
                stroke-linejoin="round"
                aria-hidden="true"
              >
                <path d="M19 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11l5 5v11a2 2 0 0 1-2 2z" />
                <polyline points="17 21 17 13 7 13 7 21" />
                <polyline points="7 3 7 8 15 8" />
              </svg>
            </template>
          </n-button>
        </template>
        保存 (Ctrl+S)
      </n-tooltip>

      <!-- 分隔线 -->
      <div class="toolbar-divider" aria-hidden="true" />

      <!-- 提交按钮 -->
      <n-tooltip trigger="hover" :delay="500">
        <template #trigger>
          <n-button
            quaternary
            size="small"
            :disabled="!gitStore.isRepo || !gitStore.hasChanges || gitStore.isBusy"
            :loading="gitStore.isCommitting"
            @click="handleCommit"
            aria-label="提交变更"
          >
            <template #icon>
              <!-- 提交图标 (checkmark) -->
              <svg
                class="icon"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
                stroke-linejoin="round"
                aria-hidden="true"
              >
                <polyline points="20 6 9 17 4 12" />
              </svg>
            </template>
          </n-button>
        </template>
        提交变更
      </n-tooltip>

      <!-- 发布（推送）按钮 -->
      <n-tooltip trigger="hover" :delay="500">
        <template #trigger>
          <n-button
            quaternary
            size="small"
            :disabled="!gitStore.isRepo || !gitStore.hasRemote || gitStore.isBusy"
            :loading="gitStore.isPushing"
            @click="handlePush"
            aria-label="推送到远程仓库"
          >
            <template #icon>
              <!-- 推送图标 (arrow up) -->
              <svg
                class="icon"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
                stroke-linejoin="round"
                aria-hidden="true"
              >
                <line x1="12" y1="19" x2="12" y2="5" />
                <polyline points="5 12 12 5 19 12" />
              </svg>
            </template>
          </n-button>
        </template>
        {{ gitStore.hasRemote ? '推送到远程仓库' : '未配置远程仓库' }}
      </n-tooltip>

      <!-- 分隔线 -->
      <div class="toolbar-divider" aria-hidden="true" />

      <!-- VuePress 配置管理按钮 -->
      <n-tooltip trigger="hover" :delay="500">
        <template #trigger>
          <n-button
            quaternary
            size="small"
            @click="emit('open-config-manager')"
            aria-label="VuePress 配置管理"
          >
            <template #icon>
              <!-- 滑块/调节图标 (sliders) -->
              <svg
                class="icon"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
                stroke-linejoin="round"
                aria-hidden="true"
              >
                <line x1="4" y1="21" x2="4" y2="14" />
                <line x1="4" y1="10" x2="4" y2="3" />
                <line x1="12" y1="21" x2="12" y2="12" />
                <line x1="12" y1="8" x2="12" y2="3" />
                <line x1="20" y1="21" x2="20" y2="16" />
                <line x1="20" y1="12" x2="20" y2="3" />
                <line x1="1" y1="14" x2="7" y2="14" />
                <line x1="9" y1="8" x2="15" y2="8" />
                <line x1="17" y1="16" x2="23" y2="16" />
              </svg>
            </template>
          </n-button>
        </template>
        VuePress 配置管理
      </n-tooltip>

      <!-- 设置按钮 -->
      <n-tooltip trigger="hover" :delay="500">
        <template #trigger>
          <n-button
            quaternary
            size="small"
            @click="emit('open-settings')"
            aria-label="打开设置"
          >
            <template #icon>
              <!-- 齿轮图标 -->
              <svg
                class="icon"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
                stroke-linejoin="round"
                aria-hidden="true"
              >
                <circle cx="12" cy="12" r="3" />
                <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1 0 2.83 2 2 0 0 1-2.83 0l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-2 2 2 2 0 0 1-2-2v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83 0 2 2 0 0 1 0-2.83l.06-.06A1.65 1.65 0 0 0 4.68 15a1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1-2-2 2 2 0 0 1 2-2h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 0-2.83 2 2 0 0 1 2.83 0l.06.06A1.65 1.65 0 0 0 9 4.68a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 2-2 2 2 0 0 1 2 2v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 0 2 2 0 0 1 0 2.83l-.06.06A1.65 1.65 0 0 0 19.4 9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 2 2 2 2 0 0 1-2 2h-.09a1.65 1.65 0 0 0-1.51 1z" />
              </svg>
            </template>
          </n-button>
        </template>
        设置
      </n-tooltip>

      <!-- 主题切换按钮 -->
      <!-- 需求 8.4: 支持浅色和深色主题模式 -->
      <!-- 需求 8.5: 切换主题时立即应用到所有界面元素 -->
      <n-tooltip trigger="hover" :delay="500">
        <template #trigger>
          <n-button
            quaternary
            size="small"
            @click="themeStore.toggleTheme"
            :aria-label="themeToggleLabel"
          >
            <template #icon>
              <!-- 浅色模式图标（太阳） -->
              <svg
                v-if="themeStore.mode === 'light'"
                class="icon"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
                stroke-linejoin="round"
                aria-hidden="true"
              >
                <circle cx="12" cy="12" r="5" />
                <line x1="12" y1="1" x2="12" y2="3" />
                <line x1="12" y1="21" x2="12" y2="23" />
                <line x1="4.22" y1="4.22" x2="5.64" y2="5.64" />
                <line x1="18.36" y1="18.36" x2="19.78" y2="19.78" />
                <line x1="1" y1="12" x2="3" y2="12" />
                <line x1="21" y1="12" x2="23" y2="12" />
                <line x1="4.22" y1="19.78" x2="5.64" y2="18.36" />
                <line x1="18.36" y1="5.64" x2="19.78" y2="4.22" />
              </svg>
              <!-- 深色模式图标（月亮） -->
              <svg
                v-else-if="themeStore.mode === 'dark'"
                class="icon"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
                stroke-linejoin="round"
                aria-hidden="true"
              >
                <path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z" />
              </svg>
              <!-- 自动模式图标（显示器） -->
              <svg
                v-else
                class="icon"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
                stroke-linejoin="round"
                aria-hidden="true"
              >
                <rect x="2" y="3" width="20" height="14" rx="2" ry="2" />
                <line x1="8" y1="21" x2="16" y2="21" />
                <line x1="12" y1="17" x2="12" y2="21" />
              </svg>
            </template>
          </n-button>
        </template>
        {{ themeToggleLabel }}
      </n-tooltip>

    </div>

    <!-- 提交消息对话框 -->
    <CommitDialog
      :visible="showCommitDialog"
      :modified-count="gitStore.modifiedCount"
      :untracked-count="gitStore.untrackedCount"
      :staged-count="gitStore.stagedCount"
      :loading="gitStore.isCommitting"
      @confirm="handleCommitConfirm"
      @cancel="showCommitDialog = false"
    />

    <!-- Git 错误详情对话框 -->
    <GitErrorDialog
      :visible="showErrorDialog"
      :error-info="gitStore.errorInfo"
      @close="handleCloseErrorDialog"
    />
  </div>
</template>

<script setup lang="ts">
  import { ref, computed, onMounted, onUnmounted } from 'vue'
  import { NButton, NTooltip, useMessage } from 'naive-ui'
  import { useProjectStore } from '../stores/project'
  import { useGitStore } from '../stores/git'
  import { useEditorStore } from '../stores/editor'
  import { useThemeStore } from '../stores/theme'
  import CommitDialog from './CommitDialog.vue'
  import GitErrorDialog from './GitErrorDialog.vue'

  // ============================================================
  // Store 实例
  // ============================================================

  const projectStore = useProjectStore()
  const gitStore = useGitStore()
  const editorStore = useEditorStore()
  const themeStore = useThemeStore()
  const message = useMessage()

  // ============================================================
  // Emits
  // ============================================================

  const emit = defineEmits<{
    /** 打开设置对话框 */
    (e: 'open-settings'): void
    /** 打开 VuePress 配置管理对话框 */
    (e: 'open-config-manager'): void
  }>()

  // ============================================================
  // 状态
  // ============================================================

  /** 提交对话框是否可见 */
  const showCommitDialog = ref(false)

  /** Git 错误详情对话框是否可见 */
  const showErrorDialog = ref(false)

  /** Git 状态轮询定时器 */
  let pollTimer: ReturnType<typeof setInterval> | null = null

  /**
   * 主题切换按钮的工具提示文本
   * 需求 8.3: 鼠标悬停时显示工具提示
   */
  const themeToggleLabel = computed(() => {
    switch (themeStore.mode) {
      case 'light':
        return '当前: 浅色主题（点击切换到深色）'
      case 'dark':
        return '当前: 深色主题（点击切换到自动）'
      case 'auto':
        return '当前: 跟随系统（点击切换到浅色）'
    }
  })

  // ============================================================
  // 方法
  // ============================================================

  /**
   * 保存当前文件
   * 需求 6.1: 保存所有已修改的文件到磁盘
   */
  const handleSave = async () => {
    const success = await editorStore.saveFile()
    if (success) {
      message.success('文件已保存')
    } else if (editorStore.saveError) {
      message.error(editorStore.saveError)
    }
  }

  /**
   * 打开提交对话框
   * 需求 6.2: 暂存所有更改并创建 Git 提交
   * 需求 6.3: 提示用户输入提交消息
   */
  const handleCommit = () => {
    showCommitDialog.value = true
  }

  /**
   * 确认提交
   * 需求 6.5: 操作失败时显示详细错误信息
   * @param commitMessage - 用户输入的提交消息
   */
  const handleCommitConfirm = async (commitMessage: string) => {
    const result = await gitStore.commitAll(commitMessage)
    if (result) {
      showCommitDialog.value = false
      message.success(`提交成功: ${result.hash.substring(0, 7)}`)
    } else if (gitStore.errorInfo) {
      // 有结构化错误信息时，显示详情对话框
      showCommitDialog.value = false
      showErrorDialog.value = true
    } else if (gitStore.error) {
      message.error(gitStore.error)
    }
  }

  /**
   * 推送到远程仓库
   * 需求 6.4: 将本地提交推送到远程仓库
   * 需求 6.5: 操作失败时显示详细错误信息
   */
  const handlePush = async () => {
    const success = await gitStore.push()
    if (success) {
      message.success('推送成功')
    } else if (gitStore.errorInfo) {
      // 有结构化错误信息时，显示详情对话框
      showErrorDialog.value = true
    } else if (gitStore.error) {
      message.error(gitStore.error)
    }
  }

  /**
   * 初始化 Git 仓库
   * 需求 6.7: 提供初始化 Git 仓库的选项
   */
  const handleInitRepo = async () => {
    const success = await gitStore.initRepo()
    if (success) {
      message.success('Git 仓库初始化成功')
    } else if (gitStore.errorInfo) {
      showErrorDialog.value = true
    } else if (gitStore.error) {
      message.error(gitStore.error)
    }
  }

  /**
   * 关闭错误详情对话框并清除错误状态
   */
  const handleCloseErrorDialog = () => {
    showErrorDialog.value = false
    gitStore.clearError()
  }

  /**
   * 启动 Git 状态轮询
   * 每 5 秒刷新一次 Git 状态，保持 UI 同步
   */
  const startPolling = () => {
    // 先立即刷新一次
    if (projectStore.hasProject && projectStore.projectPath) {
      gitStore.setRepoPath(projectStore.projectPath)
    }
    // 定时轮询
    pollTimer = setInterval(() => {
      if (projectStore.hasProject && gitStore.isRepo && !gitStore.isBusy) {
        gitStore.refreshStatus()
      }
    }, 5000)
  }

  /** 停止轮询 */
  const stopPolling = () => {
    if (pollTimer) {
      clearInterval(pollTimer)
      pollTimer = null
    }
  }

  // ============================================================
  // 生命周期
  // ============================================================

  onMounted(() => {
    startPolling()
  })

  onUnmounted(() => {
    stopPolling()
  })
</script>

<style scoped>
  .toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 40px;
    padding: 0 12px;
    background-color: var(--panel-bg);
    border-bottom: 1px solid var(--border-color);
    user-select: none;
  }

  /* 左侧：项目名称 */
  .toolbar-left {
    display: flex;
    align-items: center;
    min-width: 0;
    flex-shrink: 1;
  }

  .project-name {
    font-size: 13px;
    font-weight: 600;
    color: var(--text-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 200px;
  }

  /* 中间：Git 状态 */
  .toolbar-center {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-shrink: 0;
  }

  .git-info {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 12px;
    color: var(--text-primary);
    cursor: default;
  }

  .branch-name {
    max-width: 150px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* 变更数量徽标 */
  .changes-badge .change-count {
    color: #e8a300;
    font-weight: 500;
  }

  /* 非 Git 仓库提示 */
  .no-repo {
    color: var(--text-muted);
    gap: 8px;
  }

  /* 右侧：操作按钮 */
  .toolbar-right {
    display: flex;
    align-items: center;
    gap: 4px;
    flex-shrink: 0;
  }

  /* 分隔线 */
  .toolbar-divider {
    width: 1px;
    height: 16px;
    background-color: var(--border-color);
    margin: 0 4px;
  }

  /* SVG 图标统一大小 */
  .icon {
    width: 16px;
    height: 16px;
  }
</style>
