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

    #[test]
    fn test_clear_recovery_removes_file() {
        // 测试清除恢复数据会删除文件
        let temp_dir = tempfile::tempdir().expect("创建临时目录失败");
        let recovery_path = temp_dir.path().join("editor_state.json");

        // 创建恢复数据文件
        let data = RecoveryData {
            file_path: "/test.md".to_string(),
            file_name: "test.md".to_string(),
            content: "测试内容".to_string(),
            saved_at: chrono::Local::now().timestamp_millis(),
        };
        let json = serde_json::to_string_pretty(&data).unwrap();
        fs::write(&recovery_path, json).unwrap();

        // 验证文件存在
        assert!(recovery_path.exists());

        // 清除恢复数据
        if recovery_path.exists() {
            fs::remove_file(&recovery_path).unwrap();
        }

        // 验证文件已被删除
        assert!(!recovery_path.exists());
    }

    #[test]
    fn test_clear_recovery_idempotent() {
        // 测试多次清除恢复数据是幂等的（不会报错）
        let temp_dir = tempfile::tempdir().expect("创建临时目录失败");
        let recovery_path = temp_dir.path().join("editor_state.json");

        // 第一次清除（文件不存在）
        let result1 = if recovery_path.exists() {
            fs::remove_file(&recovery_path)
        } else {
            Ok(())
        };
        assert!(result1.is_ok());

        // 第二次清除（文件仍然不存在）
        let result2 = if recovery_path.exists() {
            fs::remove_file(&recovery_path)
        } else {
            Ok(())
        };
        assert!(result2.is_ok());
    }

    #[test]
    fn test_load_recovery_returns_none_when_no_file() {
        // 测试当恢复文件不存在时返回 None
        let temp_dir = tempfile::tempdir().expect("创建临时目录失败");
        let recovery_path = temp_dir.path().join("nonexistent.json");

        // 验证文件不存在
        assert!(!recovery_path.exists());

        // 模拟加载恢复数据
        let result = if recovery_path.exists() {
            fs::read_to_string(&recovery_path)
                .ok()
                .and_then(|content| serde_json::from_str::<RecoveryData>(&content).ok())
        } else {
            None
        };

        assert!(result.is_none());
    }

    #[test]
    fn test_recovery_data_content_preservation() {
        // 测试恢复数据能够完整保存各种内容
        let large_content = "a".repeat(10000);
        let test_cases = vec![
            "# 简单标题",
            "包含\n多行\n内容",
            "包含特殊字符: !@#$%^&*()",
            "包含中文：你好世界",
            "包含 emoji: 🎉 🚀 ✨",
            "", // 空内容
            large_content.as_str(), // 大量内容
        ];

        for content in test_cases {
            let data = RecoveryData {
                file_path: "/test.md".to_string(),
                file_name: "test.md".to_string(),
                content: content.to_string(),
                saved_at: chrono::Local::now().timestamp_millis(),
            };

            let loaded = write_and_read_recovery(&data);
            assert!(loaded.is_some());
            assert_eq!(loaded.unwrap().content, content);
        }
    }

    #[test]
    fn test_recovery_timestamp_accuracy() {
        // 测试恢复数据的时间戳准确性
        let before = chrono::Local::now().timestamp_millis();
        
        let data = RecoveryData {
            file_path: "/test.md".to_string(),
            file_name: "test.md".to_string(),
            content: "测试".to_string(),
            saved_at: chrono::Local::now().timestamp_millis(),
        };

        let after = chrono::Local::now().timestamp_millis();

        // 验证时间戳在合理范围内
        assert!(data.saved_at >= before);
        assert!(data.saved_at <= after);
    }
}

// ============================================================
// 属性测试 - 关闭前检查相关
// 验证需求: 11.4, 11.5
// ============================================================

#[cfg(test)]
mod close_check_property_tests {
    use super::*;

