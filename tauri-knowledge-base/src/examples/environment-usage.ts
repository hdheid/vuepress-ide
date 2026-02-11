/**
 * EnvironmentService 和 EnvironmentStore 使用示例
 *
 * 这个文件展示了如何使用环境检测服务和状态管理
 */

import { EnvironmentService } from '../services/environment'
import { useEnvironmentStore } from '../stores/environment'

/**
 * 示例 1: 直接使用 EnvironmentService
 * 适用于一次性检查或不需要状态管理的场景
 */
export async function exampleDirectService() {
  console.log('=== 示例 1: 直接使用 EnvironmentService ===')

  try {
    // 检查 Node.js 是否安装
    const nodeInstalled = await EnvironmentService.checkNodejs()
    console.log('Node.js 已安装:', nodeInstalled)

    if (nodeInstalled) {
      // 获取 Node.js 版本
      const nodeVersion = await EnvironmentService.getNodejsVersion()
      console.log('Node.js 版本:', nodeVersion)
    }

    // 检查 npm
    const npmInfo = await EnvironmentService.checkPackageManager('npm')
    console.log('npm 信息:', npmInfo)

    // 检查 pnpm
    const pnpmInfo = await EnvironmentService.checkPackageManager('pnpm')
    console.log('pnpm 信息:', pnpmInfo)

    // 一次性检查所有环境
    const allEnv = await EnvironmentService.checkAllEnvironments()
    console.log('完整环境信息:', allEnv)
  } catch (error) {
    console.error('环境检测失败:', error)
  }
}

/**
 * 示例 2: 使用 EnvironmentStore
 * 适用于需要在多个组件间共享环境状态的场景
 */
export async function exampleWithStore() {
  console.log('=== 示例 2: 使用 EnvironmentStore ===')

  // 获取 store 实例
  const envStore = useEnvironmentStore()

  // 执行完整的环境检测
  await envStore.checkEnvironment()

  // 访问状态
  console.log('Node.js 已安装:', envStore.nodeInstalled)
  console.log('Node.js 版本:', envStore.nodeVersion)
  console.log('包管理器:', envStore.packageManager)
  console.log('包管理器版本:', envStore.packageManagerVersion)
  console.log('环境就绪:', envStore.isReady)

  // 使用计算属性
  console.log('环境信息:', envStore.environmentInfo)

  // 检查是否有错误
  if (envStore.error) {
    console.error('环境检测错误:', envStore.error)
  }
}

/**
 * 示例 3: 在 Vue 组件中使用
 * 这是一个伪代码示例，展示在实际组件中的用法
 */
export const componentExample = `
<script setup lang="ts">
import { onMounted } from 'vue'
import { useEnvironmentStore } from '@/stores/environment'

const envStore = useEnvironmentStore()

// 组件挂载时检查环境
onMounted(async () => {
  await envStore.checkEnvironment()
  
  if (!envStore.nodeInstalled) {
    // 显示 Node.js 未安装的提示
    alert('请先安装 Node.js')
  }
})
</script>

<template>
  <div>
    <div v-if="envStore.isChecking">
      正在检测环境...
    </div>
    
    <div v-else-if="envStore.error">
      错误: {{ envStore.error }}
    </div>
    
    <div v-else>
      <p>Node.js: {{ envStore.nodeVersion || '未安装' }}</p>
      <p>包管理器: {{ envStore.packageManager || '未检测到' }} {{ envStore.packageManagerVersion }}</p>
      <p>环境状态: {{ envStore.isReady ? '就绪' : '未就绪' }}</p>
    </div>
  </div>
</template>
`

/**
 * 示例 4: 错误处理
 */
export async function exampleErrorHandling() {
  console.log('=== 示例 4: 错误处理 ===')

  const envStore = useEnvironmentStore()

  try {
    // 尝试检查环境
    await envStore.checkEnvironment()

    if (!envStore.nodeInstalled) {
      console.warn('Node.js 未安装，某些功能将不可用')
      // 可以在这里显示用户友好的提示
    }

    if (!envStore.packageManager) {
      console.warn('未检测到包管理器（npm 或 pnpm）')
      // 可以提示用户安装包管理器
    }
  } catch (error) {
    console.error('环境检测过程中发生错误:', error)
    // 可以在这里显示错误对话框或通知
  }
}

/**
 * 示例 5: 手动检查特定环境
 */
export async function exampleManualCheck() {
  console.log('=== 示例 5: 手动检查特定环境 ===')

  const envStore = useEnvironmentStore()

  // 只检查 Node.js
  const nodeInstalled = await envStore.checkNodejs()
  if (nodeInstalled) {
    await envStore.getNodejsVersion()
  }

  // 只检查 pnpm
  const pnpmInfo = await envStore.checkPackageManager('pnpm')
  if (pnpmInfo?.installed) {
    console.log('pnpm 可用:', pnpmInfo.version)
  } else {
    // 如果 pnpm 不可用，检查 npm
    const npmInfo = await envStore.checkPackageManager('npm')
    if (npmInfo?.installed) {
      console.log('npm 可用:', npmInfo.version)
    }
  }
}
