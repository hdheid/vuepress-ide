/**
 * Git 服务层
 * 封装所有 Git 相关的 Tauri IPC 调用
 *
 * 需求 6.1: 保存所有已修改的文件到磁盘
 * 需求 6.2: 暂存所有更改并创建 Git 提交
 * 需求 6.4: 将本地提交推送到远程仓库
 */

import { invoke } from '@tauri-apps/api/core'

// ============================================================
// 接口定义（与 Rust 后端 GitStatus / CommitResult 对应）
// ============================================================

/** Git 仓库状态信息 */
export interface GitStatus {
  /** 当前分支名称 */
  branch: string
  /** 工作区已修改的文件列表 */
  modified_files: string[]
  /** 未跟踪的新文件列表 */
  untracked_files: string[]
  /** 已暂存的文件列表 */
  staged_files: string[]
  /** 是否配置了远程仓库（origin） */
  has_remote: boolean
}

/** Git 提交结果 */
export interface CommitResult {
  /** 提交的 SHA 哈希值 */
  hash: string
  /** 提交消息 */
  message: string
}

// ============================================================
// Git 服务类
// ============================================================

/**
 * Git 服务
 * 封装 Git 版本控制相关的 IPC 调用
 */
export class GitService {
  /**
   * 获取 Git 仓库状态
   * 返回当前分支、已修改文件、未跟踪文件、已暂存文件等信息
   *
   * @param repoPath - Git 仓库根目录路径
   * @returns Git 仓库状态信息
   * @throws 如果路径不是 Git 仓库或获取状态失败
   */
  static async getStatus(repoPath: string): Promise<GitStatus> {
    try {
      return await invoke<GitStatus>('git_get_status', { repoPath })
    } catch (error) {
      throw new Error(`获取 Git 状态失败: ${error}`)
    }
  }

  /**
   * 暂存所有更改（等同于 git add .）
   * 将工作区中所有已修改、新增和删除的文件添加到暂存区
   *
   * @param repoPath - Git 仓库根目录路径
   * @throws 如果暂存操作失败
   */
  static async stageAll(repoPath: string): Promise<void> {
    try {
      await invoke<void>('git_stage_all', { repoPath })
    } catch (error) {
      throw new Error(`暂存文件失败: ${error}`)
    }
  }

  /**
   * 创建 Git 提交
   * 将当前暂存区的内容创建为一个新的提交
   *
   * @param repoPath - Git 仓库根目录路径
   * @param message - 提交消息（不能为空）
   * @returns 提交结果，包含提交哈希和消息
   * @throws 如果提交消息为空或提交操作失败
   */
  static async commit(repoPath: string, message: string): Promise<CommitResult> {
    try {
      return await invoke<CommitResult>('git_commit', { repoPath, message })
    } catch (error) {
      throw new Error(`提交失败: ${error}`)
    }
  }

  /**
   * 推送本地提交到远程仓库
   * 将当前分支的提交推送到 origin 远程仓库
   *
   * @param repoPath - Git 仓库根目录路径
   * @throws 如果未配置远程仓库或推送失败
   */
  static async push(repoPath: string): Promise<void> {
    try {
      await invoke<void>('git_push', { repoPath })
    } catch (error) {
      throw new Error(`推送失败: ${error}`)
    }
  }

  /**
   * 初始化 Git 仓库
   * 在指定目录创建一个新的 Git 仓库
   *
   * @param repoPath - 要初始化为 Git 仓库的目录路径
   * @throws 如果初始化失败
   */
  static async init(repoPath: string): Promise<void> {
    try {
      await invoke<void>('git_init', { repoPath })
    } catch (error) {
      throw new Error(`初始化 Git 仓库失败: ${error}`)
    }
  }

  /**
   * 检查是否配置了远程仓库
   *
   * @param repoPath - Git 仓库根目录路径
   * @returns true 表示已配置远程仓库，false 表示未配置
   * @throws 如果检查失败
   */
  static async checkRemote(repoPath: string): Promise<boolean> {
    try {
      return await invoke<boolean>('git_check_remote', { repoPath })
    } catch (error) {
      throw new Error(`检查远程仓库失败: ${error}`)
    }
  }
}
