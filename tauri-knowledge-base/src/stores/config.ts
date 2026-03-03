/**
 * 配置 Store
 * 管理应用配置状态，包括加载、保存、验证和重置
 *
 * 需求 10.1: 提供设置界面用于配置应用程序选项
 * 需求 10.6: 将所有配置保存到本地配置文件
 * 需求 10.7: 重新启动时加载并应用保存的配置
 */

import { defineStore } from 'pinia'
import { ref, computed } from 'vue'
import { ConfigService, type AppConfig, type ConfigValidation } from '../services/config'
import { ErrorLogService } from '../services/error-log'

// 导出类型
export type { AppConfig, ConfigValidation }

/** 默认配置值（与 Rust 后端保持一致） */
const DEFAULT_CONFIG: AppConfig = {
  editorFontSize: 14,
  editorFontFamily: "Consolas, 'Courier New', monospace",
  autoSaveInterval: 0,
  theme: 'auto',
  packageManager: 'npm',
  devServerPort: 0,
  devServerCommand: 'docs:dev',
}

// 配置 Store
export const useConfigStore = defineStore('config', () => {
  // ============================================================
  // 状态
  // ============================================================

  /** 当前应用配置 */
  const config = ref<AppConfig>({ ...DEFAULT_CONFIG })

  /** 是否正在加载配置 */
  const isLoading = ref(false)

  /** 是否正在保存配置 */
  const isSaving = ref(false)

  /** 配置是否有未保存的修改 */
  const isDirty = ref(false)

  /** 错误信息 */
  const error = ref<string | null>(null)

  /** 验证错误列表 */
  const validationErrors = ref<string[]>([])

  /** 配置是否已初始化（已从文件加载） */
  const isInitialized = ref(false)

  // ============================================================
  // 计算属性
  // ============================================================

  /** 自动保存是否启用 */
  const isAutoSaveEnabled = computed(() => config.value.autoSaveInterval > 0)

  /** 配置是否有效（无验证错误） */
  const isValid = computed(() => validationErrors.value.length === 0)

  // ============================================================
  // 方法
  // ============================================================

  /**
   * 加载应用配置
   * 从后端配置文件读取配置，如果文件不存在则使用默认配置
   *
   * 需求 10.7: 重新启动时加载并应用保存的配置
   */
  const loadConfig = async () => {
    isLoading.value = true
    error.value = null

    try {
      const loaded = await ConfigService.loadConfig()
      config.value = loaded
      isDirty.value = false
      validationErrors.value = []
      isInitialized.value = true
    } catch (err) {
      const msg = err instanceof Error ? err.message : '加载配置失败'
      error.value = msg
      // 记录错误到日志
      await ErrorLogService.error('config', '加载配置失败', msg)
      console.error('加载配置失败:', err)
      // 加载失败时使用默认配置
      config.value = { ...DEFAULT_CONFIG }
      isInitialized.value = true
    } finally {
      isLoading.value = false
    }
  }

  /**
   * 保存当前配置到文件
   *
   * 需求 10.6: 将所有配置保存到本地配置文件
   *
   * @returns 保存是否成功
   */
  const saveConfig = async (): Promise<boolean> => {
    isSaving.value = true
    error.value = null

    try {
      await ConfigService.saveConfig(config.value)
      isDirty.value = false
      validationErrors.value = []
      return true
    } catch (err) {
      const msg = err instanceof Error ? err.message : '保存配置失败'
      error.value = msg
      // 记录错误到日志
      await ErrorLogService.error('config', '保存配置失败', msg)
      console.error('保存配置失败:', err)
      return false
    } finally {
      isSaving.value = false
    }
  }

  /**
   * 验证当前配置（不保存）
   *
   * @returns 验证结果
   */
  const validateConfig = async (): Promise<ConfigValidation> => {
    try {
      const result = await ConfigService.validateConfig(config.value)
      validationErrors.value = result.errors
      return result
    } catch (err) {
      const msg = err instanceof Error ? err.message : '验证配置失败'
      error.value = msg
      return { isValid: false, errors: [msg] }
    }
  }

  /**
   * 重置配置为默认值
   *
   * @returns 重置是否成功
   */
  const resetConfig = async (): Promise<boolean> => {
    isLoading.value = true
    error.value = null

    try {
      const defaultConfig = await ConfigService.resetConfig()
      config.value = defaultConfig
      isDirty.value = false
      validationErrors.value = []
      return true
    } catch (err) {
      const msg = err instanceof Error ? err.message : '重置配置失败'
      error.value = msg
      console.error('重置配置失败:', err)
      return false
    } finally {
      isLoading.value = false
    }
  }

  /**
   * 更新单个配置项
   * 更新后标记为脏状态
   *
   * @param key - 配置项键名
   * @param value - 新值
   */
  const updateField = <K extends keyof AppConfig>(key: K, value: AppConfig[K]) => {
    config.value[key] = value
    isDirty.value = true
  }

  /**
   * 批量更新配置
   *
   * @param updates - 要更新的配置项
   */
  const updateConfig = (updates: Partial<AppConfig>) => {
    Object.assign(config.value, updates)
    isDirty.value = true
  }

  /**
   * 清除错误信息
   */
  const clearError = () => {
    error.value = null
    validationErrors.value = []
  }

  return {
    // 状态
    config,
    isLoading,
    isSaving,
    isDirty,
    error,
    validationErrors,
    isInitialized,
    // 计算属性
    isAutoSaveEnabled,
    isValid,
    // 方法
    loadConfig,
    saveConfig,
    validateConfig,
    resetConfig,
    updateField,
    updateConfig,
    clearError,
  }
})
