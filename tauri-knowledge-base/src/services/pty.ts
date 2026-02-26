/**
 * PTY（伪终端）服务层
 * 封装所有 PTY 相关的 Tauri IPC 调用和事件监听
 * 用于项目创建向导中的交互式终端功能
 *
 * 需求: 3.7 - 通过 Rust 后端的 PTY 模块启动交互式进程
 * 需求: 3.8 - 前端使用 xterm.js 渲染终端界面，实时显示命令输出
 * 需求: 3.9 - 支持用户在内嵌终端中通过键盘交互选择 CLI 配置选项
 */

import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'

/**
 * PTY 输出数据事件载荷
 * 与 Rust 后端的 PtyDataPayload 结构体对应
 */
export interface PtyDataPayload {
  /** PTY 进程 ID */
  id: number
  /** 终端输出数据（UTF-8 字符串） */
  data: string
}

/**
 * PTY 进程退出事件载荷
 * 与 Rust 后端的 PtyExitPayload 结构体对应
 */
export interface PtyExitPayload {
  /** PTY 进程 ID */
  id: number
  /** 进程退出码（0 表示成功，非 0 表示失败，-1 表示未知错误） */
  exit_code: number
}

/**
 * PTY 数据回调函数类型
 * @param data - 终端输出的字符串数据
 */
export type PtyDataCallback = (data: string) => void

/**
 * PTY 退出回调函数类型
 * @param exitCode - 进程退出码
 */
export type PtyExitCallback = (exitCode: number) => void

/**
 * PTY 服务
 * 封装所有 PTY 相关的 IPC 调用和事件监听/取消监听
 */
export class PtyService {
  /**
   * 启动 PTY 交互式进程
   *
   * 在指定目录下通过伪终端启动包管理器的 create 命令
   * 启动后需要通过 onData / onExit 监听输出和退出事件
   *
   * @param cwd - 工作目录路径（项目创建的目标父目录）
   * @param packageManager - 包管理器名称（"npm" 或 "pnpm"）
   * @returns 返回 PTY 进程 ID，用于后续操作（写入、调整大小、终止）
   * @throws 如果工作目录不存在或启动失败，抛出错误信息
   */
  static async spawnPtyProcess(cwd: string, packageManager: string): Promise<number> {
    try {
      const ptyId = await invoke<number>('spawn_pty_process', {
        cwd,
        packageManager,
      })
      return ptyId
    } catch (error) {
      throw new Error(`启动 PTY 进程失败: ${error}`)
    }
  }

  /**
   * 向 PTY 进程写入用户输入
   *
   * 将前端 xterm.js 捕获的键盘输入转发到后端 PTY 进程的 stdin
   *
   * @param ptyId - PTY 进程 ID（由 spawnPtyProcess 返回）
   * @param data - 用户输入数据（键盘字符）
   * @throws 如果进程不存在或写入失败，抛出错误信息
   */
  static async writePtyInput(ptyId: number, data: string): Promise<void> {
    try {
      await invoke('write_pty_input', { ptyId, data })
    } catch (error) {
      throw new Error(`写入 PTY 输入失败: ${error}`)
    }
  }

  /**
   * 终止 PTY 进程
   *
   * 关闭 PTY 连接，子进程会收到信号并退出
   * 退出后会自动触发 "pty-exit" 事件通知前端
   *
   * @param ptyId - 要终止的 PTY 进程 ID
   * @throws 如果进程不存在或终止失败，抛出错误信息
   */
  static async killPtyProcess(ptyId: number): Promise<void> {
    try {
      await invoke('kill_pty_process', { ptyId })
    } catch (error) {
      throw new Error(`终止 PTY 进程失败: ${error}`)
    }
  }

  /**
   * 调整 PTY 终端大小
   *
   * 当前端 xterm.js 终端尺寸变化时调用，同步后端 PTY 大小
   * 确保交互式 CLI 程序能正确渲染界面
   *
   * @param ptyId - PTY 进程 ID
   * @param cols - 终端列数（宽度）
   * @param rows - 终端行数（高度）
   * @throws 如果进程不存在或调整失败，抛出错误信息
   */
  static async resizePty(ptyId: number, cols: number, rows: number): Promise<void> {
    try {
      await invoke('resize_pty', { ptyId, cols, rows })
    } catch (error) {
      throw new Error(`调整 PTY 终端大小失败: ${error}`)
    }
  }

  /**
   * 监听 PTY 输出数据事件
   *
   * 注册 "pty-data" 事件监听器，当后端 PTY 进程产生输出时触发回调
   * 仅转发指定 ptyId 的数据，过滤其他进程的输出
   *
   * @param ptyId - 要监听的 PTY 进程 ID
   * @param callback - 数据回调函数，接收终端输出字符串
   * @returns 返回取消监听函数，调用后停止监听
   */
  static async onData(ptyId: number, callback: PtyDataCallback): Promise<UnlistenFn> {
    const unlisten = await listen<PtyDataPayload>('pty-data', (event) => {
      // 仅处理指定进程 ID 的数据，忽略其他进程
      if (event.payload.id === ptyId) {
        callback(event.payload.data)
      }
    })
    return unlisten
  }

  /**
   * 监听 PTY 进程退出事件
   *
   * 注册 "pty-exit" 事件监听器，当后端 PTY 进程退出时触发回调
   * 仅转发指定 ptyId 的退出事件
   *
   * @param ptyId - 要监听的 PTY 进程 ID
   * @param callback - 退出回调函数，接收进程退出码（0=成功，非0=失败）
   * @returns 返回取消监听函数，调用后停止监听
   */
  static async onExit(ptyId: number, callback: PtyExitCallback): Promise<UnlistenFn> {
    const unlisten = await listen<PtyExitPayload>('pty-exit', (event) => {
      // 仅处理指定进程 ID 的退出事件
      if (event.payload.id === ptyId) {
        callback(event.payload.exit_code)
      }
    })
    return unlisten
  }
}