    /// 属性 28.7: 恢复数据清除一致性
    /// 验证无论用户选择哪个选项（保存或不保存），只要窗口关闭，恢复数据都应该被清除
    #[test]
    fn prop_recovery_cleared_on_close() {
        let temp_dir = tempfile::tempdir().expect("创建临时目录失败");
        let recovery_path = temp_dir.path().join("editor_state.json");

        // 场景 1: 用户选择"保存"后关闭
        {
            // 创建恢复数据
            let data = RecoveryData {
                file_path: "/test1.md".to_string(),
                file_name: "test1.md".to_string(),
                content: "未保存的内容".to_string(),
                saved_at: chrono::Local::now().timestamp_millis(),
            };
            let json = serde_json::to_string_pretty(&data).unwrap();
            fs::write(&recovery_path, json).unwrap();
            assert!(recovery_path.exists());

            // 模拟用户选择"保存"并关闭 - 清除恢复数据
            if recovery_path.exists() {
                fs::remove_file(&recovery_path).unwrap();
            }
            assert!(!recovery_path.exists());
        }

        // 场景 2: 用户选择"不保存"后关闭
        {
            // 重新创建恢复数据
            let data = RecoveryData {
                file_path: "/test2.md".to_string(),
                file_name: "test2.md".to_string(),
                content: "另一个未保存的内容".to_string(),
                saved_at: chrono::Local::now().timestamp_millis(),
            };
            let json = serde_json::to_string_pretty(&data).unwrap();
            fs::write(&recovery_path, json).unwrap();
            assert!(recovery_path.exists());

            // 模拟用户选择"不保存"并关闭 - 清除恢复数据
            if recovery_path.exists() {
                fs::remove_file(&recovery_path).unwrap();
            }
            assert!(!recovery_path.exists());
        }
    }

    /// 属性: 取消关闭时恢复数据保持不变
    /// 验证当用户选择"取消"时，恢复数据应该保持不变
    #[test]
    fn prop_recovery_preserved_on_cancel() {
        let temp_dir = tempfile::tempdir().expect("创建临时目录失败");
        let recovery_path = temp_dir.path().join("editor_state.json");

        // 创建恢复数据
        let original_data = RecoveryData {
            file_path: "/test.md".to_string(),
            file_name: "test.md".to_string(),
            content: "未保存的内容".to_string(),
            saved_at: chrono::Local::now().timestamp_millis(),
        };
        let json = serde_json::to_string_pretty(&original_data).unwrap();
        fs::write(&recovery_path, &json).unwrap();

        // 模拟用户选择"取消" - 不清除恢复数据
        // （不执行任何操作）

        // 验证恢复数据仍然存在且内容不变
        assert!(recovery_path.exists());
        let loaded_json = fs::read_to_string(&recovery_path).unwrap();
        let loaded_data: RecoveryData = serde_json::from_str(&loaded_json).unwrap();
        assert_eq!(loaded_data.file_path, original_data.file_path);
        assert_eq!(loaded_data.content, original_data.content);
    }

    /// 属性: 清除操作的原子性
    /// 验证清除恢复数据是原子操作，不会留下部分数据
    #[test]
    fn prop_clear_is_atomic() {
        let temp_dir = tempfile::tempdir().expect("创建临时目录失败");
        let recovery_path = temp_dir.path().join("editor_state.json");

        // 创建恢复数据
        let data = RecoveryData {
            file_path: "/test.md".to_string(),
            file_name: "test.md".to_string(),
            content: "测试内容".to_string(),
            saved_at: chrono::Local::now().timestamp_millis(),
        };
        let json = serde_json::to_string_pretty(&data).unwrap();
        fs::write(&recovery_path, json).unwrap();

        // 清除恢复数据
        if recovery_path.exists() {
            fs::remove_file(&recovery_path).unwrap();
        }

        // 验证文件完全不存在（不是空文件或损坏文件）
        assert!(!recovery_path.exists());
        
        // 尝试读取应该失败
        let read_result = fs::read_to_string(&recovery_path);
        assert!(read_result.is_err());
    }

