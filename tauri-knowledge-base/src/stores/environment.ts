import { defineStore } from 'pinia'
import { ref, computed } from 'vue'
import { EnvironmentService, type PackageManagerInfo } from '../services/environment'

// 导出包管理器信息接口
export type { PackageManagerInfo }

// 环境 Store - 管理系统环境检测结果
export const useEnvironmentStore = defineStore('environment', () => {
  // 状态
  const nodeVersion = ref<string | null>(null)
  const nodeInstalled = ref(false)
  /** 当前优先使用的包管理器（优先 pnpm） */
  const packageManager = ref<'npm' | 'pnpm' | null>(null)
  const packageManagerVersion = ref<string | null>(null)
  /** 所有已安装的包管理器信息列表 */
  const installedManagers = ref<PackageManagerInfo[]>([])
  const isChecking = ref(false)
  const error = ref<string | null>(null)

  // 计算属性
  const isReady = computed(() => nodeInstalled.value && packageManager.value !== null)
  const environmentInfo = computed(() => ({
    nodeVersion: nodeVersion.value,
    nodeInstalled: nodeInstalled.value,
    packageManager: packageManager.value,
    packageManagerVersion: packageManagerVersion.value,
    installedManagers: installedManagers.value,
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
    installedManagers.value = []
    isChecking.value = false
    error.value = null
  }

  /**
   * 检查环境 - 调用 EnvironmentService 进行完整的环境检测
   * 这是主要的环境检测方法，会检测 Node.js 和所有包管理器
   */
  const checkEnvironment = async () => {
    setChecking(true)
    setError(null)

    try {
      // 调用 EnvironmentService 检查所有环境
      const envInfo = await EnvironmentService.checkAllEnvironments()

      // 更新 Node.js 信息
      setNodeVersion(envInfo.nodeVersion, envInfo.nodeInstalled)

      // 确定使用哪个包管理器（优先 pnpm）
      if (envInfo.pnpm?.installed) {
        setPackageManager('pnpm', envInfo.pnpm.version)
      } else if (envInfo.npm?.installed) {
        setPackageManager('npm', envInfo.npm.version)
      } else {
        // 如果都没安装，清空包管理器信息
        packageManager.value = null
        packageManagerVersion.value = null
      }

      // 收集所有已安装的包管理器
      const managers: PackageManagerInfo[] = []
      if (envInfo.npm?.installed) {
        managers.push(envInfo.npm)
      }
      if (envInfo.pnpm?.installed) {
        managers.push(envInfo.pnpm)
      }
      installedManagers.value = managers
    } catch (err) {
      const errorMsg = err instanceof Error ? err.message : '环境检测失败'
      setError(errorMsg)
      console.error('环境检测错误:', err)
    } finally {
      setChecking(false)
    }
  }

  /**
   * 检查 Node.js 是否已安装
   * @returns 返回 true 表示已安装
   */
  const checkNodejs = async (): Promise<boolean> => {
    try {
      const installed = await EnvironmentService.checkNodejs()
      nodeInstalled.value = installed
      return installed
    } catch (err) {
      const errorMsg = err instanceof Error ? err.message : '检查 Node.js 失败'
      setError(errorMsg)
      return false
    }
  }

  /**
   * 获取 Node.js 版本
   * @returns 返回版本号字符串
   */
  const getNodejsVersion = async (): Promise<string | null> => {
    try {
      const version = await EnvironmentService.getNodejsVersion()
      nodeVersion.value = version
      return version
    } catch (err) {
      const errorMsg = err instanceof Error ? err.message : '获取 Node.js 版本失败'
      setError(errorMsg)
      return null
    }
  }

  /**
   * 检查指定的包管理器
   * @param manager 包管理器名称
   * @returns 返回包管理器信息
   */
  const checkPackageManager = async (
    manager: 'npm' | 'pnpm'
  ): Promise<PackageManagerInfo | null> => {
    try {
      const info = await EnvironmentService.checkPackageManager(manager)
      if (info.installed) {
        setPackageManager(manager, info.version)
      }
      return info
    } catch (err) {
      const errorMsg = err instanceof Error ? err.message : `检查 ${manager} 失败`
      setError(errorMsg)
      return null
    }
  }

  return {
    // 状态
    nodeVersion,
    nodeInstalled,
    packageManager,
    packageManagerVersion,
    installedManagers,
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
    checkEnvironment,
    checkNodejs,
    getNodejsVersion,
    checkPackageManager,
  }
})
