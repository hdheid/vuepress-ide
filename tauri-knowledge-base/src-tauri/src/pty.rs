// PTY（伪终端）管理模块
// 提供跨平台的交互式终端进程管理能力，用于项目创建向导中的 CLI 交互
// 通过 Tauri 事件系统将终端输出推送到前端 xterm.js

use portable_pty::{native_pty_system, CommandBuilder, PtySize};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, State};

/// PTY 进程退出事件的数据结构
#[derive(Clone, serde::Serialize)]
struct PtyExitPayload {
    /// PTY 进程 ID
    id: u32,
    /// 进程退出码（0 表示成功，非 0 表示失败，-1 表示未知错误）
    exit_code: i32,
}

/// PTY 输出数据事件的数据结构
#[derive(Clone, serde::Serialize)]
struct PtyDataPayload {
    /// PTY 进程 ID
    id: u32,
    /// 终端输出数据（UTF-8 字符串）
    data: String,
}

/// PTY 进程管理器
/// 管理所有活跃的 PTY 进程的生命周期，包括创建、输入、调整大小和终止
/// 使用 Tauri State 注册为全局状态，在所有命令中共享
pub struct PtyManager {
    /// PTY writer 映射表，key 为进程 ID
    /// 用于向 PTY 进程写入用户输入
    writers: Arc<Mutex<HashMap<u32, Box<dyn Write + Send>>>>,
    /// PTY master 映射表，key 为进程 ID
    /// 用于调整终端大小（resize 操作需要 MasterPty 引用）
    masters: Arc<Mutex<HashMap<u32, Box<dyn portable_pty::MasterPty + Send>>>>,
    /// 下一个可用的进程 ID，自增分配
    next_id: Arc<Mutex<u32>>,
}

impl PtyManager {
    /// 创建新的 PTY 管理器实例
    pub fn new() -> Self {
        Self {
            writers: Arc::new(Mutex::new(HashMap::new())),
            masters: Arc::new(Mutex::new(HashMap::new())),
            next_id: Arc::new(Mutex::new(1)),
        }
    }

    /// 分配一个新的唯一进程 ID
    fn allocate_id(&self) -> u32 {
        let mut id = self.next_id.lock().unwrap();
        let current = *id;
        *id += 1;
        current
    }

    /// 启动 PTY 进程
    ///
    /// 在指定目录下通过伪终端启动交互式进程（如 pnpm create vuepress-theme-plume@latest）
    /// 后台线程持续读取 PTY 输出并通过 Tauri 事件推送到前端
    ///
    /// # 参数
    /// - `cwd`: 工作目录路径
    /// - `program`: 要执行的程序名（如 "pnpm" 或 "npm"）
    /// - `args`: 程序参数列表
    /// - `app_handle`: Tauri 应用句柄，用于发送事件
    ///
    /// # 返回
    /// 成功返回分配的 PTY 进程 ID，失败返回错误信息
    pub fn spawn(
        &self,
        cwd: &str,
        program: &str,
        args: &[&str],
        app_handle: AppHandle,
    ) -> Result<u32, String> {
        // 获取系统原生 PTY 实现
        let pty_system = native_pty_system();

        // 创建 PTY 对，设置初始终端大小为 80x24（标准终端尺寸）
        let pair = pty_system
            .openpty(PtySize {
                rows: 24,
                cols: 80,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| format!("创建 PTY 失败: {}", e))?;

        // 构建要执行的命令
        // Windows 上需要通过 cmd /C 执行 npm/pnpm 等 .cmd 脚本
        let mut cmd = if cfg!(target_os = "windows") {
            let mut c = CommandBuilder::new("cmd");
            c.arg("/C");
            c.arg(program);
            for arg in args {
                c.arg(*arg);
            }
            c
        } else {
            let mut c = CommandBuilder::new(program);
            for arg in args {
                c.arg(*arg);
            }
            c
        };
        cmd.cwd(cwd);

        // 在 PTY slave 端启动子进程
        let mut child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| format!("启动 PTY 进程失败: {}", e))?;

        // 释放 slave 端，我们只需要 master 端进行读写
        drop(pair.slave);

        // 分配进程 ID
        let pty_id = self.allocate_id();

        // 从 master 端克隆一个 reader 用于后台读取输出
        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|e| format!("克隆 PTY reader 失败: {}", e))?;

