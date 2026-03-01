/**
 * 文件备份服务
 * 封装文件备份相关的 Tauri IPC 调用
 * 在执行破坏性操作前创建文件备份，并支持列出和恢复备份
 *
 * 需求: 11.6 - 创建文件备份在执行破坏性操作之前
 */

import { invoke } from '@tauri-apps/api/core'

/**
 * 备份记录接口
 */
export interface BackupRecord {
  /** 原始文件路径（或原始文件名） */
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

  /**
   * 列出所有备份记录
   * 按时间倒序返回（最新的在前）
   *
   * @returns 备份记录列表
   */
  static async listBackups(): Promise<BackupRecord[]> {
    try {
      return await invoke<BackupRecord[]>('list_backups')
    } catch (error) {
      throw new Error(`获取备份列表失败: ${error}`)
    }
  }

  /**
   * 从备份恢复文件
   * 将备份文件复制回指定的目标路径
   *
   * @param backupPath - 备份文件的路径
   * @param restorePath - 要恢复到的目标路径
   */
  static async restoreBackup(backupPath: string, restorePath: string): Promise<void> {
    try {
      await invoke('restore_backup', { backupPath, restorePath })
    } catch (error) {
      throw new Error(`恢复备份失败: ${error}`)
    }
  }
}
