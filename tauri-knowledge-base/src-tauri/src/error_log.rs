/// 错误日志系统模块
///
/// 提供结构化的错误日志记录功能，支持：
/// - 日志写入到文件
/// - 日志轮转（按大小限制）
/// - 从前端查询最近的错误日志
///
/// 日志文件存储在系统数据目录下：
/// - Windows: %APPDATA%/tauri-knowledge-base/logs/
/// - macOS: ~/Library/Application Support/tauri-knowledge-base/logs/
/// - Linux: ~/.local/share/tauri-knowledge-base/logs/
///
/// 需求: 11.1

use chrono::Local;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// 单条错误日志记录
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ErrorLogEntry {
    /// 时间戳（ISO 8601 格式）
    pub timestamp: String,
    /// 日志级别：error, warn, info
    pub level: String,
    /// 错误来源模块
    pub source: String,
    /// 错误消息
    pub message: String,
    /// 详细信息（可选）
    pub details: Option<String>,
}

/// 日志轮转配置
const MAX_LOG_FILE_SIZE: u64 = 5 * 1024 * 1024; // 5MB
const MAX_LOG_FILES: usize = 5; // 最多保留 5 个日志文件

/// 错误日志管理器
/// 使用 Tauri State 注册为全局状态
pub struct ErrorLogManager {
    /// 日志目录路径
    log_dir: Arc<Mutex<Option<PathBuf>>>,
}

impl ErrorLogManager {
    /// 创建新的错误日志管理器
    pub fn new() -> Self {
        Self {
            log_dir: Arc::new(Mutex::new(None)),
        }
    }

    /// 初始化日志目录
    pub fn init(&self) -> Result<(), String> {
        let _ = self.ensure_log_dir()?;
        Ok(())
    }

    /// 确保日志目录已初始化并存在，返回日志目录绝对路径
    pub fn ensure_log_dir(&self) -> Result<PathBuf, String> {
        let mut guard = self.log_dir.lock().unwrap();
        if let Some(existing) = guard.as_ref() {
            return Ok(existing.clone());
        }

        let log_dir = get_log_dir()?;
        fs::create_dir_all(&log_dir)
            .map_err(|e| format!("创建日志目录失败: {}", e))?;
        *guard = Some(log_dir.clone());
        Ok(log_dir)
    }

    /// 获取当前日志文件路径
    fn current_log_path(&self) -> Result<PathBuf, String> {
        let log_dir = self.ensure_log_dir()?;
        Ok(log_dir.join("app.log"))
    }

    /// 写入一条日志记录
    pub fn log(&self, level: &str, source: &str, message: &str, details: Option<&str>) -> Result<(), String> {
        let log_path = self.current_log_path()?;

        // 检查是否需要轮转
        self.rotate_if_needed(&log_path)?;

        let entry = ErrorLogEntry {
            timestamp: Local::now().format("%Y-%m-%dT%H:%M:%S%.3f").to_string(),
            level: level.to_string(),
            source: source.to_string(),
            message: message.to_string(),
            details: details.map(|s| s.to_string()),
        };

        // 格式化日志行
        let line = if let Some(ref detail) = entry.details {
            format!(
                "[{}] [{}] [{}] {} | {}\n",
                entry.timestamp, entry.level, entry.source, entry.message, detail
            )
        } else {
            format!(
                "[{}] [{}] [{}] {}\n",
                entry.timestamp, entry.level, entry.source, entry.message
            )
        };

        // 追加写入日志文件
        use std::io::Write;
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .map_err(|e| format!("打开日志文件失败: {}", e))?;

        file.write_all(line.as_bytes())
            .map_err(|e| format!("写入日志失败: {}", e))?;

        Ok(())
    }

    /// 日志轮转：当日志文件超过大小限制时，重命名旧文件
    fn rotate_if_needed(&self, log_path: &Path) -> Result<(), String> {
        if !log_path.exists() {
            return Ok(());
        }

        let metadata = fs::metadata(log_path)
            .map_err(|e| format!("读取日志文件元数据失败: {}", e))?;

        if metadata.len() < MAX_LOG_FILE_SIZE {
            return Ok(());
        }

        let guard = self.log_dir.lock().unwrap();
        let log_dir = guard.as_ref().ok_or("日志系统未初始化")?;

        // 删除最旧的日志文件（如果超过数量限制）
        for i in (1..MAX_LOG_FILES).rev() {
            let old_name = log_dir.join(format!("app.{}.log", i));
            let new_name = log_dir.join(format!("app.{}.log", i + 1));
            if old_name.exists() {
                if i + 1 >= MAX_LOG_FILES {
                    let _ = fs::remove_file(&old_name);
                } else {
                    let _ = fs::rename(&old_name, &new_name);
                }
            }
        }

        // 将当前日志文件重命名为 app.1.log
        let rotated = log_dir.join("app.1.log");
        fs::rename(log_path, rotated)
            .map_err(|e| format!("日志轮转失败: {}", e))?;

        Ok(())
    }

