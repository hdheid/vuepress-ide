<script setup lang="ts">
  import { ref, onMounted } from 'vue'
  import { NMessageProvider, NDialogProvider } from 'naive-ui'
  import { useEnvironmentStore } from './stores/environment'
  import { useProjectStore } from './stores/project'
  import { useEditorStore } from './stores/editor'
  import { useFileSystemStore } from './stores/filesystem'
  import { usePreviewStore } from './stores/preview'
  import { extractPermalink } from './utils/frontmatter'
  import NodejsNotInstalledDialog from './components/NodejsNotInstalledDialog.vue'
  import WelcomeScreen from './components/WelcomeScreen.vue'
  import ProjectWizard from './components/ProjectWizard.vue'
  import StatusBar from './components/StatusBar.vue'
  import Toolbar from './components/Toolbar.vue'
  import FileTree from './components/FileTree.vue'
  import EditorPane from './components/EditorPane.vue'
  import PreviewPane from './components/PreviewPane.vue'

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

  // 对话框显示状态
  const showNodejsDialog = ref(false)

  // 项目创建向导显示状态
  const showProjectWizard = ref(false)

  // 检查环境
  const checkEnvironment = async () => {
    await environmentStore.checkEnvironment()

    // 如果 Node.js 未安装，显示对话框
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
   * 读取文件内容并加载到编辑器 store
   * 如果是 Markdown 文件且包含 permalink，自动导航预览面板
   */
  const handleSelectFile = async (path: string) => {
    try {
      const content = await fileSystemStore.readFile(path)
      // 从路径中提取文件名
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

  // 组件挂载时检查环境
  onMounted(() => {
    checkEnvironment()
  })
</script>

<template>
  <!-- 使用 NDialogProvider 和 NMessageProvider 包裹以支持 useDialog 和 useMessage -->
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
            <!-- 工具栏：显示 Git 状态和操作按钮 -->
            <Toolbar />

            <div class="editor-layout">
              <!-- 左侧文件树面板 -->
              <aside class="file-tree-panel">
                <FileTree @select-file="handleSelectFile" />
              </aside>

              <!-- 主编辑区域 -->
              <div class="editor-main">
                <EditorPane v-if="editorStore.hasFile" />
                <div v-else class="editor-empty">
                  <p style="color: #999">从左侧文件树中选择一个文件开始编辑</p>
                </div>
              </div>

              <!-- 右侧预览窗格 -->
              <aside class="preview-panel">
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

  /* 编辑器布局：左侧文件树 + 右侧编辑区 */
  .editor-layout {
    flex: 1;
    display: flex;
    overflow: hidden;
  }

  /* 文件树面板 */
  .file-tree-panel {
    width: 240px;
    min-width: 180px;
    max-width: 400px;
    border-right: 1px solid #e8e8e8;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  /* 主编辑区域 */
  .editor-main {
    flex: 1;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  /* 右侧预览面板 */
  .preview-panel {
    width: 50%;
    min-width: 300px;
    max-width: 70%;
    border-left: 1px solid #e8e8e8;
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

  @media (prefers-color-scheme: dark) {
    .file-tree-panel {
      border-right-color: #404040;
    }

    .preview-panel {
      border-left-color: #404040;
    }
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
