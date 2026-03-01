/**
 * 加载状态 Store
 * 管理全局加载指示器的显示状态
 *
 * 需求 8.6: 在执行长时间操作时显示加载指示器
 */

import { defineStore } from 'pinia'
import { ref, computed } from 'vue'

/** 加载任务接口 */
export interface LoadingTask {
  /** 任务 ID */
  id: string
  /** 加载提示消息 */
  message: string
  /** 任务开始时间 */
  startTime: number
}

// 加载状态 Store
export const useLoadingStore = defineStore('loading', () => {
  // ============================================================
  // 状态
  // ============================================================

  /** 当前活跃的加载任务列表 */
  const tasks = ref<LoadingTask[]>([])

  /** 任务 ID 计数器 */
  let taskIdCounter = 0

  // ============================================================
  // 计算属性
  // ============================================================

  /** 是否有活跃的加载任务 */
  const isLoading = computed(() => tasks.value.length > 0)

  /** 当前显示的加载消息（显示最新的任务消息） */
  const currentMessage = computed(() => {
    if (tasks.value.length === 0) return ''
    return tasks.value[tasks.value.length - 1].message
  })

  /** 活跃任务数量 */
  const taskCount = computed(() => tasks.value.length)

  // ============================================================
  // 方法
  // ============================================================

  /**
   * 开始一个加载任务
   * 返回任务 ID，用于后续停止任务
   *
   * @param message - 加载提示消息
   * @returns 任务 ID
   *
   * @example
   * ```typescript
   * const taskId = loadingStore.startLoading('正在保存文件...')
   * try {
   *   await saveFile()
   * } finally {
   *   loadingStore.stopLoading(taskId)
   * }
   * ```
   */
  const startLoading = (message: string): string => {
    const id = `task-${++taskIdCounter}`
    const task: LoadingTask = {
      id,
      message,
      startTime: Date.now(),
    }
    tasks.value.push(task)
    return id
  }

  /**
   * 停止指定的加载任务
   *
   * @param taskId - 任务 ID
   */
  const stopLoading = (taskId: string) => {
    const index = tasks.value.findIndex((t) => t.id === taskId)
    if (index !== -1) {
      tasks.value.splice(index, 1)
    }
  }

  /**
   * 停止所有加载任务
   */
  const stopAllLoading = () => {
    tasks.value = []
  }

  /**
   * 包装异步操作，自动管理加载状态
   *
   * @param message - 加载提示消息
   * @param fn - 异步操作函数
   * @returns 异步操作的返回值
   *
   * @example
   * ```typescript
   * const result = await loadingStore.withLoading(
   *   '正在加载项目...',
   *   async () => {
   *     return await loadProject(path)
   *   }
   * )
   * ```
   */
  const withLoading = async <T>(message: string, fn: () => Promise<T>): Promise<T> => {
    const taskId = startLoading(message)
    try {
      return await fn()
    } finally {
      stopLoading(taskId)
    }
  }

  /**
   * 清理超时的任务（超过 30 秒的任务）
   * 防止因异常导致任务未正常停止而一直显示加载状态
   */
  const cleanupTimeoutTasks = () => {
    const now = Date.now()
    const timeout = 30000 // 30 秒
    tasks.value = tasks.value.filter((task) => now - task.startTime < timeout)
  }

  // 定期清理超时任务
  setInterval(cleanupTimeoutTasks, 10000) // 每 10 秒检查一次

  return {
    // 状态
    tasks,
    // 计算属性
    isLoading,
    currentMessage,
    taskCount,
    // 方法
    startLoading,
    stopLoading,
    stopAllLoading,
    withLoading,
    cleanupTimeoutTasks,
  }
})
