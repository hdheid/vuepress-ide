import { defineStore } from 'pinia'
import { ref, computed } from 'vue'

// 包管理器信息接口
export interface PackageManagerInfo {
  name: string
  version: string
  installed: boolean
}

// 环境 Store - 管理系统环境检测结果
export const useEnvironmentStore = defineStore('environment', () => {
  // 状态
  const nodeVersion = ref<string | null>(null)
  const nodeInstalled = ref(false)
  const packageManager = ref<'npm' | 'pnpm' | null>(null)
  const packageManagerVersion = ref<string | null>(null)
  const isChecking = ref(false)
  const error = ref<string | null>(null)

  // 计算属性
  const isReady = computed(() => nodeInstalled.value && packageManager.value !== null)
  const environmentInfo = computed(() => ({
    nodeVersion: nodeVersion.value,
    nodeInstalled: nodeInstalled.value,
    packageManager: packageManager.value,
    packageManagerVersion: packageManagerVersion.value,
  }))

  // 方法
  /**
   * 设置 Node.js 版本信息
   */
  const setNodeVersion = (version: string | null, installed: boolean) => {
    nodeVersion.value = version
    nodeInstalled.value = installed
  }

  /**
   * 设置包管理器信息
   */
  const setPackageManager = (manager: 'npm' | 'pnpm', version: string) => {
    packageManager.value = manager
    packageManagerVersion.value = version
  }

  /**
   * 设置检查状态
   */
  const setChecking = (checking: boolean) => {
    isChecking.value = checking
  }

  /**
   * 设置错误信息
   */
  const setError = (errorMsg: string | null) => {
    error.value = errorMsg
  }

  /**
   * 重置环境信息
   */
  const reset = () => {
    nodeVersion.value = null
    nodeInstalled.value = false
    packageManager.value = null
    packageManagerVersion.value = null
    isChecking.value = false
    error.value = null
  }

  return {
    // 状态
    nodeVersion,
    nodeInstalled,
    packageManager,
    packageManagerVersion,
    isChecking,
    error,
    // 计算属性
    isReady,
    environmentInfo,
    // 方法
    setNodeVersion,
    setPackageManager,
    setChecking,
    setError,
    reset,
  }
})
