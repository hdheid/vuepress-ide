import { invoke } from '@tauri-apps/api/core'

/**
 * 包管理器信息接口
 */
export interface PackageManagerInfo {
  name: string
  version: string
  installed: boolean
}

/**
 * 环境检测服务
 * 封装所有环境检测相关的 IPC 调用
 */
export class EnvironmentService {
  /**
   * 检查 Node.js 是否已安装
   * @returns 返回 true 表示已安装，false 表示未安装
   * @throws 如果检查过程中出错，抛出错误信息
   */
  static async checkNodejs(): Promise<boolean> {
    try {
      const result = await invoke<boolean>('check_nodejs')
      return result
    } catch (error) {
      throw new Error(`检查 Node.js 失败: ${error}`)
    }
  }

  /**
   * 获取 Node.js 版本号
   * @returns 返回版本号字符串，如 "v20.11.0"
   * @throws 如果获取失败或 Node.js 未安装，抛出错误信息
   */
  static async getNodejsVersion(): Promise<string> {
    try {
      const version = await invoke<string>('get_nodejs_version')
      return version
    } catch (error) {
      throw new Error(`获取 Node.js 版本失败: ${error}`)
    }
  }

  /**
   * 检查指定的包管理器是否已安装
   * @param manager 包管理器名称 ('npm' 或 'pnpm')
   * @returns 返回包管理器信息，包括名称、版本和安装状态
   * @throws 如果检查过程中出错，抛出错误信息
   */
  static async checkPackageManager(manager: string): Promise<PackageManagerInfo> {
    try {
      const result = await invoke<PackageManagerInfo>('check_package_manager', { manager })
      return result
    } catch (error) {
      throw new Error(`检查包管理器 ${manager} 失败: ${error}`)
    }
  }

  /**
   * 检查所有环境（Node.js 和包管理器）
   * @returns 返回完整的环境信息
   */
  static async checkAllEnvironments(): Promise<{
    nodeInstalled: boolean
    nodeVersion: string | null
    npm: PackageManagerInfo | null
    pnpm: PackageManagerInfo | null
  }> {
    const result = {
      nodeInstalled: false,
      nodeVersion: null as string | null,
      npm: null as PackageManagerInfo | null,
      pnpm: null as PackageManagerInfo | null,
    }

    try {
      // 检查 Node.js
      result.nodeInstalled = await this.checkNodejs()

      if (result.nodeInstalled) {
        try {
          result.nodeVersion = await this.getNodejsVersion()
        } catch (error) {
          console.warn('获取 Node.js 版本失败:', error)
        }
      }

      // 检查 npm
      try {
        result.npm = await this.checkPackageManager('npm')
      } catch (error) {
        console.warn('检查 npm 失败:', error)
      }

      // 检查 pnpm
      try {
        result.pnpm = await this.checkPackageManager('pnpm')
      } catch (error) {
        console.warn('检查 pnpm 失败:', error)
      }

      return result
    } catch (error) {
      throw new Error(`环境检测失败: ${error}`)
    }
  }
}
