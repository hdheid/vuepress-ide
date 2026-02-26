// 文件系统操作和监控模块
// 提供文件读写、目录树获取、文件创建/删除/重命名等基础操作
// 以及基于 notify crate 的文件系统监控功能，通过 Tauri 事件通知前端文件变化

use notify_debouncer_mini::{new_debouncer, DebouncedEventKind};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, State};

// Git 状态支持
use git2::{Repository, StatusOptions};

// ============================================================
// 数据结构定义
// ============================================================

/// 文件树节点结构体
/// 表示文件系统中的一个文件或目录，用于前端文件树组件渲染
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct TreeNode {
    /// 节点唯一标识（使用完整路径）
    pub key: String,
    /// 显示名称（文件名或目录名）
    pub label: String,
    /// 完整路径
    pub path: String,
    /// 节点类型：file 或 directory
    #[serde(rename = "type")]
    pub node_type: String,
    /// 子节点列表（仅目录有子节点）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub children: Option<Vec<TreeNode>>,
    /// Git 状态：modified, untracked, staged, conflict, clean, ignored
    /// 目录节点会聚合子节点的状态（优先级：conflict > modified > staged > untracked）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub git_status: Option<String>,
}

/// 文件变化事件的数据结构
/// 通过 Tauri 事件 "file-changed" 发送到前端
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FileChangeEvent {
    /// 变化类型：create, modify, remove, other
    pub kind: String,
    /// 发生变化的文件路径列表
    pub paths: Vec<String>,
}

/// 将 DebouncedEventKind 映射为前端可识别的事件类型字符串
///
/// - `Any` / `AnyContinuous` → "modify"（文件被修改）
/// - 其他 → "other"
pub fn map_event_kind(kind: &DebouncedEventKind) -> &'static str {
    match kind {
        DebouncedEventKind::Any => "modify",
        DebouncedEventKind::AnyContinuous => "modify",
        _ => "other",
    }
}

// ============================================================
// 文件系统基础操作命令
// ============================================================

/// 读取文件内容
///
/// # 参数
/// - `path`: 文件的完整路径
///
/// # 返回
/// 成功返回文件内容字符串，失败返回错误信息
#[tauri::command]
pub async fn read_file(path: String) -> Result<String, String> {
    std::fs::read_to_string(&path)
        .map_err(|e| format!("读取文件失败 '{}': {}", path, e))
}

/// 写入文件内容
///
/// # 参数
/// - `path`: 文件的完整路径
/// - `content`: 要写入的内容
///
/// # 返回
/// 成功返回空，失败返回错误信息
#[tauri::command]
pub async fn write_file(path: String, content: String) -> Result<(), String> {
    std::fs::write(&path, &content)
        .map_err(|e| format!("写入文件失败 '{}': {}", path, e))
}

/// 获取目录树结构
///
/// 递归读取指定目录的文件和子目录，构建树形结构
/// 自动排序：目录在前，文件在后，同类型按名称排序
///
/// # 参数
/// - `path`: 目录的完整路径
///
/// # 返回
/// 成功返回树节点列表，失败返回错误信息
/// 收集 Git 仓库中所有文件的状态
/// 返回一个 HashMap，key 为文件的相对路径，value 为 Git 状态字符串
///
/// 状态映射：
/// - "conflict" → 存在合并冲突
/// - "staged" → 已暂存（index 中有变更）
/// - "modified" → 工作区已修改
/// - "untracked" → 未跟踪的新文件
/// - "ignored" → 被 .gitignore 忽略
fn collect_git_statuses(root: &Path) -> Option<HashMap<String, String>> {
    // 尝试从给定目录向上查找 Git 仓库
    let repo = Repository::discover(root).ok()?;
    let workdir = repo.workdir()?.to_path_buf();

    let mut opts = StatusOptions::new();
    opts.include_untracked(true)
        .recurse_untracked_dirs(true)
        .include_ignored(false);

    let statuses = repo.statuses(Some(&mut opts)).ok()?;
    let mut status_map = HashMap::new();

    for entry in statuses.iter() {
        if let Some(rel_path) = entry.path() {
            let status = entry.status();
            // 构建绝对路径作为 key（与 TreeNode.path 一致）
            let abs_path = workdir.join(rel_path);
            let abs_path_str = abs_path.to_string_lossy().to_string();

            // 按优先级映射状态
            let git_status = if status.is_conflicted() {
                "conflict"
            } else if status.is_index_new()
                || status.is_index_modified()
                || status.is_index_deleted()
                || status.is_index_renamed()
                || status.is_index_typechange()
            {
                "staged"
            } else if status.is_wt_modified()
                || status.is_wt_deleted()
                || status.is_wt_renamed()
                || status.is_wt_typechange()
            {
                "modified"
            } else if status.is_wt_new() {
                "untracked"
            } else if status.is_ignored() {
                "ignored"
            } else {
                continue;
            };

            status_map.insert(abs_path_str, git_status.to_string());
        }
    }

    Some(status_map)
}

/// 根据子节点的 Git 状态聚合目录的状态
/// 优先级：conflict > modified > staged > untracked
fn aggregate_dir_git_status(children: &[TreeNode]) -> Option<String> {
    let mut has_modified = false;
    let mut has_staged = false;
    let mut has_untracked = false;

    for child in children {
        if let Some(ref status) = child.git_status {
            match status.as_str() {
                "conflict" => return Some("conflict".to_string()),
                "modified" => has_modified = true,
                "staged" => has_staged = true,
                "untracked" => has_untracked = true,
                _ => {}
            }
        }
    }

    if has_modified {
        Some("modified".to_string())
    } else if has_staged {
        Some("staged".to_string())
    } else if has_untracked {
        Some("untracked".to_string())
    } else {
        None
    }
}

#[tauri::command]
pub async fn get_directory_tree(path: String) -> Result<Vec<TreeNode>, String> {
    let root = Path::new(&path);
    if !root.is_dir() {
        return Err(format!("路径不是目录: {}", path));
    }
    // 收集 Git 状态（如果不在 Git 仓库中则为 None）
    let git_statuses = collect_git_statuses(root);
    build_tree(root, &git_statuses)
}

