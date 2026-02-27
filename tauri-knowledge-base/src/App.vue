<script setup lang="ts">
  import { ref, onMounted } from 'vue'
  import { NMessageProvider, NDialogProvider } from 'naive-ui'
  import { useEnvironmentStore } from './stores/environment'
  import { useProjectStore } from './stores/project'
  import { useEditorStore } from './stores/editor'
  import { useFileSystemStore } from './stores/filesystem'
  import { usePreviewStore } from './stores/preview'
  import { useLayoutStore } from './stores/layout'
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

  // 对话框显示状态
  const showNodejsDialog = ref(false)

  // 项目创建向导显示状态
  const showProjectWizard = ref(false)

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

  // 组件挂载时检查环境并初始化布局
  onMounted(() => {
    checkEnvironment()
    layoutStore.initLayout()
  })
</script>

<template>
  <n-dialog-provider>
    <n-message-provider>
      <div class="app-container">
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
            <Toolbar />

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

        <!-- 状态栏 -->
        <StatusBar />
      </div>
    </n-message-provider>
  </n-dialog-provider>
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
  :root {
    font-family: Inter, Avenir, Helvetica, Arial, sans-serif;
    font-size: 16px;
    line-height: 24px;
    font-weight: 400;

    color: #0f0f0f;
    background-color: #f6f6f6;

    font-synthesis: none;
    text-rendering: optimizeLegibility;
    -webkit-font-smoothing: antialiased;
    -moz-osx-font-smoothing: grayscale;
    -webkit-text-size-adjust: 100%;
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

  @media (prefers-color-scheme: dark) {
    :root {
      color: #f6f6f6;
      background-color: #2f2f2f;
    }
  }
</style>
