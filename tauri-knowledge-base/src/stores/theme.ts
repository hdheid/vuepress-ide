/**
 * 主题 Store
 * 管理应用的浅色/深色主题切换
 *
 * 支持三种模式：
 * - 'light': 强制浅色主题
 * - 'dark': 强制深色主题
 * - 'auto': 跟随系统偏好
 *
 * 需求 8.4: 支持浅色和深色主题模式
 * 需求 8.5: 切换主题时立即应用到所有界面元素
 */

import { defineStore } from 'pinia'
import { ref, computed, watch } from 'vue'

/** 主题模式类型 */
export type ThemeMode = 'light' | 'dark' | 'auto'

/** localStorage 存储键名 */
const THEME_STORAGE_KEY = 'tauri-kb-theme'

/**
 * 从 localStorage 加载保存的主题模式
 */
function loadThemeFromStorage(): ThemeMode {
  try {
    const saved = localStorage.getItem(THEME_STORAGE_KEY)
    if (saved === 'light' || saved === 'dark' || saved === 'auto') {
      return saved
    }
  } catch {
    // 忽略存储读取错误
  }
  return 'auto'
}

/**
 * 将主题模式保存到 localStorage
 */
function saveThemeToStorage(mode: ThemeMode): void {
  try {
    localStorage.setItem(THEME_STORAGE_KEY, mode)
  } catch (err) {
    console.warn('保存主题设置失败:', err)
  }
}

/**
 * 检测系统是否偏好深色模式
 */
function getSystemPrefersDark(): boolean {
  return window.matchMedia('(prefers-color-scheme: dark)').matches
}

// 主题 Store
export const useThemeStore = defineStore('theme', () => {
  // ============================================================
  // 状态
  // ============================================================

  /** 用户选择的主题模式 */
  const mode = ref<ThemeMode>(loadThemeFromStorage())

  /** 系统是否偏好深色模式（实时跟踪） */
  const systemPrefersDark = ref(getSystemPrefersDark())

  // ============================================================
  // 计算属性
  // ============================================================

  /**
   * 当前实际生效的主题（解析 auto 后的结果）
   * 这是所有组件应该使用的值
   */
  const resolvedTheme = computed<'light' | 'dark'>(() => {
    if (mode.value === 'auto') {
      return systemPrefersDark.value ? 'dark' : 'light'
    }
    return mode.value
  })

  /** 当前是否为深色主题 */
  const isDark = computed(() => resolvedTheme.value === 'dark')

  // ============================================================
  // 方法
  // ============================================================

  /**
   * 设置主题模式
   * 需求 8.5: 切换主题时立即应用新主题到所有界面元素
   */
  const setMode = (newMode: ThemeMode) => {
    mode.value = newMode
    saveThemeToStorage(newMode)
  }

  /**
   * 在 light → dark → auto 之间循环切换
   * 用于工具栏的主题切换按钮
   */
  const toggleTheme = () => {
    const order: ThemeMode[] = ['light', 'dark', 'auto']
    const currentIndex = order.indexOf(mode.value)
    const nextIndex = (currentIndex + 1) % order.length
    setMode(order[nextIndex])
  }

  /**
   * 将当前主题应用到 DOM
   * 在 <html> 元素上设置 data-theme 属性
   */
  const applyThemeToDOM = () => {
    const theme = resolvedTheme.value
    document.documentElement.setAttribute('data-theme', theme)
    // 同时更新 color-scheme 以影响浏览器原生控件（滚动条等）
    document.documentElement.style.colorScheme = theme
  }

  /**
   * 初始化主题系统
   * - 应用保存的主题到 DOM
   * - 监听系统主题变化
   */
  const initTheme = () => {
    // 应用初始主题
    applyThemeToDOM()

    // 监听系统主题偏好变化
    const mediaQuery = window.matchMedia('(prefers-color-scheme: dark)')
    mediaQuery.addEventListener('change', (e) => {
      systemPrefersDark.value = e.matches
    })
  }

  // ============================================================
  // 监听器：主题变化时自动应用到 DOM
  // ============================================================

  watch(resolvedTheme, () => {
    applyThemeToDOM()
  })

  return {
    // 状态
    mode,
    // 计算属性
    resolvedTheme,
    isDark,
    // 方法
    setMode,
    toggleTheme,
    initTheme,
  }
})
