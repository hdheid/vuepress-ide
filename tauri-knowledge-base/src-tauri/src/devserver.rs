// VuePress 开发服务器管理模块
// 提供开发服务器的启动、停止、状态查询和端口管理功能
// 通过 Tauri 事件系统将服务器日志和状态推送到前端
//
// 需求: 3.2, 3.6, 3.8, 13.3, 13.4, 13.5, 13.6, 13.8

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::{AppHandle, Emitter, State};

// ============================================================
// 数据结构定义
// ============================================================

/// 服务器状态枚举
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum ServerState {
    /// 已停止
    Stopped,
    /// 正在启动
    Starting,
    /// 运行中
    Running,
    /// 出错
    Error,
}

/// 服务器信息（返回给前端）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerInfo {
    /// 服务器进程 ID
    pub pid: u32,
    /// 服务器 URL（启动成功后填充）
    pub url: String,
    /// 服务器端口
    pub port: u16,
}

/// 服务器状态信息（返回给前端）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerStatus {
    /// 是否正在运行
    pub running: bool,
    /// 当前状态
    pub state: ServerState,
    /// 进程 ID（如果正在运行）
    pub pid: Option<u32>,
    /// 服务器 URL（如果已就绪）
    pub url: Option<String>,
    /// 服务器端口（如果已分配）
    pub port: Option<u16>,
    /// 运行时长（秒）
    pub uptime: u64,
    /// 错误信息（如果有）
    pub error: Option<String>,
}

/// 服务器日志事件（通过 Tauri 事件推送到前端）
#[derive(Debug, Clone, Serialize)]
pub struct ServerLogPayload {
    /// 日志内容
    pub message: String,
    /// 日志来源: "stdout" 或 "stderr"
    pub source: String,
}

/// 服务器就绪事件（通过 Tauri 事件推送到前端）
#[derive(Debug, Clone, Serialize)]
pub struct ServerReadyPayload {
    /// 服务器 URL
    pub url: String,
    /// 服务器端口
    pub port: u16,
}

/// 服务器状态变更事件（通过 Tauri 事件推送到前端）
#[derive(Debug, Clone, Serialize)]
pub struct ServerStatePayload {
    /// 新状态
    pub state: ServerState,
    /// 错误信息（仅在 Error 状态时有值）
    pub error: Option<String>,
}


// ============================================================
// 内部进程记录
// ============================================================

/// 内部使用的进程记录，存储在 DevServerManager 中
struct ServerProcess {
    /// 子进程句柄
    child: Child,
    /// 进程 ID
    pid: u32,
    /// 服务器端口
    port: u16,
    /// 服务器 URL（启动成功后填充）
    url: Option<String>,
    /// 当前状态
    state: ServerState,
    /// 启动时间
    started_at: Instant,
    /// 错误信息
    error: Option<String>,
    /// 项目路径（用于标识和日志）
    #[allow(dead_code)]
    project_path: String,
}

// ============================================================
// DevServerManager - 开发服务器管理器
// ============================================================

/// VuePress 开发服务器管理器
/// 管理开发服务器进程的完整生命周期：启动、监控、停止
/// 使用 Tauri State 注册为全局状态，在所有命令中共享
///
/// 需求: 13.8 - 应用退出时自动终止服务器进程
pub struct DevServerManager {
    /// 服务器进程映射表，key 为项目路径
    /// 每个项目同时只能有一个开发服务器实例
    servers: Arc<Mutex<HashMap<String, ServerProcess>>>,
}

