/**
 * 预览 Store
 * 管理 VuePress 开发服务器状态和预览窗格的所有状态
 *
 * 需求: 3.2, 3.6, 3.7, 3.8, 13.5, 13.6, 13.8
 */

import { defineStore } from 'pinia'
import { ref, computed } from 'vue'
import {
  DevServerService,
  type ServerState,
  type ServerLogPayload,
  type ServerReadyPayload,
  type ServerStatePayload,
} from '../services/devserver'
import { ErrorLogService } from '../services/error-log'
import type { UnlistenFn } from '@tauri-apps/api/event'

/** 服务器日志条目 */
export interface ServerLogEntry {
  /** 日志内容 */
  message: string
  /** 日志来源: "stdout" 或 "stderr" */
  source: string
  /** 时间戳 */
  timestamp: number
}

// 预览 Store - 管理 VuePress 开发服务器和预览窗格状态
export const usePreviewStore = defineStore('preview', () => {
  // ============================================================
  // 状态
  // ============================================================

  /** 服务器当前状态 */
  const serverState = ref<ServerState>('stopped')
  /** 服务器 URL（就绪后填充） */
  const serverUrl = ref<string | null>(null)
  /** 服务器端口 */
  const serverPort = ref<number | null>(null)
  /** 服务器进程 ID */
  const serverPid = ref<number | null>(null)
  /** 错误信息 */
  const error = ref<string | null>(null)
  /** 服务器日志（保留最近 500 条） */
  const logs = ref<ServerLogEntry[]>([])
  /** 当前关联的项目路径 */
  const projectPath = ref<string | null>(null)
  /** 是否正在执行操作（启动/停止） */
  const isOperating = ref(false)
  /** 当前预览路径（从 frontmatter permalink 解析而来） */
  const currentPreviewPath = ref<string | null>(null)

  /** 事件监听取消函数列表 */
  let unlistenFns: UnlistenFn[] = []

  // ============================================================
  // 计算属性
  // ============================================================

  /** 服务器是否正在运行 */
  const isRunning = computed(() => serverState.value === 'running')
  /** 服务器是否正在启动 */
  const isStarting = computed(() => serverState.value === 'starting')
  /** 服务器是否已停止 */
  const isStopped = computed(() => serverState.value === 'stopped')
  /** 服务器是否出错 */
  const isError = computed(() => serverState.value === 'error')
  /** 是否有可用的预览 URL */
  const hasPreviewUrl = computed(() => serverUrl.value !== null)

  /**
   * 完整的预览 URL（serverUrl + currentPreviewPath）
   * PreviewPane 的 iframe 应使用此值作为 src
   */
  const previewUrl = computed(() => {
    if (!serverUrl.value) return null
    const base = serverUrl.value.replace(/\/$/, '')
    const path = currentPreviewPath.value || '/'
    return base + path
  })


  // ============================================================
  // 事件监听管理
  // ============================================================

  /**
   * 初始化事件监听
   * 监听后端推送的服务器日志、就绪和状态变更事件
   */
  const setupListeners = async () => {
    // 先清理旧的监听
    await cleanupListeners()

    // 监听服务器日志
    const unlistenLog = await DevServerService.onServerLog(handleServerLog)
    unlistenFns.push(unlistenLog)

    // 监听服务器就绪
    const unlistenReady = await DevServerService.onServerReady(handleServerReady)
    unlistenFns.push(unlistenReady)

    // 监听服务器状态变更
    const unlistenState = await DevServerService.onServerStateChange(handleServerStateChange)
    unlistenFns.push(unlistenState)
  }

  /**
   * 清理所有事件监听
   */
  const cleanupListeners = async () => {
    for (const unlisten of unlistenFns) {
      unlisten()
    }
    unlistenFns = []
  }

  // ============================================================
  // 事件处理
  // ============================================================

  /**
   * 处理服务器日志事件
   */
  const handleServerLog = (payload: ServerLogPayload) => {
    const entry: ServerLogEntry = {
      message: payload.message,
      source: payload.source,
      timestamp: Date.now(),
    }
    logs.value.push(entry)
    // 保留最近 500 条日志
    if (logs.value.length > 500) {
      logs.value = logs.value.slice(-500)
    }
  }

  /**
   * 处理服务器就绪事件
   * 需求: 13.5 - 服务器启动成功后在 Preview_Pane 中加载 URL
   */
  const handleServerReady = (payload: ServerReadyPayload) => {
    serverUrl.value = payload.url
    serverPort.value = payload.port
    serverState.value = 'running'
    error.value = null
  }

  /**
   * 处理服务器状态变更事件
   */
  const handleServerStateChange = (payload: ServerStatePayload) => {
    serverState.value = payload.state
    if (payload.error) {
      error.value = payload.error
    }
    // 如果服务器停止或出错，清除 URL
    if (payload.state === 'stopped' || payload.state === 'error') {
      if (payload.state === 'stopped') {
        serverUrl.value = null
        serverPort.value = null
        serverPid.value = null
      }
    }
  }

  // ============================================================
  // 操作方法
  // ============================================================

  /**
   * 启动开发服务器
   *
   * 需求: 3.2 - 启动 VuePress 开发服务器
   * 需求: 13.4 - 自动检测可用端口
   *
   * @param path - 项目根目录路径
   * @param command - 启动命令，默认 "docs:dev"
   * @param packageManager - 包管理器，默认 "npm"
   * @param port - 指定端口（0 表示自动检测）
   */
  const startServer = async (
    path: string,
    command?: string,
    packageManager?: string,
    port?: number,
  ) => {
    if (isOperating.value) return

    isOperating.value = true
    error.value = null
    serverState.value = 'starting'
    projectPath.value = path
    logs.value = [] // 清空旧日志

    try {
      // 确保事件监听已设置
      await setupListeners()

      // 调用后端启动服务器
      const info = await DevServerService.startDevServer(path, command, packageManager, port)
      serverPid.value = info.pid
      serverPort.value = info.port
      // URL 将通过 devserver-ready 事件异步获取
    } catch (err) {
      const msg = err instanceof Error ? err.message : '启动开发服务器失败'
      error.value = msg
      serverState.value = 'error'
      // 记录错误到日志
      await ErrorLogService.error(
        'devserver',
        '启动开发服务器失败',
        `项目: ${path}, 命令: ${command}, 错误: ${msg}`,
      )
      console.error('启动开发服务器失败:', err)
    } finally {
      isOperating.value = false
    }
  }

  /**
   * 停止开发服务器
   *
   * 需求: 3.6 - 停止 VuePress 开发服务器
   * 需求: 13.8 - 终止服务器进程
   */
  const stopServer = async () => {
    if (!projectPath.value || isOperating.value) return

    isOperating.value = true

    try {
      await DevServerService.stopDevServer(projectPath.value)
      // 状态更新将通过 devserver-state 事件处理
      // 但也手动重置以确保一致性
      serverState.value = 'stopped'
      serverUrl.value = null
      serverPort.value = null
      serverPid.value = null
      error.value = null
    } catch (err) {
      const msg = err instanceof Error ? err.message : '停止开发服务器失败'
      error.value = msg
      // 记录错误到日志
      await ErrorLogService.error(
        'devserver',
        '停止开发服务器失败',
        `项目: ${projectPath.value}, 错误: ${msg}`,
      )
      console.error('停止开发服务器失败:', err)
    } finally {
      isOperating.value = false
    }
  }

  /**
   * 重启开发服务器
   *
   * 需求: 13.9 - 支持手动重启
   */
  const restartServer = async (command?: string, packageManager?: string, port?: number) => {
    if (!projectPath.value) return

    const path = projectPath.value

    // 先停止
    await stopServer()

    // 等待一小段时间确保端口释放
    await new Promise((resolve) => setTimeout(resolve, 500))

    // 再启动
    await startServer(path, command, packageManager, port)
  }

  /**
   * 刷新服务器状态
   * 从后端查询最新状态并更新 store
   */
  const refreshStatus = async () => {
    if (!projectPath.value) return

    try {
      const status = await DevServerService.getServerStatus(projectPath.value)
      serverState.value = status.state
      serverPid.value = status.pid
      serverUrl.value = status.url
      serverPort.value = status.port
      error.value = status.error
    } catch (err) {
      console.error('刷新服务器状态失败:', err)
    }
  }

  /**
   * 清除日志
   */
  const clearLogs = () => {
    logs.value = []
  }

  /**
   * 导航预览到指定路径
   * 将 permalink 路径拼接到 serverUrl 上，触发 iframe 跳转
   *
   * @param path - 目标路径，如 "/blog/be2rgtx2/"
   */
  const navigateTo = (path: string) => {
    currentPreviewPath.value = path
  }

  /**
   * 重置所有状态
   * 在切换项目或关闭应用时调用
   *
   * 需求: 13.10 - 切换项目时停止当前服务器
   */
  const reset = async () => {
    // 如果有运行中的服务器，先停止
    if (serverState.value === 'running' || serverState.value === 'starting') {
      await stopServer()
    }

    // 清理事件监听
    await cleanupListeners()

    // 重置所有状态
    serverState.value = 'stopped'
    serverUrl.value = null
    serverPort.value = null
    serverPid.value = null
    error.value = null
    logs.value = []
    projectPath.value = null
    isOperating.value = false
    currentPreviewPath.value = null
  }

  return {
    // 状态
    serverState,
    serverUrl,
    serverPort,
    serverPid,
    error,
    logs,
    projectPath,
    isOperating,
    currentPreviewPath,
    // 计算属性
    isRunning,
    isStarting,
    isStopped,
    isError,
    hasPreviewUrl,
    previewUrl,
    // 方法
    startServer,
    stopServer,
    restartServer,
    refreshStatus,
    clearLogs,
    navigateTo,
    reset,
    setupListeners,
    cleanupListeners,
  }
})
