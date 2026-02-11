<script setup lang="ts">
import { ref, onMounted } from 'vue'
import { useEnvironmentStore } from './stores/environment'
import NodejsNotInstalledDialog from './components/NodejsNotInstalledDialog.vue'
import StatusBar from './components/StatusBar.vue'

// 使用环境 store
const environmentStore = useEnvironmentStore()

// 对话框显示状态
const showNodejsDialog = ref(false)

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

// 组件挂载时检查环境
onMounted(() => {
  checkEnvironment()
})
</script>

<template>
  <div class="app-container">
    <!-- Node.js 未安装提示对话框 -->
    <NodejsNotInstalledDialog
      :visible="showNodejsDialog"
      @recheck="handleRecheck"
      @close="handleCloseDialog"
    />

    <!-- 主内容区域 -->
    <main class="main-content">
      <h1>Tauri 知识库管理器</h1>
      <p v-if="environmentStore.isReady">环境检测完成，可以开始使用！</p>
      <p v-else-if="environmentStore.isChecking">正在检测环境...</p>
      <p v-else-if="environmentStore.error" style="color: red">{{ environmentStore.error }}</p>
    </main>

    <!-- 状态栏 -->
    <StatusBar />
  </div>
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
  justify-content: center;
  align-items: center;
  padding: 2rem;
  overflow: auto;
}

h1 {
  margin-bottom: 1rem;
  font-size: 2rem;
  font-weight: 600;
}

p {
  margin: 0.5rem 0;
  font-size: 1rem;
  line-height: 1.6;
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
