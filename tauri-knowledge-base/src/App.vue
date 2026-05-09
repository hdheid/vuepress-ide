<script setup lang="ts">
  import { ref, computed, onMounted, onBeforeUnmount } from 'vue'
  import { NMessageProvider, NDialogProvider, NConfigProvider, NModal, darkTheme, type GlobalTheme } from 'naive-ui'
  import { getCurrentWindow } from '@tauri-apps/api/window'
  import { message as showMessage } from '@tauri-apps/plugin-dialog'
  import type { Window as TauriWindow } from '@tauri-apps/api/window'
  import { useEnvironmentStore } from './stores/environment'
  import { useProjectStore } from './stores/project'
  import { useEditorStore } from './stores/editor'
  import { usePreviewStore } from './stores/preview'
  import { useLayoutStore } from './stores/layout'
  import { useThemeStore } from './stores/theme'
  import { useLoadingStore } from './stores/loading'
  import { extractPermalink } from './utils/frontmatter'
  import { RecoveryService } from './services/recovery'
  import NodejsNotInstalledDialog from './components/NodejsNotInstalledDialog.vue'
  import WelcomeScreen from './components/WelcomeScreen.vue'
  import ProjectWizard from './components/ProjectWizard.vue'
  import StatusBar from './components/StatusBar.vue'
  import Toolbar from './components/Toolbar.vue'
  import FileTree from './components/FileTree.vue'
  import EditorPane from './components/EditorPane.vue'
  import PreviewPane from './components/PreviewPane.vue'
  import SplitDivider from './components/SplitDivider.vue'
  import SettingsDialog from './components/SettingsDialog.vue'
  import ConfigManager from './components/ConfigManager.vue'
  import LoadingIndicator from './components/LoadingIndicator.vue'

  // 使用配置 store
  import { useConfigStore } from './stores/config'

  // 使用环境 store
  const environmentStore = useEnvironmentStore()

  // 使用项目 store
  const projectStore = useProjectStore()

  // 使用编辑器 store
  const editorStore = useEditorStore()

  // 使用预览 store
  const previewStore = usePreviewStore()

  // 使用布局 store
  const layoutStore = useLayoutStore()

  // 使用主题 store
  const themeStore = useThemeStore()

  // 使用配置 store
  const configStore = useConfigStore()

  // 使用加载状态 store
  const loadingStore = useLoadingStore()

  /**
   * 计算 Naive UI 的主题对象
   * 需求 8.4: 支持浅色和深色主题模式
   * 需求 8.5: 切换主题时立即应用到所有界面元素（包括 Naive UI 组件）
   */
  const naiveTheme = computed<GlobalTheme | null>(() => {
    return themeStore.isDark ? darkTheme : null
  })

  // 对话框显示状态
  const showNodejsDialog = ref(false)

  // 项目创建向导显示状态
  const showProjectWizard = ref(false)

  // 设置对话框显示状态
  const showSettingsDialog = ref(false)

  // 配置管理对话框显示状态
  const showConfigManager = ref(false)

  // 编辑器和预览面板的 DOM 引用（用于拖动时获取实际宽度）
  const editorMainRef = ref<HTMLElement | null>(null)
  const previewPanelRef = ref<HTMLElement | null>(null)

  // 恢复数据对话框显示状态
  const showRecoveryDialog = ref(false)
  // 恢复数据内容
  const recoveryData = ref<{ filePath: string; fileName: string; content: string; savedAt: number } | null>(null)

  // 崩溃恢复定时器 ID
  let recoveryTimer: ReturnType<typeof setInterval> | null = null
  // 窗口关闭事件取消函数
  let closeUnlisten: (() => void) | null = null

  // 检查环境
  const checkEnvironment = async () => {
    await environmentStore.checkEnvironment()
    if (!environmentStore.nodeInstalled) {
      showNodejsDialog.value = true
    }
  }

  // 重新检测环境
  const handleRecheck = async () => {
    showNodejsDialog.value = false
    await checkEnvironment()
  }

  // 关闭对话框
  const handleCloseDialog = () => {
    showNodejsDialog.value = false
  }

  // 处理创建项目事件
  const handleCreateProject = () => {
    showProjectWizard.value = true
  }

  // 处理打开设置事件
  const handleOpenSettings = () => {
    showSettingsDialog.value = true
  }

  // 处理项目创建成功
  const handleProjectCreated = (path: string) => {
    showProjectWizard.value = false
    console.log('项目已创建:', path)
  }

  /**
   * 处理文件树中选择文件
   * 需求 11.1: 文件读取失败时显示错误消息
   * 需求 11.2: 读取失败时保护编辑器中已有的内容
   */
  const handleSelectFile = async (path: string) => {
    const success = await editorStore.openFile(path)

    if (success) {
      // 解析 frontmatter 中的 permalink，自动导航预览面板
      // 需求 12.6: 使用防抖+节流（scheduleNavigate）合并高频切换，避免 iframe 反复重载
      const name = editorStore.fileName
      if (name.endsWith('.md') || name.endsWith('.markdown')) {
        const permalink = extractPermalink(editorStore.content)
        if (permalink) {
          previewStore.scheduleNavigate(permalink)
        }
      }
    }
    // 错误情况由 EditorPane 中的错误横幅显示，无需额外处理
  }

  /**
   * 处理编辑器/预览分隔条拖动
   * 将 DOM 引用传递给 store 以获取实际宽度
   */
  const handleEditorPreviewDrag = (delta: number) => {
    layoutStore.resizeEditorPreview(
      delta,
      editorMainRef.value ?? undefined,
      previewPanelRef.value ?? undefined,
    )
  }

  // 组件挂载时检查环境并初始化布局和主题
  onMounted(async () => {
    checkEnvironment()
    layoutStore.initLayout()
    themeStore.initTheme()
    configStore.loadConfig()

    // ============================================================
    // 需求 11.3: 崩溃恢复 - 检查是否有未保存的恢复数据
    // ============================================================
    try {
      const data = await editorStore.checkRecovery()
      if (data) {
        recoveryData.value = data
        showRecoveryDialog.value = true
      }
    } catch (err) {
      console.warn('检查恢复数据失败:', err)
    }

    // ============================================================
    // 需求 11.3: 定期保存恢复快照（每 10 秒）
    // ============================================================
    recoveryTimer = setInterval(() => {
      editorStore.saveRecoverySnapshot()
    }, 10000)

    // ============================================================
    // 需求 11.4, 11.5: 关闭前检查未保存的更改
    // 使用三按钮对话框：保存 / 不保存 / 取消
    // ============================================================
    try {
      const appWindow = getCurrentWindow()
      closeUnlisten = await appWindow.onCloseRequested((event) => {
        if (!editorStore.isDirty) {
          // 没有未保存的更改，直接放行关闭（不做任何异步操作）
          RecoveryService.clearRecoveryData().catch(() => {})
          return
        }

        // 有未保存的更改，阻止默认关闭行为
        event.preventDefault()

        // 异步处理用户选择（不在回调中 await，而是独立的 Promise 链）
        handleDirtyClose(appWindow)
      })
    } catch (err) {
      console.warn('注册窗口关闭事件失败:', err)
    }
  })

  // 组件卸载前清理定时器和事件监听
  onBeforeUnmount(() => {
    if (recoveryTimer) {
      clearInterval(recoveryTimer)
      recoveryTimer = null
    }
    if (closeUnlisten) {
      closeUnlisten()
      closeUnlisten = null
    }
  })

  /**
   * 处理恢复数据 - 用户选择恢复
   * 需求 11.3: 从恢复数据中还原编辑器内容
   */
  const handleRecoveryRestore = async () => {
    if (recoveryData.value) {
      await editorStore.applyRecovery(recoveryData.value)
    }
    showRecoveryDialog.value = false
    recoveryData.value = null
  }

  /**
   * 处理恢复数据 - 用户选择丢弃
   */
  const handleRecoveryDiscard = async () => {
    showRecoveryDialog.value = false
    recoveryData.value = null
    await RecoveryService.clearRecoveryData()
  }

  /**
   * 处理有未保存更改时的关闭逻辑
   * 独立的 async 函数，不在 onCloseRequested 回调中直接 await
   * 需求 11.4: 关闭前检查未保存的更改
   * 需求 11.5: 提示用户保存、放弃或取消关闭操作
   */
  const handleDirtyClose = async (appWindow: TauriWindow) => {
    try {
      // 显示三按钮确认对话框：保存 / 不保存 / 取消
      const result = await showMessage(
        '当前文件有未保存的更改，是否在关闭前保存？',
        {
          title: '未保存的更改',
          kind: 'warning',
          buttons: {
            yes: '保存',
            no: '不保存',
            cancel: '取消',
          },
        },
      )

      // 用户选择取消，不关闭窗口
      if (result === '取消' || result === 'Cancel') {
        return
      }

      // 用户选择保存
      if (result === '保存' || result === 'Yes') {
        const saved = await editorStore.saveFile()
        if (!saved) {
          // 保存失败，不关闭窗口
          return
        }
      }

      // 保存成功或用户选择不保存，清除恢复数据并关闭
      await RecoveryService.clearRecoveryData().catch(() => {})
      await appWindow.destroy()
    } catch (err) {
      console.error('关闭前检查失败:', err)
      // 出错时也尝试关闭窗口，避免卡死
      await appWindow.destroy()
    }
  }
