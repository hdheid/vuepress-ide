/**
 * 编辑器 Store
 * 管理编辑器状态、当前打开的文件、文件加载/保存、光标位置跟踪
 *
 * 需求 2.1: 打开 Markdown 文件并应用语法高亮
 * 需求 2.2: 实时捕获输入内容
 * 需求 2.3: 使用快捷键保存当前文件到磁盘
 * 需求 2.4: 显示未保存状态指示器
 */

import { defineStore } from 'pinia'
import { ref, computed } from 'vue'
import { FileService } from '../services/filesystem'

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

// 编辑器 Store - 管理编辑器状态和当前打开的文件
export const useEditorStore = defineStore('editor', () => {
  // ============================================================
  // 状态
  // ============================================================

  /** 当前打开的文件信息 */
  const currentFile = ref<FileInfo | null>(null)
  /** 编辑器中的文件内容 */
  const content = ref('')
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
    isDirty.value = false
    saveError.value = null
    updateStats()
  }

  /**
   * 更新文件内容（由编辑器内容变化触发）
   * 标记文件为已修改并更新统计信息
   *
   * 需求 2.2: 实时捕获输入内容
   *
   * @param newContent - 新的文件内容
   */
  const updateContent = (newContent: string) => {
    content.value = newContent
    isDirty.value = true
    updateStats()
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
      isDirty.value = false
      return true
    } catch (err) {
      const msg = err instanceof Error ? err.message : '保存文件失败'
      saveError.value = msg
      console.error('保存文件失败:', err)
      return false
    } finally {
      isSaving.value = false
    }
  }

  /**
   * 标记文件为已保存（外部保存场景使用）
   */
  const markAsSaved = () => {
    isDirty.value = false
    saveError.value = null
  }

  /**
   * 关闭当前文件
   * 重置所有编辑器状态
   */
  const closeFile = () => {
    currentFile.value = null
    content.value = ''
    isDirty.value = false
    cursorPosition.value = { line: 1, column: 1 }
    wordCount.value = 0
    charCount.value = 0
    saveError.value = null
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

  return {
    // 状态
    currentFile,
    content,
    isDirty,
    cursorPosition,
    wordCount,
    charCount,
    isSaving,
    saveError,
    // 计算属性
    hasFile,
    fileName,
    filePath,
    lineCount,
    // 方法
    loadFile,
    updateContent,
    setCursorPosition,
    saveFile,
    markAsSaved,
    closeFile,
    updateStats,
  }
})