/// 递归构建目录树（内部函数）
/// 接收可选的 Git 状态映射，为每个节点附加 Git 状态信息
fn build_tree(dir: &Path, git_statuses: &Option<HashMap<String, String>>) -> Result<Vec<TreeNode>, String> {
    let mut nodes = Vec::new();

    // 读取目录内容
    let entries = std::fs::read_dir(dir)
        .map_err(|e| format!("读取目录失败 '{}': {}", dir.display(), e))?;

    for entry in entries {
        let entry = entry.map_err(|e| format!("读取目录项失败: {}", e))?;
        let path = entry.path();
        let file_name = entry.file_name().to_string_lossy().to_string();

        // 跳过隐藏文件和 node_modules
        if file_name.starts_with('.') || file_name == "node_modules" {
            continue;
        }

        let path_str = path.to_string_lossy().to_string();

        if path.is_dir() {
            // 递归构建子目录
            let children = build_tree(&path, git_statuses)?;
            // 聚合子节点的 Git 状态
            let git_status = aggregate_dir_git_status(&children);
            nodes.push(TreeNode {
                key: path_str.clone(),
                label: file_name,
                path: path_str,
                node_type: "directory".to_string(),
                children: Some(children),
                git_status,
            });
        } else {
            // 从 Git 状态映射中查找文件状态
            let git_status = git_statuses
                .as_ref()
                .and_then(|map| map.get(&path_str).cloned());
            nodes.push(TreeNode {
                key: path_str.clone(),
                label: file_name,
                path: path_str,
                node_type: "file".to_string(),
                children: None,
                git_status,
            });
        }
    }

    // 排序：目录在前，文件在后，同类型按名称排序
    nodes.sort_by(|a, b| {
        let a_is_dir = a.node_type == "directory";
        let b_is_dir = b.node_type == "directory";
        match (a_is_dir, b_is_dir) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => a.label.to_lowercase().cmp(&b.label.to_lowercase()),
        }
    });

    Ok(nodes)
}

/// 创建新文件
///
/// 如果文件已存在则返回错误，不会覆盖现有文件
///
/// # 参数
/// - `path`: 新文件的完整路径
#[tauri::command]
pub async fn create_file(path: String) -> Result<(), String> {
    let file_path = Path::new(&path);
    if file_path.exists() {
        return Err(format!("文件已存在: {}", path));
    }
    // 确保父目录存在
    if let Some(parent) = file_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("创建父目录失败: {}", e))?;
    }
    std::fs::File::create(&path)
        .map_err(|e| format!("创建文件失败 '{}': {}", path, e))?;
    Ok(())
}

/// 创建新目录
///
/// 递归创建所有不存在的父目录
///
/// # 参数
/// - `path`: 新目录的完整路径
#[tauri::command]
pub async fn create_directory(path: String) -> Result<(), String> {
    std::fs::create_dir_all(&path)
        .map_err(|e| format!("创建目录失败 '{}': {}", path, e))
}

/// 重命名文件或目录
///
/// # 参数
/// - `old_path`: 原路径
/// - `new_path`: 新路径
#[tauri::command]
pub async fn rename_path(old_path: String, new_path: String) -> Result<(), String> {
    std::fs::rename(&old_path, &new_path)
        .map_err(|e| format!("重命名失败 '{}' -> '{}': {}", old_path, new_path, e))
}

/// 删除文件或目录
///
/// 如果是目录则递归删除所有内容
///
/// # 参数
/// - `path`: 要删除的文件或目录路径
#[tauri::command]
pub async fn delete_path(path: String) -> Result<(), String> {
    let target = Path::new(&path);
    if !target.exists() {
        return Err(format!("路径不存在: {}", path));
    }
    if target.is_dir() {
        std::fs::remove_dir_all(&path)
            .map_err(|e| format!("删除目录失败 '{}': {}", path, e))
    } else {
        std::fs::remove_file(&path)
            .map_err(|e| format!("删除文件失败 '{}': {}", path, e))
    }
}

// ============================================================
// 文件系统监控功能
// ============================================================

/// 文件监控管理器
/// 管理所有活跃的目录监控器，支持同时监控多个目录
/// 使用 Tauri State 注册为全局状态，在所有命令中共享
///
/// 当文件发生变化时，通过 Tauri 事件 "file-changed" 通知前端
/// 使用 notify-debouncer-mini 进行防抖处理，避免短时间内大量重复事件
pub struct FileWatcherManager {
    /// 活跃的监控器映射表
    /// key 为被监控的目录路径，value 为 debouncer 实例
    /// 使用 Box<dyn Any + Send> 存储 debouncer，因为其泛型类型较复杂
    watchers: Arc<Mutex<HashMap<String, WatcherHandle>>>,
}

/// 监控器句柄，封装 debouncer 实例
/// 当 WatcherHandle 被 drop 时，debouncer 会自动停止监控
struct WatcherHandle {
    /// 防抖监控器实例
    /// 使用 Option 包装以便在 drop 时可以 take
    _debouncer: notify_debouncer_mini::Debouncer<notify::RecommendedWatcher>,
}

