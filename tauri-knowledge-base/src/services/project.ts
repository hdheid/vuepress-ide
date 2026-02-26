import { invoke } from '@tauri-apps/api/core'

/**
 * 项目验证结果接口
 * 与 Rust 后端的 ProjectValidation 结构体对应
 */
export interface ProjectValidation {
  /** 项目是否为有效的 VuePress 项目 */
  is_valid: boolean
  /** 是否存在 package.json 文件 */
  has_package_json: boolean
  /** 是否存在 VuePress 配置文件 */
  has_vuepress_config: boolean
  /** 是否为 Theme Plume 项目 */
  is_theme_plume: boolean
  /** VuePress 配置文件所在目录（相对路径，如 "docs/.vuepress"） */
  vuepress_config_dir: string | null
  /** 文档目录路径（相对路径，如 "docs"） */
  docs_dir: string | null
  /** 项目名称（从 package.json 中读取） */
  project_name: string | null
}

/**
 * 最近打开的项目接口
 * 与 Rust 后端的 RecentProject 结构体对应（使用 camelCase）
 */
export interface RecentProjectData {
  /** 项目名称 */
  name: string
  /** 项目路径 */
  path: string
  /** 最后打开时间（Unix 时间戳，毫秒） */
  lastOpened: number
}

/**
 * 项目管理服务
 * 封装所有项目管理相关的 IPC 调用
 */
export class ProjectService {
  /**
   * 验证指定路径是否为有效的 VuePress 项目
   *
   * 检查项目目录中是否存在 package.json 和 .vuepress/config.ts（或 config.js）
   *
   * @param path - 项目目录的绝对路径
   * @returns 项目验证结果
   * @throws 如果验证过程中出错（如路径不存在），抛出错误信息
   */
  static async validateProject(path: string): Promise<ProjectValidation> {
    try {
      const result = await invoke<ProjectValidation>('validate_project', { path })
      return result
    } catch (error) {
      throw new Error(`验证项目失败: ${error}`)
    }
  }

  /**
   * 获取最近打开的项目列表
   * 从 Rust 后端读取持久化的最近项目数据
   *
   * @returns 最近项目列表（最多 10 个，按最后打开时间降序）
   * @throws 如果读取失败，抛出错误信息
   *
   * 需求: 4.14 - 在欢迎界面显示最近打开的项目列表
   */
  static async getRecentProjects(): Promise<RecentProjectData[]> {
    try {
      const result = await invoke<RecentProjectData[]>('get_recent_projects')
      return result
    } catch (error) {
      throw new Error(`获取最近项目列表失败: ${error}`)
    }
  }

  /**
   * 添加项目到最近打开列表
   * 调用 Rust 后端将项目信息持久化到配置文件
   *
   * @param project - 要添加的最近项目信息
   * @throws 如果保存失败，抛出错误信息
   *
   * 需求: 4.13 - 项目打开成功后保存项目路径到最近打开列表
   */
  static async addRecentProject(project: RecentProjectData): Promise<void> {
    try {
      await invoke('add_recent_project', { project })
    } catch (error) {
      throw new Error(`添加最近项目失败: ${error}`)
    }
  }

  /**
   * 列出指定目录下的所有直接子目录名称
   *
   * 用于项目创建向导中，在 PTY 进程启动前后对比目录变化，
   * 从而识别新创建的项目目录。
   *
   * @param path - 要扫描的父目录路径
   * @returns 子目录名称列表（仅目录名，非完整路径）
   * @throws 如果路径不存在或读取失败，抛出错误信息
   *
   * 需求: 3.11 - 项目创建成功后自动检测新创建的项目目录
   */
  static async listSubdirectories(path: string): Promise<string[]> {
    try {
      const result = await invoke<string[]>('list_subdirectories', { path })
      return result
    } catch (error) {
      throw new Error(`列出子目录失败: ${error}`)
    }
  }

}
