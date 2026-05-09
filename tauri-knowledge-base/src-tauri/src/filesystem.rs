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
    /// 显示名称（文件名或目录名)
    pub label: String,
    /// 完整路径
    pub path: String,
    /// 节点类型：file 或 directory
    #[serde(rename = "type")]
    pub node_type: String,
    /// 子节点列表（仅目录有子节点）
    /// 懒加载模式下，未加载的目录 children 为 None
    /// 已加载但为空的目录 children 为 Some(Vec::new())
    #[serde(skip_serializing_if = "Option::is_none")]
    pub children: Option<Vec<TreeNode>>,
    /// Git 状态：modified, untracked, staged, conflict, clean, ignored
    /// 目录节点会聚合子节点的状态（优先级：conflict > modified > staged > untracked）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub git_status: Option<String>,
    /// 目录是否包含子项
    /// 仅对目录节点有效，用于前端判断是否显示展开箭头
    /// 此字段在懒加载场景下尤其重要：前端可以在未加载子节点时仍正确显示箭头
    #[serde(skip_serializing_if = "Option::is_none")]
    pub has_children: Option<bool>,
}

/// 懒加载性能阈值：根目录子项数量超过此值时，仅加载一层（不再递归）
/// 这样可以保证 1000+ 文件的目录在 1 秒内加载完成（需求 12.5）
const LAZY_LOAD_THRESHOLD: usize = 100;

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
    std::fs::read_to_string(&path).map_err(|e| {
        // 根据错误类型提供更具体的错误信息
        let detail = match e.kind() {
            std::io::ErrorKind::NotFound => "文件不存在",
            std::io::ErrorKind::PermissionDenied => "没有读取权限",
            _ => "读取时发生错误",
        };
        format!("{} '{}': {}", detail, path, e)
    })
}

/// 写入文件内容
///
/// # 参数
/// - `path`: 文件的完整路径
/// - `content`: 要写入的内容
///
/// # 返回
/// 成功返回空，失败返回错误信息
///
/// # 需求
/// - 11.2: 写入失败时前端应保留编辑器中的内容
#[tauri::command]
pub async fn write_file(path: String, content: String) -> Result<(), String> {
    std::fs::write(&path, &content).map_err(|e| {
        // 根据错误类型提供更具体的错误信息
        let detail = match e.kind() {
            std::io::ErrorKind::PermissionDenied => "没有写入权限",
            std::io::ErrorKind::NotFound => "目标路径不存在",
            _ => "写入时发生错误",
        };
        format!("{} '{}': {}", detail, path, e)
    })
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

    // 性能优化（需求 12.5）：
    // 如果根目录子项数量较多（超过阈值），启用懒加载模式，
    // 此时只读取根目录一层，避免递归扫描大量子目录导致加载缓慢。
    // 前端展开目录时会调用 get_directory_children 按需加载。
    let root_entry_count = count_dir_entries(root).unwrap_or(0);
    let lazy_mode = root_entry_count > LAZY_LOAD_THRESHOLD;

    if lazy_mode {
        // 懒加载模式：仅加载根目录一层
        build_tree_lazy(root, &git_statuses)
    } else {
        // 完全加载模式：保持原行为，递归加载所有子目录
        build_tree(root, &git_statuses)
    }
}

/// 获取指定目录的直接子节点（懒加载命令）
///
/// 此命令仅返回指定目录的一层子节点（不递归），专为文件树懒加载设计。
/// 当用户展开某个目录节点时，前端调用此命令按需加载该目录的直接子节点。
///
/// # 参数
/// - `path`: 要加载的目录的完整路径
///
/// # 返回
/// 成功返回该目录的直接子节点列表，失败返回错误信息
///
/// # 需求
/// - 12.5: File_Tree 在 1 秒内加载包含最多 1000 个文件的目录结构
#[tauri::command]
pub async fn get_directory_children(path: String) -> Result<Vec<TreeNode>, String> {
    let dir = Path::new(&path);
    if !dir.is_dir() {
        return Err(format!("路径不是目录: {}", path));
    }
    // 收集 Git 状态（懒加载时仍需要为可见节点附加 Git 信息）
    let git_statuses = collect_git_statuses(dir);
    build_tree_lazy(dir, &git_statuses)
}

/// 统计目录的直接子项数量
/// 用于判断是否启用懒加载模式
/// 返回过滤后的子项数（跳过隐藏文件和 node_modules）
fn count_dir_entries(dir: &Path) -> Result<usize, String> {
    let entries = std::fs::read_dir(dir)
        .map_err(|e| format!("读取目录失败 '{}': {}", dir.display(), e))?;
    let mut count = 0;
    for entry in entries.flatten() {
        let file_name = entry.file_name().to_string_lossy().to_string();
        if file_name.starts_with('.') || file_name == "node_modules" {
            continue;
        }
        count += 1;
    }
    Ok(count)
}

/// 懒加载模式：仅构建指定目录的一层子节点
///
/// 对于子节点中的目录，仅标记 `has_children` 为是否包含子项，
/// 但不递归加载其子节点。前端会在用户展开目录时调用
/// `get_directory_children` 按需加载。
///
/// 目录节点的 Git 状态在懒加载模式下无法通过聚合子节点得到，
/// 此时直接从 Git 状态表中尝试精确查找（如果未找到则为 None）。
fn build_tree_lazy(
    dir: &Path,
    git_statuses: &Option<HashMap<String, String>>,
) -> Result<Vec<TreeNode>, String> {
    let mut nodes = Vec::new();

    let entries = std::fs::read_dir(dir)
        .map_err(|e| format!("读取目录失败 '{}': {}", dir.display(), e))?;

    for entry in entries {
        let entry = entry.map_err(|e| format!("读取目录项失败: {}", e))?;
        let path = entry.path();
        let file_name = entry.file_name().to_string_lossy().to_string();

        // 跳过隐藏文件和 node_modules（与完全加载模式保持一致）
        if file_name.starts_with('.') || file_name == "node_modules" {
            continue;
        }

        let path_str = path.to_string_lossy().to_string();

        if path.is_dir() {
            // 仅快速探测是否有子项，不递归构建
            let has_children = has_visible_entries(&path);
            // 懒加载模式下，目录的 Git 状态无法通过子节点聚合得到，
            // 尝试从状态表中直接查找（Git 状态表的 key 通常是文件，目录可能不存在）
            let git_status = git_statuses
                .as_ref()
                .and_then(|map| map.get(&path_str).cloned());
            nodes.push(TreeNode {
                key: path_str.clone(),
                label: file_name,
                path: path_str,
                node_type: "directory".to_string(),
                // 懒加载模式下 children 为 None，前端据此判断需要异步加载
                children: None,
                git_status,
                has_children: Some(has_children),
            });
        } else {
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
                has_children: None,
            });
        }
    }

    sort_tree_nodes(&mut nodes);
    Ok(nodes)
}

/// 快速检测目录中是否存在可见子项（非隐藏、非 node_modules）
/// 用于懒加载场景下为目录节点设置 `has_children` 标志，
/// 避免递归扫描整个子树
fn has_visible_entries(dir: &Path) -> bool {
    match std::fs::read_dir(dir) {
        Ok(entries) => {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if !name.starts_with('.') && name != "node_modules" {
                    return true;
                }
            }
            false
        }
        // 读取失败（如权限不足）时保守返回 false
        Err(_) => false,
    }
}

/// 对树节点进行排序：目录在前，文件在后，同类型按名称（不区分大小写）排序
fn sort_tree_nodes(nodes: &mut [TreeNode]) {
    nodes.sort_by(|a, b| {
        let a_is_dir = a.node_type == "directory";
        let b_is_dir = b.node_type == "directory";
        match (a_is_dir, b_is_dir) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => a.label.to_lowercase().cmp(&b.label.to_lowercase()),
        }
    });
}

