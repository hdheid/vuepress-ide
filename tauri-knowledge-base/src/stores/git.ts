/**
 * Git Store
 * 管理 Git 仓库状态和操作
 *
 * 需求 6.1: 保存所有已修改的文件到磁盘
 * 需求 6.2: 暂存所有更改并创建 Git 提交
 * 需求 6.4: 将本地提交推送到远程仓库
 * 需求 6.5: Git 操作失败时显示错误消息并提供详细错误信息
 * 需求 6.6: 显示当前 Git 状态（分支名称、未提交更改数量）
 * 需求 6.7: 提供初始化 Git 仓库的选项
 * 需求 6.8: 推送前检查远程仓库配置
 * 需求 11.7: Git 操作产生冲突时提供清晰的冲突解决指导
 */

import { defineStore } from 'pinia'
import { ref, computed } from 'vue'
import { GitService, parseGitError } from '../services/git'
import type { GitStatus, CommitResult, GitErrorInfo } from '../services/git'
import { ErrorLogService } from '../services/error-log'

export type { GitStatus, CommitResult, GitErrorInfo }

export const useGitStore = defineStore('git', () => {
  // ============================================================
  // 状态
  // ============================================================

  /** 当前仓库路径 */
  const repoPath = ref<string | null>(null)
  /** 当前目录是否为 Git 仓库 */
  const isRepo = ref(false)
  /** Git 仓库状态 */
  const status = ref<GitStatus | null>(null)
  /** 是否正在加载状态 */
  const isLoading = ref(false)
  /** 是否正在执行提交操作 */
  const isCommitting = ref(false)
  /** 是否正在执行推送操作 */
  const isPushing = ref(false)
  /** 是否正在初始化仓库 */
  const isInitializing = ref(false)
  /** 简单错误消息（向后兼容） */
  const error = ref<string | null>(null)
  /** 结构化错误信息（包含类型、详情和建议） */
  const errorInfo = ref<GitErrorInfo | null>(null)
  /** 最近一次提交结果 */
  const lastCommit = ref<CommitResult | null>(null)

  // ============================================================
  // 计算属性
  // ============================================================

  /** 当前分支名称 */
  const branch = computed(() => status.value?.branch || '')

  /** 是否配置了远程仓库 */
  const hasRemote = computed(() => status.value?.has_remote || false)

  /** 已修改文件数量 */
  const modifiedCount = computed(() => status.value?.modified_files.length || 0)

  /** 未跟踪文件数量 */
  const untrackedCount = computed(() => status.value?.untracked_files.length || 0)

  /** 已暂存文件数量 */
  const stagedCount = computed(() => status.value?.staged_files.length || 0)

  /** 总变更数量（已修改 + 未跟踪） */
  const totalChanges = computed(() => modifiedCount.value + untrackedCount.value)

  /** 是否有未提交的变更 */
  const hasChanges = computed(() => totalChanges.value > 0 || stagedCount.value > 0)

  /** 是否正在执行任何操作 */
  const isBusy = computed(
    () => isLoading.value || isCommitting.value || isPushing.value || isInitializing.value
  )

  /** 是否存在合并冲突 */
  const hasConflict = computed(() => errorInfo.value?.kind === 'MergeConflict')

  // ============================================================
  // 内部辅助方法
  // ============================================================

  /**
   * 设置结构化错误信息
   * 同时更新 error（简单消息）和 errorInfo（结构化信息）
   * 并记录到错误日志
   */
  const setError = async (err: unknown) => {
    const info = parseGitError(err)
    errorInfo.value = info
    error.value = info.message
    // 记录错误到日志文件
    await ErrorLogService.error(
      'git',
      `Git 操作失败: ${info.kind}`,
      `仓库: ${repoPath.value}, 消息: ${info.message}, 建议: ${info.suggestions?.join(', ') || '无'}`,
    )
  }

  // ============================================================
  // 方法
  // ============================================================

  /**
   * 设置仓库路径并刷新状态
   * 在项目打开时调用，初始化 Git 状态
   *
   * @param path - 项目/仓库根目录路径
   */
  const setRepoPath = async (path: string) => {
    repoPath.value = path
    error.value = null
    errorInfo.value = null
    lastCommit.value = null
    await refreshStatus()
  }

  /**
   * 刷新 Git 仓库状态
   * 从后端获取最新的仓库状态信息
   */
  const refreshStatus = async () => {
    if (!repoPath.value) return

    isLoading.value = true
    error.value = null
    errorInfo.value = null

    try {
      const result = await GitService.getStatus(repoPath.value)
      status.value = result
      isRepo.value = true
    } catch (err) {
      // 获取状态失败通常意味着不是 Git 仓库
      status.value = null
      isRepo.value = false
      // 不将"非 Git 仓库"视为错误，只在控制台记录
      console.warn('获取 Git 状态失败:', err)
    } finally {
      isLoading.value = false
    }
  }

  /**
   * 暂存所有更改并创建提交
   *
   * 需求 6.2: 暂存所有更改并创建一个 Git 提交
   * 需求 6.5: 操作失败时显示详细错误信息
   *
   * @param message - 提交消息
   * @returns 提交结果，如果失败返回 null
   */
  const commitAll = async (message: string): Promise<CommitResult | null> => {
    if (!repoPath.value) {
      error.value = '未打开项目'
      errorInfo.value = null
      return null
    }

    isCommitting.value = true
    error.value = null
    errorInfo.value = null

    try {
      // 先暂存所有更改
      await GitService.stageAll(repoPath.value)
      // 然后创建提交
      const result = await GitService.commit(repoPath.value, message)
      lastCommit.value = result
      // 提交后刷新状态
      await refreshStatus()
      return result
    } catch (err) {
      await setError(err)
      return null
    } finally {
      isCommitting.value = false
    }
  }

  /**
   * 推送到远程仓库
   *
   * 需求 6.4: 将本地提交推送到远程仓库
   * 需求 6.5: 操作失败时显示详细错误信息
   * 需求 6.8: 推送前检查远程仓库配置
   *
   * @returns 推送是否成功
   */
  const push = async (): Promise<boolean> => {
    if (!repoPath.value) {
      error.value = '未打开项目'
      errorInfo.value = null
      return false
    }

    // 推送前检查远程仓库配置
    if (!hasRemote.value) {
      errorInfo.value = {
        kind: 'NoRemote',
        message: '未配置远程仓库 (origin)，请先添加远程仓库',
        detail: null,
        suggestions: [
          '请先添加远程仓库，例如: git remote add origin <仓库地址>',
          '可以在终端中执行上述命令后重试',
        ],
      }
      error.value = errorInfo.value.message
      return false
    }

    isPushing.value = true
    error.value = null
    errorInfo.value = null

    try {
      await GitService.push(repoPath.value)
      // 推送后刷新状态
      await refreshStatus()
      return true
    } catch (err) {
      await setError(err)
      return false
    } finally {
      isPushing.value = false
    }
  }

  /**
   * 初始化 Git 仓库
   *
   * 需求 6.7: 提供初始化 Git 仓库的选项
   *
   * @returns 初始化是否成功
   */
  const initRepo = async (): Promise<boolean> => {
    if (!repoPath.value) {
      error.value = '未打开项目'
      errorInfo.value = null
      return false
    }

    isInitializing.value = true
    error.value = null
    errorInfo.value = null

    try {
      await GitService.init(repoPath.value)
      // 初始化后刷新状态
      await refreshStatus()
      return true
    } catch (err) {
      await setError(err)
      return false
    } finally {
      isInitializing.value = false
    }
  }

  /**
   * 清除错误信息
   */
  const clearError = () => {
    error.value = null
    errorInfo.value = null
  }

  /**
   * 重置所有状态
   * 在项目关闭时调用
   */
  const reset = () => {
    repoPath.value = null
    isRepo.value = false
    status.value = null
    isLoading.value = false
    isCommitting.value = false
    isPushing.value = false
    isInitializing.value = false
    error.value = null
    errorInfo.value = null
    lastCommit.value = null
  }

  return {
    // 状态
    repoPath,
    isRepo,
    status,
    isLoading,
    isCommitting,
    isPushing,
    isInitializing,
    error,
    errorInfo,
    lastCommit,
    // 计算属性
    branch,
    hasRemote,
    modifiedCount,
    untrackedCount,
    stagedCount,
    totalChanges,
    hasChanges,
    isBusy,
    hasConflict,
    // 方法
    setRepoPath,
    refreshStatus,
    commitAll,
    push,
    initRepo,
    clearError,
    reset,
  }
})