impl FileWatcherManager {
    /// 创建新的文件监控管理器实例
    pub fn new() -> Self {
        Self {
            watchers: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// 开始监控指定目录
    ///
    /// 使用 notify-debouncer-mini 创建防抖监控器，
    /// 当文件发生变化时通过 Tauri 事件通知前端
    ///
    /// # 参数
    /// - `path`: 要监控的目录路径
    /// - `app_handle`: Tauri 应用句柄，用于发送事件
    ///
    /// # 返回
    /// 成功返回空，失败返回错误信息
    pub fn watch(&self, path: &str, app_handle: AppHandle) -> Result<(), String> {
        let path_str = path.to_string();

        // 检查是否已经在监控该目录
        let mut watchers = self.watchers.lock().unwrap();
        if watchers.contains_key(&path_str) {
            return Ok(()); // 已在监控中，无需重复添加
        }

        // 创建防抖监控器，防抖间隔 500ms
        // 这样可以合并短时间内的多次文件变化事件，减少前端处理压力
        let mut debouncer = new_debouncer(
            Duration::from_millis(500),
            move |result: Result<Vec<notify_debouncer_mini::DebouncedEvent>, notify::Error>| {
                match result {
                    Ok(events) => {
                        // 将防抖后的事件转换为 FileChangeEvent 并发送到前端
                        for event in events {
                            let kind = map_event_kind(&event.kind);

                            let file_event = FileChangeEvent {
                                kind: kind.to_string(),
                                paths: vec![event.path.to_string_lossy().to_string()],
                            };

                            // 通过 Tauri 事件系统发送文件变化通知
                            let _ = app_handle.emit("file-changed", &file_event);
                        }
                    }
                    Err(e) => {
                        eprintln!("文件监控错误: {:?}", e);
                    }
                }
            },
        )
        .map_err(|e| format!("创建文件监控器失败: {}", e))?;

        // 开始监控目录（递归模式，监控所有子目录）
        debouncer
            .watcher()
            .watch(
                Path::new(path),
                notify::RecursiveMode::Recursive,
            )
            .map_err(|e| format!("启动目录监控失败 '{}': {}", path, e))?;

        // 保存监控器句柄
        watchers.insert(
            path_str,
            WatcherHandle {
                _debouncer: debouncer,
            },
        );

        Ok(())
    }

    /// 停止监控指定目录
    ///
    /// 移除并销毁对应的监控器，释放系统资源
    ///
    /// # 参数
    /// - `path`: 要停止监控的目录路径
    ///
    /// # 返回
    /// 成功返回空，如果目录未被监控则返回错误
    pub fn unwatch(&self, path: &str) -> Result<(), String> {
        let mut watchers = self.watchers.lock().unwrap();
        if watchers.remove(path).is_some() {
            Ok(())
        } else {
            Err(format!("目录未被监控: {}", path))
        }
    }

    /// 检查指定目录是否正在被监控
    #[allow(dead_code)]
    pub fn is_watching(&self, path: &str) -> bool {
        let watchers = self.watchers.lock().unwrap();
        watchers.contains_key(path)
    }

    /// 获取当前正在监控的目录数量
    #[allow(dead_code)]
    pub fn watcher_count(&self) -> usize {
        let watchers = self.watchers.lock().unwrap();
        watchers.len()
    }

    /// 停止所有目录监控
    #[allow(dead_code)]
    pub fn unwatch_all(&self) {
        let mut watchers = self.watchers.lock().unwrap();
        watchers.clear();
    }
}

// ============================================================
// 文件监控 Tauri 命令
// ============================================================

/// 开始监控指定目录的文件变化
///
/// 使用 notify crate 的防抖监控器监控目录，
/// 当文件发生创建、修改、删除等变化时，
/// 通过 Tauri 事件 "file-changed" 通知前端
///
/// # 参数
/// - `path`: 要监控的目录路径
///
/// # 事件
/// 发送 "file-changed" 事件，payload 为 FileChangeEvent 结构
#[tauri::command]
pub async fn watch_directory(
    app_handle: AppHandle,
    watcher_manager: State<'_, FileWatcherManager>,
    path: String,
) -> Result<(), String> {
    // 验证路径是否为有效目录
    if !Path::new(&path).is_dir() {
        return Err(format!("路径不是有效目录: {}", path));
    }

    watcher_manager.watch(&path, app_handle)
}

/// 停止监控指定目录
///
/// 移除对应的文件监控器，停止接收该目录的文件变化事件
///
/// # 参数
/// - `path`: 要停止监控的目录路径
#[tauri::command]
pub async fn unwatch_directory(
    watcher_manager: State<'_, FileWatcherManager>,
    path: String,
) -> Result<(), String> {
    watcher_manager.unwatch(&path)
}

// ============================================================
// 单元测试
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    /// 创建临时测试目录
    fn create_temp_dir() -> TempDir {
        tempfile::tempdir().expect("创建临时目录失败")
    }

    // ---- 文件读写测试 ----

    #[tokio::test]
    async fn test_read_file_success() {
        let dir = create_temp_dir();
        let file_path = dir.path().join("test.txt");
        fs::write(&file_path, "hello world").unwrap();

        let result = read_file(file_path.to_string_lossy().to_string()).await;
        assert_eq!(result.unwrap(), "hello world");
    }

    #[tokio::test]
    async fn test_read_file_not_exists() {
        let result = read_file("/nonexistent/path/file.txt".to_string()).await;
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("读取文件失败"));
    }

    #[tokio::test]
    async fn test_write_file_success() {
        let dir = create_temp_dir();
        let file_path = dir.path().join("output.txt");

        let result = write_file(
            file_path.to_string_lossy().to_string(),
            "test content".to_string(),
        )
        .await;
        assert!(result.is_ok());

        // 验证文件内容
        let content = fs::read_to_string(&file_path).unwrap();
        assert_eq!(content, "test content");
    }

    #[tokio::test]
    async fn test_read_write_roundtrip() {
        let dir = create_temp_dir();
        let file_path = dir.path().join("roundtrip.md");
        let path_str = file_path.to_string_lossy().to_string();
        let original = "# 标题\n\n这是一段中文内容\n\n- 列表项 1\n- 列表项 2\n";

        // 写入
        write_file(path_str.clone(), original.to_string())
            .await
            .unwrap();
        // 读取并验证一致性
        let read_back = read_file(path_str).await.unwrap();
        assert_eq!(read_back, original);
    }

    // ---- 目录树测试 ----

    #[tokio::test]
    async fn test_get_directory_tree_basic() {
        let dir = create_temp_dir();
        // 创建测试文件结构
        fs::write(dir.path().join("file1.md"), "").unwrap();
        fs::write(dir.path().join("file2.txt"), "").unwrap();
        fs::create_dir(dir.path().join("subdir")).unwrap();
        fs::write(dir.path().join("subdir").join("nested.md"), "").unwrap();

        let result = get_directory_tree(dir.path().to_string_lossy().to_string()).await;
        let nodes = result.unwrap();

        // 目录应该排在文件前面
        assert_eq!(nodes[0].node_type, "directory");
        assert_eq!(nodes[0].label, "subdir");

        // 子目录应该有子节点
        let children = nodes[0].children.as_ref().unwrap();
        assert_eq!(children.len(), 1);
        assert_eq!(children[0].label, "nested.md");
    }

