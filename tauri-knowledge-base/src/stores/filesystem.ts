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
  /**
   * 正在懒加载的目录路径集合
   * 用于防止重复发起加载请求，并让 UI 显示加载中状态
   */
  const loadingDirs = ref<Set<string>>(new Set())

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
   *
   * 重新加载根目录，并保留已展开目录的懒加载子节点状态：
   * - 已展开的目录在新树中仍保持展开并重新加载其子节点
   * - 未展开的目录保持懒加载占位（children = undefined）
   *
   * 此优化避免了文件变化时一次性全量加载整棵树（需求 12.5）
   */
  const refreshTree = async () => {
    if (!rootPath.value) return
    // 先记录当前展开状态
    const prevExpanded = new Set(expandedKeys.value)
    // 重新加载根目录（触发后端懒加载判定）
    await loadTree(rootPath.value)
    // 为之前已展开的目录重新按需加载子节点
    // 仅加载确实存在于新树中的节点（可能已被外部删除）
    for (const key of prevExpanded) {
      if (findNode(treeData.value, key)) {
        await ensureChildrenLoaded(key)
      } else {
        // 节点已不存在，移除展开状态
        expandedKeys.value.delete(key)
      }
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
   * 当展开一个未加载子节点的目录时，会自动触发懒加载（需求 12.5）
   *
   * @param key - 节点的 key（路径）
   */
  const toggleExpanded = async (key: string) => {
    if (expandedKeys.value.has(key)) {
      expandedKeys.value.delete(key)
    } else {
      expandedKeys.value.add(key)
      // 懒加载：展开目录时按需加载其子节点
      await ensureChildrenLoaded(key)
    }
  }

  /**
   * 设置节点为展开状态
   *
   * @param key - 节点的 key（路径）
   */
  const expandNode = async (key: string) => {
    expandedKeys.value.add(key)
    // 同样触发懒加载
    await ensureChildrenLoaded(key)
  }

  /**
   * 确保指定目录节点的子节点已加载
   *
   * 在树数据中查找节点，如果其 children 为 undefined（懒加载未加载），
   * 则调用 getDirectoryChildren 按需加载并更新节点
   *
   * 需求 12.5: 文件树懒加载，避免一次性加载所有深层子目录
   *
   * @param key - 目录节点的 key（完整路径）
   */
  const ensureChildrenLoaded = async (key: string) => {
    // 防止重复加载
    if (loadingDirs.value.has(key)) return

    // 在树中查找节点（深度优先搜索）
    const node = findNode(treeData.value, key)
    if (!node || node.type !== 'directory') return

    // 如果 children 已经加载（数组），无需重复加载
    // 懒加载未加载的节点 children 为 undefined
    if (node.children !== undefined) return

    loadingDirs.value.add(key)
    try {
      const children = await FileService.getDirectoryChildren(node.path)
      // 直接修改节点的 children（Vue 响应式会检测到深层变化）
      node.children = children
    } catch (err) {
      const msg = err instanceof Error ? err.message : '加载子目录失败'
      error.value = msg
      console.error('懒加载目录失败:', node.path, err)
      // 失败时仍标记为已加载（空数组），避免反复重试
      node.children = []
    } finally {
      loadingDirs.value.delete(key)
    }
  }

  /**
   * 在文件树中递归查找指定 key 的节点
   * 用于懒加载时定位需要更新的节点
   */
  const findNode = (nodes: TreeNode[], key: string): TreeNode | null => {
    for (const node of nodes) {
      if (node.key === key) return node
      if (node.children && node.children.length > 0) {
        const found = findNode(node.children, key)
        if (found) return found
      }
    }
    return null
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
    loadingDirs.value.clear()
  }

  return {
    // 状态
    treeData,
    rootPath,
    isLoading,
    error,
    selectedNodePath,
    expandedKeys,
    loadingDirs,
    // 计算属性
    hasTree,
    expandedKeysArray,
    // 文件树操作
    loadTree,
    refreshTree,
    setSelectedNode,
    toggleExpanded,
    expandNode,
    ensureChildrenLoaded,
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