        // 从 master 端获取 writer 用于写入用户输入
        let writer = pair
            .master
            .take_writer()
            .map_err(|e| format!("获取 PTY writer 失败: {}", e))?;

        // 将 writer 存入映射表，后续用于写入输入
        self.writers.lock().unwrap().insert(pty_id, writer);

        // 将 master 端存入映射表，后续用于调整终端大小
        self.masters.lock().unwrap().insert(pty_id, pair.master);

        // 后台线程：持续读取 PTY 输出并通过 "pty-data" 事件发送到前端
        let app_handle_data = app_handle.clone();
        std::thread::spawn(move || {
            let mut buf = [0u8; 4096];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break, // EOF，进程已关闭输出
                    Ok(n) => {
                        // 将字节数据转换为字符串（使用 lossy 处理非 UTF-8 字节）
                        let data = String::from_utf8_lossy(&buf[..n]).to_string();
                        let _ = app_handle_data.emit(
                            "pty-data",
                            PtyDataPayload {
                                id: pty_id,
                                data,
                            },
                        );
                    }
                    Err(_) => break, // 读取错误，退出循环
                }
            }
        });

        // 后台线程：等待进程退出并通过 "pty-exit" 事件通知前端
        let writers_ref = self.writers.clone();
        let masters_ref = self.masters.clone();
        std::thread::spawn(move || {
            // 等待子进程退出
            let exit_code = match child.wait() {
                Ok(status) => {
                    // portable-pty 的 ExitStatus 没有直接的 exit_code 方法
                    // 通过 success() 判断是否成功退出
                    if status.success() {
                        0
                    } else {
                        1
                    }
                }
                Err(_) => -1, // 等待失败，返回 -1
            };

            // 发送退出事件到前端
            let _ = app_handle.emit(
                "pty-exit",
                PtyExitPayload {
                    id: pty_id,
                    exit_code,
                },
            );

            // 清理：从映射表中移除已退出进程的 writer 和 master
            writers_ref.lock().unwrap().remove(&pty_id);
            masters_ref.lock().unwrap().remove(&pty_id);
        });

        Ok(pty_id)
    }

    /// 向指定 PTY 进程写入用户输入
    ///
    /// 将前端 xterm.js 捕获的键盘输入转发到 PTY 进程的 stdin
    ///
    /// # 参数
    /// - `pty_id`: PTY 进程 ID
    /// - `data`: 要写入的数据（通常是键盘输入字符）
    pub fn write(&self, pty_id: u32, data: &str) -> Result<(), String> {
        let mut writers = self.writers.lock().unwrap();
        if let Some(master) = writers.get_mut(&pty_id) {
            master
                .write_all(data.as_bytes())
                .map_err(|e| format!("写入 PTY 失败: {}", e))
        } else {
            Err(format!("PTY 进程 {} 不存在或已退出", pty_id))
        }
    }

    /// 调整指定 PTY 进程的终端大小
    ///
    /// 当前端 xterm.js 终端大小变化时（如窗口缩放），同步调整后端 PTY 大小
    /// 确保 CLI 程序能正确渲染交互界面
    ///
    /// # 参数
    /// - `pty_id`: PTY 进程 ID
    /// - `cols`: 终端列数（宽度）
    /// - `rows`: 终端行数（高度）
    pub fn resize(&self, pty_id: u32, cols: u16, rows: u16) -> Result<(), String> {
        let masters = self.masters.lock().unwrap();
        if let Some(master) = masters.get(&pty_id) {
            master
                .resize(PtySize {
                    rows,
                    cols,
                    pixel_width: 0,
                    pixel_height: 0,
                })
                .map_err(|e| format!("调整 PTY 大小失败: {}", e))
        } else {
            Err(format!("PTY 进程 {} 不存在或已退出", pty_id))
        }
    }

    /// 终止指定的 PTY 进程
    ///
    /// 通过移除 master 端来关闭 PTY 连接，这会导致子进程收到 EOF 信号
    /// 子进程退出后，后台监控线程会自动发送 "pty-exit" 事件
    ///
    /// # 参数
    /// - `pty_id`: 要终止的 PTY 进程 ID
    pub fn kill(&self, pty_id: u32) -> Result<(), String> {
        let mut writers = self.writers.lock().unwrap();
        let mut masters = self.masters.lock().unwrap();
        // 同时移除 writer 和 master，关闭 PTY 连接
        let had_writer = writers.remove(&pty_id).is_some();
        let had_master = masters.remove(&pty_id).is_some();
        if had_writer || had_master {
            // 移除 master 端会关闭 PTY 连接
            // 子进程会收到 EOF/SIGHUP 信号并退出
            Ok(())
        } else {
            Err(format!("PTY 进程 {} 不存在或已退出", pty_id))
        }
    }
}

