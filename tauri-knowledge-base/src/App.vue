<script setup lang="ts">
  import { ref, computed, onMounted } from 'vue'
  import { NMessageProvider, NDialogProvider, NConfigProvider, darkTheme, type GlobalTheme } from 'naive-ui'
  import { useEnvironmentStore } from './stores/environment'
  import { useProjectStore } from './stores/project'
  import { useEditorStore } from './stores/editor'
  import { useFileSystemStore } from './stores/filesystem'
  import { usePreviewStore } from './stores/preview'
  import { useLayoutStore } from './stores/layout'
  import { useThemeStore } from './stores/theme'
  import { useLoadingStore } from './stores/loading'
  import { extractPermalink } from './utils/frontmatter'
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

  // 使用文件系统 store
  const fileSystemStore = useFileSystemStore()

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
   */
  const handleSelectFile = async (path: string) => {
    try {
      const content = await fileSystemStore.readFile(path)
      const separator = path.includes('\\') ? '\\' : '/'
      const name = path.split(separator).pop() || ''
      editorStore.loadFile(
        {
          path,
          name,
          type: 'file',
          size: content.length,
          modified: Date.now(),
        },
        content
      )

      // 解析 frontmatter 中的 permalink，自动导航预览面板
      if (name.endsWith('.md') || name.endsWith('.markdown')) {
        const permalink = extractPermalink(content)
        if (permalink) {
          previewStore.navigateTo(permalink)
        }
      }
    } catch (err) {
      console.error('打开文件失败:', err)
    }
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
  onMounted(() => {
    checkEnvironment()
    layoutStore.initLayout()
    themeStore.initTheme()
    configStore.loadConfig()
  })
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