</script>

<template>
  <n-config-provider :theme="naiveTheme">
  <n-dialog-provider>
    <n-message-provider>
      <div class="app-container" :class="{ 'theme-dark': themeStore.isDark }">
        <!-- Node.js 未安装提示对话框 -->
        <NodejsNotInstalledDialog
          :visible="showNodejsDialog"
          @recheck="handleRecheck"
          @close="handleCloseDialog"
        />

        <!-- 崩溃恢复对话框 -->
        <!-- 需求 11.3: 应用崩溃时在重启时恢复未保存的编辑器内容 -->
        <n-modal
          v-model:show="showRecoveryDialog"
          preset="dialog"
          title="恢复未保存的内容"
          :closable="false"
          :mask-closable="false"
          positive-text="恢复"
          negative-text="丢弃"
          @positive-click="handleRecoveryRestore"
          @negative-click="handleRecoveryDiscard"
        >
          <template v-if="recoveryData">
            <p>检测到上次编辑的文件有未保存的内容：</p>
            <p style="margin: 8px 0; font-weight: 500;">{{ recoveryData.fileName }}</p>
            <p style="color: #999; font-size: 12px;">{{ recoveryData.filePath }}</p>
            <p style="color: #999; font-size: 12px; margin-top: 4px;">
              保存时间: {{ new Date(recoveryData.savedAt).toLocaleString() }}
            </p>
            <p style="margin-top: 8px;">是否恢复这些内容？</p>
          </template>
        </n-modal>

        <!-- 主内容区域 -->
        <main class="main-content">
          <!-- 未打开项目时显示欢迎界面 -->
          <WelcomeScreen v-if="!projectStore.hasProject" @create-project="handleCreateProject" />

          <!-- 已打开项目时显示工具栏 + 编辑器布局 -->
          <template v-else>
            <Toolbar @open-settings="handleOpenSettings" @open-config-manager="showConfigManager = true" />

            <div class="editor-layout">
              <!-- 左侧文件树面板：固定宽度 -->
              <aside
                class="file-tree-panel"
                :style="{ width: layoutStore.fileTreeWidth + 'px' }"
              >
                <FileTree @select-file="handleSelectFile" />
              </aside>

              <!-- 文件树与编辑器之间的分隔条 -->
              <SplitDivider
                direction="vertical"
                @drag="layoutStore.resizeFileTree"
                @drag-start="layoutStore.startDragging"
                @drag-end="layoutStore.stopDragging"
              />

              <!-- 主编辑区域：flex-grow 按比例分配 -->
              <div
                ref="editorMainRef"
                class="editor-main"
                :style="{ flexGrow: layoutStore.editorFlex, minWidth: '300px' }"
              >
                <EditorPane v-if="editorStore.hasFile" />
                <div v-else class="editor-empty">
                  <p style="color: #999">从左侧文件树中选择一个文件开始编辑</p>
                </div>
              </div>

              <!-- 编辑器与预览之间的分隔条 -->
              <SplitDivider
                direction="vertical"
                @drag="handleEditorPreviewDrag"
                @drag-start="layoutStore.startDragging"
                @drag-end="layoutStore.stopDragging"
              />

              <!-- 右侧预览窗格：flex-grow 按比例分配 -->
              <aside
                ref="previewPanelRef"
                class="preview-panel"
                :style="{ flexGrow: layoutStore.previewFlex, minWidth: '300px' }"
              >
                <PreviewPane />
              </aside>
            </div>
          </template>
        </main>

        <!-- 项目创建向导 -->
        <ProjectWizard
          :visible="showProjectWizard"
          @update:visible="showProjectWizard = $event"
          @project-created="handleProjectCreated"
        />

        <!-- 设置对话框 -->
        <SettingsDialog
          :visible="showSettingsDialog"
          @update:visible="showSettingsDialog = $event"
        />

        <!-- VuePress 配置管理对话框 -->
        <ConfigManager
          :visible="showConfigManager"
          @update:visible="showConfigManager = $event"
          @saved="() => {}"
        />

        <!-- 状态栏 -->
        <StatusBar />

        <!-- 全局加载指示器 -->
        <!-- 需求 8.6: 在执行长时间操作时显示加载指示器 -->
        <LoadingIndicator
          :visible="loadingStore.isLoading"
          :message="loadingStore.currentMessage"
          fullscreen
        />
      </div>
    </n-message-provider>
  </n-dialog-provider>
  </n-config-provider>
