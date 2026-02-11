import { defineStore } from 'pinia'
import { ref, computed } from 'vue'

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
  // 状态
  const currentFile = ref<FileInfo | null>(null)
  const content = ref('')
  const isDirty = ref(false)
  const cursorPosition = ref<Position>({ line: 0, column: 0 })
  const wordCount = ref(0)
  const charCount = ref(0)

  // 计算属性
  const hasFile = computed(() => currentFile.value !== null)
  const fileName = computed(() => currentFile.value?.name || '')
  const filePath = computed(() => currentFile.value?.path || '')
  const lineCount = computed(() => {
    return content.value.split('\n').length
  })

  // 方法
  /**
   * 加载文件
   */
  const loadFile = (file: FileInfo, fileContent: string) => {
    currentFile.value = file
    content.value = fileContent
    isDirty.value = false
    updateStats()
  }

  /**
   * 更新文件内容
   */
  const updateContent = (newContent: string) => {
    content.value = newContent
    isDirty.value = true
    updateStats()
  }

  /**
   * 更新光标位置
   */
  const setCursorPosition = (line: number, column: number) => {
    cursorPosition.value = { line, column }
  }

  /**
   * 标记文件为已保存
   */
  const markAsSaved = () => {
    isDirty.value = false
  }

  /**
   * 关闭当前文件
   */
  const closeFile = () => {
    currentFile.value = null
    content.value = ''
    isDirty.value = false
    cursorPosition.value = { line: 0, column: 0 }
    wordCount.value = 0
    charCount.value = 0
  }

  /**
   * 更新统计信息（字数、字符数）
   */
  const updateStats = () => {
    charCount.value = content.value.length
    // 简单的字数统计：按空格分割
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
    // 计算属性
    hasFile,
    fileName,
    filePath,
    lineCount,
    // 方法
    loadFile,
    updateContent,
    setCursorPosition,
    markAsSaved,
    closeFile,
    updateStats,
  }
})
