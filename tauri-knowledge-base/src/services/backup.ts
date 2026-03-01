/**
 * 文件备份服务
 * 封装文件备份相关的 Tauri IPC 调用
 * 在执行破坏性操作前创建文件备份
 *
 * 需求: 11.6 - 创建文件备份在执行破坏性操作之前
 */

import { invoke } from '@tauri-apps/api/core'

/**
 * 备份记录接口
 */
export interface BackupRecord {
  /** 原始文件路径 */
  originalPath: string
  /** 备份文件路径 */
  backupPath: string
  /** 备份时间（ISO 8601） */
  createdAt: string
  /** 文件大小（字节） */
  size: number
}

/**
 * 文件备份服务
 */
export class BackupService {
  /**
   * 创建文件备份
   *
   * @param path - 要备份的文件或目录路径
   * @returns 备份记录
   */
  static async createBackup(path: string): Promise<BackupRecord> {
    try {
      return await invoke<BackupRecord>('create_backup', { path })
    } catch (error) {
      throw new Error(`创建备份失败: ${error}`)
    }
  }
}