</template>

<style scoped>
  .app-container {
    display: flex;
    flex-direction: column;
    height: 100vh;
    width: 100vw;
    overflow: hidden;
  }

  .main-content {
    flex: 1;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  /* 编辑器布局：文件树 + 分隔条 + 编辑器 + 分隔条 + 预览 */
  .editor-layout {
    flex: 1;
    display: flex;
    overflow: hidden;
  }

  /* 文件树面板：固定宽度，不参与 flex 伸缩 */
  .file-tree-panel {
    flex-shrink: 0;
    flex-grow: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  /* 主编辑区域：通过 flex-grow 按比例分配空间 */
  .editor-main {
    flex-shrink: 1;
    flex-basis: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  /* 右侧预览面板：通过 flex-grow 按比例分配空间 */
  .preview-panel {
    flex-shrink: 1;
    flex-basis: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  /* 编辑器空状态 */
  .editor-empty {
    flex: 1;
    display: flex;
    flex-direction: column;
    justify-content: center;
    align-items: center;
    padding: 2rem;
  }
</style>

<style>
  /* ============================================================
   * 全局 CSS 变量 - 主题系统
   * 需求 8.4: 支持浅色和深色主题模式
   * 需求 8.5: 切换主题时立即应用到所有界面元素
   * ============================================================ */

  /* 浅色主题（默认） */
  :root,
  :root[data-theme='light'] {
    /* 基础颜色 */
    --app-bg: #f6f6f6;
    --app-text: #0f0f0f;

    /* 面板/卡片背景 */
    --panel-bg: #f3f3f3;
    --panel-bg-elevated: #ffffff;

    /* 边框 */
    --border-color: #e0e0e0;
    --border-color-light: #e8e8e8;

    /* 文本层级 */
    --text-primary: #333333;
    --text-secondary: #616161;
    --text-muted: #999999;

    /* 交互状态 */
    --hover-bg: rgba(0, 0, 0, 0.04);
    --hover-bg-strong: rgba(0, 0, 0, 0.08);
    --selected-bg: rgba(24, 160, 88, 0.08);
    --selected-hover-bg: rgba(24, 160, 88, 0.12);

    /* 按钮 */
    --btn-text: #616161;
    --btn-hover-bg: rgba(0, 0, 0, 0.08);
    --btn-hover-text: #333333;

    /* 右键菜单 */
    --menu-bg: #ffffff;
    --menu-shadow: 0 4px 12px rgba(0, 0, 0, 0.12);
    --menu-danger-hover-bg: #fff0f0;

    /* 滚动条 */
    --scrollbar-thumb: rgba(0, 0, 0, 0.15);
    --scrollbar-thumb-hover: rgba(0, 0, 0, 0.25);

    /* 分隔条 */
    --divider-handle: #c0c4cc;

    /* iframe / 预览 */
    --iframe-bg: #ffffff;
    --iframe-overlay-bg: rgba(255, 255, 255, 0.9);

    /* 错误/警告横幅 */
    --error-banner-bg: #fff0f0;
    --error-banner-border: #ffd0d0;
    --error-banner-text: #c04040;
    --warn-banner-bg: #fff8f0;
    --warn-banner-border: #ffe0c0;
    --warn-banner-text: #a06020;

    font-family: Inter, Avenir, Helvetica, Arial, sans-serif;
    font-size: 16px;
    line-height: 24px;
    font-weight: 400;
    color: var(--app-text);
    background-color: var(--app-bg);
    font-synthesis: none;
    text-rendering: optimizeLegibility;
    -webkit-font-smoothing: antialiased;
    -moz-osx-font-smoothing: grayscale;
    -webkit-text-size-adjust: 100%;
  }

  /* 深色主题 */
  :root[data-theme='dark'] {
    --app-bg: #1e1e1e;
    --app-text: #e0e0e0;

    --panel-bg: #252526;
    --panel-bg-elevated: #2a2a2a;

    --border-color: #3c3c3c;
    --border-color-light: #404040;

    --text-primary: #cccccc;
    --text-secondary: #aaaaaa;
    --text-muted: #666666;

    --hover-bg: rgba(255, 255, 255, 0.06);
    --hover-bg-strong: rgba(255, 255, 255, 0.1);
    --selected-bg: rgba(24, 160, 88, 0.12);
    --selected-hover-bg: rgba(24, 160, 88, 0.18);

    --btn-text: #aaaaaa;
    --btn-hover-bg: rgba(255, 255, 255, 0.1);
    --btn-hover-text: #e0e0e0;

    --menu-bg: #2a2a2a;
    --menu-shadow: 0 4px 12px rgba(0, 0, 0, 0.3);
    --menu-danger-hover-bg: #3a2020;

    --scrollbar-thumb: rgba(255, 255, 255, 0.15);
    --scrollbar-thumb-hover: rgba(255, 255, 255, 0.25);

    --divider-handle: #555555;

    --iframe-bg: #1e1e1e;
    --iframe-overlay-bg: rgba(30, 30, 30, 0.9);

    /* 错误/警告横幅 */
    --error-banner-bg: #3a2020;
    --error-banner-border: #5c3030;
    --error-banner-text: #f0a0a0;
    --warn-banner-bg: #3a3020;
    --warn-banner-border: #5c4a30;
    --warn-banner-text: #f0c080;

    color: var(--app-text);
    background-color: var(--app-bg);
  }

  * {
    margin: 0;
    padding: 0;
    box-sizing: border-box;
  }

  body {
    margin: 0;
    padding: 0;
    overflow: hidden;
  }

  #app {
    height: 100vh;
    width: 100vw;
  }
</style>
