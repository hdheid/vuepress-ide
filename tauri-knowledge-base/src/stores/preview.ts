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
import { debounceWithMaxWait, throttle } from '../utils/debounce'
import type { UnlistenFn } from '@tauri-apps/api/event'

// ============================================================
// 预览更新频率控制常量
// 需求 12.6: 使用防抖技术优化预览更新频率
// ============================================================

/**
 * 预览导航防抖延迟（毫秒）
 * 在此时间内连续触发 scheduleNavigate 只会应用最后一次路径
 */
const NAVIGATE_DEBOUNCE_MS = 200

/**
 * 预览导航最大等待时间（毫秒）
 * 即使用户持续高频切换，也保证 1 秒内至少会有一次预览刷新，
 * 避免"一直输入就永远看不到更新"的坏情况
 */
const NAVIGATE_MAX_WAIT_MS = 1000

/**
 * iframe 手动刷新节流间隔（毫秒）
 * 防止用户连点刷新按钮导致 iframe 反复重置
 */
const REFRESH_THROTTLE_MS = 500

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
   * 导航预览到指定路径（立即生效，不做频率控制）
   * 将 permalink 路径拼接到 serverUrl 上，触发 iframe 跳转
   *
   * 需求 12.6: 频率敏感的调用路径请使用 scheduleNavigate
   *
   * @param path - 目标路径，如 "/blog/be2rgtx2/"
   */
  const navigateTo = (path: string) => {
    currentPreviewPath.value = path
  }

  /**
   * 节流式的预览导航入口
   *
   * 使用 debounceWithMaxWait（防抖 + 最大等待上界）合并高频切换：
   * - 快速切换文件/快速修改 permalink 时，合并为一次 iframe 跳转，避免反复重载
   * - 如果用户持续切换（超过 NAVIGATE_MAX_WAIT_MS），强制应用最新的路径，保证可见性
   *
   * 需求 12.6: 使用防抖技术优化预览更新频率
   *
   * @param path - 目标路径
   */
  const scheduleNavigate: (path: string) => void = debounceWithMaxWait(
    (path: unknown) => {
      currentPreviewPath.value = path as string
    },
    NAVIGATE_DEBOUNCE_MS,
    NAVIGATE_MAX_WAIT_MS,
  )

  /**
   * 立即应用待处理的预览导航（跳过防抖延迟）
   * 用于用户显式点击刷新时确保最新状态被应用
   */
  const flushScheduledNavigate = () => {
    ;(scheduleNavigate as unknown as { flush: () => void }).flush()
  }

  /**
   * 取消任何待处理的预览导航
   * 用于切换项目、卸载组件等场景，避免旧路径被延迟应用
   */
  const cancelScheduledNavigate = () => {
    ;(scheduleNavigate as unknown as { cancel: () => void }).cancel()
  }

  /**
   * 节流式的手动刷新请求器
   *
   * PreviewPane 可通过返回的函数订阅刷新事件，在节流窗口内
   * 重复调用只会触发一次实际的 iframe 重载。
   *
   * 需求 12.6: 使用节流技术限制手动刷新频率
   */
  const createThrottledRefresher = (refreshFn: () => void) => {
    return throttle(refreshFn, REFRESH_THROTTLE_MS)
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

    // 取消任何待处理的预览导航，避免旧路径影响新项目
    cancelScheduledNavigate()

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
    scheduleNavigate,
    flushScheduledNavigate,
    cancelScheduledNavigate,
    createThrottledRefresher,
    reset,
    setupListeners,
    cleanupListeners,
  }
})
