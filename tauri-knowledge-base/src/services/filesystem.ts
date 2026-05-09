/**
 * 文件系统服务层
 * 封装所有文件系统相关的 Tauri IPC 调用和事件监听
 * 提供文件读写、目录树获取、文件创建/删除/重命名等操作
 * 以及文件系统监控功能
 *
 * 需求: 2.1 - 打开 Markdown 文件并显示内容
 * 需求: 2.3 - 保存文件到磁盘
 * 需求: 5.1 - 显示目录结构
 * 需求: 5.2 - 点击文件树中的文件打开
 * 需求: 5.4 - 创建新文件或文件夹后立即更新
 */

import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'

// ============================================================
// 数据类型定义
// ============================================================

/**
 * 文件树节点接口
 * 与 Rust 后端的 TreeNode 结构体对应（camelCase）
 */
export interface TreeNode {
  /** 节点唯一标识（完整路径） */
  key: string
  /** 显示名称（文件名或目录名） */
  label: string
  /** 完整路径 */
  path: string
  /** 节点类型：file 或 directory */
  type: 'file' | 'directory'
  /**
   * 子节点列表（仅目录有）
   * - undefined：懒加载模式下尚未加载的目录
   * - []：已加载但为空的目录
   * - [...]：已加载的子节点
   */
  children?: TreeNode[]
  /** Git 状态：modified, untracked, staged, conflict, clean, ignored */
  gitStatus?: string
  /**
   * 目录是否包含子项
   * 仅目录节点有值，用于在 children 未加载时决定是否显示展开箭头
   */
  hasChildren?: boolean
}

/**
 * 文件变化事件接口
 * 与 Rust 后端的 FileChangeEvent 结构体对应（camelCase）
 */
export interface FileChangeEvent {
  /** 变化类型：create, modify, remove, other */
  kind: string
  /** 发生变化的文件路径列表 */
  paths: string[]
}

/**
 * 文件变化回调函数类型
 */
export type FileChangeCallback = (event: FileChangeEvent) => void

// ============================================================
// 文件系统服务
// ============================================================

/**
 * 文件系统服务
 * 封装所有文件系统相关的 IPC 调用
 */
export class FileService {
  /**
   * 读取文件内容
   *
   * @param path - 文件的完整路径
   * @returns 文件内容字符串
   * @throws 如果文件不存在或读取失败，抛出错误信息
   */
  static async readFile(path: string): Promise<string> {
    try {
      const content = await invoke<string>('read_file', { path })
      return content
    } catch (error) {
      throw new Error(`读取文件失败: ${error}`)
    }
  }

  /**
   * 写入文件内容
   *
   * @param path - 文件的完整路径
   * @param content - 要写入的内容
   * @throws 如果写入失败，抛出错误信息
   */
  static async writeFile(path: string, content: string): Promise<void> {
    try {
      await invoke('write_file', { path, content })
    } catch (error) {
      throw new Error(`写入文件失败: ${error}`)
    }
  }

  /**
   * 获取目录树结构
   *
   * 递归读取指定目录的文件和子目录，返回树形结构数据
   * 自动排序：目录在前，文件在后
   * 自动跳过隐藏文件和 node_modules
   *
   * 性能优化（需求 12.5）：
   * 当根目录子项数量超过阈值时，后端自动启用懒加载模式，
   * 此时目录节点的 children 为 undefined，前端应在展开时
   * 调用 getDirectoryChildren 按需加载
   *
   * @param path - 目录的完整路径
   * @returns 树节点列表
   * @throws 如果路径不是目录或读取失败，抛出错误信息
   */
  static async getDirectoryTree(path: string): Promise<TreeNode[]> {
    try {
      const tree = await invoke<TreeNode[]>('get_directory_tree', { path })
      return tree
    } catch (error) {
      throw new Error(`获取目录树失败: ${error}`)
    }
  }

  /**
   * 获取指定目录的直接子节点（懒加载专用）
   *
   * 仅返回目标目录的一层子节点，不递归扫描子目录
   * 用于文件树展开目录时按需加载
   *
   * 需求 12.5: 优化大目录处理，保障 1 秒内加载 1000+ 文件
   *
   * @param path - 目录的完整路径
   * @returns 该目录的直接子节点列表
   * @throws 如果路径不是目录或读取失败，抛出错误信息
   */
  static async getDirectoryChildren(path: string): Promise<TreeNode[]> {
    try {
      const children = await invoke<TreeNode[]>('get_directory_children', { path })
      return children
    } catch (error) {
      throw new Error(`加载目录子节点失败: ${error}`)
    }
  }

  /**
   * 创建新文件
   *
   * 如果文件已存在则返回错误，不会覆盖现有文件
   * 会自动创建不存在的父目录
   *
   * @param path - 新文件的完整路径
   * @throws 如果文件已存在或创建失败，抛出错误信息
   */
  static async createFile(path: string): Promise<void> {
    try {
      await invoke('create_file', { path })
    } catch (error) {
      throw new Error(`创建文件失败: ${error}`)
    }
  }

  /**
   * 创建新目录
   *
   * 递归创建所有不存在的父目录
   *
   * @param path - 新目录的完整路径
   * @throws 如果创建失败，抛出错误信息
   */
  static async createDirectory(path: string): Promise<void> {
    try {
      await invoke('create_directory', { path })
    } catch (error) {
      throw new Error(`创建目录失败: ${error}`)
    }
  }

  /**
   * 重命名文件或目录
   *
   * @param oldPath - 原路径
   * @param newPath - 新路径
   * @throws 如果重命名失败，抛出错误信息
   */
  static async renamePath(oldPath: string, newPath: string): Promise<void> {
    try {
      await invoke('rename_path', { oldPath, newPath })
    } catch (error) {
      throw new Error(`重命名失败: ${error}`)
    }
  }

  /**
   * 删除文件或目录
   *
   * 如果是目录则递归删除所有内容
   *
   * @param path - 要删除的文件或目录路径
   * @throws 如果路径不存在或删除失败，抛出错误信息
   */
  static async deletePath(path: string): Promise<void> {
    try {
      await invoke('delete_path', { path })
    } catch (error) {
      throw new Error(`删除失败: ${error}`)
    }
  }

  // ============================================================
  // 文件系统监控
  // ============================================================

  /**
   * 开始监控指定目录的文件变化
   *
   * 使用后端 notify crate 的防抖监控器，
   * 当文件发生变化时通过 "file-changed" 事件通知前端
   *
   * @param path - 要监控的目录路径
   * @throws 如果路径不是有效目录或监控启动失败，抛出错误信息
   */
  static async watchDirectory(path: string): Promise<void> {
    try {
      await invoke('watch_directory', { path })
    } catch (error) {
      throw new Error(`启动目录监控失败: ${error}`)
    }
  }

  /**
   * 停止监控指定目录
   *
   * @param path - 要停止监控的目录路径
   * @throws 如果目录未被监控或停止失败，抛出错误信息
   */
  static async unwatchDirectory(path: string): Promise<void> {
    try {
      await invoke('unwatch_directory', { path })
    } catch (error) {
      throw new Error(`停止目录监控失败: ${error}`)
    }
  }

  /**
   * 监听文件变化事件
   *
   * 注册 "file-changed" 事件监听器，当被监控目录中的文件发生变化时触发回调
   *
   * @param callback - 文件变化回调函数
   * @returns 返回取消监听函数，调用后停止监听
   */
  static async onFileChanged(callback: FileChangeCallback): Promise<UnlistenFn> {
    const unlisten = await listen<FileChangeEvent>('file-changed', (event) => {
      callback(event.payload)
    })
    return unlisten
  }
}
