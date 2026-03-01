/// 文件备份模块
///
/// 在执行破坏性操作（如删除）前创建文件备份
/// 备份存储在系统数据目录下的 backups 子目录中
///
/// 需求: 11.6

use chrono::Local;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// 备份记录
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BackupRecord {
    /// 原始文件路径
    pub original_path: String,
    /// 备份文件路径
    pub backup_path: String,
    /// 备份时间（ISO 8601）
    pub created_at: String,
    /// 文件大小（字节）
    pub size: u64,
}

/// 最大备份保留数量
const MAX_BACKUPS: usize = 50;

/// 获取备份目录路径
fn get_backup_dir() -> Result<PathBuf, String> {
    let data_dir = dirs::data_dir()
        .ok_or_else(|| "无法获取系统数据目录".to_string())?;
    Ok(data_dir.join("tauri-knowledge-base").join("backups"))
}

/// 为文件创建备份
///
/// 将文件复制到备份目录，文件名包含时间戳以避免冲突
///
/// # 参数
/// - `path`: 要备份的文件路径
///
/// # 返回
/// 成功返回备份记录，失败返回错误信息
fn create_backup_internal(path: &str) -> Result<BackupRecord, String> {
    let source = Path::new(path);
    if !source.exists() {
        return Err(format!("文件不存在，无法备份: {}", path));
    }

    let backup_dir = get_backup_dir()?;
    fs::create_dir_all(&backup_dir)
        .map_err(|e| format!("创建备份目录失败: {}", e))?;

    // 生成备份文件名：原始文件名_时间戳.扩展名
    let file_name = source
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "unknown".to_string());

    let timestamp = Local::now().format("%Y%m%d_%H%M%S_%3f").to_string();
    let backup_name = format!("{}_{}", timestamp, file_name);
    let backup_path = backup_dir.join(&backup_name);

    // 获取文件大小
    let metadata = fs::metadata(source)
        .map_err(|e| format!("读取文件元数据失败: {}", e))?;

    // 如果是目录，使用递归复制
    if source.is_dir() {
        copy_dir_recursive(source, &backup_path)?;
    } else {
        fs::copy(source, &backup_path)
            .map_err(|e| format!("备份文件失败: {}", e))?;
    }

    // 清理旧备份
    cleanup_old_backups(&backup_dir)?;

    Ok(BackupRecord {
        original_path: path.to_string(),
        backup_path: backup_path.to_string_lossy().to_string(),
        created_at: Local::now().format("%Y-%m-%dT%H:%M:%S").to_string(),
        size: metadata.len(),
    })
}

/// 递归复制目录
fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst)
        .map_err(|e| format!("创建备份目录失败: {}", e))?;

    let entries = fs::read_dir(src)
        .map_err(|e| format!("读取目录失败: {}", e))?;

    for entry in entries {
        let entry = entry.map_err(|e| format!("读取目录项失败: {}", e))?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());

        if src_path.is_dir() {
            copy_dir_recursive(&src_path, &dst_path)?;
        } else {
            fs::copy(&src_path, &dst_path)
                .map_err(|e| format!("复制文件失败: {}", e))?;
        }
    }

    Ok(())
}

/// 清理旧备份，保留最新的 MAX_BACKUPS 个
fn cleanup_old_backups(backup_dir: &Path) -> Result<(), String> {
    let mut entries: Vec<_> = fs::read_dir(backup_dir)
        .map_err(|e| format!("读取备份目录失败: {}", e))?
        .filter_map(|e| e.ok())
        .collect();

    if entries.len() <= MAX_BACKUPS {
        return Ok(());
    }

    // 按修改时间排序（最新的在前）
    entries.sort_by(|a, b| {
        let a_time = a.metadata().and_then(|m| m.modified()).ok();
        let b_time = b.metadata().and_then(|m| m.modified()).ok();
        b_time.cmp(&a_time)
    });

    // 删除超出限制的旧备份
    for entry in entries.iter().skip(MAX_BACKUPS) {
        let path = entry.path();
        if path.is_dir() {
            let _ = fs::remove_dir_all(&path);
        } else {
            let _ = fs::remove_file(&path);
        }
    }

    Ok(())
}

// ============================================================
// Tauri 命令
// ============================================================

/// 在执行破坏性操作前创建文件备份
///
/// # 参数
/// - `path`: 要备份的文件或目录路径
///
/// # 返回
/// 成功返回备份记录，失败返回错误信息
///
/// # 需求
/// - 11.6: 创建文件备份在执行破坏性操作之前
#[tauri::command]
pub async fn create_backup(path: String) -> Result<BackupRecord, String> {
    create_backup_internal(&path)
}

