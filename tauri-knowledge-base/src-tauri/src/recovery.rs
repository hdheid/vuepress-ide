/// 崩溃恢复模块
///
/// 自动保存编辑器内容到本地存储，在应用重启时恢复未保存内容
/// 恢复数据存储在系统数据目录下的 recovery 子目录中
///
/// 需求: 11.3

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// 恢复数据记录
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryData {
    /// 原始文件路径
    pub file_path: String,
    /// 文件名
    pub file_name: String,
    /// 编辑器内容
    pub content: String,
    /// 保存时间戳（毫秒）
    pub saved_at: i64,
}

/// 获取恢复数据目录路径
fn get_recovery_dir() -> Result<PathBuf, String> {
    let data_dir = dirs::data_dir()
        .ok_or_else(|| "无法获取系统数据目录".to_string())?;
    Ok(data_dir.join("tauri-knowledge-base").join("recovery"))
}

/// 获取恢复数据文件路径（使用固定文件名，每次覆盖）
fn get_recovery_file_path() -> Result<PathBuf, String> {
    let dir = get_recovery_dir()?;
    Ok(dir.join("editor_state.json"))
}

// ============================================================
// Tauri 命令
// ============================================================

/// 保存编辑器恢复数据
///
/// 将当前编辑器内容保存到恢复文件，用于崩溃后恢复
///
/// # 参数
/// - `file_path`: 当前编辑的文件路径
/// - `file_name`: 文件名
/// - `content`: 编辑器内容
///
/// # 需求
/// - 11.3: 应用崩溃时在重启时恢复未保存的编辑器内容
#[tauri::command]
pub async fn save_recovery_data(
    file_path: String,
    file_name: String,
    content: String,
) -> Result<(), String> {
    let recovery_dir = get_recovery_dir()?;
    fs::create_dir_all(&recovery_dir)
        .map_err(|e| format!("创建恢复目录失败: {}", e))?;

    let data = RecoveryData {
        file_path,
        file_name,
        content,
        saved_at: chrono::Local::now().timestamp_millis(),
    };

    let json = serde_json::to_string_pretty(&data)
        .map_err(|e| format!("序列化恢复数据失败: {}", e))?;

    let recovery_path = get_recovery_file_path()?;
    fs::write(&recovery_path, json)
        .map_err(|e| format!("写入恢复数据失败: {}", e))?;

    Ok(())
}

/// 加载恢复数据
///
/// 读取上次保存的恢复数据，如果不存在则返回 null
///
/// # 返回
/// 恢复数据或 null
#[tauri::command]
pub async fn load_recovery_data() -> Result<Option<RecoveryData>, String> {
    let recovery_path = get_recovery_file_path()?;

    if !recovery_path.exists() {
        return Ok(None);
    }

    let content = fs::read_to_string(&recovery_path)
        .map_err(|e| format!("读取恢复数据失败: {}", e))?;

    let data: RecoveryData = serde_json::from_str(&content)
        .map_err(|e| format!("解析恢复数据失败: {}", e))?;

    Ok(Some(data))
}

/// 清除恢复数据
///
/// 在文件成功保存后调用，清除不再需要的恢复数据
#[tauri::command]
pub async fn clear_recovery_data() -> Result<(), String> {
    let recovery_path = get_recovery_file_path()?;

    if recovery_path.exists() {
        fs::remove_file(&recovery_path)
            .map_err(|e| format!("清除恢复数据失败: {}", e))?;
    }

    Ok(())
}

// ============================================================
// 测试
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    /// 使用临时目录模拟恢复数据存储
    fn write_and_read_recovery(data: &RecoveryData) -> Option<RecoveryData> {
        let temp_dir = tempfile::tempdir().expect("创建临时目录失败");
        let recovery_path = temp_dir.path().join("editor_state.json");

        let json = serde_json::to_string_pretty(data).unwrap();
        fs::write(&recovery_path, json).unwrap();

        let content = fs::read_to_string(&recovery_path).unwrap();
        serde_json::from_str(&content).ok()
    }

    #[test]
    fn test_recovery_data_roundtrip() {
        let data = RecoveryData {
            file_path: "/path/to/file.md".to_string(),
            file_name: "file.md".to_string(),
            content: "# 测试内容\n\n这是恢复数据".to_string(),
            saved_at: 1700000000000,
        };

        let loaded = write_and_read_recovery(&data);
        assert!(loaded.is_some());

        let loaded = loaded.unwrap();
        assert_eq!(loaded.file_path, data.file_path);
        assert_eq!(loaded.file_name, data.file_name);
        assert_eq!(loaded.content, data.content);
        assert_eq!(loaded.saved_at, data.saved_at);
    }

    #[test]
    fn test_recovery_data_serialization() {
        let data = RecoveryData {
            file_path: "/test.md".to_string(),
            file_name: "test.md".to_string(),
            content: "内容".to_string(),
            saved_at: 0,
        };

        let json = serde_json::to_string(&data).unwrap();
        // 验证 camelCase 序列化
        assert!(json.contains("filePath"));
        assert!(json.contains("fileName"));
        assert!(json.contains("savedAt"));
    }
}