/**
 * 错误日志服务
 * 封装错误日志相关的 Tauri IPC 调用
 * 提供统一的错误记录接口，将错误写入后端日志文件
 *
 * 需求: 11.1 - 显示错误消息并记录详细错误信息
 */

import { invoke } from '@tauri-apps/api/core'

/** 日志级别 */
export type LogLevel = 'error' | 'warn' | 'info'

/**
 * 错误日志服务
 */
export class ErrorLogService {
  /**
   * 记录错误日志
   *
   * @param level - 日志级别
   * @param source - 错误来源模块
   * @param message - 错误消息
   * @param details - 详细信息（可选）
   */
  static async log(
    level: LogLevel,
    source: string,
    message: string,
    details?: string,
  ): Promise<void> {
    try {
      await invoke('log_error', { level, source, message, details: details ?? null })
    } catch (err) {
      // 日志记录本身失败时，回退到 console
      console.error('[ErrorLogService] 日志记录失败:', err)
    }
  }

  /**
   * 记录错误级别日志（快捷方法）
   */
  static async error(source: string, message: string, details?: string): Promise<void> {
    await this.log('error', source, message, details)
  }

  /**
   * 记录警告级别日志（快捷方法）
   */
  static async warn(source: string, message: string, details?: string): Promise<void> {
    await this.log('warn', source, message, details)
  }

  /**
   * 记录信息级别日志（快捷方法）
   */
  static async info(source: string, message: string, details?: string): Promise<void> {
    await this.log('info', source, message, details)
  }

  /**
   * 获取最近的错误日志
   *
   * @param maxLines - 最大返回行数（默认 50）
   * @returns 日志行列表
   */
  static async getRecentLogs(maxLines?: number): Promise<string[]> {
    try {
      return await invoke<string[]>('get_recent_logs', { maxLines: maxLines ?? null })
    } catch (err) {
      console.error('[ErrorLogService] 获取日志失败:', err)
      return []
    }
  }

  /**
   * 获取错误日志目录绝对路径
   *
   * @returns 日志目录绝对路径
   */
  static async getLogDirectory(): Promise<string> {
    return await invoke<string>('get_error_log_dir')
  }
}