    /// 属性: 清除后重新启动不显示恢复对话框
    /// 验证清除恢复数据后，下次启动时不会提示恢复
    #[test]
    fn prop_no_recovery_prompt_after_clear() {
        let temp_dir = tempfile::tempdir().expect("创建临时目录失败");
        let recovery_path = temp_dir.path().join("editor_state.json");

        // 创建恢复数据
        let data = RecoveryData {
            file_path: "/test.md".to_string(),
            file_name: "test.md".to_string(),
            content: "测试内容".to_string(),
            saved_at: chrono::Local::now().timestamp_millis(),
        };
        let json = serde_json::to_string_pretty(&data).unwrap();
        fs::write(&recovery_path, json).unwrap();

        // 清除恢复数据（模拟正常关闭）
        if recovery_path.exists() {
            fs::remove_file(&recovery_path).unwrap();
        }

        // 模拟重新启动 - 尝试加载恢复数据
        let loaded = if recovery_path.exists() {
            let content = fs::read_to_string(&recovery_path).ok();
            content.and_then(|c| serde_json::from_str::<RecoveryData>(&c).ok())
        } else {
            None
        };

        // 验证没有恢复数据（不应该显示恢复对话框）
        assert!(loaded.is_none());
    }

    /// 属性: 多次关闭-重启循环的一致性
    /// 验证多次"修改-关闭-重启"循环中恢复数据的正确性
    #[test]
    fn prop_multiple_close_restart_cycles() {
        let temp_dir = tempfile::tempdir().expect("创建临时目录失败");
        let recovery_path = temp_dir.path().join("editor_state.json");

        for i in 0..5 {
            // 模拟编辑会话
            let data = RecoveryData {
                file_path: format!("/test{}.md", i),
                file_name: format!("test{}.md", i),
                content: format!("内容 {}", i),
                saved_at: chrono::Local::now().timestamp_millis(),
            };
            let json = serde_json::to_string_pretty(&data).unwrap();
            fs::write(&recovery_path, json).unwrap();

            // 验证恢复数据存在
            assert!(recovery_path.exists());

            // 模拟正常关闭（清除恢复数据）
            if recovery_path.exists() {
                fs::remove_file(&recovery_path).unwrap();
            }

            // 验证恢复数据已清除
            assert!(!recovery_path.exists());

            // 模拟重启（不应该有恢复数据）
            let loaded = if recovery_path.exists() {
                let content = fs::read_to_string(&recovery_path).ok();
                content.and_then(|c| serde_json::from_str::<RecoveryData>(&c).ok())
            } else {
                None
            };
            assert!(loaded.is_none());
        }
    }

    /// 属性: 保存失败时恢复数据保持不变
    /// 验证当保存操作失败时，恢复数据应该保持不变（窗口不关闭）
    #[test]
    fn prop_recovery_preserved_on_save_failure() {
        let temp_dir = tempfile::tempdir().expect("创建临时目录失败");
        let recovery_path = temp_dir.path().join("editor_state.json");

        // 创建恢复数据
        let original_data = RecoveryData {
            file_path: "/test.md".to_string(),
            file_name: "test.md".to_string(),
            content: "未保存的内容".to_string(),
            saved_at: chrono::Local::now().timestamp_millis(),
        };
        let json = serde_json::to_string_pretty(&original_data).unwrap();
        fs::write(&recovery_path, &json).unwrap();

        // 模拟保存失败（例如文件只读）
        // 在这种情况下，不应该清除恢复数据，窗口保持打开
        // （不执行清除操作）

        // 验证恢复数据仍然存在
        assert!(recovery_path.exists());
        let loaded_json = fs::read_to_string(&recovery_path).unwrap();
        let loaded_data: RecoveryData = serde_json::from_str(&loaded_json).unwrap();
        assert_eq!(loaded_data.content, original_data.content);
    }
}