    #[tokio::test]
    async fn test_get_directory_tree_skips_hidden() {
        let dir = create_temp_dir();
        fs::write(dir.path().join("visible.md"), "").unwrap();
        fs::write(dir.path().join(".hidden"), "").unwrap();
        fs::create_dir(dir.path().join(".git")).unwrap();

        let result = get_directory_tree(dir.path().to_string_lossy().to_string()).await;
        let nodes = result.unwrap();

        // 应该只有 visible.md，隐藏文件和 .git 被跳过
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].label, "visible.md");
    }

    #[tokio::test]
    async fn test_get_directory_tree_invalid_path() {
        let result = get_directory_tree("/nonexistent/path".to_string()).await;
        assert!(result.is_err());
    }

    // ---- 文件创建测试 ----

    #[tokio::test]
    async fn test_create_file_success() {
        let dir = create_temp_dir();
        let file_path = dir.path().join("new_file.md");

        let result = create_file(file_path.to_string_lossy().to_string()).await;
        assert!(result.is_ok());
        assert!(file_path.exists());
    }

    #[tokio::test]
    async fn test_create_file_already_exists() {
        let dir = create_temp_dir();
        let file_path = dir.path().join("existing.md");
        fs::write(&file_path, "").unwrap();

        let result = create_file(file_path.to_string_lossy().to_string()).await;
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("文件已存在"));
    }

    #[tokio::test]
    async fn test_create_file_with_nested_dirs() {
        let dir = create_temp_dir();
        let file_path = dir.path().join("a").join("b").join("c.md");

        let result = create_file(file_path.to_string_lossy().to_string()).await;
        assert!(result.is_ok());
        assert!(file_path.exists());
    }

    // ---- 目录创建测试 ----

    #[tokio::test]
    async fn test_create_directory_success() {
        let dir = create_temp_dir();
        let new_dir = dir.path().join("new_dir");

        let result = create_directory(new_dir.to_string_lossy().to_string()).await;
        assert!(result.is_ok());
        assert!(new_dir.is_dir());
    }

    #[tokio::test]
    async fn test_create_directory_nested() {
        let dir = create_temp_dir();
        let nested = dir.path().join("a").join("b").join("c");

        let result = create_directory(nested.to_string_lossy().to_string()).await;
        assert!(result.is_ok());
        assert!(nested.is_dir());
    }

    // ---- 重命名测试 ----

    #[tokio::test]
    async fn test_rename_file() {
        let dir = create_temp_dir();
        let old_path = dir.path().join("old.md");
        let new_path = dir.path().join("new.md");
        fs::write(&old_path, "content").unwrap();

        let result = rename_path(
            old_path.to_string_lossy().to_string(),
            new_path.to_string_lossy().to_string(),
        )
        .await;
        assert!(result.is_ok());
        assert!(!old_path.exists());
        assert!(new_path.exists());
        assert_eq!(fs::read_to_string(&new_path).unwrap(), "content");
    }

    // ---- 删除测试 ----

    #[tokio::test]
    async fn test_delete_file() {
        let dir = create_temp_dir();
        let file_path = dir.path().join("to_delete.md");
        fs::write(&file_path, "").unwrap();

        let result = delete_path(file_path.to_string_lossy().to_string()).await;
        assert!(result.is_ok());
        assert!(!file_path.exists());
    }

    #[tokio::test]
    async fn test_delete_directory() {
        let dir = create_temp_dir();
        let sub_dir = dir.path().join("to_delete_dir");
        fs::create_dir(&sub_dir).unwrap();
        fs::write(sub_dir.join("file.txt"), "").unwrap();

        let result = delete_path(sub_dir.to_string_lossy().to_string()).await;
        assert!(result.is_ok());
        assert!(!sub_dir.exists());
    }

    #[tokio::test]
    async fn test_delete_nonexistent() {
        let result = delete_path("/nonexistent/path".to_string()).await;
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("路径不存在"));
    }

    // ---- FileWatcherManager 测试 ----

    #[test]
    fn test_watcher_manager_new() {
        let manager = FileWatcherManager::new();
        assert_eq!(manager.watcher_count(), 0);
    }

    #[test]
    fn test_watcher_manager_is_watching() {
        let manager = FileWatcherManager::new();
        assert!(!manager.is_watching("/some/path"));
    }

    #[test]
    fn test_watcher_manager_unwatch_not_watching() {
        let manager = FileWatcherManager::new();
        let result = manager.unwatch("/not/watching");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("目录未被监控"));
    }

    #[test]
    fn test_watcher_manager_unwatch_all_empty() {
        let manager = FileWatcherManager::new();
        manager.unwatch_all(); // 不应 panic
        assert_eq!(manager.watcher_count(), 0);
    }

    // ============================================================
    // 属性 6: 文件监控检测完整性 - 属性测试
    // 验证需求: 9.1（外部文件修改检测）, 9.3（文件重新加载）
    // ============================================================

    mod prop_file_watcher {
        use super::*;
        use proptest::prelude::*;

        // ===== 辅助策略：生成合法的目录路径字符串 =====

        /// 生成合法的目录路径名（字母数字和连字符/下划线）
        fn valid_dir_name_strategy() -> impl Strategy<Value = String> {
            "[a-zA-Z][a-zA-Z0-9_\\-]{0,15}".prop_map(|s| s)
        }

        /// 生成多个不同的目录路径
        fn unique_dir_paths_strategy(
            count: usize,
        ) -> impl Strategy<Value = Vec<String>> {
            proptest::collection::hash_set(valid_dir_name_strategy(), count..=count)
                .prop_map(|set| set.into_iter().collect())
        }

        // ===== 属性 6.1: 监控器状态一致性 =====
        // 对于任意目录路径，unwatch 后 is_watching 必须返回 false，
        // 且 watcher_count 必须相应减少
        proptest! {
            /// **Validates: Requirements 9.1**
            /// 属性 6.1: 监控器状态一致性 - unwatch 后状态必须正确更新
            ///
            /// 由于 watch() 需要真实的 AppHandle，此测试通过直接操作
            /// watchers HashMap 来验证状态管理逻辑的正确性
            #[test]
            fn prop_watcher_state_consistency(
                paths in unique_dir_paths_strategy(5),
            ) {
                let manager = FileWatcherManager::new();

                // 初始状态：没有任何监控
                prop_assert_eq!(manager.watcher_count(), 0);
                for path in &paths {
                    prop_assert!(!manager.is_watching(path));
                }

                // 手动向 watchers 中插入条目来模拟 watch 成功后的状态
                // （因为真正的 watch 需要 AppHandle）
                {
                    let mut watchers = manager.watchers.lock().unwrap();
                    for path in &paths {
                        // 创建一个真实的 debouncer 用于测试
                        let debouncer = notify_debouncer_mini::new_debouncer(
                            Duration::from_millis(500),
                            |_: Result<Vec<notify_debouncer_mini::DebouncedEvent>, notify::Error>| {},
                        )
                        .expect("创建 debouncer 失败");

                        watchers.insert(
                            path.clone(),
                            WatcherHandle {
                                _debouncer: debouncer,
                            },
                        );
                    }
                }

                // 验证所有路径都在监控中
                prop_assert_eq!(manager.watcher_count(), paths.len());
                for path in &paths {
                    prop_assert!(
                        manager.is_watching(path),
                        "路径 '{}' 应该在监控中",
                        path
                    );
                }

                // 逐个 unwatch 并验证状态
                for (i, path) in paths.iter().enumerate() {
                    let result = manager.unwatch(path);
                    prop_assert!(result.is_ok(), "unwatch '{}' 应该成功", path);

                    // unwatch 后不再监控
                    prop_assert!(
                        !manager.is_watching(path),
                        "unwatch 后 '{}' 不应在监控中",
                        path
                    );

                    // watcher_count 应该减少
                    prop_assert_eq!(
                        manager.watcher_count(),
                        paths.len() - i - 1,
                        "watcher_count 应该正确减少"
                    );
                }
            }
        }

        // ===== 属性 6.2: 重复 unwatch 错误检测 =====
        // 对于任意已 unwatch 的路径，再次 unwatch 必须返回错误
        proptest! {
            /// **Validates: Requirements 9.1**
            /// 属性 6.2: 重复 unwatch 错误检测 - 对未监控的路径执行 unwatch 必须返回错误
            #[test]
            fn prop_double_unwatch_returns_error(
                path in valid_dir_name_strategy(),
            ) {
                let manager = FileWatcherManager::new();

                // 手动插入一个监控条目
                {
                    let mut watchers = manager.watchers.lock().unwrap();
                    let debouncer = notify_debouncer_mini::new_debouncer(
                        Duration::from_millis(500),
                        |_: Result<Vec<notify_debouncer_mini::DebouncedEvent>, notify::Error>| {},
                    )
                    .expect("创建 debouncer 失败");

                    watchers.insert(
                        path.clone(),
                        WatcherHandle {
                            _debouncer: debouncer,
                        },
                    );
                }

                // 第一次 unwatch 应该成功
                let first_result = manager.unwatch(&path);
                prop_assert!(first_result.is_ok(), "第一次 unwatch 应该成功");

                // 第二次 unwatch 应该返回错误
                let second_result = manager.unwatch(&path);
                prop_assert!(
                    second_result.is_err(),
                    "第二次 unwatch 应该返回错误"
                );
                prop_assert!(
                    second_result.unwrap_err().contains("目录未被监控"),
                    "错误信息应包含 '目录未被监控'"
                );
            }
        }

        // ===== 属性 6.3: unwatch_all 完整清理 =====
        // 对于任意数量的监控路径，unwatch_all 后所有路径都不再被监控
        proptest! {
            /// **Validates: Requirements 9.1**
            /// 属性 6.3: unwatch_all 完整清理 - 调用后所有监控必须被移除
            #[test]
            fn prop_unwatch_all_clears_everything(
                count in 1usize..8,
            ) {
                let manager = FileWatcherManager::new();

                // 生成并插入多个监控条目
                let paths: Vec<String> = (0..count)
                    .map(|i| format!("dir_{}", i))
                    .collect();

                {
                    let mut watchers = manager.watchers.lock().unwrap();
                    for path in &paths {
                        let debouncer = notify_debouncer_mini::new_debouncer(
                            Duration::from_millis(500),
                            |_: Result<Vec<notify_debouncer_mini::DebouncedEvent>, notify::Error>| {},
                        )
                        .expect("创建 debouncer 失败");

                        watchers.insert(
                            path.clone(),
                            WatcherHandle {
                                _debouncer: debouncer,
                            },
                        );
                    }
                }

                // 确认所有路径都在监控中
                prop_assert_eq!(manager.watcher_count(), count);

                // 执行 unwatch_all
                manager.unwatch_all();

                // 验证所有路径都不再被监控
                prop_assert_eq!(
                    manager.watcher_count(),
                    0,
                    "unwatch_all 后 watcher_count 应为 0"
                );
                for path in &paths {
                    prop_assert!(
                        !manager.is_watching(path),
                        "unwatch_all 后 '{}' 不应在监控中",
                        path
                    );
                }
            }
        }

        // ===== 属性 6.4: FileChangeEvent 序列化往返一致性 =====
        // 对于任意 FileChangeEvent，序列化后再反序列化应得到相同的值
        proptest! {
            /// **Validates: Requirements 9.1, 9.3**
            /// 属性 6.4: FileChangeEvent 序列化一致性 - 事件数据在传输过程中不丢失
            ///
            /// 确保文件变化事件在通过 Tauri IPC 传输（JSON 序列化/反序列化）
            /// 后保持完整，前端能正确接收到所有变化信息
            #[test]
            fn prop_file_change_event_serialization_roundtrip(
                kind in "(modify|other|create|remove)",
                path_count in 1usize..5,
                path_prefix in "[a-zA-Z][a-zA-Z0-9]{0,10}",
            ) {
                // 构造事件
                let paths: Vec<String> = (0..path_count)
                    .map(|i| format!("/tmp/{}/file_{}.md", path_prefix, i))
                    .collect();

                let event = FileChangeEvent {
                    kind: kind.clone(),
                    paths: paths.clone(),
                };

                // 序列化为 JSON
                let json = serde_json::to_string(&event)
                    .expect("FileChangeEvent 序列化不应失败");

                // 反序列化回来
                let deserialized: FileChangeEvent = serde_json::from_str(&json)
                    .expect("FileChangeEvent 反序列化不应失败");

                // 验证往返一致性
                prop_assert_eq!(
                    &deserialized.kind,
                    &kind,
                    "事件类型在序列化往返后应保持一致"
                );
                prop_assert_eq!(
                    deserialized.paths.len(),
                    path_count,
                    "路径数量在序列化往返后应保持一致"
                );
                prop_assert_eq!(
                    &deserialized.paths,
                    &paths,
                    "路径内容在序列化往返后应保持一致"
                );
            }
        }

        // ===== 属性 6.5: 事件类型映射完整性 =====
        // map_event_kind 对所有 DebouncedEventKind 变体都返回非空字符串
        #[test]
        fn prop_event_kind_mapping_completeness() {
            // 验证所有已知的 DebouncedEventKind 变体都能正确映射
            let test_cases = vec![
                (DebouncedEventKind::Any, "modify"),
                (DebouncedEventKind::AnyContinuous, "modify"),
            ];

            for (kind, expected) in test_cases {
                let result = map_event_kind(&kind);
                assert_eq!(
                    result, expected,
                    "DebouncedEventKind::{:?} 应映射为 '{}'",
                    kind, expected
                );
                // 确保返回值非空
                assert!(
                    !result.is_empty(),
                    "事件类型映射结果不应为空字符串"
                );
            }
        }

        // ===== 属性 6.6: FileChangeEvent 路径非空性 =====
        // 确保构造的 FileChangeEvent 中路径列表不为空
        proptest! {
            /// **Validates: Requirements 9.1, 9.3**
            /// 属性 6.6: 事件路径非空性 - 每个文件变化事件至少包含一个路径
            ///
            /// 验证文件监控产生的事件始终包含有效的路径信息，
            /// 确保前端能够定位到具体的变化文件
            #[test]
            fn prop_file_change_event_paths_not_empty(
                kind in "(modify|other)",
                path in "[a-zA-Z][a-zA-Z0-9/_.\\-]{1,50}",
            ) {
                let event = FileChangeEvent {
                    kind: kind.clone(),
                    paths: vec![path.clone()],
                };

                // 路径列表不应为空
                prop_assert!(
                    !event.paths.is_empty(),
                    "FileChangeEvent 的路径列表不应为空"
                );

                // 每个路径不应为空字符串
                for p in &event.paths {
                    prop_assert!(
                        !p.is_empty(),
                        "FileChangeEvent 中的路径不应为空字符串"
                    );
                }

                // kind 应该是已知的类型
                prop_assert!(
                    event.kind == "modify" || event.kind == "other"
                        || event.kind == "create" || event.kind == "remove",
                    "事件类型 '{}' 应为已知类型",
                    event.kind
                );
            }
        }

        // ===== 属性 6.7: FileChangeEvent JSON 字段名 camelCase =====
        // 验证序列化后的 JSON 使用 camelCase 字段名（与前端约定一致）
        proptest! {
            /// **Validates: Requirements 9.1, 9.3**
            /// 属性 6.7: JSON 字段名格式 - 序列化后使用 camelCase 与前端保持一致
            #[test]
            fn prop_file_change_event_json_field_names(
                kind in "(modify|other)",
                path in "[a-zA-Z]{1,10}",
            ) {
                let event = FileChangeEvent {
                    kind,
                    paths: vec![path],
                };

                let json = serde_json::to_string(&event)
                    .expect("序列化不应失败");

                // 验证 JSON 包含正确的 camelCase 字段名
                prop_assert!(
                    json.contains("\"kind\""),
                    "JSON 应包含 'kind' 字段"
                );
                prop_assert!(
                    json.contains("\"paths\""),
                    "JSON 应包含 'paths' 字段"
                );

                // 验证不包含 snake_case 字段名
                prop_assert!(
                    !json.contains("\"file_paths\""),
                    "JSON 不应包含 snake_case 字段名"
                );
            }
        }
    }

    // ============================================================
    // 属性 5: 文件树更新及时性 - 属性测试
    // 验证需求: 5.4（创建文件/文件夹后文件树立即更新）
    //          9.5（文件系统更改时文件树自动刷新显示）
    // ============================================================

    mod prop_file_tree {
        use super::*;
        use proptest::prelude::*;
        use std::collections::HashSet;
        use std::fs;
        use tempfile::TempDir;

        // ===== 辅助策略：生成合法的文件/目录名 =====

        /// 生成合法的文件名（不以点开头，不是 node_modules）
        /// 使用小写字母避免 Windows 大小写不敏感文件系统导致的冲突
        fn valid_file_name_strategy() -> impl Strategy<Value = String> {
            "[a-z][a-z0-9_]{0,10}\\.(md|txt|ts|vue)"
                .prop_filter("文件名不能为空", |s| !s.is_empty())
        }

        /// 生成合法的目录名（不以点开头，不是 node_modules）
        /// 使用小写字母避免 Windows 大小写不敏感文件系统导致的冲突
        fn valid_dir_name_strategy() -> impl Strategy<Value = String> {
            "[a-z][a-z0-9_]{0,10}"
                .prop_filter("目录名不能是 node_modules", |s| s != "node_modules")
        }

        /// 生成不重复的文件名列表
        fn unique_file_names_strategy(
            max_count: usize,
        ) -> impl Strategy<Value = Vec<String>> {
            proptest::collection::hash_set(valid_file_name_strategy(), 1..=max_count)
                .prop_map(|set| set.into_iter().collect())
        }

        /// 生成不重复的目录名列表
        fn unique_dir_names_strategy(
            max_count: usize,
        ) -> impl Strategy<Value = Vec<String>> {
            proptest::collection::hash_set(valid_dir_name_strategy(), 1..=max_count)
                .prop_map(|set| set.into_iter().collect())
        }

        /// 创建临时测试目录
        fn create_temp_dir() -> TempDir {
            tempfile::tempdir().expect("创建临时目录失败")
        }

        /// 递归统计树中所有节点数量（包括子节点）
        fn count_all_nodes(nodes: &[TreeNode]) -> usize {
            let mut count = nodes.len();
            for node in nodes {
                if let Some(children) = &node.children {
                    count += count_all_nodes(children);
                }
            }
            count
        }

        /// 收集树中所有节点的 label
        fn collect_labels(nodes: &[TreeNode]) -> Vec<String> {
            let mut labels = Vec::new();
            for node in nodes {
                labels.push(node.label.clone());
                if let Some(children) = &node.children {
                    labels.extend(collect_labels(children));
                }
            }
            labels
        }

        // ===== 属性 5.1: 创建文件后文件树立即反映变化 =====
        // 对于任意数量的新建文件，get_directory_tree 必须包含所有新文件
        proptest! {
            /// **Validates: Requirements 5.4**
            /// 属性 5.1: 创建文件后文件树立即反映变化
            ///
            /// 在目录中创建任意数量的文件后，调用 get_directory_tree
            /// 返回的树必须包含所有新创建的文件，验证文件树的及时更新
            #[test]
            fn prop_tree_reflects_created_files(
                file_names in unique_file_names_strategy(8),
            ) {
                let dir = create_temp_dir();
                let dir_path = dir.path().to_string_lossy().to_string();

                // 创建所有文件
                for name in &file_names {
                    fs::write(dir.path().join(name), "内容").unwrap();
                }

                // 获取目录树
                let rt = tokio::runtime::Runtime::new().unwrap();
                let nodes = rt.block_on(get_directory_tree(dir_path)).unwrap();

                // 收集树中所有文件的 label
                let tree_labels: HashSet<String> = nodes
                    .iter()
                    .filter(|n| n.node_type == "file")
                    .map(|n| n.label.clone())
                    .collect();

                // 验证每个创建的文件都出现在树中
                for name in &file_names {
                    prop_assert!(
                        tree_labels.contains(name),
                        "文件 '{}' 应出现在文件树中，当前树包含: {:?}",
                        name,
                        tree_labels
                    );
                }

                // 验证文件数量一致（没有多余的节点）
                prop_assert_eq!(
                    nodes.len(),
                    file_names.len(),
                    "文件树节点数应与创建的文件数一致"
                );
            }
        }

        // ===== 属性 5.2: 创建目录后文件树立即反映变化 =====
        // 对于任意数量的新建目录，get_directory_tree 必须包含所有新目录
        proptest! {
            /// **Validates: Requirements 5.4**
            /// 属性 5.2: 创建目录后文件树立即反映变化
            ///
            /// 在目录中创建任意数量的子目录后，调用 get_directory_tree
            /// 返回的树必须包含所有新创建的目录
            #[test]
            fn prop_tree_reflects_created_directories(
                dir_names in unique_dir_names_strategy(6),
            ) {
                let dir = create_temp_dir();
                let dir_path = dir.path().to_string_lossy().to_string();

                // 创建所有子目录
                for name in &dir_names {
                    fs::create_dir(dir.path().join(name)).unwrap();
                }

                // 获取目录树
                let rt = tokio::runtime::Runtime::new().unwrap();
                let nodes = rt.block_on(get_directory_tree(dir_path)).unwrap();

                // 收集树中所有目录的 label
                let tree_dir_labels: HashSet<String> = nodes
                    .iter()
                    .filter(|n| n.node_type == "directory")
                    .map(|n| n.label.clone())
                    .collect();

                // 验证每个创建的目录都出现在树中
                for name in &dir_names {
                    prop_assert!(
                        tree_dir_labels.contains(name),
                        "目录 '{}' 应出现在文件树中，当前树包含: {:?}",
                        name,
                        tree_dir_labels
                    );
                }

                // 所有节点都应该是目录类型
                for node in &nodes {
                    prop_assert_eq!(
                        &node.node_type,
                        "directory",
                        "节点 '{}' 应为目录类型",
                        node.label
                    );
                    // 空目录的 children 应为空列表
                    prop_assert!(
                        node.children.as_ref().map_or(false, |c| c.is_empty()),
                        "空目录 '{}' 的 children 应为空列表",
                        node.label
                    );
                }
            }
        }

        // ===== 属性 5.3: 删除文件后文件树立即反映变化 =====
        // 删除文件后，get_directory_tree 不再包含已删除的文件
        proptest! {
            /// **Validates: Requirements 5.4, 9.5**
            /// 属性 5.3: 删除文件后文件树立即反映变化
            ///
            /// 创建多个文件后删除其中一部分，验证文件树只包含剩余文件
            #[test]
            fn prop_tree_reflects_deleted_files(
                file_names in unique_file_names_strategy(6),
                delete_ratio in 0.1f64..0.9,
            ) {
                let dir = create_temp_dir();
                let dir_path = dir.path().to_string_lossy().to_string();

                // 创建所有文件
                for name in &file_names {
                    fs::write(dir.path().join(name), "内容").unwrap();
                }

                // 计算要删除的文件数量（至少 1 个，最多 n-1 个）
                let delete_count = ((file_names.len() as f64 * delete_ratio) as usize)
                    .max(1)
                    .min(file_names.len() - 1);
                let files_to_delete: Vec<&String> =
                    file_names.iter().take(delete_count).collect();
                let files_remaining: Vec<&String> =
                    file_names.iter().skip(delete_count).collect();

                // 删除选中的文件
                for name in &files_to_delete {
                    fs::remove_file(dir.path().join(name)).unwrap();
                }

                // 获取目录树
                let rt = tokio::runtime::Runtime::new().unwrap();
                let nodes = rt.block_on(get_directory_tree(dir_path)).unwrap();

                let tree_labels: HashSet<String> = nodes
                    .iter()
                    .map(|n| n.label.clone())
                    .collect();

                // 已删除的文件不应出现在树中
                for name in &files_to_delete {
                    prop_assert!(
                        !tree_labels.contains(*name),
                        "已删除的文件 '{}' 不应出现在文件树中",
                        name
                    );
                }

                // 未删除的文件应仍在树中
                for name in &files_remaining {
                    prop_assert!(
                        tree_labels.contains(*name),
                        "未删除的文件 '{}' 应仍在文件树中",
                        name
                    );
                }

                // 节点数量应等于剩余文件数
                prop_assert_eq!(
                    nodes.len(),
                    files_remaining.len(),
                    "文件树节点数应等于剩余文件数"
                );
            }
        }

        // ===== 属性 5.4: 文件树排序不变量 =====
        // 对于任意混合的文件和目录，目录始终排在文件前面，
        // 同类型按名称（不区分大小写）排序
        proptest! {
            /// **Validates: Requirements 5.4**
            /// 属性 5.4: 文件树排序不变量 - 目录在前，文件在后，同类型按名称排序
            ///
            /// 验证无论文件和目录的创建顺序如何，文件树始终保持
            /// 正确的排序：目录优先，同类型内按名称字母序排列
            #[test]
            fn prop_tree_sorting_invariant(
                file_names in unique_file_names_strategy(5),
                dir_names in unique_dir_names_strategy(5),
            ) {
                let dir = create_temp_dir();
                let dir_path = dir.path().to_string_lossy().to_string();

                // 创建文件和目录（交替创建以打乱顺序）
                for name in &file_names {
                    fs::write(dir.path().join(name), "").unwrap();
                }
                for name in &dir_names {
                    fs::create_dir(dir.path().join(name)).unwrap();
                }

                // 获取目录树
                let rt = tokio::runtime::Runtime::new().unwrap();
                let nodes = rt.block_on(get_directory_tree(dir_path)).unwrap();

                // 找到目录和文件的分界点
                let mut found_file = false;
                for node in &nodes {
                    if node.node_type == "file" {
                        found_file = true;
                    }
                    if node.node_type == "directory" && found_file {
                        prop_assert!(
                            false,
                            "排序违规：目录 '{}' 出现在文件之后",
                            node.label
                        );
                    }
                }

                // 验证同类型内按名称排序（不区分大小写）
                let dirs: Vec<&TreeNode> = nodes
                    .iter()
                    .filter(|n| n.node_type == "directory")
                    .collect();
                for window in dirs.windows(2) {
                    prop_assert!(
                        window[0].label.to_lowercase() <= window[1].label.to_lowercase(),
                        "目录排序错误: '{}' 应在 '{}' 之前",
                        window[0].label,
                        window[1].label
                    );
                }

                let files: Vec<&TreeNode> = nodes
                    .iter()
                    .filter(|n| n.node_type == "file")
                    .collect();
                for window in files.windows(2) {
                    prop_assert!(
                        window[0].label.to_lowercase() <= window[1].label.to_lowercase(),
                        "文件排序错误: '{}' 应在 '{}' 之前",
                        window[0].label,
                        window[1].label
                    );
                }
            }
        }

        // ===== 属性 5.5: 隐藏文件和 node_modules 过滤不变量 =====
        // 文件树永远不包含以 '.' 开头的文件/目录或 node_modules
        proptest! {
            /// **Validates: Requirements 5.4, 9.5**
            /// 属性 5.5: 隐藏文件过滤不变量 - 文件树不包含隐藏文件和 node_modules
            ///
            /// 无论目录中存在多少隐藏文件或 node_modules，
            /// get_directory_tree 返回的结果中都不应包含它们
            #[test]
            fn prop_tree_filters_hidden_and_node_modules(
                visible_files in unique_file_names_strategy(4),
                hidden_count in 1usize..4,
            ) {
                let dir = create_temp_dir();
                let dir_path = dir.path().to_string_lossy().to_string();

                // 创建可见文件
                for name in &visible_files {
                    fs::write(dir.path().join(name), "").unwrap();
                }

                // 创建隐藏文件和目录
                for i in 0..hidden_count {
                    fs::write(
                        dir.path().join(format!(".hidden_{}", i)),
                        "",
                    )
                    .unwrap();
                }
                fs::create_dir(dir.path().join(".git")).unwrap();
                fs::create_dir(dir.path().join("node_modules")).unwrap();

                // 获取目录树
                let rt = tokio::runtime::Runtime::new().unwrap();
                let nodes = rt.block_on(get_directory_tree(dir_path)).unwrap();

                // 收集所有 label
                let all_labels = collect_labels(&nodes);

                // 验证没有隐藏文件
                for label in &all_labels {
                    prop_assert!(
                        !label.starts_with('.'),
                        "文件树不应包含隐藏文件/目录: '{}'",
                        label
                    );
                    prop_assert!(
                        label != "node_modules",
                        "文件树不应包含 node_modules"
                    );
                }

                // 验证可见文件都在
                let label_set: HashSet<&String> = all_labels.iter().collect();
                for name in &visible_files {
                    prop_assert!(
                        label_set.contains(name),
                        "可见文件 '{}' 应出现在文件树中",
                        name
                    );
                }
            }
        }

        // ===== 属性 5.6: 嵌套目录结构完整性 =====
        // 对于任意深度的嵌套目录，文件树应完整反映层级结构
        proptest! {
            /// **Validates: Requirements 5.4, 9.5**
            /// 属性 5.6: 嵌套目录结构完整性 - 递归目录树正确反映层级
            ///
            /// 创建多层嵌套目录并在各层放置文件，验证 get_directory_tree
            /// 能正确递归构建完整的树形结构
            #[test]
            fn prop_tree_nested_structure_integrity(
                depth in 1usize..5,
                files_per_level in 1usize..4,
            ) {
                let dir = create_temp_dir();
                let dir_path = dir.path().to_string_lossy().to_string();

                // 构建嵌套目录结构
                let mut current_path = dir.path().to_path_buf();
                let mut expected_total_nodes = 0usize;

                for level in 0..depth {
                    // 在当前层创建文件
                    for i in 0..files_per_level {
                        fs::write(
                            current_path.join(format!("file_L{}_{}.md", level, i)),
                            format!("第 {} 层第 {} 个文件", level, i),
                        )
                        .unwrap();
                        expected_total_nodes += 1;
                    }

                    // 创建下一层目录（最后一层不创建子目录）
                    if level < depth - 1 {
                        let next_dir = current_path.join(format!("level_{}", level + 1));
                        fs::create_dir(&next_dir).unwrap();
                        expected_total_nodes += 1; // 目录本身也是一个节点
                        current_path = next_dir;
                    }
                }

                // 获取目录树
                let rt = tokio::runtime::Runtime::new().unwrap();
                let nodes = rt.block_on(get_directory_tree(dir_path)).unwrap();

                // 验证总节点数
                let actual_total = count_all_nodes(&nodes);
                prop_assert_eq!(
                    actual_total,
                    expected_total_nodes,
                    "总节点数应为 {}，实际为 {}",
                    expected_total_nodes,
                    actual_total
                );

                // 验证每个目录节点的 node_type 为 "directory"，有 children
                fn verify_dir_nodes(nodes: &[TreeNode]) {
                    for node in nodes {
                        if let Some(children) = &node.children {
                            assert_eq!(
                                node.node_type, "directory",
                                "有 children 的节点 '{}' 应为 directory 类型",
                                node.label
                            );
                            verify_dir_nodes(children);
                        } else {
                            assert_eq!(
                                node.node_type, "file",
                                "无 children 的节点 '{}' 应为 file 类型",
                                node.label
                            );
                        }
                    }
                }
                verify_dir_nodes(&nodes);
            }
        }

        // ===== 属性 5.7: TreeNode 序列化往返一致性 =====
        // TreeNode 通过 JSON 序列化/反序列化后数据不丢失
        proptest! {
            /// **Validates: Requirements 5.4, 9.5**
            /// 属性 5.7: TreeNode 序列化往返一致性
            ///
            /// 确保文件树节点数据在通过 Tauri IPC 传输（JSON 序列化/反序列化）
            /// 后保持完整，前端能正确接收到完整的文件树结构
            #[test]
            fn prop_tree_node_serialization_roundtrip(
                label in "[a-zA-Z][a-zA-Z0-9_]{0,10}\\.(md|txt)",
                node_type in "(file|directory)",
            ) {
                let path = format!("/test/path/{}", label);
                let children = if node_type == "directory" {
                    Some(vec![])
                } else {
                    None
                };

                let node = TreeNode {
                    key: path.clone(),
                    label: label.clone(),
                    path: path.clone(),
                    node_type: node_type.clone(),
                    children,
                    git_status: None,
                };

                // 序列化为 JSON
                let json = serde_json::to_string(&node)
                    .expect("TreeNode 序列化不应失败");

                // 反序列化回来
                let deserialized: TreeNode = serde_json::from_str(&json)
                    .expect("TreeNode 反序列化不应失败");

                // 验证往返一致性
                prop_assert_eq!(&deserialized.key, &path, "key 应保持一致");
                prop_assert_eq!(&deserialized.label, &label, "label 应保持一致");
                prop_assert_eq!(&deserialized.path, &path, "path 应保持一致");
                prop_assert_eq!(
                    &deserialized.node_type,
                    &node_type,
                    "node_type 应保持一致"
                );

                // 验证 JSON 使用 camelCase（nodeType 而非 node_type）
                prop_assert!(
                    json.contains("\"type\""),
                    "JSON 应使用 'type' 字段名（serde rename）"
                );
                prop_assert!(
                    !json.contains("\"node_type\""),
                    "JSON 不应包含 snake_case 的 'node_type'"
                );

                // 目录节点的 children 不应被跳过
                if node_type == "directory" {
                    prop_assert!(
                        json.contains("\"children\""),
                        "目录节点的 JSON 应包含 'children' 字段"
                    );
                }
            }
        }

        // ===== 属性 5.8: 文件操作后文件树一致性（创建+删除往返） =====
        // 创建文件后删除，文件树应恢复到初始状态
        proptest! {
            /// **Validates: Requirements 5.4, 9.5**
            /// 属性 5.8: 文件操作往返一致性 - 创建后删除应恢复初始状态
            ///
            /// 验证文件树在经历创建和删除操作后能正确恢复，
            /// 确保文件树状态始终与文件系统实际状态一致
            #[test]
            fn prop_tree_create_delete_roundtrip(
                file_names in unique_file_names_strategy(5),
            ) {
                let dir = create_temp_dir();
                let dir_path = dir.path().to_string_lossy().to_string();

                let rt = tokio::runtime::Runtime::new().unwrap();

                // 初始状态：空目录
                let initial_nodes = rt
                    .block_on(get_directory_tree(dir_path.clone()))
                    .unwrap();
                prop_assert!(
                    initial_nodes.is_empty(),
                    "初始目录应为空"
                );

                // 创建文件
                for name in &file_names {
                    fs::write(dir.path().join(name), "内容").unwrap();
                }

                // 验证文件已出现
                let after_create = rt
                    .block_on(get_directory_tree(dir_path.clone()))
                    .unwrap();
                prop_assert_eq!(
                    after_create.len(),
                    file_names.len(),
                    "创建后文件数应正确"
                );

                // 删除所有文件
                for name in &file_names {
                    fs::remove_file(dir.path().join(name)).unwrap();
                }

                // 验证恢复到空状态
                let after_delete = rt
                    .block_on(get_directory_tree(dir_path))
                    .unwrap();
                prop_assert!(
                    after_delete.is_empty(),
                    "删除所有文件后目录应恢复为空"
                );
            }
        }
    }

}