impl DevServerManager {
    /// 创建新的开发服务器管理器实例
    pub fn new() -> Self {
        Self {
            servers: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// 启动开发服务器
    ///
    /// 在指定项目目录下启动 VuePress 开发服务器
    /// 自动检测可用端口，监控输出日志，解析服务器 URL
    ///
    /// # 参数
    /// - `project_path`: 项目根目录路径
    /// - `command`: 启动命令（如 "docs:dev"）
    /// - `package_manager`: 包管理器（"npm" 或 "pnpm"）
    /// - `port`: 指定端口（0 表示自动检测）
    /// - `app_handle`: Tauri 应用句柄，用于发送事件
    ///
    /// # 返回
    /// 成功返回服务器信息，失败返回错误信息
    pub fn start(
        &self,
        project_path: &str,
        command: &str,
        package_manager: &str,
        port: u16,
        app_handle: AppHandle,
    ) -> Result<ServerInfo, String> {
        // 检查是否已有运行中的服务器
        {
            let servers = self.servers.lock().unwrap();
            if let Some(server) = servers.get(project_path) {
                if server.state == ServerState::Running || server.state == ServerState::Starting {
                    return Err(format!(
                        "项目 {} 已有运行中的开发服务器 (PID: {})",
                        project_path, server.pid
                    ));
                }
            }
        }

        // 确定使用的端口
        let actual_port = if port == 0 {
            find_available_port_internal(8080)?
        } else {
            port
        };

        // 验证项目路径存在
        if !std::path::Path::new(project_path).is_dir() {
            return Err(format!("项目目录不存在: {}", project_path));
        }

        // 构建启动命令
        // Windows 上需要通过 cmd /C 执行 npm/pnpm
        let mut child = if cfg!(target_os = "windows") {
            Command::new("cmd")
                .args(["/C", package_manager, "run", command, "--", "--port", &actual_port.to_string()])
                .current_dir(project_path)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|e| format!("启动开发服务器失败: {}", e))?
        } else {
            Command::new(package_manager)
                .args(["run", command, "--", "--port", &actual_port.to_string()])
                .current_dir(project_path)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|e| format!("启动开发服务器失败: {}", e))?
        };

        let pid = child.id();

        // 获取 stdout 和 stderr 用于监控
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        // 发送状态变更事件：Starting
        let _ = app_handle.emit(
            "devserver-state",
            ServerStatePayload {
                state: ServerState::Starting,
                error: None,
            },
        );

        // 记录服务器进程
        let project_key = project_path.to_string();
        {
            let mut servers = self.servers.lock().unwrap();
            servers.insert(
                project_key.clone(),
                ServerProcess {
                    child,
                    pid,
                    port: actual_port,
                    url: None,
                    state: ServerState::Starting,
                    started_at: Instant::now(),
                    error: None,
                    project_path: project_key.clone(),
                },
            );
        }

        // 启动 stdout 监控线程
        let servers_ref = self.servers.clone();
        let app_handle_stdout = app_handle.clone();
        let project_key_stdout = project_key.clone();
        if let Some(stdout) = stdout {
            std::thread::spawn(move || {
                monitor_output(
                    stdout,
                    "stdout",
                    &project_key_stdout,
                    &servers_ref,
                    &app_handle_stdout,
                );
            });
        }

        // 启动 stderr 监控线程
        let servers_ref2 = self.servers.clone();
        let app_handle_stderr = app_handle.clone();
        let project_key_stderr = project_key.clone();
        if let Some(stderr) = stderr {
            std::thread::spawn(move || {
                monitor_output(
                    stderr,
                    "stderr",
                    &project_key_stderr,
                    &servers_ref2,
                    &app_handle_stderr,
                );
            });
        }

        // 启动进程退出监控线程
        let servers_ref3 = self.servers.clone();
        let app_handle_exit = app_handle;
        let project_key_exit = project_key;
        std::thread::spawn(move || {
            // 等待进程退出需要可变引用，从 map 中取出 child
            // 这里通过轮询检查进程状态
            loop {
                std::thread::sleep(std::time::Duration::from_millis(500));
                let mut servers = servers_ref3.lock().unwrap();
                if let Some(server) = servers.get_mut(&project_key_exit) {
                    match server.child.try_wait() {
                        Ok(Some(status)) => {
                            // 进程已退出
                            let exit_code = status.code().unwrap_or(-1);
                            if exit_code != 0 {
                                server.state = ServerState::Error;
                                server.error = Some(format!("服务器进程异常退出，退出码: {}", exit_code));
                                let _ = app_handle_exit.emit(
                                    "devserver-state",
                                    ServerStatePayload {
                                        state: ServerState::Error,
                                        error: server.error.clone(),
                                    },
                                );
                            } else {
                                server.state = ServerState::Stopped;
                                let _ = app_handle_exit.emit(
                                    "devserver-state",
                                    ServerStatePayload {
                                        state: ServerState::Stopped,
                                        error: None,
                                    },
                                );
                            }
                            // 从映射表中移除已退出的进程
                            drop(servers);
                            servers_ref3.lock().unwrap().remove(&project_key_exit);
                            break;
                        }
                        Ok(None) => {
                            // 进程仍在运行，继续轮询
                        }
                        Err(e) => {
                            // 检查进程状态出错
                            server.state = ServerState::Error;
                            server.error = Some(format!("检查进程状态失败: {}", e));
                            let _ = app_handle_exit.emit(
                                "devserver-state",
                                ServerStatePayload {
                                    state: ServerState::Error,
                                    error: server.error.clone(),
                                },
                            );
                            drop(servers);
                            servers_ref3.lock().unwrap().remove(&project_key_exit);
                            break;
                        }
                    }
                } else {
                    // 进程已被手动移除（stop 操作）
                    break;
                }
            }
        });

        Ok(ServerInfo {
            pid,
            url: String::new(), // URL 将通过事件异步返回
            port: actual_port,
        })
    }