    /// 读取最近的日志条目
    pub fn read_recent(&self, max_lines: usize) -> Result<Vec<String>, String> {
        let log_path = self.current_log_path()?;
        if !log_path.exists() {
            return Ok(Vec::new());
        }

        let content = fs::read_to_string(&log_path)
            .map_err(|e| format!("读取日志文件失败: {}", e))?;

        let lines: Vec<String> = content
            .lines()
            .rev()
            .take(max_lines)
            .map(|s| s.to_string())
            .collect();

        Ok(lines)
    }
}

/// 获取日志目录路径
fn get_log_dir() -> Result<PathBuf, String> {
    let data_dir = dirs::data_dir()
        .ok_or_else(|| "无法获取系统数据目录".to_string())?;
    Ok(data_dir.join("tauri-knowledge-base").join("logs"))
}

// ============================================================
// Tauri 命令
// ============================================================

/// 记录错误日志
///
/// # 参数
/// - `level`: 日志级别（error, warn, info）
/// - `source`: 错误来源模块
/// - `message`: 错误消息
/// - `details`: 详细信息（可选）
#[tauri::command]
pub async fn log_error(
    log_manager: tauri::State<'_, ErrorLogManager>,
    level: String,
    source: String,
    message: String,
    details: Option<String>,
) -> Result<(), String> {
    log_manager.log(&level, &source, &message, details.as_deref())
}

/// 获取最近的错误日志
///
/// # 参数
/// - `max_lines`: 最大返回行数（默认 50）
#[tauri::command]
pub async fn get_recent_logs(
    log_manager: tauri::State<'_, ErrorLogManager>,
    max_lines: Option<usize>,
) -> Result<Vec<String>, String> {
    log_manager.read_recent(max_lines.unwrap_or(50))
}

/// 获取错误日志目录绝对路径（并确保目录存在）
#[tauri::command]
pub async fn get_error_log_dir(
    log_manager: tauri::State<'_, ErrorLogManager>,
) -> Result<String, String> {
    let dir = log_manager.ensure_log_dir()?;
    Ok(dir.to_string_lossy().to_string())
}

// ============================================================
// 测试
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn create_test_manager() -> (ErrorLogManager, TempDir) {
        let temp_dir = tempfile::tempdir().expect("创建临时目录失败");
        let manager = ErrorLogManager::new();
        *manager.log_dir.lock().unwrap() = Some(temp_dir.path().to_path_buf());
        (manager, temp_dir)
    }

    #[test]
    fn test_log_and_read() {
        let (manager, _dir) = create_test_manager();

        manager.log("error", "filesystem", "读取文件失败", Some("/path/to/file")).unwrap();
        manager.log("warn", "git", "推送失败", None).unwrap();

        let logs = manager.read_recent(10).unwrap();
        assert_eq!(logs.len(), 2);
        // 最近的日志在前
        assert!(logs[0].contains("推送失败"));
        assert!(logs[1].contains("读取文件失败"));
    }

    #[test]
    fn test_read_empty_log() {
        let (manager, _dir) = create_test_manager();
        let logs = manager.read_recent(10).unwrap();
        assert!(logs.is_empty());
    }

    #[test]
    fn test_log_rotation() {
        let (manager, dir) = create_test_manager();
        let log_path = dir.path().join("app.log");

        // 写入一个大文件来触发轮转
        let large_content = "x".repeat(MAX_LOG_FILE_SIZE as usize + 1);
        fs::write(&log_path, &large_content).unwrap();

        // 写入新日志应触发轮转
        manager.log("info", "test", "轮转后的日志", None).unwrap();

        // 旧日志应被重命名为 app.1.log
        assert!(dir.path().join("app.1.log").exists());
        // 新日志文件应存在且较小
        let new_size = fs::metadata(&log_path).unwrap().len();
        assert!(new_size < MAX_LOG_FILE_SIZE);
    }
}