/// 列出所有备份记录
///
/// 按时间倒序返回备份目录中的所有备份
///
/// # 返回
/// 备份记录列表（最新的在前）
#[tauri::command]
pub async fn list_backups() -> Result<Vec<BackupRecord>, String> {
    let backup_dir = get_backup_dir()?;
    if !backup_dir.exists() {
        return Ok(Vec::new());
    }

    let mut records: Vec<BackupRecord> = Vec::new();

    let mut entries: Vec<_> = fs::read_dir(&backup_dir)
        .map_err(|e| format!("读取备份目录失败: {}", e))?
        .filter_map(|e| e.ok())
        .collect();

    // 按修改时间倒序排列（最新的在前）
    entries.sort_by(|a, b| {
        let a_time = a.metadata().and_then(|m| m.modified()).ok();
        let b_time = b.metadata().and_then(|m| m.modified()).ok();
        b_time.cmp(&a_time)
    });

    for entry in entries {
        let path = entry.path();
        let metadata = entry.metadata().ok();
        let size = metadata.as_ref().map(|m| m.len()).unwrap_or(0);

        // 从备份文件名中提取创建时间（格式：YYYYMMDD_HHMMSS_mmm_原始文件名）
        let file_name = path.file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();

        // 解析时间戳部分
        let created_at = if file_name.len() >= 19 {
            // 尝试从文件名解析时间：20240101_120000_000
            let date_part = &file_name[..8];
            let time_part = &file_name[9..15];
            format!(
                "{}-{}-{}T{}:{}:{}",
                &date_part[..4], &date_part[4..6], &date_part[6..8],
                &time_part[..2], &time_part[2..4], &time_part[4..6]
            )
        } else {
            // 回退到文件修改时间
            metadata.as_ref()
                .and_then(|m| m.modified().ok())
                .map(|t| {
                    let datetime: chrono::DateTime<Local> = t.into();
                    datetime.format("%Y-%m-%dT%H:%M:%S").to_string()
                })
                .unwrap_or_else(|| "未知".to_string())
        };

        // 从文件名中提取原始文件名（去掉时间戳前缀）
        // 格式：YYYYMMDD_HHMMSS_mmm_原始文件名
        let original_name = if file_name.len() > 20 && file_name.chars().nth(19) == Some('_') {
            file_name[20..].to_string()
        } else {
            file_name.clone()
        };

        records.push(BackupRecord {
            original_path: original_name,
            backup_path: path.to_string_lossy().to_string(),
            created_at,
            size,
        });
    }

    Ok(records)
}

/// 从备份恢复文件
///
/// 将备份文件复制回原始位置
///
/// # 参数
/// - `backup_path`: 备份文件的路径
/// - `restore_path`: 要恢复到的目标路径
///
/// # 返回
/// 成功返回空，失败返回错误信息
#[tauri::command]
pub async fn restore_backup(backup_path: String, restore_path: String) -> Result<(), String> {
    let source = Path::new(&backup_path);
    if !source.exists() {
        return Err(format!("备份文件不存在: {}", backup_path));
    }

    let target = Path::new(&restore_path);

    // 如果目标已存在，先为目标创建备份（防止恢复操作覆盖当前内容）
    if target.exists() {
        if let Err(e) = create_backup_internal(&restore_path) {
            eprintln!("恢复前备份当前文件失败: {}", e);
        }
    }

    // 确保目标的父目录存在
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("创建目标目录失败: {}", e))?;
    }

    // 复制备份到目标位置
    if source.is_dir() {
        copy_dir_recursive(source, target)?;
    } else {
        fs::copy(source, target)
            .map_err(|e| format!("恢复文件失败: {}", e))?;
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

    fn create_temp_dir() -> TempDir {
        tempfile::tempdir().expect("创建临时目录失败")
    }

    #[test]
    fn test_backup_file() {
        let temp_dir = create_temp_dir();
        let file_path = temp_dir.path().join("test.md");
        fs::write(&file_path, "# 测试内容").unwrap();

        let result = create_backup_internal(&file_path.to_string_lossy());
        assert!(result.is_ok());

        let record = result.unwrap();
        assert!(Path::new(&record.backup_path).exists());
        // 验证备份内容一致
        let backup_content = fs::read_to_string(&record.backup_path).unwrap();
        assert_eq!(backup_content, "# 测试内容");
    }

    #[test]
    fn test_backup_directory() {
        let temp_dir = create_temp_dir();
        let dir_path = temp_dir.path().join("test_dir");
        fs::create_dir(&dir_path).unwrap();
        fs::write(dir_path.join("file1.md"), "内容1").unwrap();
        fs::write(dir_path.join("file2.md"), "内容2").unwrap();

        let result = create_backup_internal(&dir_path.to_string_lossy());
        assert!(result.is_ok());

        let record = result.unwrap();
        let backup_path = Path::new(&record.backup_path);
        assert!(backup_path.exists());
        assert!(backup_path.is_dir());
    }

    #[test]
    fn test_backup_nonexistent_file() {
        let result = create_backup_internal("/nonexistent/file.md");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("文件不存在"));
    }

    #[test]
    fn test_backup_record_fields() {
        // 验证备份记录包含正确的字段信息
        let temp_dir = create_temp_dir();
        let file_path = temp_dir.path().join("record_test.md");
        fs::write(&file_path, "测试内容").unwrap();

        let record = create_backup_internal(&file_path.to_string_lossy()).unwrap();

        // 原始路径应匹配
        assert_eq!(record.original_path, file_path.to_string_lossy().to_string());
        // 备份路径应存在
        assert!(Path::new(&record.backup_path).exists());
        // 创建时间不为空
        assert!(!record.created_at.is_empty());
        // 文件大小应大于 0
        assert!(record.size > 0);
    }

    #[test]
    fn test_cleanup_old_backups() {
        // 验证旧备份清理逻辑
        let temp_dir = create_temp_dir();
        let backup_dir = temp_dir.path().join("test_backups");
        fs::create_dir_all(&backup_dir).unwrap();

        // 创建超过 MAX_BACKUPS 数量的备份文件
        for i in 0..(MAX_BACKUPS + 5) {
            let file_path = backup_dir.join(format!("backup_{}.md", i));
            fs::write(&file_path, format!("备份内容 {}", i)).unwrap();
        }

        // 执行清理
        let result = cleanup_old_backups(&backup_dir);
        assert!(result.is_ok());

        // 验证只保留了 MAX_BACKUPS 个文件
        let remaining: Vec<_> = fs::read_dir(&backup_dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .collect();
        assert!(remaining.len() <= MAX_BACKUPS);
    }
}