    /// 停止指定项目的开发服务器
    ///
    /// 终止服务器进程并清理资源
    /// Windows 上使用 taskkill /T /F 杀掉整个进程树，
    /// 确保 cmd.exe 启动的 node 子进程也被终止，端口被释放
    ///
    /// 需求: 13.8 - 应用退出时自动终止服务器进程
    ///
    /// # 参数
    /// - `project_path`: 项目路径
    pub fn stop(&self, project_path: &str) -> Result<(), String> {
        let mut servers = self.servers.lock().unwrap();
        if let Some(mut server) = servers.remove(project_path) {
            // 终止子进程及其整个进程树
            kill_process_tree(server.pid);
            // 等待进程退出以回收资源
            let _ = server.child.wait();
            Ok(())
        } else {
            Err(format!("项目 {} 没有运行中的开发服务器", project_path))
        }
    }

    /// 获取指定项目的服务器状态
    ///
    /// # 参数
    /// - `project_path`: 项目路径
    ///
    /// # 返回
    /// 服务器状态信息
    pub fn get_status(&self, project_path: &str) -> ServerStatus {
        let servers = self.servers.lock().unwrap();
        if let Some(server) = servers.get(project_path) {
            ServerStatus {
                running: server.state == ServerState::Running
                    || server.state == ServerState::Starting,
                state: server.state.clone(),
                pid: Some(server.pid),
                url: server.url.clone(),
                port: Some(server.port),
                uptime: server.started_at.elapsed().as_secs(),
                error: server.error.clone(),
            }
        } else {
            ServerStatus {
                running: false,
                state: ServerState::Stopped,
                pid: None,
                url: None,
                port: None,
                uptime: 0,
                error: None,
            }
        }
    }

    /// 停止所有运行中的服务器
    /// 在应用退出时调用，确保所有子进程被正确终止
    ///
    /// 需求: 13.8 - 应用退出时自动终止服务器进程
    pub fn stop_all(&self) {
        let mut servers = self.servers.lock().unwrap();
        for (_, mut server) in servers.drain() {
            kill_process_tree(server.pid);
            let _ = server.child.wait();
        }
    }
}

/// 在 DevServerManager 被丢弃时自动停止所有服务器
impl Drop for DevServerManager {
    fn drop(&mut self) {
        self.stop_all();
    }
}


// ============================================================
// 辅助函数
// ============================================================

