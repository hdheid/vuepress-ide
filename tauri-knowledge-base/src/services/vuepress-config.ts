/**
 * VuePress 配置服务
 * 封装 VuePress Theme Plume 配置相关的 Tauri IPC 调用
 *
 * 需求: 14.1
 */

import { invoke } from '@tauri-apps/api/core'

/**
 * Plume 主题单个 markdown 配置项
 * 与 Rust 后端 PlumeConfigItem 结构体对应
 */
export interface PlumeConfigItem {
  /** 配置项的键名（如 "hint", "alert" 等） */
  key: string
  /** 配置项的显示名称 */
  name: string
  /** 配置项的功能描述 */
  description: string
  /** 配置项的分类: "container" | "code" | "embed" | "chart" | "other" */
  category: string
  /** 是否启用 */
  enabled: boolean
}

/**
 * VuePress markdown 配置解析结果
 * 与 Rust 后端 VuePressMarkdownConfig 结构体对应
 */
export interface VuePressMarkdownConfig {
  /** 所有配置项列表 */
  items: PlumeConfigItem[]
  /** 原始文件内容（用于错误恢复） */
  rawContent: string
}

/**
 * VuePress 配置服务类
 * 封装与 Rust 后端的 IPC 通信
 */
export class VuePressConfigService {
  /**
   * 解析 VuePress 配置文件
   * 读取指定路径的 .vuepress/config.ts 文件，提取 markdown 配置
   *
   * @param configPath - 配置文件的完整路径
   * @returns 解析后的 markdown 配置
   * @throws 文件读取或解析失败时抛出错误
   */
  static async parseConfig(configPath: string): Promise<VuePressMarkdownConfig> {
    try {
      return await invoke<VuePressMarkdownConfig>('parse_vuepress_config', { configPath })
    } catch (error) {
      throw new Error(`解析 VuePress 配置失败: ${error}`)
    }
  }

  /**
   * 获取所有 Plume 配置项的元数据
   * 返回所有可配置项，默认全部为禁用状态
   *
   * @returns 所有配置项列表
   * @throws 获取失败时抛出错误
   */
  static async getConfigItems(): Promise<PlumeConfigItem[]> {
    try {
      return await invoke<PlumeConfigItem[]>('get_plume_config_items')
    } catch (error) {
      throw new Error(`获取配置项失败: ${error}`)
    }
  }

  /**
   * 更新 VuePress 配置文件中的 markdown 配置项
   * 仅修改指定的配置项值，保持文件格式和其他配置不变
   *
   * @param configPath - 配置文件的完整路径
   * @param updates - 需要更新的配置项映射（key -> enabled）
   * @throws 文件读取、解析或写入失败时抛出错误
   *
   * 需求: 14.5, 14.6
   */
  static async updateMarkdownConfig(
    configPath: string,
    updates: Record<string, boolean>
  ): Promise<void> {
    try {
      await invoke<void>('update_markdown_config', { configPath, updates })
    } catch (error) {
      throw new Error(`更新 VuePress 配置失败: ${error}`)
    }
  }
}
