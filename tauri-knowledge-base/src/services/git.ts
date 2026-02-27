/**
 * Git 服务层
 * 封装所有 Git 相关的 Tauri IPC 调用
 *
 * 需求 6.1: 保存所有已修改的文件到磁盘
 * 需求 6.2: 暂存所有更改并创建 Git 提交
 * 需求 6.4: 将本地提交推送到远程仓库
 * 需求 6.5: Git 操作失败时显示错误消息并提供详细错误信息
 * 需求 11.7: Git 操作产生冲突时提供清晰的冲突解决指导
 */

import { invoke } from '@tauri-apps/api/core'

// ============================================================
// 接口定义（与 Rust 后端 GitStatus / CommitResult / GitErrorInfo 对应）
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

/** Git 错误类型枚举（与 Rust 后端 GitErrorKind 对应） */
export type GitErrorKind =
  | 'NotARepo'
  | 'NoRemote'
  | 'AuthFailed'
  | 'EmptyMessage'
  | 'MergeConflict'
  | 'NetworkError'
  | 'IndexError'
  | 'PushRejected'
  | 'Unknown'

/** Git 结构化错误信息（与 Rust 后端 GitErrorInfo 对应） */
export interface GitErrorInfo {
  /** 错误类型分类 */
  kind: GitErrorKind
  /** 用户友好的错误消息 */
  message: string
  /** 详细的技术错误信息 */
  detail: string | null
  /** 解决建议列表 */
  suggestions: string[]
}

// ============================================================
// 错误解析工具
// ============================================================

/**
 * 尝试将后端返回的错误字符串解析为结构化的 GitErrorInfo
 * 后端通过 JSON 序列化 GitErrorInfo 返回错误，前端尝试反序列化
 *
 * @param error - 捕获到的错误（可能是 string 或 Error）
 * @returns 结构化的 GitErrorInfo，如果解析失败则构造一个 Unknown 类型的错误
 */
export function parseGitError(error: unknown): GitErrorInfo {
  // 提取错误字符串
  let errorStr: string
  if (typeof error === 'string') {
    errorStr = error
  } else if (error instanceof Error) {
    errorStr = error.message
  } else {
    errorStr = String(error)
  }

  // 尝试解析 JSON 格式的结构化错误
  try {
    const parsed = JSON.parse(errorStr) as GitErrorInfo
    // 验证解析结果包含必要字段
    if (parsed.kind && parsed.message && Array.isArray(parsed.suggestions)) {
      return parsed
    }
  } catch {
    // JSON 解析失败，继续尝试其他方式
  }

  // 如果无法解析为结构化错误，构造一个 Unknown 类型的错误
  return {
    kind: 'Unknown',
    message: errorStr,
    detail: null,
    suggestions: ['请查看详细错误信息以了解具体原因'],
  }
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
   * @throws GitErrorInfo 结构化错误
   */
  static async getStatus(repoPath: string): Promise<GitStatus> {
    return await invoke<GitStatus>('git_get_status', { repoPath })
  }

  /**
   * 暂存所有更改（等同于 git add .）
   * 将工作区中所有已修改、新增和删除的文件添加到暂存区
   *
   * @param repoPath - Git 仓库根目录路径
   * @throws GitErrorInfo 结构化错误
   */
  static async stageAll(repoPath: string): Promise<void> {
    await invoke<void>('git_stage_all', { repoPath })
  }

  /**
   * 创建 Git 提交
   * 将当前暂存区的内容创建为一个新的提交
   *
   * @param repoPath - Git 仓库根目录路径
   * @param message - 提交消息（不能为空）
   * @returns 提交结果，包含提交哈希和消息
   * @throws GitErrorInfo 结构化错误
   */
  static async commit(repoPath: string, message: string): Promise<CommitResult> {
    return await invoke<CommitResult>('git_commit', { repoPath, message })
  }

  /**
   * 推送本地提交到远程仓库
   * 将当前分支的提交推送到 origin 远程仓库
   *
   * @param repoPath - Git 仓库根目录路径
   * @throws GitErrorInfo 结构化错误
   */
  static async push(repoPath: string): Promise<void> {
    await invoke<void>('git_push', { repoPath })
  }

  /**
   * 初始化 Git 仓库
   * 在指定目录创建一个新的 Git 仓库
   *
   * @param repoPath - 要初始化为 Git 仓库的目录路径
   * @throws GitErrorInfo 结构化错误
   */
  static async init(repoPath: string): Promise<void> {
    await invoke<void>('git_init', { repoPath })
  }

  /**
   * 检查是否配置了远程仓库
   *
   * @param repoPath - Git 仓库根目录路径
   * @returns true 表示已配置远程仓库，false 表示未配置
   * @throws GitErrorInfo 结构化错误
   */
  static async checkRemote(repoPath: string): Promise<boolean> {
    return await invoke<boolean>('git_check_remote', { repoPath })
  }
}
