/**
 * 编辑器 Store
 * 管理编辑器状态、当前打开的文件、文件加载/保存、光标位置跟踪、
 * 未保存状态指示、撤销/重做历史
 *
 * 需求 2.1: 打开 Markdown 文件并应用语法高亮
 * 需求 2.2: 实时捕获输入内容
 * 需求 2.3: 使用快捷键保存当前文件到磁盘
 * 需求 2.4: 显示未保存状态指示器
 * 需求 2.5: 支持常见的文本编辑操作（撤销、重做、复制、粘贴、查找、替换）
 */

import { defineStore } from 'pinia'
import { ref, computed, watch } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { FileService } from '../services/filesystem'
import { ErrorLogService } from '../services/error-log'
import { RecoveryService } from '../services/recovery'

// 文件信息接口
export interface FileInfo {
  path: string
  name: string
  type: 'file' | 'directory'
  size: number
  modified: number
  gitStatus?: GitFileStatus
}

// Git 文件状态类型
export type GitFileStatus = 'modified' | 'untracked' | 'staged' | 'clean' | 'deleted'

// 光标位置接口
export interface Position {
  line: number
  column: number
}

// 撤销/重做状态接口
export interface UndoRedoState {
  /** 是否可以撤销 */
  canUndo: boolean
  /** 是否可以重做 */
  canRedo: boolean
}

/** 应用标题前缀 */
const APP_TITLE = 'Tauri 知识库管理器'

