/**
 * 文件系统 Store
 * 管理文件树状态、文件操作和文件系统监控
 *
 * 需求: 5.1 - 显示 Docs_Directory 的完整目录结构
 * 需求: 5.2 - 点击文件树中的文件在编辑器中打开
 * 需求: 5.4 - 创建新文件或文件夹后立即更新文件树
 * 需求: 2.1 - 打开 Markdown 文件并显示内容
 * 需求: 2.3 - 保存文件到磁盘
 */

import { defineStore } from 'pinia'
import { ref, computed } from 'vue'
import { FileService, type TreeNode, type FileChangeEvent } from '../services/filesystem'
import { BackupService } from '../services/backup'
import { ErrorLogService } from '../services/error-log'
import type { UnlistenFn } from '@tauri-apps/api/event'

// 导出类型供外部使用
export type { TreeNode, FileChangeEvent }

/**
 * 文件系统 Store
 */
export const useFileSystemStore = defineStore('filesystem', () => {
  // ============================================================
  // 状态
  // ============================================================

  /** 文件树数据 */
  const treeData = ref<TreeNode[]>([])
  /** 当前根目录路径（被监控的目录） */
  const rootPath = ref<string | null>(null)
  /** 是否正在加载文件树 */
  const isLoading = ref(false)
  /** 错误信息 */
  const error = ref<string | null>(null)
  /** 当前选中的节点路径 */
  const selectedNodePath = ref<string | null>(null)
  /** 展开的节点路径集合 */
  const expandedKeys = ref<Set<string>>(new Set())

  /** 文件变化事件监听取消函数（内部管理） */
  let fileChangeUnlisten: UnlistenFn | null = null

  // ============================================================
  // 计算属性
  // ============================================================

  /** 是否已加载文件树 */
  const hasTree = computed(() => treeData.value.length > 0)
  /** 展开的节点路径数组（用于组件绑定） */
  const expandedKeysArray = computed(() => Array.from(expandedKeys.value))

  // ============================================================
  // 文件树操作
  // ============================================================

  /**
   * 加载指定目录的文件树
   *
   * @param path - 目录的完整路径
   */
  const loadTree = async (path: string) => {
    isLoading.value = true
    error.value = null

    try {
      const tree = await FileService.getDirectoryTree(path)
      treeData.value = tree
      rootPath.value = path
    } catch (err) {
      const msg = err instanceof Error ? err.message : '加载文件树失败'
      error.value = msg
      console.error('加载文件树失败:', err)
    } finally {
      isLoading.value = false
    }
  }

  /**
   * 刷新当前文件树
   * 重新加载当前根目录的文件树数据
   */
  const refreshTree = async () => {
    if (rootPath.value) {
      await loadTree(rootPath.value)
    }
  }

  /**
   * 设置选中的节点
   *
   * @param path - 节点路径，null 表示取消选中
   */
  const setSelectedNode = (path: string | null) => {
    selectedNodePath.value = path
  }

  /**
   * 切换节点展开/折叠状态
   *
   * @param key - 节点的 key（路径）
   */
  const toggleExpanded = (key: string) => {
    if (expandedKeys.value.has(key)) {
      expandedKeys.value.delete(key)
    } else {
      expandedKeys.value.add(key)
    }
  }

  /**
   * 设置节点为展开状态
   *
   * @param key - 节点的 key（路径）
   */
  const expandNode = (key: string) => {
    expandedKeys.value.add(key)
  }

  // ============================================================
  // 文件操作
  // ============================================================

  /**
   * 读取文件内容
   * 需求 11.1: 读取失败时记录详细错误信息
   *
   * @param path - 文件路径
   * @returns 文件内容字符串
   */
  const readFile = async (path: string): Promise<string> => {
    try {
      return await FileService.readFile(path)
    } catch (err) {
      const msg = err instanceof Error ? err.message : '读取文件失败'
      error.value = msg
      // 需求 11.1: 记录详细错误信息
      await ErrorLogService.error('filesystem', `读取文件失败: ${path}`, msg)
      throw err
    }
  }

  /**
   * 保存文件内容
   * 需求 11.2: 写入失败时保留编辑器中的内容
   *
   * @param path - 文件路径
   * @param content - 文件内容
   */
  const writeFile = async (path: string, content: string) => {
    try {
      await FileService.writeFile(path, content)
    } catch (err) {
      const msg = err instanceof Error ? err.message : '保存文件失败'
      error.value = msg
      // 需求 11.1: 记录详细错误信息
      await ErrorLogService.error('filesystem', `写入文件失败: ${path}`, msg)
      throw err
    }
  }

  /**
   * 创建新文件并刷新文件树
   *
   * @param path - 新文件的完整路径
   */
  const createFile = async (path: string) => {
    try {
      await FileService.createFile(path)
      // 创建成功后刷新文件树
      await refreshTree()
    } catch (err) {
      const msg = err instanceof Error ? err.message : '创建文件失败'
      error.value = msg
      throw err
    }
  }

  /**
   * 创建新目录并刷新文件树
   *
   * @param path - 新目录的完整路径
   */
  const createDirectory = async (path: string) => {
    try {
      await FileService.createDirectory(path)
      // 创建成功后刷新文件树
      await refreshTree()
    } catch (err) {
      const msg = err instanceof Error ? err.message : '创建目录失败'
      error.value = msg
      throw err
    }
  }

  /**
   * 重命名文件或目录并刷新文件树
   * 需求 11.6: 在破坏性操作前创建备份
   *
   * @param oldPath - 原路径
   * @param newPath - 新路径
   */
  const renamePath = async (oldPath: string, newPath: string) => {
    try {
      // 需求 11.6: 重命名前创建备份（重命名可能导致数据丢失）
      try {
        await BackupService.createBackup(oldPath)
      } catch (backupErr) {
        // 备份失败不阻止重命名，但记录警告
        const msg = backupErr instanceof Error ? backupErr.message : '备份失败'
        await ErrorLogService.warn('filesystem', `重命名前备份失败: ${oldPath}`, msg)
        console.warn('重命名前备份失败:', backupErr)
      }

      await FileService.renamePath(oldPath, newPath)
      // 如果重命名的是当前选中的节点，更新选中路径
      if (selectedNodePath.value === oldPath) {
        selectedNodePath.value = newPath
      }
      // 重命名成功后刷新文件树
      await refreshTree()
    } catch (err) {
      const msg = err instanceof Error ? err.message : '重命名失败'
      error.value = msg
      throw err
    }
  }

  /**
   * 删除文件或目录并刷新文件树
   * 需求 11.6: 在执行破坏性操作前创建备份
   *
   * @param path - 要删除的路径
   */
  const deletePath = async (path: string) => {
    try {
      // 需求 11.6: 删除前创建备份
      try {
        await BackupService.createBackup(path)
      } catch (backupErr) {
        // 备份失败不阻止删除，但记录警告
        const msg = backupErr instanceof Error ? backupErr.message : '备份失败'
        await ErrorLogService.warn('filesystem', `删除前备份失败: ${path}`, msg)
        console.warn('删除前备份失败:', backupErr)
      }

      await FileService.deletePath(path)
      // 如果删除的是当前选中的节点，清除选中状态
      if (selectedNodePath.value === path) {
        selectedNodePath.value = null
      }
      // 删除成功后刷新文件树
      await refreshTree()
    } catch (err) {
      const msg = err instanceof Error ? err.message : '删除失败'
      error.value = msg
      await ErrorLogService.error('filesystem', `删除失败: ${path}`, msg)
      throw err
    }
  }

  // ============================================================
  // 文件系统监控
  // ============================================================

  /**
   * 开始监控目录并自动刷新文件树
   *
   * 启动后端文件监控，并注册前端事件监听器
   * 当文件发生变化时自动刷新文件树
   *
   * @param path - 要监控的目录路径
   */
  const startWatching = async (path: string) => {
    try {
      // 先停止之前的监控
      await stopWatching()

      // 启动后端文件监控
      await FileService.watchDirectory(path)

      // 注册前端事件监听器，文件变化时自动刷新文件树
      fileChangeUnlisten = await FileService.onFileChanged((_event: FileChangeEvent) => {
        // 文件变化时刷新文件树
        refreshTree()
      })
    } catch (err) {
      console.error('启动文件监控失败:', err)
    }
  }

  /**
   * 停止当前目录监控
   */
  const stopWatching = async () => {
    // 取消前端事件监听
    if (fileChangeUnlisten) {
      fileChangeUnlisten()
      fileChangeUnlisten = null
    }

    // 停止后端文件监控
    if (rootPath.value) {
      try {
        await FileService.unwatchDirectory(rootPath.value)
      } catch {
        // 停止监控失败不影响后续操作（可能本来就没在监控）
      }
    }
  }

  // ============================================================
  // 清理
  // ============================================================

  /**
   * 重置 store 状态并停止监控
   */
  const reset = async () => {
    await stopWatching()
    treeData.value = []
    rootPath.value = null
    isLoading.value = false
    error.value = null
    selectedNodePath.value = null
    expandedKeys.value.clear()
  }

  return {
    // 状态
    treeData,
    rootPath,
    isLoading,
    error,
    selectedNodePath,
    expandedKeys,
    // 计算属性
    hasTree,
    expandedKeysArray,
    // 文件树操作
    loadTree,
    refreshTree,
    setSelectedNode,
    toggleExpanded,
    expandNode,
    // 文件操作
    readFile,
    writeFile,
    createFile,
    createDirectory,
    renamePath,
    deletePath,
    // 文件监控
    startWatching,
    stopWatching,
    // 清理
    reset,
  }
})
