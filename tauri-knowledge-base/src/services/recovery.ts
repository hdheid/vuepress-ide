/**
 * 崩溃恢复服务
 * 封装恢复数据相关的 Tauri IPC 调用
 * 自动保存编辑器内容到本地存储，在重启时恢复未保存内容
 *
 * 需求: 11.3 - 应用崩溃时在重启时恢复未保存的编辑器内容
 */

import { invoke } from '@tauri-apps/api/core'

/**
 * 恢复数据接口
 */
export interface RecoveryData {
  /** 原始文件路径 */
  filePath: string
  /** 文件名 */
  fileName: string
  /** 编辑器内容 */
  content: string
  /** 保存时间戳（毫秒） */
  savedAt: number
}

/**
 * 崩溃恢复服务
 */
export class RecoveryService {
  /**
   * 保存恢复数据
   * 将当前编辑器内容保存到恢复文件
   *
   * @param filePath - 当前编辑的文件路径
   * @param fileName - 文件名
   * @param content - 编辑器内容
   */
  static async saveRecoveryData(
    filePath: string,
    fileName: string,
    content: string,
  ): Promise<void> {
    try {
      await invoke('save_recovery_data', { filePath, fileName, content })
    } catch (err) {
      console.error('[RecoveryService] 保存恢复数据失败:', err)
    }
  }

  /**
   * 加载恢复数据
   * 读取上次保存的恢复数据
   *
   * @returns 恢复数据或 null
   */
  static async loadRecoveryData(): Promise<RecoveryData | null> {
    try {
      return await invoke<RecoveryData | null>('load_recovery_data')
    } catch (err) {
      console.error('[RecoveryService] 加载恢复数据失败:', err)
      return null
    }
  }

  /**
   * 清除恢复数据
   * 在文件成功保存后调用
   */
  static async clearRecoveryData(): Promise<void> {
    try {
      await invoke('clear_recovery_data')
    } catch (err) {
      console.error('[RecoveryService] 清除恢复数据失败:', err)
    }
  }
}