// 编辑器 Store - 管理编辑器状态和当前打开的文件
export const useEditorStore = defineStore('editor', () => {
  // ============================================================
  // 状态
  // ============================================================

  /** 当前打开的文件信息 */
  const currentFile = ref<FileInfo | null>(null)
  /** 编辑器中的文件内容 */
  const content = ref('')
  /** 文件加载时的原始内容（用于精确判断是否有修改） */
  const originalContent = ref('')
  /** 文件是否有未保存的修改 */
  const isDirty = ref(false)
  /** 当前光标位置 */
  const cursorPosition = ref<Position>({ line: 1, column: 1 })
  /** 字数统计 */
  const wordCount = ref(0)
  /** 字符数统计 */
  const charCount = ref(0)
  /** 是否正在保存 */
  const isSaving = ref(false)
  /** 保存错误信息 */
  const saveError = ref<string | null>(null)
  /** 文件加载错误信息 */
  const loadError = ref<string | null>(null)
  /** 撤销/重做状态（由 Monaco Editor 实例同步） */
  const undoRedoState = ref<UndoRedoState>({ canUndo: false, canRedo: false })
  /** 文件外部修改检测状态 */
  const externalModificationDetected = ref(false)
  /** 外部修改的文件路径 */
  const externalModifiedPath = ref<string | null>(null)
  /** 文件监听取消函数 */
  let fileWatchUnlisten: (() => void) | null = null

  // ============================================================
  // 计算属性
  // ============================================================

  /** 是否有打开的文件 */
  const hasFile = computed(() => currentFile.value !== null)
  /** 当前文件名 */
  const fileName = computed(() => currentFile.value?.name || '')
  /** 当前文件路径 */
  const filePath = computed(() => currentFile.value?.path || '')
  /** 总行数 */
  const lineCount = computed(() => {
    return content.value.split('\n').length
  })
  /** 窗口标题（包含文件名和未保存指示） */
  const windowTitle = computed(() => {
    if (!currentFile.value) return APP_TITLE
    const dirtyMark = isDirty.value ? '● ' : ''
    return `${dirtyMark}${currentFile.value.name} - ${APP_TITLE}`
  })

  // ============================================================
  // 窗口标题同步
  // ============================================================

  /**
   * 监听窗口标题变化，自动更新 Tauri 窗口标题
   * 需求 2.4: 在标题栏显示未保存状态指示器
   */
  watch(windowTitle, async (title) => {
    try {
      const appWindow = getCurrentWindow()
      await appWindow.setTitle(title)
    } catch (err) {
      // 在非 Tauri 环境（如测试）中忽略错误
      console.warn('无法更新窗口标题:', err)
    }
  })

  // ============================================================
  // 方法
  // ============================================================

  /**
   * 加载文件到编辑器
   * 设置文件信息和内容，重置脏标记和统计信息
   *
   * @param file - 文件信息
   * @param fileContent - 文件内容
   */
  const loadFile = (file: FileInfo, fileContent: string) => {
    currentFile.value = file
    content.value = fileContent
    originalContent.value = fileContent
    isDirty.value = false
    saveError.value = null
    loadError.value = null
    externalModificationDetected.value = false
    externalModifiedPath.value = null
    // 重置撤销/重做状态（新文件加载后由 Monaco 重新同步）
    undoRedoState.value = { canUndo: false, canRedo: false }
    updateStats()
    // 开始监听当前文件的外部修改
    startWatchingCurrentFile()
  }

  /**
   * 从磁盘打开文件到编辑器
   * 封装文件读取和加载流程，统一处理错误
   *
   * 需求 11.1: 文件读取失败时显示错误消息并记录详细错误信息
   * 需求 11.2: 保护编辑器中已有的内容不被覆盖
   *
   * @param path - 文件的完整路径
   * @returns 是否成功打开文件
   */
  const openFile = async (path: string): Promise<boolean> => {
    loadError.value = null

    try {
      const fileContent = await FileService.readFile(path)
      const separator = path.includes('\\') ? '\\' : '/'
      const name = path.split(separator).pop() || ''
      loadFile(
        {
          path,
          name,
          type: 'file',
          size: fileContent.length,
          modified: Date.now(),
        },
        fileContent,
      )
      return true
    } catch (err) {
      const msg = err instanceof Error ? err.message : '读取文件失败'
      loadError.value = msg
      // 需求 11.1: 记录详细错误信息到日志
      await ErrorLogService.error('editor', `打开文件失败: ${path}`, msg)
      // 需求 11.2: 不清除编辑器中已有的内容
      return false
    }
  }

  /**
   * 更新文件内容（由编辑器内容变化触发）
   * 通过与原始内容比较来精确判断是否有修改
   *
   * 需求 2.2: 实时捕获输入内容
   * 需求 2.4: 显示未保存状态指示器
   *
   * @param newContent - 新的文件内容
   */
  const updateContent = (newContent: string) => {
    content.value = newContent
    // 通过与原始内容比较来精确判断脏状态
    // 如果用户撤销所有修改回到原始内容，isDirty 应为 false
    isDirty.value = newContent !== originalContent.value
    updateStats()
  }

  /**
   * 更新撤销/重做状态
   * 由 EditorPane 组件在 Monaco Editor 内容变化时调用
   *
   * 需求 2.5: 支持撤销、重做操作
   *
   * @param canUndo - 是否可以撤销
   * @param canRedo - 是否可以重做
   */
  const updateUndoRedoState = (canUndo: boolean, canRedo: boolean) => {
    undoRedoState.value = { canUndo, canRedo }
  }

  /**
   * 更新光标位置
   * 由编辑器光标变化事件触发
   *
   * @param line - 行号（从 1 开始）
   * @param column - 列号（从 1 开始）
   */
  const setCursorPosition = (line: number, column: number) => {
    cursorPosition.value = { line, column }
  }

  /**
   * 保存当前文件到磁盘
   * 调用后端 write_file 命令将编辑器内容写入文件
   *
   * 需求 2.3: 使用快捷键保存当前文件到磁盘
   * 需求 11.1: 写入失败时记录详细错误信息
   * 需求 11.2: 写入失败时保留编辑器中的内容
   *
   * @returns 保存是否成功
   */
  const saveFile = async (): Promise<boolean> => {
    // 没有打开的文件或没有修改，无需保存
    if (!currentFile.value || !isDirty.value) return true

    isSaving.value = true
    saveError.value = null

    try {
      await FileService.writeFile(currentFile.value.path, content.value)
      // 保存成功后，更新原始内容为当前内容
      originalContent.value = content.value
      isDirty.value = false
      // 保存成功后清除恢复数据和错误状态
      loadError.value = null
      await RecoveryService.clearRecoveryData()
      return true
    } catch (err) {
      const msg = err instanceof Error ? err.message : '保存文件失败'
      saveError.value = msg
      // 需求 11.1: 记录详细错误信息到日志
      await ErrorLogService.error(
        'editor',
        `保存文件失败: ${currentFile.value.path}`,
        msg,
      )
      console.error('保存文件失败:', err)
      // 需求 11.2: 写入失败时保留编辑器中的内容（不清除 content）
      return false
    } finally {
      isSaving.value = false
    }
  }

  /**
   * 清除保存错误状态
   * 用于用户关闭错误提示后调用
   */
  const clearSaveError = () => {
    saveError.value = null
  }

  /**
   * 标记文件为已保存（外部保存场景使用）
   */
  const markAsSaved = () => {
    originalContent.value = content.value
    isDirty.value = false
    saveError.value = null
  }

  /**
   * 关闭当前文件
   * 重置所有编辑器状态
   */
  const closeFile = () => {
    stopWatchingCurrentFile()
    currentFile.value = null
    content.value = ''
    originalContent.value = ''
    isDirty.value = false
    cursorPosition.value = { line: 1, column: 1 }
    wordCount.value = 0
    charCount.value = 0
    saveError.value = null
    loadError.value = null
    undoRedoState.value = { canUndo: false, canRedo: false }
    externalModificationDetected.value = false
    externalModifiedPath.value = null
  }

  /**
   * 更新统计信息（字数、字符数）
   */
  const updateStats = () => {
    charCount.value = content.value.length
    // 按空白字符分割统计字数
    const words = content.value
      .trim()
      .split(/\s+/)
      .filter((w) => w.length > 0)
    wordCount.value = words.length
  }

  /**
   * 保存恢复快照
   * 将当前编辑器内容保存到恢复文件，用于崩溃后恢复
   *
   * 需求 11.3: 应用崩溃时在重启时恢复未保存的编辑器内容
   */
  const saveRecoverySnapshot = async () => {
    if (!currentFile.value || !isDirty.value) return
    try {
      await RecoveryService.saveRecoveryData(
        currentFile.value.path,
        currentFile.value.name,
        content.value,
      )
    } catch (err) {
      console.warn('保存恢复快照失败:', err)
    }
  }

  /**
   * 检查并加载恢复数据
   * 在应用启动时调用，检查是否有上次崩溃时未保存的内容
   *
   * 需求 11.3: 应用崩溃时在重启时恢复未保存的编辑器内容
   *
   * @returns 恢复数据或 null
   */
  const checkRecovery = async () => {
    try {
      const data = await RecoveryService.loadRecoveryData()
      return data
    } catch (err) {
      console.warn('检查恢复数据失败:', err)
      return null
    }
  }

  /**
   * 应用恢复数据到编辑器
   * 用户确认恢复后调用
   * 会尝试从磁盘读取原始文件内容，以便精确判断是否有差异
   *
   * @param recoveryData - 恢复数据
   */
  const applyRecovery = async (recoveryData: { filePath: string; fileName: string; content: string }) => {
    currentFile.value = {
      path: recoveryData.filePath,
      name: recoveryData.fileName,
      type: 'file',
      size: recoveryData.content.length,
      modified: Date.now(),
    }
    content.value = recoveryData.content

    // 尝试从磁盘读取原始文件内容，精确判断恢复内容是否与磁盘一致
    try {
      const diskContent = await FileService.readFile(recoveryData.filePath)
      originalContent.value = diskContent
      isDirty.value = recoveryData.content !== diskContent
    } catch {
      // 文件可能已被删除或不可读，标记为有修改
      originalContent.value = ''
      isDirty.value = true
    }

    saveError.value = null
    loadError.value = null
    updateStats()
    // 开始监听当前文件的外部修改
    startWatchingCurrentFile()
  }

  // ============================================================
  // 外部修改检测
  // 需求 9.2: 监听当前打开文件的外部修改
  // 需求 9.3: 提示用户重新加载文件
  // ============================================================

  /**
   * 开始监听当前打开文件的外部修改
   * 当文件被外部程序修改时，检测并提示用户重新加载
   *
   * 需求 9.2: 当前打开的文件被外部修改时检测到更改
   */
  const startWatchingCurrentFile = async () => {
    // 先停止之前的监听
    stopWatchingCurrentFile()

    if (!currentFile.value) return

    try {
      // 监听文件变化事件
      fileWatchUnlisten = await FileService.onFileChanged((event) => {
        // 检查变化的文件是否包含当前打开的文件
        if (!currentFile.value) return

        const currentPath = currentFile.value.path
        const isCurrentFileModified = event.paths.some((path) => path === currentPath)

        if (isCurrentFileModified && event.kind === 'modify') {
          // 当前文件被外部修改
          handleExternalModification()
        }
      })
    } catch (err) {
      console.warn('启动文件监听失败:', err)
    }
  }

  /**
   * 停止监听当前文件的外部修改
   */
  const stopWatchingCurrentFile = () => {
    if (fileWatchUnlisten) {
      fileWatchUnlisten()
      fileWatchUnlisten = null
    }
  }

  /**
   * 处理外部修改检测
   * 当检测到当前文件被外部修改时调用
   *
   * 需求 9.2: 检测到外部修改
   * 需求 9.3: 提示用户重新加载文件
   * 需求 9.4: 检测本地和外部同时修改（冲突）
   */
  const handleExternalModification = () => {
    if (!currentFile.value) return

    // 需求 9.4: 检测冲突 - 如果本地也有未保存的修改，这是一个冲突场景
    if (isDirty.value) {
      // 冲突：本地和外部都有修改
      externalModificationDetected.value = true
      externalModifiedPath.value = currentFile.value.path
      // 记录警告日志
      ErrorLogService.warn(
        'editor',
        `文件冲突: ${currentFile.value.path}`,
        '文件在编辑器中有未保存的修改，同时被外部程序修改'
      )
    } else {
      // 无冲突：本地没有修改，可以安全提示重新加载
      externalModificationDetected.value = true
      externalModifiedPath.value = currentFile.value.path
    }
  }

  /**
   * 重新加载当前文件（从磁盘）
   * 用户确认重新加载后调用
   *
   * 需求 9.3: 用户选择重新加载文件
   *
   * @returns 是否成功重新加载
   */
  const reloadFile = async (): Promise<boolean> => {
    if (!currentFile.value) return false

    try {
      const fileContent = await FileService.readFile(currentFile.value.path)
      // 重新加载文件内容
      content.value = fileContent
      originalContent.value = fileContent
      isDirty.value = false
      externalModificationDetected.value = false
      externalModifiedPath.value = null
      saveError.value = null
      loadError.value = null
      updateStats()
      return true
    } catch (err) {
      const msg = err instanceof Error ? err.message : '重新加载文件失败'
      loadError.value = msg
      await ErrorLogService.error('editor', `重新加载文件失败: ${currentFile.value.path}`, msg)
      return false
    }
  }

  /**
   * 忽略外部修改提示
   * 用户选择保留当前编辑器内容时调用
   */
  const dismissExternalModification = () => {
    externalModificationDetected.value = false
    externalModifiedPath.value = null
  }

  return {
    // 状态
    currentFile,
    content,
    originalContent,
    isDirty,
    cursorPosition,
    wordCount,
    charCount,
    isSaving,
    saveError,
    loadError,
    undoRedoState,
    externalModificationDetected,
    externalModifiedPath,
    // 计算属性
    hasFile,
    fileName,
    filePath,
    lineCount,
    windowTitle,
    // 方法
    loadFile,
    openFile,
    updateContent,
    updateUndoRedoState,
    setCursorPosition,
    saveFile,
    clearSaveError,
    markAsSaved,
    closeFile,
    updateStats,
    saveRecoverySnapshot,
    checkRecovery,
    applyRecovery,
    // 外部修改检测
    reloadFile,
    dismissExternalModification,
  }
})
