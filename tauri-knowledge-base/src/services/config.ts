/**
 * 应用配置服务
 * 封装所有配置相关的 Tauri IPC 调用
 *
 * 需求: 10.1, 10.6, 10.7
 */

import { invoke } from '@tauri-apps/api/core'

/**
 * 应用配置接口
 * 与 Rust 后端 AppConfig 结构体对应
 */
export interface AppConfig {
  /** 编辑器字体大小（像素），范围 10-30 */
  editorFontSize: number
  /** 编辑器字体系列 */
  editorFontFamily: string
  /** 自动保存间隔（秒），0 表示禁用，范围 0 或 1-60 */
  autoSaveInterval: number
  /** 主题模式: "light" | "dark" | "auto" */
  theme: string
  /** 包管理器: "npm" | "pnpm" */
  packageManager: string
  /** VuePress 开发服务器端口，0 表示自动检测 */
  devServerPort: number
  /** VuePress 开发服务器启动命令 */
  devServerCommand: string
}

/**
 * 配置验证结果接口
 */
export interface ConfigValidation {
  /** 配置是否有效 */
  isValid: boolean
  /** 验证错误列表 */
  errors: string[]
}

/**
 * 配置服务类
 * 封装与 Rust 后端的 IPC 通信
 */
export class ConfigService {
  /**
   * 加载应用配置
   * 从配置文件读取，如果文件不存在则返回默认配置
   *
   * @returns 应用配置
   * @throws 读取失败时抛出错误
   */
  static async loadConfig(): Promise<AppConfig> {
    try {
      return await invoke<AppConfig>('load_app_config')
    } catch (error) {
      throw new Error(`加载配置失败: ${error}`)
    }
  }

  /**
   * 保存应用配置
   * 验证后保存到配置文件
   *
   * @param config - 要保存的配置
   * @throws 验证失败或写入失败时抛出错误
   */
  static async saveConfig(config: AppConfig): Promise<void> {
    try {
      await invoke('save_app_config', { config })
    } catch (error) {
      throw new Error(`保存配置失败: ${error}`)
    }
  }

  /**
   * 验证应用配置（不保存）
   *
   * @param config - 要验证的配置
   * @returns 验证结果
   */
  static async validateConfig(config: AppConfig): Promise<ConfigValidation> {
    try {
      return await invoke<ConfigValidation>('validate_app_config', { config })
    } catch (error) {
      throw new Error(`验证配置失败: ${error}`)
    }
  }

  /**
   * 重置配置为默认值
   *
   * @returns 默认配置
   * @throws 保存失败时抛出错误
   */
  static async resetConfig(): Promise<AppConfig> {
    try {
      return await invoke<AppConfig>('reset_app_config')
    } catch (error) {
      throw new Error(`重置配置失败: ${error}`)
    }
  }
}