// ============================================================
// Tauri 命令：暴露给前端调用的 IPC 接口
// ============================================================

/// 启动 PTY 交互式进程
///
/// 在指定目录下通过伪终端启动包管理器的 create 命令
/// 前端通过监听 "pty-data" 和 "pty-exit" 事件获取输出和退出状态
///
/// # 参数
/// - `cwd`: 工作目录路径（项目创建的目标父目录）
/// - `package_manager`: 包管理器名称（"npm" 或 "pnpm"）
///
/// # 返回
/// 成功返回 PTY 进程 ID，前端用此 ID 进行后续操作（写入、调整大小、终止）
#[tauri::command]
pub async fn spawn_pty_process(
    app_handle: AppHandle,
    pty_manager: State<'_, PtyManager>,
    cwd: String,
    package_manager: String,
) -> Result<u32, String> {
    // 验证工作目录是否存在
    if !std::path::Path::new(&cwd).is_dir() {
        return Err(format!("工作目录不存在: {}", cwd));
    }

    // 构建创建命令的参数
    let args = vec!["create", "vuepress-theme-plume@latest"];

    pty_manager.spawn(&cwd, &package_manager, &args, app_handle)
}

/// 向 PTY 进程写入用户输入
///
/// 将前端 xterm.js 捕获的键盘输入转发到后端 PTY 进程
///
/// # 参数
/// - `pty_id`: PTY 进程 ID（由 spawn_pty_process 返回）
/// - `data`: 用户输入数据（键盘字符）
#[tauri::command]
pub async fn write_pty_input(
    pty_manager: State<'_, PtyManager>,
    pty_id: u32,
    data: String,
) -> Result<(), String> {
    pty_manager.write(pty_id, &data)
}

/// 终止 PTY 进程
///
/// 关闭 PTY 连接，子进程会收到信号并退出
/// 退出后会自动触发 "pty-exit" 事件通知前端
///
/// # 参数
/// - `pty_id`: 要终止的 PTY 进程 ID
#[tauri::command]
pub async fn kill_pty_process(
    pty_manager: State<'_, PtyManager>,
    pty_id: u32,
) -> Result<(), String> {
    pty_manager.kill(pty_id)
}

/// 调整 PTY 终端大小
///
/// 当前端 xterm.js 终端尺寸变化时调用，同步后端 PTY 大小
/// 确保交互式 CLI 程序能正确渲染界面
///
/// # 参数
/// - `pty_id`: PTY 进程 ID
/// - `cols`: 终端列数（宽度）
/// - `rows`: 终端行数（高度）
#[tauri::command]
pub async fn resize_pty(
    pty_manager: State<'_, PtyManager>,
    pty_id: u32,
    cols: u16,
    rows: u16,
) -> Result<(), String> {
    pty_manager.resize(pty_id, cols, rows)
}

// ============================================================
// 单元测试
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;

    /// 测试 PtyManager 创建和 ID 分配
    #[test]
    fn test_pty_manager_id_allocation() {
        let manager = PtyManager::new();

        // 验证初始 ID 为 1
        let id1 = manager.allocate_id();
        assert_eq!(id1, 1);

        // 验证 ID 自增
        let id2 = manager.allocate_id();
        assert_eq!(id2, 2);

        let id3 = manager.allocate_id();
        assert_eq!(id3, 3);
    }

    /// 测试向不存在的 PTY 进程写入数据应返回错误
    #[test]
    fn test_write_to_nonexistent_pty() {
        let manager = PtyManager::new();
        let result = manager.write(999, "test");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("不存在"));
    }

    /// 测试调整不存在的 PTY 进程大小应返回错误
    #[test]
    fn test_resize_nonexistent_pty() {
        let manager = PtyManager::new();
        let result = manager.resize(999, 80, 24);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("不存在"));
    }

    /// 测试终止不存在的 PTY 进程应返回错误
    #[test]
    fn test_kill_nonexistent_pty() {
        let manager = PtyManager::new();
        let result = manager.kill(999);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("不存在"));
    }
}