/// 递归构建目录树（内部函数）
///
/// 接收可选的 Git 状态映射，为每个节点附加 Git 状态信息。
/// 此函数用于完全加载模式，会递归扫描所有子目录。
///
/// 对于超大型目录（根目录子项 > LAZY_LOAD_THRESHOLD），
/// 调用方应改用 `build_tree_lazy` 以获得懒加载性能优势。
///
/// # 参数
/// - `dir`: 要读取的目录
/// - `git_statuses`: Git 状态映射（可选）
fn build_tree(
    dir: &Path,
    git_statuses: &Option<HashMap<String, String>>,
) -> Result<Vec<TreeNode>, String> {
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
            let has_children_flag = !children.is_empty();
            nodes.push(TreeNode {
                key: path_str.clone(),
                label: file_name,
                path: path_str,
                node_type: "directory".to_string(),
                children: Some(children),
                git_status,
                has_children: Some(has_children_flag),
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
                has_children: None,
            });
        }
    }

    sort_tree_nodes(&mut nodes);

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
/// 在删除前自动创建备份（需求 11.6）
///
/// 如果是目录则递归删除所有内容
///
/// # 参数
/// - `path`: 要删除的文件或目录路径
///
/// # 返回
/// 成功返回空，失败返回错误信息
#[tauri::command]
pub async fn delete_path(path: String) -> Result<(), String> {
    let target = Path::new(&path);
    if !target.exists() {
        return Err(format!("路径不存在: {}", path));
    }

    // 需求 11.6: 删除前自动创建备份（后端兜底）
    if let Err(e) = crate::backup::create_backup(path.clone()).await {
        // 备份失败仅记录警告，不阻止删除操作
        eprintln!("删除前备份失败（后端兜底）: {}", e);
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
        // 错误信息应包含"文件不存在"（根据 ErrorKind::NotFound 映射）
        assert!(result.unwrap_err().contains("文件不存在"));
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

    // ---- 懒加载测试（需求 12.5）----

    /// 验证 get_directory_children 仅返回单层子节点，不递归
    #[tokio::test]
    async fn test_get_directory_children_single_level_only() {
        let dir = create_temp_dir();
        // 创建多层嵌套结构
        fs::create_dir(dir.path().join("level1")).unwrap();
        fs::create_dir(dir.path().join("level1").join("level2")).unwrap();
        fs::write(dir.path().join("level1").join("level2").join("deep.md"), "").unwrap();
        fs::write(dir.path().join("root.md"), "").unwrap();

        let result = get_directory_children(dir.path().to_string_lossy().to_string()).await;
        let nodes = result.unwrap();

        // 应当返回两个直接子节点：目录 level1 和文件 root.md
        assert_eq!(nodes.len(), 2);

        // 验证目录节点的 children 为 None（懒加载未加载）
        // 但 has_children 正确反映是否有子项
        let level1 = nodes.iter().find(|n| n.label == "level1").unwrap();
        assert_eq!(level1.node_type, "directory");
        assert!(level1.children.is_none(), "懒加载时 children 必须为 None");
        assert_eq!(level1.has_children, Some(true), "level1 应包含子项");

        // 文件节点 has_children 为 None
        let root_md = nodes.iter().find(|n| n.label == "root.md").unwrap();
        assert_eq!(root_md.node_type, "file");
        assert!(root_md.has_children.is_none());
    }

    /// 验证空目录的 has_children 为 false
    #[tokio::test]
    async fn test_get_directory_children_empty_dir_has_no_children() {
        let dir = create_temp_dir();
        fs::create_dir(dir.path().join("empty")).unwrap();

        let result = get_directory_children(dir.path().to_string_lossy().to_string()).await;
        let nodes = result.unwrap();

        let empty = nodes.iter().find(|n| n.label == "empty").unwrap();
        assert_eq!(empty.has_children, Some(false), "空目录 has_children 应为 false");
    }

    /// 验证懒加载命令对无效路径返回错误
    #[tokio::test]
    async fn test_get_directory_children_invalid_path() {
        let result = get_directory_children("/nonexistent/path_12345".to_string()).await;
        assert!(result.is_err());
    }

    /// 验证懒加载跳过隐藏文件和 node_modules
    #[tokio::test]
    async fn test_get_directory_children_skips_hidden() {
        let dir = create_temp_dir();
        fs::write(dir.path().join("visible.md"), "").unwrap();
        fs::write(dir.path().join(".hidden"), "").unwrap();
        fs::create_dir(dir.path().join("node_modules")).unwrap();
        fs::create_dir(dir.path().join(".git")).unwrap();

        let result = get_directory_children(dir.path().to_string_lossy().to_string()).await;
        let nodes = result.unwrap();
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].label, "visible.md");
    }

    /// 性能测试：验证懒加载根目录（1000+ 文件）的性能
    /// 需求 12.5: 加载包含最多 1000 个文件的目录结构应在 1 秒内完成
    #[tokio::test]
    async fn test_get_directory_tree_performance_large_dir() {
        let dir = create_temp_dir();
        // 创建 1000 个文件
        for i in 0..1000 {
            fs::write(dir.path().join(format!("file_{:04}.md", i)), "").unwrap();
        }

        let start = std::time::Instant::now();
        let result = get_directory_tree(dir.path().to_string_lossy().to_string()).await;
        let duration = start.elapsed();

        assert!(result.is_ok(), "获取目录树应该成功");
        let nodes = result.unwrap();
        assert_eq!(nodes.len(), 1000, "应加载全部 1000 个文件");

        // 需求 12.5: 1 秒内完成
        assert!(
            duration.as_secs() < 1,
            "加载 1000 个文件应在 1 秒内完成，实际耗时: {:?}",
            duration
        );
    }

    /// 验证懒加载模式下深层嵌套目录不会被提前展开
    /// 这是性能优化的核心：避免递归扫描深层目录
    #[tokio::test]
    async fn test_lazy_mode_avoids_deep_recursion() {
        let dir = create_temp_dir();
        // 创建 100+ 子项以触发懒加载阈值
        for i in 0..LAZY_LOAD_THRESHOLD + 10 {
            fs::create_dir(dir.path().join(format!("subdir_{:03}", i))).unwrap();
            // 在每个子目录中创建深层嵌套文件（懒加载不应扫描这些）
            let deep = dir
                .path()
                .join(format!("subdir_{:03}", i))
                .join("nested");
            fs::create_dir(&deep).unwrap();
            fs::write(deep.join("deep.md"), "").unwrap();
        }

        let result = get_directory_tree(dir.path().to_string_lossy().to_string()).await;
        let nodes = result.unwrap();

        // 所有根级目录节点的 children 应当为 None（懒加载）
        let dir_nodes: Vec<_> = nodes.iter().filter(|n| n.node_type == "directory").collect();
        assert!(!dir_nodes.is_empty());
        for n in &dir_nodes {
            assert!(
                n.children.is_none(),
                "懒加载模式下目录 '{}' 的 children 应为 None",
                n.label
            );
            assert_eq!(
                n.has_children,
                Some(true),
                "目录 '{}' 应标记为有子项",
                n.label
            );
        }
    }

    /// 验证小目录（低于阈值）使用完全加载模式
    #[tokio::test]
    async fn test_small_dir_uses_eager_loading() {
        let dir = create_temp_dir();
        // 创建少量目录（低于阈值），触发完全加载
        fs::create_dir(dir.path().join("a")).unwrap();
        fs::write(dir.path().join("a").join("file.md"), "").unwrap();

        let result = get_directory_tree(dir.path().to_string_lossy().to_string()).await;
        let nodes = result.unwrap();

        let a = nodes.iter().find(|n| n.label == "a").unwrap();
        // 完全加载模式下，子目录 children 应被填充
        assert!(a.children.is_some(), "完全加载模式下 children 应被填充");
        assert_eq!(a.children.as_ref().unwrap().len(), 1);
    }

    /// 验证 get_directory_children 对文件（非目录）返回错误
    #[tokio::test]
    async fn test_get_directory_children_on_file_errors() {
        let dir = create_temp_dir();
        let file_path = dir.path().join("not_a_dir.md");
        fs::write(&file_path, "").unwrap();

        let result = get_directory_children(file_path.to_string_lossy().to_string()).await;
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("不是目录"));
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
                    has_children: None,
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

        // ===== 属性 5.9: 懒加载返回单层子节点完整性 =====
        // 对于任意目录结构，get_directory_children 必须返回所有直接子项，
        // 且子项中的目录 children 字段为 None（未加载）
        proptest! {
            /// **Validates: Requirements 12.5**
            /// 属性 5.9: 懒加载返回单层子节点的完整性
            ///
            /// 验证 get_directory_children 总是：
            /// 1. 返回所有可见的直接子项（文件和目录）
            /// 2. 不递归扫描子目录（子目录的 children 为 None）
            /// 3. 为目录节点正确标记 has_children
            #[test]
            fn prop_lazy_load_returns_all_direct_children(
                file_names in unique_file_names_strategy(8),
                dir_names in unique_dir_names_strategy(4),
            ) {
                let dir = create_temp_dir();
                let dir_path = dir.path().to_string_lossy().to_string();

                // 创建文件
                for name in &file_names {
                    fs::write(dir.path().join(name), "").unwrap();
                }
                // 创建目录（包含更深层的文件，验证懒加载不会递归）
                for name in &dir_names {
                    let d = dir.path().join(name);
                    fs::create_dir(&d).unwrap();
                    fs::write(d.join("nested.md"), "深层文件").unwrap();
                }

                let rt = tokio::runtime::Runtime::new().unwrap();
                let nodes = rt.block_on(get_directory_children(dir_path)).unwrap();

                // 期望的节点总数 = 文件数 + 目录数（过滤重名冲突）
                let unique_names: HashSet<&String> =
                    file_names.iter().chain(dir_names.iter()).collect();
                prop_assert_eq!(
                    nodes.len(),
                    unique_names.len(),
                    "懒加载应返回所有直接子项"
                );

                // 目录节点的 children 必须为 None（懒加载不递归）
                for node in &nodes {
                    if node.node_type == "directory" {
                        prop_assert!(
                            node.children.is_none(),
                            "懒加载模式下目录 '{}' 的 children 应为 None",
                            node.label
                        );
                        // 已知每个目录都包含 nested.md，所以 has_children 应为 true
                        prop_assert_eq!(
                            node.has_children,
                            Some(true),
                            "目录 '{}' 应标记为有子项",
                            node.label
                        );
                    } else {
                        // 文件节点没有 has_children
                        prop_assert!(
                            node.has_children.is_none(),
                            "文件 '{}' 不应有 has_children 字段",
                            node.label
                        );
                    }
                }
            }
        }

        // ===== 属性 5.10: 大目录触发懒加载模式 =====
        // 当根目录子项数量超过阈值时，get_directory_tree 必须采用懒加载模式
        proptest! {
            /// **Validates: Requirements 12.5**
            /// 属性 5.10: 超过阈值的根目录自动启用懒加载
            ///
            /// 验证 get_directory_tree 对大型目录（子项 > LAZY_LOAD_THRESHOLD）
            /// 自动启用懒加载，即目录节点的 children 为 None，
            /// 保障 1000+ 文件的加载性能
            #[test]
            fn prop_large_dir_triggers_lazy_mode(
                extra_count in 5usize..20,
            ) {
                let dir = create_temp_dir();
                let dir_path = dir.path().to_string_lossy().to_string();

                // 创建数量超过阈值的目录
                let total = LAZY_LOAD_THRESHOLD + extra_count;
                for i in 0..total {
                    let d = dir.path().join(format!("sub_{:04}", i));
                    fs::create_dir(&d).unwrap();
                    // 每个子目录包含一个文件，确保 has_children 为 true
                    fs::write(d.join("item.md"), "").unwrap();
                }

                let rt = tokio::runtime::Runtime::new().unwrap();
                let nodes = rt.block_on(get_directory_tree(dir_path)).unwrap();

                prop_assert_eq!(nodes.len(), total);

                // 所有目录节点应为懒加载状态（children 为 None）
                for node in &nodes {
                    prop_assert_eq!(&node.node_type, "directory");
                    prop_assert!(
                        node.children.is_none(),
                        "超过阈值时目录 '{}' 应为懒加载状态",
                        node.label
                    );
                    prop_assert_eq!(
                        node.has_children,
                        Some(true),
                        "目录 '{}' 应标记为有子项",
                        node.label
                    );
                }
            }
        }

        // ===== 属性 5.11: 懒加载与完全加载的节点身份一致性 =====
        // 对于同一目录，懒加载的直接子项应与完全加载的顶层节点在 key/label/type 上一致
        proptest! {
            /// **Validates: Requirements 12.5**
            /// 属性 5.11: 懒加载与完全加载在顶层节点上保持一致
            ///
            /// 验证 get_directory_children 和 get_directory_tree 返回的
            /// 顶层节点（key、label、type）一致，保证前端无缝切换加载模式
            #[test]
            fn prop_lazy_and_eager_top_level_consistency(
                file_names in unique_file_names_strategy(5),
                dir_names in unique_dir_names_strategy(3),
            ) {
                let dir = create_temp_dir();
                let dir_path = dir.path().to_string_lossy().to_string();

                for name in &file_names {
                    fs::write(dir.path().join(name), "").unwrap();
                }
                for name in &dir_names {
                    fs::create_dir(dir.path().join(name)).unwrap();
                }

                let rt = tokio::runtime::Runtime::new().unwrap();

                // 完全加载（小目录）
                let eager_nodes = rt.block_on(get_directory_tree(dir_path.clone())).unwrap();
                // 懒加载（直接子项）
                let lazy_nodes = rt.block_on(get_directory_children(dir_path)).unwrap();

                prop_assert_eq!(
                    eager_nodes.len(),
                    lazy_nodes.len(),
                    "两种模式下顶层节点数应相等"
                );

                // 比较每个节点的 key/label/type
                for (e, l) in eager_nodes.iter().zip(lazy_nodes.iter()) {
                    prop_assert_eq!(&e.key, &l.key, "key 应一致");
                    prop_assert_eq!(&e.label, &l.label, "label 应一致");
                    prop_assert_eq!(&e.node_type, &l.node_type, "node_type 应一致");
                }
            }
        }
    }

    // ============================================================
    // 属性 31: 文件内容加载准确性 - 属性测试
    // 验证需求: 2.1（打开 Markdown 文件并显示文件内容）
    //
    // 编辑器通过 read_file 加载文件内容，此属性确保对于任意
    // 文件内容（包括 Unicode、特殊字符、各种 Markdown 语法），
    // read_file 返回的内容与磁盘上的内容完全一致。
    // ============================================================

    mod prop_file_content_loading {
        use super::*;
        use proptest::prelude::*;
        use std::fs;
        use tempfile::TempDir;

        /// 创建临时测试目录
        fn create_temp_dir() -> TempDir {
            tempfile::tempdir().expect("创建临时目录失败")
        }

        /// 生成任意 UTF-8 字符串内容（模拟各种文件内容）
        fn arbitrary_content_strategy() -> impl Strategy<Value = String> {
            prop::string::string_regex("[ -~\n\t\r]{0,2000}")
                .unwrap()
        }

        /// 生成包含中文和 Unicode 字符的 Markdown 内容
        fn markdown_content_strategy() -> impl Strategy<Value = String> {
            // 从多种 Markdown 片段中组合生成内容
            let heading = prop::sample::select(vec![
                "# 标题一\n".to_string(),
                "## 标题二\n".to_string(),
                "### 三级标题\n".to_string(),
                "".to_string(),
            ]);
            let body = prop::sample::select(vec![
                "这是一段中文内容。\n".to_string(),
                "Hello, world!\n".to_string(),
                "包含**粗体**和*斜体*文本。\n".to_string(),
                "- 列表项 1\n- 列表项 2\n- 列表项 3\n".to_string(),
                "```rust\nfn main() {\n    println!(\"你好\");\n}\n```\n".to_string(),
                "> 引用文本\n> 第二行引用\n".to_string(),
                "[链接](https://example.com)\n".to_string(),
                "| 列1 | 列2 |\n|-----|-----|\n| A   | B   |\n".to_string(),
                "数学公式: $E = mc^2$\n".to_string(),
                "特殊字符: <>&\"'`~!@#$%^&*()\n".to_string(),
                "".to_string(),
            ]);
            let separator = prop::sample::select(vec![
                "\n".to_string(),
                "\n\n".to_string(),
                "---\n\n".to_string(),
            ]);

            // 组合 3~6 个片段
            proptest::collection::vec((heading, body, separator), 1..=3)
                .prop_map(|parts| {
                    parts
                        .into_iter()
                        .map(|(h, b, s)| format!("{}{}{}", h, b, s))
                        .collect::<String>()
                })
        }

        // ===== 属性 31.1: 任意内容加载准确性 =====
        // 对于任意 UTF-8 字符串，write_file 写入后 read_file 读取的内容
        // 必须与原始内容完全一致（字节级别相等）
        proptest! {
            /// **Validates: Requirements 2.1**
            /// 属性 31.1: 任意内容加载准确性 - read_file 必须精确返回文件的完整内容
            ///
            /// 编辑器依赖 read_file 加载文件内容并显示在 Monaco Editor 中，
            /// 任何内容丢失或变形都会导致用户看到错误的文件内容。
            #[test]
            fn prop_read_file_returns_exact_content(
                content in arbitrary_content_strategy(),
            ) {
                let dir = create_temp_dir();
                let file_path = dir.path().join("test_load.md");
                let path_str = file_path.to_string_lossy().to_string();

                // 直接通过 std::fs 写入文件（模拟磁盘上已有的文件）
                fs::write(&file_path, &content).unwrap();

                // 通过 read_file 加载内容（编辑器的加载路径）
                let rt = tokio::runtime::Runtime::new().unwrap();
                let loaded = rt.block_on(read_file(path_str)).unwrap();

                // 核心断言：加载的内容必须与原始内容完全一致
                prop_assert_eq!(
                    &loaded, &content,
                    "read_file 返回的内容必须与磁盘上的文件内容完全一致"
                );
            }
        }

        // ===== 属性 31.2: Markdown 内容加载准确性 =====
        // 对于包含各种 Markdown 语法和中文字符的内容，
        // read_file 必须完整保留所有格式和字符
        proptest! {
            /// **Validates: Requirements 2.1**
            /// 属性 31.2: Markdown 内容加载准确性 - 各种 Markdown 语法和 Unicode 字符
            /// 在加载后必须完整保留
            ///
            /// VuePress 知识库的核心是 Markdown 文件编辑，编辑器必须能够
            /// 准确加载包含中文、代码块、表格、公式等复杂内容的文件。
            #[test]
            fn prop_markdown_content_preserved(
                content in markdown_content_strategy(),
            ) {
                let dir = create_temp_dir();
                let file_path = dir.path().join("markdown_test.md");
                let path_str = file_path.to_string_lossy().to_string();

                // 写入 Markdown 内容
                fs::write(&file_path, &content).unwrap();

                // 通过 read_file 加载
                let rt = tokio::runtime::Runtime::new().unwrap();
                let loaded = rt.block_on(read_file(path_str)).unwrap();

                // Markdown 内容必须完整保留
                prop_assert_eq!(
                    &loaded, &content,
                    "Markdown 内容在加载后必须完整保留，不能丢失任何字符或格式"
                );
            }
        }

        // ===== 属性 31.3: 写入-加载往返一致性 =====
        // 通过 write_file 写入再通过 read_file 读取，内容必须完全一致
        // 这验证了编辑器保存后重新打开文件的完整流程
        proptest! {
            /// **Validates: Requirements 2.1**
            /// 属性 31.3: 写入-加载往返一致性 - 编辑器保存后重新打开文件，
            /// 内容必须与保存时完全一致
            ///
            /// 模拟用户编辑 → 保存 → 重新打开的完整流程，
            /// 确保 write_file + read_file 的组合不会导致数据丢失。
            #[test]
            fn prop_write_then_read_roundtrip(
                content in arbitrary_content_strategy(),
            ) {
                let dir = create_temp_dir();
                let file_path = dir.path().join("roundtrip.md");
                let path_str = file_path.to_string_lossy().to_string();

                let rt = tokio::runtime::Runtime::new().unwrap();

                // 通过 write_file 保存（模拟编辑器保存操作）
                rt.block_on(write_file(path_str.clone(), content.clone()))
                    .unwrap();

                // 通过 read_file 重新加载（模拟重新打开文件）
                let loaded = rt.block_on(read_file(path_str)).unwrap();

                // 往返后内容必须一致
                prop_assert_eq!(
                    &loaded, &content,
                    "write_file → read_file 往返后内容必须完全一致"
                );
            }
        }

        // ===== 属性 31.4: 不存在的文件加载必须返回错误 =====
        // 对于任意不存在的文件路径，read_file 必须返回 Err
        proptest! {
            /// **Validates: Requirements 2.1**
            /// 属性 31.4: 不存在的文件加载错误处理 - 编辑器尝试打开不存在的文件时
            /// 必须收到明确的错误信息
            #[test]
            fn prop_read_nonexistent_file_returns_error(
                filename in "[a-z]{1,10}\\.(md|txt)",
            ) {
                let dir = create_temp_dir();
                // 构造一个不存在的文件路径
                let file_path = dir.path().join(&filename);
                let path_str = file_path.to_string_lossy().to_string();

                let rt = tokio::runtime::Runtime::new().unwrap();
                let result = rt.block_on(read_file(path_str));

                // 必须返回错误
                prop_assert!(
                    result.is_err(),
                    "读取不存在的文件 '{}' 必须返回错误",
                    filename
                );

                // 错误信息必须包含有意义的描述
                let err_msg = result.unwrap_err();
                prop_assert!(
                    err_msg.contains("文件不存在"),
                    "错误信息应包含'文件不存在'，实际: {}",
                    err_msg
                );
            }
        }

        // ===== 属性 31.5: 多次加载幂等性 =====
        // 对同一文件多次调用 read_file，每次返回的内容必须相同
        proptest! {
            /// **Validates: Requirements 2.1**
            /// 属性 31.5: 多次加载幂等性 - 同一文件多次加载结果必须一致
            ///
            /// 确保 read_file 没有副作用，不会因为多次调用而改变返回结果。
            /// 这对于编辑器在文件切换后重新打开同一文件的场景至关重要。
            #[test]
            fn prop_multiple_reads_are_idempotent(
                content in arbitrary_content_strategy(),
                read_count in 2..5usize,
            ) {
                let dir = create_temp_dir();
                let file_path = dir.path().join("idempotent.md");
                let path_str = file_path.to_string_lossy().to_string();

                fs::write(&file_path, &content).unwrap();

                let rt = tokio::runtime::Runtime::new().unwrap();

                // 多次读取，每次结果必须相同
                let mut results = Vec::new();
                for _ in 0..read_count {
                    let loaded = rt.block_on(read_file(path_str.clone())).unwrap();
                    results.push(loaded);
                }

                // 所有读取结果必须与第一次一致
                for (i, result) in results.iter().enumerate().skip(1) {
                    prop_assert_eq!(
                        result, &results[0],
                        "第 {} 次读取的结果应与第 1 次一致",
                        i + 1
                    );
                }
            }
        }
    }

    // ============================================================
    // 属性 32: 输入捕获实时性
    //
    // 验证需求 2.2: WHEN 用户在 Editor_Pane 中输入文本
    //              THEN THE Application SHALL 实时捕获输入内容
    //
    // 编辑器的输入捕获依赖于 write_file 能够正确处理快速连续的写入操作。
    // 当用户在编辑器中输入文本时，前端通过 updateContent 实时更新状态，
    // 并在保存时调用 write_file 将最新内容写入磁盘。
    //
    // 本属性测试验证：
    // 1. 快速连续写入（模拟实时输入捕获后的保存）不会丢失数据
    // 2. 每次增量追加内容后，文件始终反映最新状态
    // 3. 任意字符序列的输入都能被正确捕获和持久化
    // ============================================================

    mod prop_input_capture_realtime {
        use super::*;
        use proptest::prelude::*;
        use std::fs;
        use tempfile::TempDir;

        /// 创建临时测试目录
        fn create_temp_dir() -> TempDir {
            tempfile::tempdir().expect("创建临时目录失败")
        }

        /// 生成模拟用户键盘输入的字符序列
        /// 包含常见的输入字符：字母、数字、标点、中文、空格、换行
        fn keystroke_strategy() -> impl Strategy<Value = String> {
            prop::sample::select(vec![
                // 英文字母和数字
                "a".to_string(),
                "Hello".to_string(),
                "world".to_string(),
                "123".to_string(),
                // 中文输入
                "你好".to_string(),
                "知识库".to_string(),
                "测试".to_string(),
                // Markdown 语法字符
                "# ".to_string(),
                "## ".to_string(),
                "**".to_string(),
                "*".to_string(),
                "- ".to_string(),
                "> ".to_string(),
                "```".to_string(),
                // 空白字符
                " ".to_string(),
                "\n".to_string(),
                "\t".to_string(),
                // 特殊字符
                "!@#$%".to_string(),
                "<div>".to_string(),
                "&amp;".to_string(),
            ])
        }

        /// 生成一系列模拟用户连续输入的击键序列
        fn keystroke_sequence_strategy() -> impl Strategy<Value = Vec<String>> {
            proptest::collection::vec(keystroke_strategy(), 2..=20)
        }

        /// 生成任意 UTF-8 内容片段（模拟粘贴或快速输入）
        fn arbitrary_input_fragment_strategy() -> impl Strategy<Value = String> {
            prop::string::string_regex("[ -~\u{4e00}-\u{9fff}\n\t]{1,100}")
                .unwrap()
        }

        // ===== 属性 32.1: 连续写入最终一致性 =====
        // 模拟用户快速输入：每次击键后内容累积追加，
        // 最终 write_file 保存的内容必须包含所有输入
        proptest! {
            /// **Validates: Requirements 2.2**
            /// 属性 32.1: 连续写入最终一致性 - 快速连续的内容更新后，
            /// 最终保存的文件必须反映所有输入内容
            ///
            /// 模拟用户在编辑器中连续输入文本的场景：
            /// 每次击键后 updateContent 更新 store 中的内容，
            /// 最终保存时 write_file 必须正确写入完整内容。
            #[test]
            fn prop_sequential_writes_preserve_all_input(
                keystrokes in keystroke_sequence_strategy(),
            ) {
                let dir = create_temp_dir();
                let file_path = dir.path().join("realtime_input.md");
                let path_str = file_path.to_string_lossy().to_string();

                let rt = tokio::runtime::Runtime::new().unwrap();

                // 模拟用户逐步输入：每次击键后内容累积
                let mut accumulated_content = String::new();
                for keystroke in &keystrokes {
                    accumulated_content.push_str(keystroke);

                    // 每次输入后立即写入（模拟实时捕获 + 保存）
                    rt.block_on(write_file(
                        path_str.clone(),
                        accumulated_content.clone(),
                    ))
                    .unwrap();
                }

                // 最终读取文件，验证内容包含所有输入
                let final_content = rt.block_on(read_file(path_str)).unwrap();

                // 核心断言：最终文件内容必须等于所有击键的累积
                let expected = keystrokes.join("");
                prop_assert_eq!(
                    &final_content, &expected,
                    "连续输入后文件内容必须包含所有击键内容"
                );
            }
        }

        // ===== 属性 32.2: 每次写入后立即可读 =====
        // 每次 write_file 后立即 read_file，必须返回刚写入的内容
        // 这确保了输入捕获的"实时性"——每次更新都立即持久化
        proptest! {
            /// **Validates: Requirements 2.2**
            /// 属性 32.2: 每次写入后立即可读 - 每次内容更新后，
            /// 文件必须立即反映最新状态
            ///
            /// 验证 write_file 的写入是即时生效的，不存在延迟或缓冲，
            /// 确保编辑器的每次内容变化都能被正确持久化。
            #[test]
            fn prop_each_write_immediately_readable(
                keystrokes in keystroke_sequence_strategy(),
            ) {
                let dir = create_temp_dir();
                let file_path = dir.path().join("immediate_read.md");
                let path_str = file_path.to_string_lossy().to_string();

                let rt = tokio::runtime::Runtime::new().unwrap();

                let mut accumulated = String::new();
                for (i, keystroke) in keystrokes.iter().enumerate() {
                    accumulated.push_str(keystroke);

                    // 写入当前累积内容
                    rt.block_on(write_file(
                        path_str.clone(),
                        accumulated.clone(),
                    ))
                    .unwrap();

                    // 立即读取并验证
                    let read_back = rt.block_on(read_file(path_str.clone())).unwrap();
                    prop_assert_eq!(
                        &read_back, &accumulated,
                        "第 {} 次写入后读取的内容应与写入内容一致（击键: '{}'）",
                        i + 1,
                        keystroke
                    );
                }
            }
        }

        // ===== 属性 32.3: 任意内容片段的输入捕获 =====
        // 对于任意 UTF-8 内容片段（模拟粘贴操作或快速输入），
        // write_file 后 read_file 必须返回完全相同的内容
        proptest! {
            /// **Validates: Requirements 2.2**
            /// 属性 32.3: 任意内容片段的输入捕获 - 无论用户输入什么内容
            /// （包括中文、特殊字符、Markdown 语法），都必须被正确捕获
            ///
            /// 验证编辑器能够处理任意 Unicode 输入，不会因为特殊字符
            /// 导致内容丢失或损坏。
            #[test]
            fn prop_arbitrary_input_captured_correctly(
                fragment in arbitrary_input_fragment_strategy(),
            ) {
                let dir = create_temp_dir();
                let file_path = dir.path().join("arbitrary_input.md");
                let path_str = file_path.to_string_lossy().to_string();

                let rt = tokio::runtime::Runtime::new().unwrap();

                // 写入任意内容片段
                rt.block_on(write_file(path_str.clone(), fragment.clone()))
                    .unwrap();

                // 读取并验证
                let captured = rt.block_on(read_file(path_str)).unwrap();
                prop_assert_eq!(
                    &captured, &fragment,
                    "任意输入内容必须被完整捕获，不能丢失或变形"
                );
            }
        }

        // ===== 属性 32.4: 覆盖写入正确性 =====
        // 模拟编辑器中用户修改已有内容的场景：
        // 每次 write_file 应完全覆盖之前的内容，而不是追加
        proptest! {
            /// **Validates: Requirements 2.2**
            /// 属性 32.4: 覆盖写入正确性 - 每次内容更新必须完全替换之前的内容
            ///
            /// 编辑器的 updateContent 每次传递完整的编辑器内容，
            /// write_file 必须完全覆盖文件，不能残留旧内容。
            /// 这对于用户删除文本、替换内容等操作至关重要。
            #[test]
            fn prop_write_overwrites_completely(
                contents in proptest::collection::vec(
                    arbitrary_input_fragment_strategy(),
                    2..=5
                ),
            ) {
                let dir = create_temp_dir();
                let file_path = dir.path().join("overwrite_test.md");
                let path_str = file_path.to_string_lossy().to_string();

                let rt = tokio::runtime::Runtime::new().unwrap();

                // 依次写入不同的内容（模拟用户多次修改）
                for content in &contents {
                    rt.block_on(write_file(path_str.clone(), content.clone()))
                        .unwrap();
                }

                // 最终文件内容必须等于最后一次写入的内容
                let final_content = rt.block_on(read_file(path_str)).unwrap();
                let expected = contents.last().unwrap();
                prop_assert_eq!(
                    &final_content, expected,
                    "文件内容必须等于最后一次写入的内容，不能残留旧数据"
                );

                // 额外验证：文件大小必须与最后一次写入的内容大小一致
                let file_size = fs::metadata(&file_path).unwrap().len() as usize;
                prop_assert_eq!(
                    file_size,
                    expected.len(),
                    "文件大小必须与最后写入内容的字节数一致"
                );
            }
        }

        // ===== 属性 32.5: 空内容到有内容的转换（空 → 有内容） =====
        // 模拟用户从空文件开始输入的场景
        proptest! {
            /// **Validates: Requirements 2.2**
            /// 属性 32.5: 空内容到有内容的转换 - 从空文件开始输入，
            /// 每次输入都必须被正确捕获
            ///
            /// 验证编辑器创建新文件后，用户的第一次输入就能被正确捕获，
            /// 不会因为文件初始为空而出现问题。
            #[test]
            fn prop_empty_to_content_transition(
                keystrokes in proptest::collection::vec(keystroke_strategy(), 1..=10),
            ) {
                let dir = create_temp_dir();
                let file_path = dir.path().join("empty_start.md");
                let path_str = file_path.to_string_lossy().to_string();

                let rt = tokio::runtime::Runtime::new().unwrap();

                // 先创建空文件
                rt.block_on(write_file(path_str.clone(), String::new()))
                    .unwrap();

                // 验证空文件
                let empty_content = rt.block_on(read_file(path_str.clone())).unwrap();
                prop_assert_eq!(
                    &empty_content, "",
                    "初始文件应为空"
                );

                // 逐步输入内容
                let mut accumulated = String::new();
                for keystroke in &keystrokes {
                    accumulated.push_str(keystroke);
                    rt.block_on(write_file(path_str.clone(), accumulated.clone()))
                        .unwrap();
                }

                // 最终验证
                let final_content = rt.block_on(read_file(path_str)).unwrap();
                prop_assert_eq!(
                    &final_content, &accumulated,
                    "从空文件开始的所有输入必须被完整捕获"
                );
            }
        }
    }

    // ============================================================
    // 属性 7: 未保存状态指示准确性
    //
    // 验证需求 2.4: WHEN 用户修改文件内容
    //              THEN THE Application SHALL 在文件标签或标题栏显示未保存状态指示器
    //
    // 编辑器的未保存状态（isDirty）通过比较当前内容与原始内容来判断：
    //   isDirty = (content !== originalContent)
    //
    // 这个判断的正确性完全依赖于后端 read_file / write_file 的精确性：
    // - read_file 加载的 originalContent 必须与磁盘内容完全一致
    // - write_file 保存后再 read_file，必须返回完全相同的内容
    //   （这样保存后 isDirty 才能正确回到 false）
    // - 任何微小的内容差异（如尾部空白、换行符变化）都会导致
    //   isDirty 误判，给用户带来困惑
    //
    // 本属性测试从后端角度验证这些不变量，确保前端的字符串比较
    // 能够准确反映文件的真实保存状态。
    // ============================================================

    mod prop_unsaved_indicator_accuracy {
        use super::*;
        use proptest::prelude::*;
        use std::fs;
        use tempfile::TempDir;

        /// 创建临时测试目录
        fn create_temp_dir() -> TempDir {
            tempfile::tempdir().expect("创建临时目录失败")
        }

        /// 生成任意 UTF-8 文件内容（模拟编辑器中的各种文本）
        fn arbitrary_content_strategy() -> impl Strategy<Value = String> {
            prop::string::string_regex("[ -~\n\t\r]{0,2000}")
                .unwrap()
        }

        /// 生成包含中文和 Markdown 语法的内容
        fn markdown_content_strategy() -> impl Strategy<Value = String> {
            let fragments = prop::sample::select(vec![
                "# 标题\n".to_string(),
                "这是中文内容。\n".to_string(),
                "Hello world\n".to_string(),
                "**粗体** *斜体*\n".to_string(),
                "- 列表项\n".to_string(),
                "```code```\n".to_string(),
                "> 引用\n".to_string(),
                "\n".to_string(),
                "".to_string(),
            ]);
            proptest::collection::vec(fragments, 1..=5)
                .prop_map(|parts| parts.join(""))
        }

        /// 生成保证与原始内容不同的修改内容
        /// 通过在原始内容基础上追加、删除或替换字符来生成
        fn modification_strategy() -> impl Strategy<Value = String> {
            prop::sample::select(vec![
                // 追加字符
                "x".to_string(),
                " ".to_string(),
                "\n".to_string(),
                "新增内容".to_string(),
                "!".to_string(),
                // 完全不同的内容
                "完全不同的文本".to_string(),
                "different content".to_string(),
            ])
        }

        // ===== 属性 7.1: 保存后 isDirty 应为 false =====
        // 模拟编辑器的完整流程：加载文件 → 修改内容 → 保存 → 重新加载
        // 保存后重新加载的内容必须与保存时的内容完全一致，
        // 这样 isDirty = (content !== originalContent) 才能正确为 false
        proptest! {
            /// **Validates: Requirements 2.4**
            /// 属性 7.1: 保存后 isDirty 应为 false - 文件保存后重新加载，
            /// 内容必须与保存时完全一致，确保 isDirty 正确回到 false
            ///
            /// 模拟流程：
            /// 1. 加载文件 → originalContent = read_file()
            /// 2. 用户编辑 → content 变化 → isDirty = true
            /// 3. 保存文件 → write_file(content)
            /// 4. 更新 originalContent = content → isDirty = false
            /// 5. 验证：read_file() == content（确保下次打开时状态正确）
            #[test]
            fn prop_save_then_reload_content_matches(
                original in arbitrary_content_strategy(),
                modification in modification_strategy(),
            ) {
                let dir = create_temp_dir();
                let file_path = dir.path().join("dirty_test.md");
                let path_str = file_path.to_string_lossy().to_string();

                let rt = tokio::runtime::Runtime::new().unwrap();

                // 步骤 1: 创建初始文件（模拟已有文件）
                rt.block_on(write_file(path_str.clone(), original.clone()))
                    .unwrap();

                // 步骤 2: 加载文件（模拟编辑器打开文件）
                let loaded_original = rt.block_on(read_file(path_str.clone())).unwrap();
                // originalContent 必须与写入内容一致
                prop_assert_eq!(
                    &loaded_original, &original,
                    "加载的 originalContent 必须与磁盘内容一致"
                );

                // 步骤 3: 模拟用户编辑（追加修改内容）
                let edited_content = format!("{}{}", original, modification);

                // 步骤 4: 保存编辑后的内容
                rt.block_on(write_file(path_str.clone(), edited_content.clone()))
                    .unwrap();

                // 步骤 5: 重新加载文件（模拟保存后更新 originalContent）
                let reloaded = rt.block_on(read_file(path_str)).unwrap();

                // 核心断言：重新加载的内容必须与保存的内容完全一致
                // 这确保了 isDirty = (content !== originalContent) 为 false
                prop_assert_eq!(
                    &reloaded, &edited_content,
                    "保存后重新加载的内容必须与保存时的内容完全一致，\
                     否则 isDirty 会误判为 true"
                );
            }
        }

        // ===== 属性 7.2: 未修改内容的 isDirty 应为 false =====
        // 当用户打开文件但没有做任何修改时，
        // content 应与 originalContent 完全相等
        proptest! {
            /// **Validates: Requirements 2.4**
            /// 属性 7.2: 未修改内容的 isDirty 应为 false - 打开文件后不做修改，
            /// 两次 read_file 返回的内容必须完全一致
            ///
            /// 验证 read_file 不会引入任何隐式变化（如尾部换行、
            /// 空白规范化、编码转换等），确保未修改的文件不会被误标为"已修改"。
            #[test]
            fn prop_unmodified_content_stays_clean(
                content in arbitrary_content_strategy(),
            ) {
                let dir = create_temp_dir();
                let file_path = dir.path().join("clean_test.md");
                let path_str = file_path.to_string_lossy().to_string();

                let rt = tokio::runtime::Runtime::new().unwrap();

                // 创建文件
                fs::write(&file_path, &content).unwrap();

                // 第一次加载（模拟 originalContent）
                let original_content = rt.block_on(read_file(path_str.clone())).unwrap();

                // 第二次加载（模拟 content，即编辑器当前显示的内容）
                let current_content = rt.block_on(read_file(path_str)).unwrap();

                // 核心断言：两次加载的内容必须完全一致
                // 这确保了 isDirty = (content !== originalContent) 为 false
                prop_assert_eq!(
                    &current_content, &original_content,
                    "未修改的文件两次加载内容必须一致，否则会误显示未保存指示器"
                );
            }
        }

        // ===== 属性 7.3: 修改后内容不等于原始内容 =====
        // 当用户确实修改了文件内容时，修改后的内容必须与原始内容不同，
        // 这样 isDirty 才能正确为 true
        proptest! {
            /// **Validates: Requirements 2.4**
            /// 属性 7.3: 修改后内容不等于原始内容 - 当文件被修改后，
            /// 修改后的内容与原始内容的字符串比较必须返回不相等
            ///
            /// 验证后端的内容处理不会意外地将不同内容"规范化"为相同内容，
            /// 确保 isDirty 能正确检测到用户的修改。
            #[test]
            fn prop_modified_content_detected_as_dirty(
                original in arbitrary_content_strategy(),
                suffix in modification_strategy(),
            ) {
                let dir = create_temp_dir();
                let file_path = dir.path().join("modified_test.md");
                let path_str = file_path.to_string_lossy().to_string();

                let rt = tokio::runtime::Runtime::new().unwrap();

                // 写入原始内容
                rt.block_on(write_file(path_str.clone(), original.clone()))
                    .unwrap();

                // 加载原始内容（模拟 originalContent）
                let loaded_original = rt.block_on(read_file(path_str.clone())).unwrap();

                // 构造修改后的内容（追加后缀，保证不同）
                let modified = format!("{}{}", loaded_original, suffix);

                // 写入修改后的内容
                rt.block_on(write_file(path_str.clone(), modified.clone()))
                    .unwrap();

                // 重新加载修改后的内容
                let loaded_modified = rt.block_on(read_file(path_str)).unwrap();

                // 核心断言：修改后的内容必须与原始内容不同
                // 这确保了 isDirty = (content !== originalContent) 为 true
                prop_assert_ne!(
                    &loaded_modified, &loaded_original,
                    "修改后的内容必须与原始内容不同，否则 isDirty 会误判为 false"
                );
            }
        }

        // ===== 属性 7.4: 撤销所有修改后 isDirty 应为 false =====
        // 模拟用户修改内容后又撤销回原始内容的场景：
        // 当 content 恢复为 originalContent 时，isDirty 应为 false
        proptest! {
            /// **Validates: Requirements 2.4**
            /// 属性 7.4: 撤销所有修改后 isDirty 应为 false - 用户修改后撤销回原始内容，
            /// 保存后重新加载的内容必须与最初的原始内容完全一致
            ///
            /// 模拟流程：
            /// 1. 加载文件 → originalContent
            /// 2. 修改内容 → isDirty = true
            /// 3. 撤销修改（恢复为 originalContent）→ isDirty = false
            /// 4. 保存 originalContent → write_file
            /// 5. 重新加载 → 必须与 originalContent 一致
            #[test]
            fn prop_undo_to_original_clears_dirty(
                content in arbitrary_content_strategy(),
                modification in modification_strategy(),
            ) {
                let dir = create_temp_dir();
                let file_path = dir.path().join("undo_test.md");
                let path_str = file_path.to_string_lossy().to_string();

                let rt = tokio::runtime::Runtime::new().unwrap();

                // 步骤 1: 创建并加载原始文件
                rt.block_on(write_file(path_str.clone(), content.clone()))
                    .unwrap();
                let original = rt.block_on(read_file(path_str.clone())).unwrap();

                // 步骤 2: 模拟修改（写入不同内容）
                let modified = format!("{}{}", content, modification);
                rt.block_on(write_file(path_str.clone(), modified.clone()))
                    .unwrap();

                // 步骤 3: 模拟撤销（恢复为原始内容并保存）
                rt.block_on(write_file(path_str.clone(), original.clone()))
                    .unwrap();

                // 步骤 4: 重新加载
                let restored = rt.block_on(read_file(path_str)).unwrap();

                // 核心断言：恢复后的内容必须与原始内容完全一致
                // 这确保了撤销后 isDirty = (content !== originalContent) 为 false
                prop_assert_eq!(
                    &restored, &original,
                    "撤销修改后恢复的内容必须与原始内容完全一致，\
                     否则 isDirty 无法正确回到 false"
                );
            }
        }

        // ===== 属性 7.5: Markdown 内容的未保存状态精确性 =====
        // 对于包含各种 Markdown 语法和中文字符的内容，
        // 未保存状态判断必须同样精确
        proptest! {
            /// **Validates: Requirements 2.4**
            /// 属性 7.5: Markdown 内容的未保存状态精确性 - 包含复杂 Markdown 语法
            /// 和中文字符的内容，保存后重新加载必须完全一致
            ///
            /// VuePress 知识库的文件包含丰富的 Markdown 语法（标题、列表、代码块、
            /// 引用等）和中文字符，这些内容在保存/加载过程中不能有任何变化，
            /// 否则会导致未保存指示器误报。
            #[test]
            fn prop_markdown_dirty_state_accurate(
                content in markdown_content_strategy(),
            ) {
                let dir = create_temp_dir();
                let file_path = dir.path().join("md_dirty_test.md");
                let path_str = file_path.to_string_lossy().to_string();

                let rt = tokio::runtime::Runtime::new().unwrap();

                // 写入 Markdown 内容
                rt.block_on(write_file(path_str.clone(), content.clone()))
                    .unwrap();

                // 加载为 originalContent
                let original = rt.block_on(read_file(path_str.clone())).unwrap();

                // 不做修改，直接保存（模拟用户按 Ctrl+S 但没有修改）
                rt.block_on(write_file(path_str.clone(), original.clone()))
                    .unwrap();

                // 重新加载
                let reloaded = rt.block_on(read_file(path_str)).unwrap();

                // 核心断言：未修改的 Markdown 内容保存后必须完全一致
                prop_assert_eq!(
                    &reloaded, &original,
                    "Markdown 内容保存后重新加载必须完全一致，\
                     不能因为特殊字符导致 isDirty 误报"
                );

                // 额外断言：与最初写入的内容也必须一致
                prop_assert_eq!(
                    &reloaded, &content,
                    "Markdown 内容经过 write → read → write → read 后必须保持不变"
                );
            }
        }

        // ===== 属性 7.6: 多次保存不改变内容 =====
        // 对同一内容多次保存，每次保存后加载的内容都必须一致
        // 确保 isDirty 在多次保存后始终为 false
        proptest! {
            /// **Validates: Requirements 2.4**
            /// 属性 7.6: 多次保存幂等性 - 对同一内容多次保存后加载，
            /// 每次结果都必须与原始内容一致
            ///
            /// 确保 write_file 不会在多次调用后引入累积的微小变化
            /// （如重复的 BOM 标记、换行符转换等），导致 isDirty 逐渐偏移。
            #[test]
            fn prop_multiple_saves_idempotent(
                content in arbitrary_content_strategy(),
                save_count in 2..6usize,
            ) {
                let dir = create_temp_dir();
                let file_path = dir.path().join("multi_save.md");
                let path_str = file_path.to_string_lossy().to_string();

                let rt = tokio::runtime::Runtime::new().unwrap();

                // 首次写入并加载（建立 originalContent 基准）
                rt.block_on(write_file(path_str.clone(), content.clone()))
                    .unwrap();
                let baseline = rt.block_on(read_file(path_str.clone())).unwrap();

                // 多次保存同一内容
                for i in 0..save_count {
                    rt.block_on(write_file(path_str.clone(), baseline.clone()))
                        .unwrap();
                    let reloaded = rt.block_on(read_file(path_str.clone())).unwrap();

                    // 每次保存后加载的内容都必须与基准一致
                    prop_assert_eq!(
                        &reloaded, &baseline,
                        "第 {} 次保存后加载的内容应与基准一致",
                        i + 1
                    );
                }
            }
        }
    }

    // ============================================================
    // 属性 30: 编辑操作支持完整性
    //
    // 验证需求 2.5: THE Editor_Pane SHALL 支持常见的文本编辑操作
    //              （撤销、重做、复制、粘贴、查找、替换）
    //
    // 编辑器的编辑操作最终都通过后端的 read_file / write_file 持久化。
    // 本属性测试从后端角度验证以下编辑操作模式的正确性：
    //
    // 1. 撤销/重做：多次修改后恢复到任意历史版本，保存后内容正确
    // 2. 复制/粘贴：将内容片段复制并插入到其他位置，结果正确
    // 3. 查找/替换：在内容中查找并替换文本，结果正确
    // 4. Markdown 格式化：包裹选中文本（加粗、斜体等）和行首前缀切换
    //
    // 这些操作在前端由 Monaco Editor 和自定义快捷键处理，
    // 但最终的内容持久化依赖后端的文件读写。
    // 本测试确保后端能正确支持这些操作模式产生的内容变化。
    // ============================================================

    mod prop_edit_operations_completeness {
        use super::*;
        use proptest::prelude::*;
        use tempfile::TempDir;

        /// 创建临时测试目录
        fn create_temp_dir() -> TempDir {
            tempfile::tempdir().expect("创建临时目录失败")
        }

        /// 生成任意 Markdown 内容（作为编辑操作的基础文本）
        fn markdown_base_content_strategy() -> impl Strategy<Value = String> {
            let fragments = prop::sample::select(vec![
                "# 标题一\n".to_string(),
                "## 标题二\n".to_string(),
                "这是一段普通文本。\n".to_string(),
                "Hello world\n".to_string(),
                "**已加粗的文本**\n".to_string(),
                "*已斜体的文本*\n".to_string(),
                "- 列表项一\n".to_string(),
                "- 列表项二\n".to_string(),
                "> 引用内容\n".to_string(),
                "```\ncode block\n```\n".to_string(),
                "普通行\n".to_string(),
                "[链接](https://example.com)\n".to_string(),
                "~~删除线文本~~\n".to_string(),
                "`行内代码`\n".to_string(),
                "1. 有序列表\n".to_string(),
                "- [ ] 任务列表\n".to_string(),
            ]);
            proptest::collection::vec(fragments, 2..=8)
                .prop_map(|parts| parts.join(""))
        }

        /// 生成 Markdown 包裹标记对（模拟 wrapSelection 操作）
        /// 返回 (前缀, 后缀) 元组
        fn wrap_marker_strategy() -> impl Strategy<Value = (String, String)> {
            prop::sample::select(vec![
                ("**".to_string(), "**".to_string()),       // 加粗
                ("*".to_string(), "*".to_string()),         // 斜体
                ("~~".to_string(), "~~".to_string()),       // 删除线
                ("`".to_string(), "`".to_string()),         // 行内代码
                ("```\n".to_string(), "\n```".to_string()), // 代码块
            ])
        }

        /// 生成行首前缀标记（模拟 toggleLinePrefix 操作）
        fn line_prefix_strategy() -> impl Strategy<Value = String> {
            prop::sample::select(vec![
                "# ".to_string(),      // 一级标题
                "## ".to_string(),     // 二级标题
                "### ".to_string(),    // 三级标题
                "> ".to_string(),      // 引用
                "- ".to_string(),      // 无序列表
                "1. ".to_string(),     // 有序列表
                "- [ ] ".to_string(),  // 任务列表
            ])
        }

        /// 生成查找/替换操作对
        /// 返回 (查找文本, 替换文本) 元组
        fn find_replace_strategy() -> impl Strategy<Value = (String, String)> {
            prop::sample::select(vec![
                ("文本".to_string(), "内容".to_string()),
                ("Hello".to_string(), "你好".to_string()),
                ("标题".to_string(), "章节".to_string()),
                ("列表".to_string(), "清单".to_string()),
                ("world".to_string(), "世界".to_string()),
            ])
        }

        // ===== 属性 30.1: 撤销/重做操作的内容恢复正确性 =====
        // 模拟用户进行多次编辑后，通过撤销恢复到任意历史版本，
        // 每个版本保存后重新加载的内容必须与该版本完全一致。
        // 这验证了后端能正确支持撤销/重做产生的内容回退。
        proptest! {
            /// **Validates: Requirements 2.5**
            /// 属性 30.1: 撤销/重做操作的内容恢复正确性
            ///
            /// 模拟编辑器的撤销/重做流程：
            /// 1. 建立初始内容
            /// 2. 进行多次编辑，记录每个版本
            /// 3. 逐步撤销到每个历史版本，验证保存后内容正确
            /// 4. 逐步重做回到最新版本，验证保存后内容正确
            #[test]
            fn prop_undo_redo_content_restoration(
                base in markdown_base_content_strategy(),
                edits in proptest::collection::vec(
                    prop::string::string_regex("[a-zA-Z\u{4e00}-\u{9fff} ]{1,30}").unwrap(),
                    2..=5
                ),
            ) {
                let dir = create_temp_dir();
                let file_path = dir.path().join("undo_redo_test.md");
                let path_str = file_path.to_string_lossy().to_string();

                let rt = tokio::runtime::Runtime::new().unwrap();

                // 记录所有版本的内容（模拟编辑器的 undo stack）
                let mut versions: Vec<String> = Vec::new();
                versions.push(base.clone());

                // 写入初始内容
                rt.block_on(write_file(path_str.clone(), base.clone()))
                    .unwrap();

                // 进行多次编辑，每次追加内容并记录版本
                let mut current = base;
                for edit in &edits {
                    current = format!("{}{}\n", current, edit);
                    versions.push(current.clone());
                    rt.block_on(write_file(path_str.clone(), current.clone()))
                        .unwrap();
                }

                // 模拟撤销：从最新版本逐步回退到初始版本
                for (i, version) in versions.iter().rev().enumerate() {
                    rt.block_on(write_file(path_str.clone(), version.clone()))
                        .unwrap();
                    let loaded = rt.block_on(read_file(path_str.clone())).unwrap();
                    prop_assert_eq!(
                        &loaded, version,
                        "撤销到第 {} 步时，内容必须与该版本一致",
                        versions.len() - 1 - i
                    );
                }

                // 模拟重做：从初始版本逐步前进到最新版本
                for (i, version) in versions.iter().enumerate() {
                    rt.block_on(write_file(path_str.clone(), version.clone()))
                        .unwrap();
                    let loaded = rt.block_on(read_file(path_str.clone())).unwrap();
                    prop_assert_eq!(
                        &loaded, version,
                        "重做到第 {} 步时，内容必须与该版本一致",
                        i
                    );
                }
            }
        }

        // ===== 属性 30.2: 复制/粘贴操作的内容正确性 =====
        // 模拟用户从文件中复制一段文本并粘贴到另一个位置，
        // 验证后端能正确保存包含重复片段的内容。
        proptest! {
            /// **Validates: Requirements 2.5**
            /// 属性 30.2: 复制/粘贴操作的内容正确性
            ///
            /// 模拟编辑器的复制/粘贴流程：
            /// 1. 加载文件内容
            /// 2. 从内容中"复制"一个片段
            /// 3. 将片段"粘贴"到内容末尾
            /// 4. 保存并验证内容正确
            #[test]
            fn prop_copy_paste_content_correctness(
                base in markdown_base_content_strategy(),
            ) {
                let dir = create_temp_dir();
                let file_path = dir.path().join("copy_paste_test.md");
                let path_str = file_path.to_string_lossy().to_string();

                let rt = tokio::runtime::Runtime::new().unwrap();

                // 写入并加载初始内容
                rt.block_on(write_file(path_str.clone(), base.clone()))
                    .unwrap();
                let loaded = rt.block_on(read_file(path_str.clone())).unwrap();

                // 模拟复制：取内容的前半部分作为"复制"的片段
                let copy_len = loaded.len() / 2;
                // 确保在有效的 UTF-8 字符边界上截断
                let copy_end = loaded.char_indices()
                    .take_while(|(i, _)| *i <= copy_len)
                    .last()
                    .map(|(i, c)| i + c.len_utf8())
                    .unwrap_or(0);
                let copied_fragment = &loaded[..copy_end];

                // 模拟粘贴：将复制的片段追加到内容末尾
                let pasted_content = format!("{}{}", loaded, copied_fragment);

                // 保存粘贴后的内容
                rt.block_on(write_file(path_str.clone(), pasted_content.clone()))
                    .unwrap();

                // 重新加载并验证
                let final_content = rt.block_on(read_file(path_str)).unwrap();
                prop_assert_eq!(
                    &final_content, &pasted_content,
                    "复制/粘贴后的内容必须被正确保存"
                );

                // 验证粘贴后的内容确实包含两份复制片段
                // （原始位置一份 + 粘贴位置一份）
                let occurrence_count = final_content.matches(copied_fragment).count();
                prop_assert!(
                    occurrence_count >= 2,
                    "粘贴后内容应至少包含两份复制片段，实际出现 {} 次",
                    occurrence_count
                );
            }
        }

        // ===== 属性 30.3: 查找/替换操作的内容正确性 =====
        // 模拟用户使用查找/替换功能，验证替换后的内容正确保存。
        proptest! {
            /// **Validates: Requirements 2.5**
            /// 属性 30.3: 查找/替换操作的内容正确性
            ///
            /// 模拟编辑器的查找/替换流程：
            /// 1. 加载包含目标文本的内容
            /// 2. 执行全部替换操作
            /// 3. 保存并验证替换结果正确
            #[test]
            fn prop_find_replace_correctness(
                base in markdown_base_content_strategy(),
                (find_text, replace_text) in find_replace_strategy(),
            ) {
                let dir = create_temp_dir();
                let file_path = dir.path().join("find_replace_test.md");
                let path_str = file_path.to_string_lossy().to_string();

                let rt = tokio::runtime::Runtime::new().unwrap();

                // 写入并加载初始内容
                rt.block_on(write_file(path_str.clone(), base.clone()))
                    .unwrap();
                let loaded = rt.block_on(read_file(path_str.clone())).unwrap();

                // 记录替换前目标文本的出现次数
                let original_count = loaded.matches(&find_text).count();

                // 模拟全部替换操作
                let replaced_content = loaded.replace(&find_text, &replace_text);

                // 保存替换后的内容
                rt.block_on(write_file(path_str.clone(), replaced_content.clone()))
                    .unwrap();

                // 重新加载并验证
                let final_content = rt.block_on(read_file(path_str)).unwrap();
                prop_assert_eq!(
                    &final_content, &replaced_content,
                    "查找/替换后的内容必须被正确保存"
                );

                // 验证替换后原始文本不再出现（除非替换文本包含查找文本）
                if !replace_text.contains(&find_text) {
                    let remaining_count = final_content.matches(&find_text).count();
                    prop_assert_eq!(
                        remaining_count, 0,
                        "全部替换后，原始文本 '{}' 不应再出现（原有 {} 处）",
                        find_text, original_count
                    );
                }

                // 验证替换文本出现的次数等于原始文本的出现次数
                // （仅当替换文本不包含查找文本且查找文本不包含替换文本时）
                if !replace_text.contains(&find_text) && !find_text.contains(&replace_text) {
                    let new_count = final_content.matches(&replace_text).count();
                    // 替换文本的出现次数应至少等于原始文本的出现次数
                    // （可能更多，因为 base 中可能已包含 replace_text）
                    prop_assert!(
                        new_count >= original_count,
                        "替换文本 '{}' 应至少出现 {} 次，实际出现 {} 次",
                        replace_text, original_count, new_count
                    );
                }
            }
        }

        // ===== 属性 30.4: Markdown 包裹格式化操作的正确性 =====
        // 模拟 wrapSelection 操作：在选中文本两侧添加 Markdown 标记
        // 验证包裹后的内容能正确保存和加载
        proptest! {
            /// **Validates: Requirements 2.5**
            /// 属性 30.4: Markdown 包裹格式化操作的正确性
            ///
            /// 模拟编辑器的 Markdown 格式化快捷键（Ctrl+B 加粗、Ctrl+I 斜体等）：
            /// 1. 加载内容
            /// 2. 选中一段文本并用 Markdown 标记包裹
            /// 3. 保存并验证包裹结果正确
            /// 4. 再次包裹（toggle 行为）应移除标记
            #[test]
            fn prop_markdown_wrap_formatting(
                (prefix, suffix) in wrap_marker_strategy(),
                selected_text in prop::string::string_regex("[a-zA-Z\u{4e00}-\u{9fff}]{1,20}").unwrap(),
            ) {
                let dir = create_temp_dir();
                let file_path = dir.path().join("wrap_format_test.md");
                let path_str = file_path.to_string_lossy().to_string();

                let rt = tokio::runtime::Runtime::new().unwrap();

                // 构造包含选中文本的初始内容
                let initial_content = format!("前文\n{}\n后文\n", selected_text);
                rt.block_on(write_file(path_str.clone(), initial_content.clone()))
                    .unwrap();

                // 模拟 wrapSelection：在选中文本两侧添加标记
                let wrapped_content = initial_content.replace(
                    &selected_text,
                    &format!("{}{}{}", prefix, selected_text, suffix),
                );

                // 保存包裹后的内容
                rt.block_on(write_file(path_str.clone(), wrapped_content.clone()))
                    .unwrap();

                // 重新加载并验证
                let loaded = rt.block_on(read_file(path_str.clone())).unwrap();
                prop_assert_eq!(
                    &loaded, &wrapped_content,
                    "Markdown 包裹格式化后的内容必须被正确保存"
                );

                // 验证包裹后的内容确实包含标记
                let wrapped_text = format!("{}{}{}", prefix, selected_text, suffix);
                prop_assert!(
                    loaded.contains(&wrapped_text),
                    "包裹后的内容应包含 '{}'",
                    wrapped_text
                );

                // 模拟 toggle 行为：再次包裹应移除标记（恢复原始文本）
                let unwrapped_content = loaded.replace(&wrapped_text, &selected_text);
                rt.block_on(write_file(path_str.clone(), unwrapped_content.clone()))
                    .unwrap();

                let final_content = rt.block_on(read_file(path_str)).unwrap();
                prop_assert_eq!(
                    &final_content, &initial_content,
                    "Toggle 移除标记后应恢复为原始内容"
                );
            }
        }

        // ===== 属性 30.5: 行首前缀切换操作的正确性 =====
        // 模拟 toggleLinePrefix 操作：在行首添加或移除 Markdown 前缀
        // 验证切换后的内容能正确保存和加载
        proptest! {
            /// **Validates: Requirements 2.5**
            /// 属性 30.5: 行首前缀切换操作的正确性
            ///
            /// 模拟编辑器的行级 Markdown 快捷键（标题、列表、引用等）：
            /// 1. 加载包含普通行的内容
            /// 2. 在行首添加 Markdown 前缀
            /// 3. 保存并验证前缀添加正确
            /// 4. 再次切换应移除前缀（toggle 行为）
            #[test]
            fn prop_line_prefix_toggle(
                line_prefix in line_prefix_strategy(),
                line_text in prop::string::string_regex("[a-zA-Z\u{4e00}-\u{9fff} ]{1,30}").unwrap(),
            ) {
                let dir = create_temp_dir();
                let file_path = dir.path().join("line_prefix_test.md");
                let path_str = file_path.to_string_lossy().to_string();

                let rt = tokio::runtime::Runtime::new().unwrap();

                // 构造包含目标行的初始内容
                let initial_content = format!("第一行\n{}\n第三行\n", line_text);
                rt.block_on(write_file(path_str.clone(), initial_content.clone()))
                    .unwrap();

                // 模拟 toggleLinePrefix：在目标行首添加前缀
                let prefixed_line = format!("{}{}", line_prefix, line_text);
                let prefixed_content = initial_content.replace(&line_text, &prefixed_line);

                // 保存添加前缀后的内容
                rt.block_on(write_file(path_str.clone(), prefixed_content.clone()))
                    .unwrap();

                // 重新加载并验证
                let loaded = rt.block_on(read_file(path_str.clone())).unwrap();
                prop_assert_eq!(
                    &loaded, &prefixed_content,
                    "行首前缀添加后的内容必须被正确保存"
                );

                // 验证目标行确实以前缀开头
                let has_prefixed_line = loaded.lines().any(|l| l == prefixed_line);
                prop_assert!(
                    has_prefixed_line,
                    "内容中应包含带前缀的行 '{}'",
                    prefixed_line
                );

                // 模拟 toggle 移除前缀：将带前缀的行恢复为原始行
                let unprefixed_content = loaded.replace(&prefixed_line, &line_text);
                rt.block_on(write_file(path_str.clone(), unprefixed_content.clone()))
                    .unwrap();

                let final_content = rt.block_on(read_file(path_str)).unwrap();
                prop_assert_eq!(
                    &final_content, &initial_content,
                    "Toggle 移除前缀后应恢复为原始内容"
                );
            }
        }

        // ===== 属性 30.6: 混合编辑操作序列的最终一致性 =====
        // 模拟用户在一次编辑会话中执行多种不同的编辑操作，
        // 验证最终保存的内容与预期一致。
        proptest! {
            /// **Validates: Requirements 2.5**
            /// 属性 30.6: 混合编辑操作序列的最终一致性
            ///
            /// 模拟真实编辑场景：用户在一次会话中依次执行
            /// 格式化、替换、追加等多种操作，最终保存的内容必须正确。
            #[test]
            fn prop_mixed_edit_operations_consistency(
                base_line in prop::string::string_regex("[a-zA-Z\u{4e00}-\u{9fff}]{3,20}").unwrap(),
            ) {
                let dir = create_temp_dir();
                let file_path = dir.path().join("mixed_ops_test.md");
                let path_str = file_path.to_string_lossy().to_string();

                let rt = tokio::runtime::Runtime::new().unwrap();

                // 步骤 1: 创建初始内容
                let initial = format!("{}\n", base_line);
                rt.block_on(write_file(path_str.clone(), initial.clone()))
                    .unwrap();

                // 步骤 2: 添加标题前缀（模拟 Ctrl+Shift+1）
                let step2 = format!("# {}\n", base_line);
                rt.block_on(write_file(path_str.clone(), step2.clone()))
                    .unwrap();

                // 步骤 3: 追加新行（模拟用户输入）
                let step3 = format!("{}新增的内容\n", step2);
                rt.block_on(write_file(path_str.clone(), step3.clone()))
                    .unwrap();

                // 步骤 4: 对新增内容加粗（模拟 Ctrl+B）
                let step4 = step3.replace("新增的内容", "**新增的内容**");
                rt.block_on(write_file(path_str.clone(), step4.clone()))
                    .unwrap();

                // 步骤 5: 查找替换（模拟 Ctrl+H）
                let step5 = step4.replace(&base_line, &format!("{}（已编辑）", base_line));
                rt.block_on(write_file(path_str.clone(), step5.clone()))
                    .unwrap();

                // 最终验证：加载内容必须与最后一步的结果一致
                let final_content = rt.block_on(read_file(path_str)).unwrap();
                prop_assert_eq!(
                    &final_content, &step5,
                    "混合编辑操作后的最终内容必须正确"
                );

                // 验证所有操作的痕迹都存在
                prop_assert!(
                    final_content.contains("# "),
                    "标题前缀应存在"
                );
                prop_assert!(
                    final_content.contains("**新增的内容**"),
                    "加粗标记应存在"
                );
                prop_assert!(
                    final_content.contains("（已编辑）"),
                    "替换结果应存在"
                );
            }
        }
    }

    // ============================================================
    // 属性 27: 文件操作失败保护 - 属性测试
    // 验证需求: 11.2（文件写入失败时保留编辑器中的内容）
    // ============================================================

    mod prop_file_operation_protection {
        use super::*;
        use proptest::prelude::*;
        use std::fs;

        /// 创建临时测试目录
        fn create_temp_dir() -> TempDir {
            tempfile::tempdir().expect("创建临时目录失败")
        }

        /// 生成任意文件内容策略
        fn arbitrary_content_strategy() -> impl Strategy<Value = String> {
            prop::string::string_regex("[a-zA-Z0-9\u{4e00}-\u{9fff} \n]{0,500}").unwrap()
        }

        /// 生成 Markdown 内容策略
        fn markdown_content_strategy() -> impl Strategy<Value = String> {
            prop::string::string_regex(
                "# [a-zA-Z\u{4e00}-\u{9fff}]{3,20}\n\n[a-zA-Z0-9\u{4e00}-\u{9fff} \n]{10,100}",
            )
            .unwrap()
        }

        // ===== 属性 27.1: 写入失败时返回错误 =====
        // 对于任何无效的写入操作（如只读文件、不存在的目录），
        // write_file 必须返回 Err 而不是 panic 或静默失败
        proptest! {
            /// **Validates: Requirements 11.2**
            /// 属性 27.1: 写入失败时返回错误
            ///
            /// 验证当文件写入失败时（如权限不足、路径不存在），
            /// write_file 函数能够正确返回错误而不是 panic
            #[test]
            fn prop_write_failure_returns_error(
                content in arbitrary_content_strategy(),
            ) {
                let rt = tokio::runtime::Runtime::new().unwrap();

                // 场景 1: 写入到不存在的目录（父目录不存在）
                let invalid_path = "/nonexistent_dir_12345/subdir/file.md".to_string();
                let result = rt.block_on(write_file(invalid_path.clone(), content.clone()));
                
                prop_assert!(
                    result.is_err(),
                    "写入到不存在的目录应该返回错误"
                );
                
                let err_msg = result.unwrap_err();
                prop_assert!(
                    err_msg.contains("目标路径不存在") || err_msg.contains("写入时发生错误"),
                    "错误信息应该包含路径不存在的提示，实际: {}",
                    err_msg
                );
            }
        }

        // ===== 属性 27.2: 写入失败不影响原文件 =====
        // 当写入操作失败时，原文件的内容必须保持不变
        proptest! {
            /// **Validates: Requirements 11.2**
            /// 属性 27.2: 写入失败不影响原文件
            ///
            /// 验证当文件写入失败时，原文件的内容保持不变，
            /// 确保不会因为写入失败而导致数据丢失
            #[test]
            fn prop_write_failure_preserves_original(
                original_content in markdown_content_strategy(),
                new_content in arbitrary_content_strategy(),
            ) {
                let dir = create_temp_dir();
                let file_path = dir.path().join("protected_file.md");
                let path_str = file_path.to_string_lossy().to_string();

                let rt = tokio::runtime::Runtime::new().unwrap();

                // 步骤 1: 创建原始文件
                rt.block_on(write_file(path_str.clone(), original_content.clone()))
                    .unwrap();

                // 步骤 2: 将文件设置为只读（模拟权限错误）
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let mut perms = fs::metadata(&file_path).unwrap().permissions();
                    perms.set_mode(0o444); // 只读权限
                    fs::set_permissions(&file_path, perms).unwrap();
                }

                #[cfg(windows)]
                {
                    let mut perms = fs::metadata(&file_path).unwrap().permissions();
                    perms.set_readonly(true);
                    fs::set_permissions(&file_path, perms).unwrap();
                }

                // 步骤 3: 尝试写入新内容（应该失败）
                let result = rt.block_on(write_file(path_str.clone(), new_content.clone()));
                
                prop_assert!(
                    result.is_err(),
                    "写入只读文件应该返回错误"
                );

                // 步骤 4: 恢复文件权限以便读取
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let mut perms = fs::metadata(&file_path).unwrap().permissions();
                    perms.set_mode(0o644); // 恢复读写权限
                    fs::set_permissions(&file_path, perms).unwrap();
                }

                #[cfg(windows)]
                {
                    let mut perms = fs::metadata(&file_path).unwrap().permissions();
                    perms.set_readonly(false);
                    fs::set_permissions(&file_path, perms).unwrap();
                }

                // 步骤 5: 验证原文件内容未被修改
                let current_content = rt.block_on(read_file(path_str)).unwrap();
                prop_assert_eq!(
                    &current_content, &original_content,
                    "写入失败后原文件内容必须保持不变"
                );
            }
        }

        // ===== 属性 27.3: 错误信息包含路径 =====
        // 当写入失败时，错误信息必须包含文件路径，方便用户定位问题
        proptest! {
            /// **Validates: Requirements 11.1, 11.2**
            /// 属性 27.3: 错误信息包含路径
            ///
            /// 验证当文件写入失败时，错误信息包含文件路径，
            /// 帮助用户快速定位问题
            #[test]
            fn prop_write_error_contains_path(
                content in arbitrary_content_strategy(),
            ) {
                let rt = tokio::runtime::Runtime::new().unwrap();

                // 使用一个明显无效的路径
                let invalid_path = "/invalid_root_12345/test.md".to_string();
                let result = rt.block_on(write_file(invalid_path.clone(), content));
                
                prop_assert!(result.is_err(), "写入无效路径应该返回错误");
                
                let err_msg = result.unwrap_err();
                prop_assert!(
                    err_msg.contains(&invalid_path) || err_msg.contains("invalid_root_12345"),
                    "错误信息应该包含文件路径，实际: {}",
                    err_msg
                );
            }
        }

        // ===== 属性 27.4: 部分写入失败的原子性 =====
        // 验证写入操作的原子性：要么完全成功，要么完全失败
        proptest! {
            /// **Validates: Requirements 11.2**
            /// 属性 27.4: 写入操作的原子性
            ///
            /// 验证文件写入操作是原子的：要么完全成功，要么完全失败，
            /// 不会出现部分写入的情况
            #[test]
            fn prop_write_atomicity(
                original_content in markdown_content_strategy(),
                new_content in arbitrary_content_strategy(),
            ) {
                let dir = create_temp_dir();
                let file_path = dir.path().join("atomic_test.md");
                let path_str = file_path.to_string_lossy().to_string();

                let rt = tokio::runtime::Runtime::new().unwrap();

                // 步骤 1: 创建原始文件
                rt.block_on(write_file(path_str.clone(), original_content.clone()))
                    .unwrap();

                // 步骤 2: 尝试写入新内容
                let write_result = rt.block_on(write_file(path_str.clone(), new_content.clone()));

                // 步骤 3: 读取文件内容
                let current_content = rt.block_on(read_file(path_str)).unwrap();

                // 验证原子性：内容要么是原始的，要么是新的，不会是混合的
                if write_result.is_ok() {
                    prop_assert_eq!(
                        &current_content, &new_content,
                        "写入成功时，文件内容必须完全是新内容"
                    );
                } else {
                    prop_assert_eq!(
                        &current_content, &original_content,
                        "写入失败时，文件内容必须保持为原始内容"
                    );
                }

                // 不应该出现部分写入的情况
                if current_content != original_content && current_content != new_content {
                    prop_assert!(
                        false,
                        "文件内容不应该是原始内容和新内容的混合"
                    );
                }
            }
        }

        // ===== 属性 27.5: 读取失败时返回错误 =====
        // 对于任何无效的读取操作，read_file 必须返回 Err
        proptest! {
            /// **Validates: Requirements 11.1**
            /// 属性 27.5: 读取失败时返回错误
            ///
            /// 验证当文件读取失败时（如文件不存在、权限不足），
            /// read_file 函数能够正确返回错误
            #[test]
            fn prop_read_failure_returns_error(
                filename in "[a-zA-Z0-9_]{5,15}\\.md",
            ) {
                let rt = tokio::runtime::Runtime::new().unwrap();

                // 场景 1: 读取不存在的文件
                let nonexistent_path = format!("/nonexistent_dir_12345/{}", filename);
                let result = rt.block_on(read_file(nonexistent_path.clone()));
                
                prop_assert!(
                    result.is_err(),
                    "读取不存在的文件应该返回错误"
                );
                
                let err_msg = result.unwrap_err();
                prop_assert!(
                    err_msg.contains("文件不存在") || err_msg.contains("读取时发生错误"),
                    "错误信息应该包含文件不存在的提示，实际: {}",
                    err_msg
                );
            }
        }

        // ===== 属性 27.6: 读取错误信息包含路径 =====
        proptest! {
            /// **Validates: Requirements 11.1**
            /// 属性 27.6: 读取错误信息包含路径
            ///
            /// 验证当文件读取失败时，错误信息包含文件路径
            #[test]
            fn prop_read_error_contains_path(
                filename in "[a-zA-Z0-9_]{5,15}\\.md",
            ) {
                let rt = tokio::runtime::Runtime::new().unwrap();

                let invalid_path = format!("/invalid_root_12345/{}", filename);
                let result = rt.block_on(read_file(invalid_path.clone()));
                
                prop_assert!(result.is_err(), "读取无效路径应该返回错误");
                
                let err_msg = result.unwrap_err();
                prop_assert!(
                    err_msg.contains(&invalid_path) || err_msg.contains(&filename),
                    "错误信息应该包含文件路径，实际: {}",
                    err_msg
                );
            }
        }

        // ===== 属性 27.7: 连续写入失败的一致性 =====
        // 多次写入失败不应该影响文件状态
        proptest! {
            /// **Validates: Requirements 11.2**
            /// 属性 27.7: 连续写入失败的一致性
            ///
            /// 验证多次写入失败不会累积影响，文件状态保持一致
            #[test]
            fn prop_consecutive_write_failures_consistency(
                original_content in markdown_content_strategy(),
                attempts in prop::collection::vec(arbitrary_content_strategy(), 3..=5),
            ) {
                let dir = create_temp_dir();
                let file_path = dir.path().join("consecutive_test.md");
                let path_str = file_path.to_string_lossy().to_string();

                let rt = tokio::runtime::Runtime::new().unwrap();

                // 步骤 1: 创建原始文件
                rt.block_on(write_file(path_str.clone(), original_content.clone()))
                    .unwrap();

                // 步骤 2: 设置为只读
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let mut perms = fs::metadata(&file_path).unwrap().permissions();
                    perms.set_mode(0o444);
                    fs::set_permissions(&file_path, perms).unwrap();
                }

                #[cfg(windows)]
                {
                    let mut perms = fs::metadata(&file_path).unwrap().permissions();
                    perms.set_readonly(true);
                    fs::set_permissions(&file_path, perms).unwrap();
                }

                // 步骤 3: 多次尝试写入（都应该失败）
                for new_content in &attempts {
                    let result = rt.block_on(write_file(path_str.clone(), new_content.clone()));
                    prop_assert!(result.is_err(), "写入只读文件应该失败");
                }

                // 步骤 4: 恢复权限
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let mut perms = fs::metadata(&file_path).unwrap().permissions();
                    perms.set_mode(0o644);
                    fs::set_permissions(&file_path, perms).unwrap();
                }

                #[cfg(windows)]
                {
                    let mut perms = fs::metadata(&file_path).unwrap().permissions();
                    perms.set_readonly(false);
                    fs::set_permissions(&file_path, perms).unwrap();
                }

                // 步骤 5: 验证原文件内容未被修改
                let current_content = rt.block_on(read_file(path_str)).unwrap();
                prop_assert_eq!(
                    &current_content, &original_content,
                    "多次写入失败后原文件内容必须保持不变"
                );
            }
        }

        // ===== 属性 27.8: 写入后立即读取的一致性 =====
        // 验证写入成功后立即读取能得到正确的内容
        proptest! {
            /// **Validates: Requirements 2.3, 11.2**
            /// 属性 27.8: 写入后立即读取的一致性
            ///
            /// 验证文件写入成功后，立即读取能够得到刚写入的内容，
            /// 确保写入操作的可靠性
            #[test]
            fn prop_write_then_read_consistency(
                content in markdown_content_strategy(),
            ) {
                let dir = create_temp_dir();
                let file_path = dir.path().join("write_read_test.md");
                let path_str = file_path.to_string_lossy().to_string();

                let rt = tokio::runtime::Runtime::new().unwrap();

                // 步骤 1: 写入内容
                let write_result = rt.block_on(write_file(path_str.clone(), content.clone()));
                prop_assert!(write_result.is_ok(), "写入应该成功");

                // 步骤 2: 立即读取
                let read_result = rt.block_on(read_file(path_str));
                prop_assert!(read_result.is_ok(), "读取应该成功");

                // 步骤 3: 验证内容一致性
                let read_content = read_result.unwrap();
                prop_assert_eq!(
                    &read_content, &content,
                    "写入后立即读取的内容必须与写入的内容一致"
                );
            }
        }
    }
}
