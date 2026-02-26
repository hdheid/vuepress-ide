<script setup lang="ts">
  import { ref, onMounted } from 'vue'
  import { NMessageProvider, NDialogProvider } from 'naive-ui'
  import { useEnvironmentStore } from './stores/environment'
  import { useProjectStore } from './stores/project'
  import NodejsNotInstalledDialog from './components/NodejsNotInstalledDialog.vue'
  import WelcomeScreen from './components/WelcomeScreen.vue'
  import ProjectWizard from './components/ProjectWizard.vue'
  import StatusBar from './components/StatusBar.vue'

  // 使用环境 store
  const environmentStore = useEnvironmentStore()

  // 使用项目 store
  const projectStore = useProjectStore()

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

          <!-- 已打开项目时显示编辑器布局（后续任务实现） -->
          <div v-else class="editor-layout">
            <p>项目已打开: {{ projectStore.projectName }}</p>
            <p>路径: {{ projectStore.projectPath }}</p>
          </div>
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
    overflow: auto;
  }

  /* 编辑器布局占位（后续任务实现） */
  .editor-layout {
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
