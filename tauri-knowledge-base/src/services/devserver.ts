/**
 * VuePress 开发服务器服务层
 * 封装所有开发服务器相关的 IPC 调用和事件监听
 *
 * 需求: 3.2, 3.6, 3.7, 3.8, 13.3, 13.4, 13.5, 13.6, 13.8
 */

import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'

// ============================================================
// 类型定义
// ============================================================

/** 服务器状态枚举 */
export type ServerState = 'stopped' | 'starting' | 'running' | 'error'

/** 服务器信息（启动时返回） */
export interface ServerInfo {
  /** 进程 ID */
  pid: number
  /** 服务器 URL（启动后通过事件异步获取） */
  url: string
  /** 服务器端口 */
  port: number
}

/** 服务器状态详情 */
export interface ServerStatus {
  /** 是否正在运行 */
  running: boolean
  /** 当前状态 */
  state: ServerState
  /** 进程 ID */
  pid: number | null
  /** 服务器 URL */
  url: string | null
  /** 服务器端口 */
  port: number | null
  /** 运行时长（秒） */
  uptime: number
  /** 错误信息 */
  error: string | null
}

/** 服务器日志事件数据 */
export interface ServerLogPayload {
  /** 日志内容 */
  message: string
  /** 日志来源: "stdout" 或 "stderr" */
  source: string
}

/** 服务器就绪事件数据 */
export interface ServerReadyPayload {
  /** 服务器 URL */
  url: string
  /** 服务器端口 */
  port: number
}

/** 服务器状态变更事件数据 */
export interface ServerStatePayload {
  /** 新状态 */
  state: ServerState
  /** 错误信息（仅在 Error 状态时有值） */
  error: string | null
}


// ============================================================
// DevServerService - 开发服务器服务
// ============================================================

/**
 * 开发服务器服务
 * 封装所有与 Rust 后端 DevServerManager 交互的 IPC 调用
 */
export class DevServerService {
  /**
   * 启动 VuePress 开发服务器
   *
   * @param projectPath - 项目根目录路径
   * @param command - 启动命令（如 "docs:dev"），默认 "docs:dev"
   * @param packageManager - 包管理器（"npm" 或 "pnpm"），默认 "npm"
   * @param port - 指定端口（0 表示自动检测），默认 0
   * @returns 服务器信息（PID、端口）
   */
  static async startDevServer(
    projectPath: string,
    command?: string,
    packageManager?: string,
    port?: number,
  ): Promise<ServerInfo> {
    try {
      return await invoke<ServerInfo>('start_dev_server', {
        projectPath,
        command: command ?? undefined,
        packageManager: packageManager ?? undefined,
        port: port ?? undefined,
      })
    } catch (error) {
      throw new Error(`启动开发服务器失败: ${error}`)
    }
  }

  /**
   * 停止 VuePress 开发服务器
   *
   * @param projectPath - 项目根目录路径
   */
  static async stopDevServer(projectPath: string): Promise<void> {
    try {
      await invoke<void>('stop_dev_server', { projectPath })
    } catch (error) {
      throw new Error(`停止开发服务器失败: ${error}`)
    }
  }

  /**
   * 获取开发服务器状态
   *
   * @param projectPath - 项目根目录路径
   * @returns 服务器状态信息
   */
  static async getServerStatus(projectPath: string): Promise<ServerStatus> {
    try {
      return await invoke<ServerStatus>('get_server_status', { projectPath })
    } catch (error) {
      throw new Error(`获取服务器状态失败: ${error}`)
    }
  }

  /**
   * 查找可用端口
   *
   * @param startPort - 起始端口号，默认 8080
   * @returns 可用端口号
   */
  static async findAvailablePort(startPort?: number): Promise<number> {
    try {
      return await invoke<number>('find_available_port', {
        startPort: startPort ?? undefined,
      })
    } catch (error) {
      throw new Error(`查找可用端口失败: ${error}`)
    }
  }

  // ============================================================
  // 事件监听
  // ============================================================

  /**
   * 监听服务器日志事件
   * 后端每输出一行日志都会触发此事件
   *
   * @param callback - 日志回调函数
   * @returns 取消监听函数
   */
  static async onServerLog(callback: (payload: ServerLogPayload) => void): Promise<UnlistenFn> {
    return listen<ServerLogPayload>('devserver-log', (event) => {
      callback(event.payload)
    })
  }

  /**
   * 监听服务器就绪事件
   * 当服务器成功启动并解析到 URL 时触发
   *
   * @param callback - 就绪回调函数
   * @returns 取消监听函数
   */
  static async onServerReady(
    callback: (payload: ServerReadyPayload) => void,
  ): Promise<UnlistenFn> {
    return listen<ServerReadyPayload>('devserver-ready', (event) => {
      callback(event.payload)
    })
  }

  /**
   * 监听服务器状态变更事件
   * 当服务器状态发生变化时触发（Starting → Running → Stopped/Error）
   *
   * @param callback - 状态变更回调函数
   * @returns 取消监听函数
   */
  static async onServerStateChange(
    callback: (payload: ServerStatePayload) => void,
  ): Promise<UnlistenFn> {
    return listen<ServerStatePayload>('devserver-state', (event) => {
      callback(event.payload)
    })
  }
}