/// 终止进程及其整个进程树
///
/// Windows 上 `cmd /C npm run ...` 会创建进程树：
///   cmd.exe → npm.cmd → node.exe
/// 直接 kill cmd.exe 不会终止 node 子进程，导致端口仍被占用。
/// 使用 `taskkill /T /F /PID` 可以递归终止整个进程树。
///
/// 非 Windows 平台使用 kill -9 发送 SIGKILL 信号。
fn kill_process_tree(pid: u32) {
    if cfg!(target_os = "windows") {
        // Windows: taskkill /T (终止进程树) /F (强制) /PID
        let _ = Command::new("taskkill")
            .args(["/T", "/F", "/PID", &pid.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    } else {
        // Unix: 先尝试 kill 进程组，再 kill 单个进程
        // 负 PID 表示发送信号给整个进程组
        let _ = Command::new("kill")
            .args(["-9", &format!("-{}", pid)])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        // 兜底：直接 kill 单个进程
        let _ = Command::new("kill")
            .args(["-9", &pid.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

/// 剥离 ANSI 转义序列
///
/// VuePress/Vite 的终端输出包含 ANSI 颜色码（如 `\x1b[32m`），
/// 这些转义序列会导致 URL 提取失败或提取到乱码 URL。
/// 此函数移除所有 ANSI 转义序列，返回纯文本。
///
/// 支持的转义序列格式：
/// - CSI 序列: `\x1b[...m`（颜色、样式）
/// - CSI 序列: `\x1b[...H`（光标定位）等
/// - OSC 序列: `\x1b]...BEL` 或 `\x1b]...\x1b\\`
fn strip_ansi_codes(input: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();

    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            // 遇到 ESC 字符，跳过整个转义序列
            match chars.peek() {
                Some('[') => {
                    // CSI 序列: ESC [ ... (参数字节 0x30-0x3F)* (中间字节 0x20-0x2F)* (最终字节 0x40-0x7E)
                    chars.next(); // 消费 '['
                    // 跳过参数字节和中间字节，直到遇到最终字节
                    while let Some(&c) = chars.peek() {
                        chars.next();
                        // 最终字节范围: 0x40-0x7E (@ A-Z [ \ ] ^ _ ` a-z { | } ~)
                        if ('@'..='~').contains(&c) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    // OSC 序列: ESC ] ... (BEL 或 ST)
                    chars.next(); // 消费 ']'
                    while let Some(&c) = chars.peek() {
                        if c == '\x07' {
                            // BEL 终止
                            chars.next();
                            break;
                        } else if c == '\x1b' {
                            // ST 终止 (ESC \)
                            chars.next();
                            if chars.peek() == Some(&'\\') {
                                chars.next();
                            }
                            break;
                        }
                        chars.next();
                    }
                }
                Some('(' | ')' | '*' | '+') => {
                    // 字符集选择序列: ESC ( B 等，跳过两个字符
                    chars.next();
                    chars.next();
                }
                _ => {
                    // 其他单字符转义序列，跳过下一个字符
                    chars.next();
                }
            }
        } else {
            result.push(ch);
        }
    }

    result
}

/// 监控进程输出流（stdout 或 stderr）
/// 逐行读取输出，发送日志事件到前端，并解析服务器 URL
///
/// # 参数
/// - `reader`: 输出流（stdout 或 stderr）
/// - `source`: 来源标识（"stdout" 或 "stderr"）
/// - `project_key`: 项目路径（用于更新服务器状态）
/// - `servers`: 服务器映射表引用
/// - `app_handle`: Tauri 应用句柄
fn monitor_output<R: std::io::Read>(
    reader: R,
    source: &str,
    project_key: &str,
    servers: &Arc<Mutex<HashMap<String, ServerProcess>>>,
    app_handle: &AppHandle,
) {
    let buf_reader = BufReader::new(reader);
    let source_str = source.to_string();

    for line in buf_reader.lines() {
        match line {
            Ok(raw_line) => {
                // 剥离 ANSI 转义序列，避免乱码
                let line = strip_ansi_codes(&raw_line);

                // 发送日志事件到前端（发送清理后的文本）
                let _ = app_handle.emit(
                    "devserver-log",
                    ServerLogPayload {
                        message: line.clone(),
                        source: source_str.clone(),
                    },
                );

                // 尝试从清理后的输出中解析服务器 URL
                if let Some(url) = extract_server_url(&line) {
                    let mut servers_lock = servers.lock().unwrap();
                    if let Some(server) = servers_lock.get_mut(project_key) {
                        // 更新服务器状态为 Running
                        server.url = Some(url.clone());
                        server.state = ServerState::Running;

                        // 发送服务器就绪事件
                        let _ = app_handle.emit(
                            "devserver-ready",
                            ServerReadyPayload {
                                url,
                                port: server.port,
                            },
                        );

                        // 发送状态变更事件
                        let _ = app_handle.emit(
                            "devserver-state",
                            ServerStatePayload {
                                state: ServerState::Running,
                                error: None,
                            },
                        );
                    }
                }
            }
            Err(_) => break, // 读取错误，流已关闭
        }
    }
}

/// 从日志行中提取服务器 URL
///
/// VuePress/Vite 开发服务器启动后会输出类似以下格式的日志：
/// - `  ➜  Local:   http://localhost:5173/`
/// - `  > Local: http://localhost:8080/`
/// - `  VuePress dev server is listening at http://localhost:8080/`
///
/// # 参数
/// - `line`: 日志行文本
///
/// # 返回
/// 如果找到 URL 则返回 Some(url)，否则返回 None
fn extract_server_url(line: &str) -> Option<String> {
    // 查找 http://localhost: 或 http://127.0.0.1: 开头的 URL
    let prefixes = ["http://localhost:", "http://127.0.0.1:"];

    for prefix in &prefixes {
        if let Some(start) = line.find(prefix) {
            let url_start = start;
            let remaining = &line[url_start..];

            // 找到 URL 的结束位置（空白字符或行尾）
            let end = remaining
                .find(|c: char| c.is_whitespace())
                .unwrap_or(remaining.len());

            let url = remaining[..end].trim_end_matches('/').to_string();
            // 确保 URL 格式有效（至少包含端口号）
            if url.len() > prefix.len() {
                return Some(url);
            }
        }
    }

    None
}

/// 查找可用端口
///
/// 从指定起始端口开始，逐个尝试绑定，找到第一个可用端口
/// 需求: 13.4 - 自动检测可用端口
///
/// # 参数
/// - `start_port`: 起始端口号
///
/// # 返回
/// 找到的可用端口号
fn find_available_port_internal(start_port: u16) -> Result<u16, String> {
    // 从起始端口开始，最多尝试 100 个端口
    for port in start_port..start_port.saturating_add(100) {
        if TcpListener::bind(("127.0.0.1", port)).is_ok() {
            return Ok(port);
        }
    }
    Err(format!(
        "在端口范围 {}-{} 内未找到可用端口",
        start_port,
        start_port + 100
    ))
}

// ============================================================
// Tauri 命令：暴露给前端调用的 IPC 接口
// ============================================================

/// 启动 VuePress 开发服务器
///
/// 在指定项目目录下启动开发服务器，自动检测可用端口
/// 前端通过监听以下事件获取服务器状态：
/// - "devserver-log": 服务器日志输出
/// - "devserver-ready": 服务器就绪（包含 URL 和端口）
/// - "devserver-state": 服务器状态变更
///
/// # 参数
/// - `project_path`: 项目根目录路径
/// - `command`: 启动命令（如 "docs:dev"），默认 "docs:dev"
/// - `package_manager`: 包管理器（"npm" 或 "pnpm"），默认 "npm"
/// - `port`: 指定端口（0 表示自动检测），默认 0
///
/// # 返回
/// 成功返回服务器信息（PID、端口），失败返回错误信息
#[tauri::command]
pub async fn start_dev_server(
    app_handle: AppHandle,
    server_manager: State<'_, DevServerManager>,
    project_path: String,
    command: Option<String>,
    package_manager: Option<String>,
    port: Option<u16>,
) -> Result<ServerInfo, String> {
    let cmd = command.unwrap_or_else(|| "docs:dev".to_string());
    let pm = package_manager.unwrap_or_else(|| "npm".to_string());
    let p = port.unwrap_or(0);

    server_manager.start(&project_path, &cmd, &pm, p, app_handle)
}

/// 停止 VuePress 开发服务器
///
/// 终止指定项目的开发服务器进程并释放端口
///
/// # 参数
/// - `project_path`: 项目根目录路径
#[tauri::command]
pub async fn stop_dev_server(
    server_manager: State<'_, DevServerManager>,
    project_path: String,
) -> Result<(), String> {
    server_manager.stop(&project_path)
}

/// 获取开发服务器状态
///
/// 查询指定项目的开发服务器当前状态
///
/// # 参数
/// - `project_path`: 项目根目录路径
///
/// # 返回
/// 服务器状态信息（运行状态、URL、端口、运行时长等）
#[tauri::command]
pub async fn get_server_status(
    server_manager: State<'_, DevServerManager>,
    project_path: String,
) -> Result<ServerStatus, String> {
    Ok(server_manager.get_status(&project_path))
}

/// 查找可用端口
///
/// 从指定起始端口开始查找第一个可用端口
/// 需求: 13.4 - 自动检测可用端口
///
/// # 参数
/// - `start_port`: 起始端口号，默认 8080
///
/// # 返回
/// 找到的可用端口号
#[tauri::command]
pub async fn find_available_port(start_port: Option<u16>) -> Result<u16, String> {
    let port = start_port.unwrap_or(8080);
    find_available_port_internal(port)
}


// ============================================================
// 单元测试
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;

    /// 测试 URL 提取 - Vite 格式
    #[test]
    fn test_extract_server_url_vite_format() {
        let line = "  ➜  Local:   http://localhost:5173/";
        let url = extract_server_url(line);
        assert_eq!(url, Some("http://localhost:5173".to_string()));
    }

    /// 测试 URL 提取 - VuePress 格式
    #[test]
    fn test_extract_server_url_vuepress_format() {
        let line = "  > Local: http://localhost:8080/";
        let url = extract_server_url(line);
        assert_eq!(url, Some("http://localhost:8080".to_string()));
    }

    /// 测试 URL 提取 - 127.0.0.1 格式
    #[test]
    fn test_extract_server_url_ip_format() {
        let line = "  VuePress dev server is listening at http://127.0.0.1:8080/";
        let url = extract_server_url(line);
        assert_eq!(url, Some("http://127.0.0.1:8080".to_string()));
    }

    /// 测试 URL 提取 - 无 URL 的行
    #[test]
    fn test_extract_server_url_no_url() {
        let line = "  Compiling TypeScript...";
        let url = extract_server_url(line);
        assert_eq!(url, None);
    }

    /// 测试 URL 提取 - 空行
    #[test]
    fn test_extract_server_url_empty_line() {
        let url = extract_server_url("");
        assert_eq!(url, None);
    }

    /// 测试查找可用端口
    #[test]
    fn test_find_available_port() {
        // 应该能找到一个可用端口
        let port = find_available_port_internal(49152);
        assert!(port.is_ok());
        let port = port.unwrap();
        assert!(port >= 49152);
    }

    /// 测试 DevServerManager 创建
    #[test]
    fn test_dev_server_manager_creation() {
        let manager = DevServerManager::new();
        // 新创建的管理器应该没有运行中的服务器
        let status = manager.get_status("/nonexistent/path");
        assert!(!status.running);
        assert_eq!(status.state, ServerState::Stopped);
        assert_eq!(status.pid, None);
        assert_eq!(status.url, None);
    }

    /// 测试停止不存在的服务器
    #[test]
    fn test_stop_nonexistent_server() {
        let manager = DevServerManager::new();
        let result = manager.stop("/nonexistent/path");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("没有运行中的开发服务器"));
    }

    /// 测试 ServerState 序列化
    #[test]
    fn test_server_state_serialization() {
        let state = ServerState::Running;
        let json = serde_json::to_string(&state).unwrap();
        assert_eq!(json, "\"running\"");

        let state = ServerState::Stopped;
        let json = serde_json::to_string(&state).unwrap();
        assert_eq!(json, "\"stopped\"");

        let state = ServerState::Starting;
        let json = serde_json::to_string(&state).unwrap();
        assert_eq!(json, "\"starting\"");

        let state = ServerState::Error;
        let json = serde_json::to_string(&state).unwrap();
        assert_eq!(json, "\"error\"");
    }

    /// 测试 ServerStatus 默认值
    #[test]
    fn test_server_status_default() {
        let manager = DevServerManager::new();
        let status = manager.get_status("/any/path");
        assert!(!status.running);
        assert_eq!(status.state, ServerState::Stopped);
        assert_eq!(status.uptime, 0);
        assert!(status.error.is_none());
    }

    // ============================================================
    // 属性测试 (Property-Based Tests)
    // ============================================================

    use proptest::prelude::*;

    // 属性 14: 服务器生命周期管理
    // 验证需求: 3.6, 13.8
    //
    // 属性：对于任意项目路径，DevServerManager 的状态转换应保持一致性：
    // - 未启动的服务器状态应为 Stopped
    // - 停止不存在的服务器应返回错误
    // - stop_all 不应 panic
    // - 管理器 Drop 时应安全清理
    proptest! {
        #[test]
        fn property_server_lifecycle_management(
            project_path in "[a-zA-Z][a-zA-Z0-9_/]{1,50}"
        ) {
            let manager = DevServerManager::new();

            // 属性 1: 未启动的服务器状态应为 Stopped
            let status = manager.get_status(&project_path);
            prop_assert!(!status.running, "未启动的服务器不应处于运行状态");
            prop_assert_eq!(status.state, ServerState::Stopped, "未启动的服务器状态应为 Stopped");
            prop_assert_eq!(status.pid, None, "未启动的服务器不应有 PID");
            prop_assert_eq!(status.url, None, "未启动的服务器不应有 URL");
            prop_assert_eq!(status.port, None, "未启动的服务器不应有端口");
            prop_assert_eq!(status.uptime, 0, "未启动的服务器运行时长应为 0");
            prop_assert!(status.error.is_none(), "未启动的服务器不应有错误信息");

            // 属性 2: 停止不存在的服务器应返回错误
            let stop_result = manager.stop(&project_path);
            prop_assert!(stop_result.is_err(), "停止不存在的服务器应返回错误");

            // 属性 3: stop_all 对空管理器不应 panic
            manager.stop_all();

            // 属性 4: stop_all 后状态仍为 Stopped
            let status_after = manager.get_status(&project_path);
            prop_assert_eq!(status_after.state, ServerState::Stopped);
        }
    }

    // 属性 15: 服务器状态同步
    // 验证需求: 3.7, 13.6
    //
    // 属性：对于任意项目路径组合，不同项目的服务器状态应相互独立
    proptest! {
        #[test]
        fn property_server_state_sync(
            path_a in "[a-zA-Z][a-zA-Z0-9_]{1,20}",
            path_b in "[a-zA-Z][a-zA-Z0-9_]{1,20}"
        ) {
            let manager = DevServerManager::new();

            // 属性: 不同项目路径的状态查询应相互独立
            let status_a = manager.get_status(&path_a);
            let status_b = manager.get_status(&path_b);

            // 两个都应该是 Stopped 状态
            prop_assert_eq!(status_a.state, ServerState::Stopped);
            prop_assert_eq!(status_b.state, ServerState::Stopped);

            // 停止 path_a 不应影响 path_b 的状态
            let _ = manager.stop(&path_a);
            let status_b_after = manager.get_status(&path_b);
            prop_assert_eq!(status_b_after.state, ServerState::Stopped);
        }
    }

    // 属性 16: 端口释放完整性
    // 验证需求: 3.8
    //
    // 属性：find_available_port_internal 应始终返回有效端口，
    // 且返回的端口应在合理范围内
    proptest! {
        #[test]
        fn property_port_release_completeness(
            // 使用高端口范围避免与系统服务冲突
            start_port in 49152u16..65000u16
        ) {
            let result = find_available_port_internal(start_port);

            // 属性 1: 应该能找到可用端口（在高端口范围内几乎总是成功）
            prop_assert!(result.is_ok(), "应该能在高端口范围内找到可用端口");

            let port = result.unwrap();

            // 属性 2: 返回的端口应 >= 起始端口
            prop_assert!(
                port >= start_port,
                "返回的端口 {} 应 >= 起始端口 {}",
                port,
                start_port
            );

            // 属性 3: 返回的端口应在搜索范围内
            prop_assert!(
                port < start_port.saturating_add(100),
                "返回的端口 {} 应在搜索范围 {}-{} 内",
                port,
                start_port,
                start_port + 100
            );

            // 属性 4: 返回的端口应该是可绑定的
            let bind_result = std::net::TcpListener::bind(("127.0.0.1", port));
            prop_assert!(
                bind_result.is_ok(),
                "返回的端口 {} 应该是可绑定的",
                port
            );
        }
    }

    // 属性: URL 提取函数对任意输入不应 panic
    proptest! {
        #[test]
        fn property_extract_url_no_panic(line in ".*") {
            // 属性: extract_server_url 对任意字符串输入不应 panic
            let _ = extract_server_url(&line);
        }
    }

    // 属性: URL 提取函数对包含 localhost URL 的行应正确提取
    proptest! {
        #[test]
        fn property_extract_url_with_valid_port(
            prefix in "[a-zA-Z ➜>:]{0,30}",
            port in 1024u16..65535u16,
            suffix in "[a-zA-Z/ ]{0,20}"
        ) {
            let line = format!("{}http://localhost:{}/{}", prefix, port, suffix.trim());
            let result = extract_server_url(&line);

            // 属性: 包含有效 localhost URL 的行应该能提取出 URL
            prop_assert!(result.is_some(), "应该能从 '{}' 中提取 URL", line);

            let url = result.unwrap();
            // 属性: 提取的 URL 应包含正确的端口
            prop_assert!(
                url.contains(&port.to_string()),
                "提取的 URL '{}' 应包含端口 {}",
                url,
                port
            );
        }
    }

    // ============================================================
    // ANSI 转义序列剥离测试
    // ============================================================

    /// 测试剥离 ANSI 颜色码 - Vite 典型输出
    #[test]
    fn test_strip_ansi_vite_output() {
        // Vite 输出中常见的带颜色的 URL 行
        let input = "\x1b[32m  ➜\x1b[39m  \x1b[1mLocal\x1b[22m:   \x1b[36mhttp://localhost:5173/\x1b[39m";
        let stripped = strip_ansi_codes(input);
        assert_eq!(stripped, "  ➜  Local:   http://localhost:5173/");
    }

    /// 测试剥离 ANSI 颜色码后 URL 提取正常
    #[test]
    fn test_extract_url_from_ansi_output() {
        let input = "\x1b[32m  ➜\x1b[39m  \x1b[1mLocal\x1b[22m:   \x1b[36mhttp://localhost:8080/\x1b[39m";
        let stripped = strip_ansi_codes(input);
        let url = extract_server_url(&stripped);
        assert_eq!(url, Some("http://localhost:8080".to_string()));
    }

    /// 测试无 ANSI 序列的文本不受影响
    #[test]
    fn test_strip_ansi_plain_text() {
        let input = "  > Local: http://localhost:8080/";
        let stripped = strip_ansi_codes(input);
        assert_eq!(stripped, input);
    }

    /// 测试空字符串
    #[test]
    fn test_strip_ansi_empty() {
        assert_eq!(strip_ansi_codes(""), "");
    }

    // 属性 17: 服务器切换原子性
    // 验证需求: 13.10
    //
    // 属性：当从项目 A 切换到项目 B 时，DevServerManager 应保证：
    // 1. 停止项目 A 的服务器后，项目 A 的状态变为 Stopped
    // 2. 停止操作不影响其他项目的状态
    // 3. 停止后可以为新项目启动服务器（状态查询不冲突）
    // 4. 多次停止同一项目不会导致 panic（幂等性）
    proptest! {
        #[test]
        fn property_server_switch_atomicity(
            path_a in "[a-zA-Z][a-zA-Z0-9_]{1,20}",
            path_b in "[a-zA-Z][a-zA-Z0-9_]{1,20}",
            path_c in "[a-zA-Z][a-zA-Z0-9_]{1,20}"
        ) {
            let manager = DevServerManager::new();

            // 属性 1: 初始状态下所有项目都是 Stopped
            let status_a = manager.get_status(&path_a);
            let status_b = manager.get_status(&path_b);
            let status_c = manager.get_status(&path_c);
            prop_assert_eq!(status_a.state, ServerState::Stopped);
            prop_assert_eq!(status_b.state, ServerState::Stopped);
            prop_assert_eq!(status_c.state, ServerState::Stopped);

            // 属性 2: 停止不存在的服务器返回错误，但不影响其他项目
            let stop_a = manager.stop(&path_a);
            prop_assert!(stop_a.is_err(), "停止未启动的项目 A 应返回错误");

            // 停止 A 后，B 和 C 的状态不受影响
            let status_b_after = manager.get_status(&path_b);
            let status_c_after = manager.get_status(&path_c);
            prop_assert_eq!(status_b_after.state, ServerState::Stopped,
                "停止项目 A 不应影响项目 B 的状态");
            prop_assert_eq!(status_c_after.state, ServerState::Stopped,
                "停止项目 A 不应影响项目 C 的状态");

            // 属性 3: 多次停止同一项目不会 panic（幂等性）
            let stop_a_again = manager.stop(&path_a);
            prop_assert!(stop_a_again.is_err(), "重复停止应返回错误而非 panic");

            // 属性 4: stop_all 后所有项目状态一致为 Stopped
            manager.stop_all();
            let final_a = manager.get_status(&path_a);
            let final_b = manager.get_status(&path_b);
            let final_c = manager.get_status(&path_c);
            prop_assert_eq!(final_a.state, ServerState::Stopped);
            prop_assert_eq!(final_b.state, ServerState::Stopped);
            prop_assert_eq!(final_c.state, ServerState::Stopped);

            // 属性 5: stop_all 后管理器仍可正常使用（不会进入无效状态）
            let status_after_reset = manager.get_status(&path_a);
            prop_assert!(!status_after_reset.running,
                "stop_all 后管理器应仍可正常查询状态");
        }
    }

    // 属性: strip_ansi_codes 对任意输入不应 panic，且结果不包含 ESC 字符
    proptest! {
        #[test]
        fn property_strip_ansi_no_panic_no_esc(input in ".*") {
            let result = strip_ansi_codes(&input);
            // 剥离后不应包含 ESC 字符
            prop_assert!(
                !result.contains('\x1b'),
                "剥离后的文本不应包含 ESC 字符"
            );
        }
    }

    // 属性: 包含 ANSI 序列的 localhost URL 行，剥离后应能正确提取 URL
    proptest! {
        #[test]
        fn property_extract_url_from_ansi_line(
            port in 1024u16..65535u16
        ) {
            // 模拟 Vite 的典型带颜色输出
            let ansi_line = format!(
                "\x1b[32m  ➜\x1b[39m  \x1b[1mLocal\x1b[22m:   \x1b[36mhttp://localhost:{}/\x1b[39m",
                port
            );
            let stripped = strip_ansi_codes(&ansi_line);
            let result = extract_server_url(&stripped);

            prop_assert!(result.is_some(), "应该能从剥离 ANSI 后的行中提取 URL");
            let url = result.unwrap();
            prop_assert!(
                url.contains(&port.to_string()),
                "提取的 URL '{}' 应包含端口 {}",
                url,
                port
            );
        }
    }
}
