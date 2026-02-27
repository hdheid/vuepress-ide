/**
 * 布局 Store
 * 管理应用窗格布局状态：文件树宽度、编辑器/预览比例
 * 支持拖动分隔条实时调整和布局持久化
 *
 * 设计思路：
 * - 文件树使用固定像素宽度（flex-shrink: 0）
 * - 编辑器和预览使用 flex-grow 按比例分配剩余空间
 * - 这样窗口调整大小时，编辑器和预览会自动按比例缩放
 *
 * 需求 7.1: 可拖动的 Split_Divider
 * 需求 7.2: 实时调整两个窗格的宽度
 * 需求 7.3: 限制每个窗格的最小宽度为 300 像素
 * 需求 7.4: 保存布局偏好设置
 * 需求 7.5: 重新启动时恢复上次保存的窗格大小配置
 */

import { defineStore } from 'pinia'
import { ref } from 'vue'

/** 窗格最小宽度（像素） */
export const MIN_PANE_WIDTH = 300

/** 文件树最小宽度（像素） */
export const MIN_FILE_TREE_WIDTH = 180

/** 文件树最大宽度（像素） */
export const MAX_FILE_TREE_WIDTH = 400

/** 文件树默认宽度（像素） */
export const DEFAULT_FILE_TREE_WIDTH = 240

/** localStorage 存储键名 */
const LAYOUT_STORAGE_KEY = 'tauri-kb-layout'

/** 布局持久化数据结构 */
export interface LayoutConfig {
  /** 文件树宽度 */
  fileTreeWidth: number
  /** 编辑器 flex-grow 值（与预览的 flex-grow 配合使用） */
  editorFlex: number
  /** 预览 flex-grow 值 */
  previewFlex: number
}

/** 默认布局配置 */
const DEFAULT_LAYOUT: LayoutConfig = {
  fileTreeWidth: DEFAULT_FILE_TREE_WIDTH,
  editorFlex: 1,
  previewFlex: 1,
}

/**
 * 从 localStorage 加载布局配置
 */
function loadLayoutFromStorage(): LayoutConfig | null {
  try {
    const raw = localStorage.getItem(LAYOUT_STORAGE_KEY)
    if (!raw) return null
    const parsed = JSON.parse(raw) as LayoutConfig
    // 基本校验
    if (
      typeof parsed.fileTreeWidth === 'number' &&
      typeof parsed.editorFlex === 'number' &&
      typeof parsed.previewFlex === 'number' &&
      parsed.fileTreeWidth >= MIN_FILE_TREE_WIDTH &&
      parsed.fileTreeWidth <= MAX_FILE_TREE_WIDTH &&
      parsed.editorFlex > 0 &&
      parsed.previewFlex > 0
    ) {
      return parsed
    }
    return null
  } catch {
    return null
  }
}

/**
 * 将布局配置保存到 localStorage
 */
function saveLayoutToStorage(config: LayoutConfig): void {
  try {
    localStorage.setItem(LAYOUT_STORAGE_KEY, JSON.stringify(config))
  } catch (err) {
    console.warn('保存布局配置失败:', err)
  }
}

// 布局 Store
export const useLayoutStore = defineStore('layout', () => {
  // ============================================================
  // 状态
  // ============================================================

  /** 文件树宽度（像素） */
  const fileTreeWidth = ref(DEFAULT_FILE_TREE_WIDTH)

  /**
   * 编辑器 flex-grow 值
   * 与 previewFlex 配合，通过 CSS flex-grow 按比例分配剩余空间
   * 例如 editorFlex=1, previewFlex=1 表示各占 50%
   * editorFlex=2, previewFlex=1 表示编辑器占 2/3，预览占 1/3
   */
  const editorFlex = ref(1)

  /** 预览 flex-grow 值 */
  const previewFlex = ref(1)

  /** 是否正在拖动分隔条 */
  const isDragging = ref(false)

  // ============================================================
  // 方法
  // ============================================================

  /**
   * 初始化布局
   * 从 localStorage 恢复上次保存的布局配置
   */
  const initLayout = () => {
    const saved = loadLayoutFromStorage()
    if (saved) {
      fileTreeWidth.value = saved.fileTreeWidth
      editorFlex.value = saved.editorFlex
      previewFlex.value = saved.previewFlex
    }
  }

  /**
   * 处理文件树分隔条拖动
   * 调整文件树宽度，受最小/最大宽度约束
   */
  const resizeFileTree = (delta: number) => {
    const newWidth = fileTreeWidth.value + delta
    fileTreeWidth.value = Math.min(
      MAX_FILE_TREE_WIDTH,
      Math.max(MIN_FILE_TREE_WIDTH, newWidth),
    )
  }

  /**
   * 处理编辑器/预览分隔条拖动
   * 通过调整 flex-grow 比例来改变编辑器和预览的宽度分配
   *
   * 原理：获取编辑器和预览的实际 DOM 宽度，加上 delta 后
   * 重新计算 flex-grow 比例
   *
   * @param delta - 鼠标移动的像素差值
   * @param editorEl - 编辑器 DOM 元素（用于获取当前实际宽度）
   * @param previewEl - 预览 DOM 元素（用于获取当前实际宽度）
   */
  const resizeEditorPreview = (delta: number, editorEl?: HTMLElement, previewEl?: HTMLElement) => {
    if (!editorEl || !previewEl) return

    const currentEditorW = editorEl.offsetWidth
    const currentPreviewW = previewEl.offsetWidth
    const totalW = currentEditorW + currentPreviewW

    if (totalW <= 0) return

    // 计算新的宽度
    let newEditorW = currentEditorW + delta
    let newPreviewW = currentPreviewW - delta

    // 约束最小宽度
    if (newEditorW < MIN_PANE_WIDTH) {
      newEditorW = MIN_PANE_WIDTH
      newPreviewW = totalW - MIN_PANE_WIDTH
    }
    if (newPreviewW < MIN_PANE_WIDTH) {
      newPreviewW = MIN_PANE_WIDTH
      newEditorW = totalW - MIN_PANE_WIDTH
    }

    // 转换为 flex-grow 比例（保持总和不变，方便理解）
    const total = newEditorW + newPreviewW
    editorFlex.value = newEditorW / total * 2
    previewFlex.value = newPreviewW / total * 2
  }

  /**
   * 标记拖动开始
   */
  const startDragging = () => {
    isDragging.value = true
  }

  /**
   * 标记拖动结束，并持久化布局
   */
  const stopDragging = () => {
    isDragging.value = false
    persistLayout()
  }

  /**
   * 持久化当前布局到 localStorage
   */
  const persistLayout = () => {
    saveLayoutToStorage({
      fileTreeWidth: fileTreeWidth.value,
      editorFlex: editorFlex.value,
      previewFlex: previewFlex.value,
    })
  }

  /**
   * 重置布局为默认值
   */
  const resetLayout = () => {
    fileTreeWidth.value = DEFAULT_LAYOUT.fileTreeWidth
    editorFlex.value = DEFAULT_LAYOUT.editorFlex
    previewFlex.value = DEFAULT_LAYOUT.previewFlex
    persistLayout()
  }

  return {
    // 状态
    fileTreeWidth,
    editorFlex,
    previewFlex,
    isDragging,
    // 方法
    initLayout,
    resizeFileTree,
    resizeEditorPreview,
    startDragging,
    stopDragging,
    persistLayout,
    resetLayout,
  }
})
