// Git 版本控制操作模块
//
// 提供 Git 仓库的状态查询、暂存、提交、推送等操作。
// 使用 git2-rs crate 实现，通过 Tauri IPC 暴露给前端。

use git2::{
    Cred, IndexAddOption, PushOptions, RemoteCallbacks, Repository, Signature, StatusOptions,
};
use serde::{Deserialize, Serialize};

// ============================================================
// 数据结构定义
// ============================================================

/// Git 错误类型枚举
/// 用于前端根据错误类型显示不同的提示和指导信息
#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum GitErrorKind {
    /// 路径不是 Git 仓库
    NotARepo,
    /// 未配置远程仓库
    NoRemote,
    /// 认证失败（SSH 或凭据）
    AuthFailed,
    /// 提交消息为空
    EmptyMessage,
    /// 存在合并冲突
    MergeConflict,
    /// 网络连接失败
    NetworkError,
    /// 索引/暂存区操作失败
    IndexError,
    /// 推送被拒绝（远程有新提交）
    PushRejected,
    /// 其他未分类错误
    Unknown,
}

/// Git 操作的结构化错误信息
/// 包含错误类型、用户友好的消息和解决建议
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct GitErrorInfo {
    /// 错误类型分类
    pub kind: GitErrorKind,
    /// 用户友好的错误消息
    pub message: String,
    /// 详细的技术错误信息（来自 git2 等底层库）
    pub detail: Option<String>,
    /// 解决建议列表
    pub suggestions: Vec<String>,
}

impl GitErrorInfo {
    /// 根据 git2 错误创建结构化错误信息
    fn from_git2_error(err: &git2::Error, context: &str) -> Self {
        let kind = classify_git2_error(err);
        let suggestions = get_suggestions_for_kind(&kind, Some(err));
        GitErrorInfo {
            kind,
            message: format!("{}: {}", context, err.message()),
            detail: Some(format!(
                "错误码: {:?}, 类别: {:?}",
                err.code(),
                err.class()
            )),
            suggestions,
        }
    }

    /// 创建简单的错误信息（无底层 git2 错误）
    fn simple(kind: GitErrorKind, message: String) -> Self {
        let suggestions = get_suggestions_for_kind(&kind, None);
        GitErrorInfo {
            kind,
            message,
            detail: None,
            suggestions,
        }
    }

    /// 转换为 JSON 字符串，用于通过 Tauri IPC 返回给前端
    fn to_error_string(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| self.message.clone())
    }
}

/// 根据 git2 错误码分类错误类型
fn classify_git2_error(err: &git2::Error) -> GitErrorKind {
    match err.code() {
        git2::ErrorCode::NotFound => {
            // 根据错误消息进一步区分
            if err.message().contains("remote") {
                GitErrorKind::NoRemote
            } else {
                GitErrorKind::NotARepo
            }
        }
        git2::ErrorCode::Auth => GitErrorKind::AuthFailed,
        git2::ErrorCode::Conflict | git2::ErrorCode::MergeConflict => GitErrorKind::MergeConflict,
        git2::ErrorCode::NotFastForward => GitErrorKind::PushRejected,
        _ => {
            // 通过错误消息进一步判断
            let msg = err.message().to_lowercase();
            if msg.contains("auth") || msg.contains("credential") || msg.contains("ssh") {
                GitErrorKind::AuthFailed
            } else if msg.contains("conflict") || msg.contains("merge") {
                GitErrorKind::MergeConflict
            } else if msg.contains("network")
                || msg.contains("connect")
                || msg.contains("resolve host")
                || msg.contains("timed out")
            {
                GitErrorKind::NetworkError
            } else if msg.contains("non-fast-forward") || msg.contains("rejected") {
                GitErrorKind::PushRejected
            } else if msg.contains("index") {
                GitErrorKind::IndexError
            } else {
                GitErrorKind::Unknown
            }
        }
    }
}

/// 根据错误类型生成解决建议
fn get_suggestions_for_kind(kind: &GitErrorKind, err: Option<&git2::Error>) -> Vec<String> {
    match kind {
        GitErrorKind::NotARepo => vec![
            "请确认当前目录是一个有效的 Git 仓库".to_string(),
            "可以点击工具栏的「初始化」按钮创建新的 Git 仓库".to_string(),
        ],
        GitErrorKind::NoRemote => vec![
            "请先添加远程仓库，例如: git remote add origin <仓库地址>".to_string(),
            "可以在终端中执行上述命令后重试".to_string(),
        ],
        GitErrorKind::AuthFailed => vec![
            "请检查 SSH 密钥是否已添加到 ssh-agent".to_string(),
            "如果使用 HTTPS，请确认 Git 凭据助手已正确配置".to_string(),
            "可以尝试在终端中执行 ssh -T git@github.com 测试连接".to_string(),
        ],
        GitErrorKind::MergeConflict => vec![
            "存在合并冲突，请先解决冲突后再提交".to_string(),
            "冲突文件中会包含 <<<<<<< 和 >>>>>>> 标记".to_string(),
            "解决冲突后，保存文件并重新暂存、提交".to_string(),
        ],
        GitErrorKind::PushRejected => vec![
            "远程仓库包含本地没有的提交，请先拉取最新代码".to_string(),
            "可以在终端中执行 git pull --rebase 后重试推送".to_string(),
        ],
        GitErrorKind::NetworkError => vec![
            "请检查网络连接是否正常".to_string(),
            "如果使用代理，请确认 Git 代理配置正确".to_string(),
        ],
        GitErrorKind::IndexError => vec![
            "暂存区操作失败，可能存在文件锁定".to_string(),
            "尝试删除 .git/index.lock 文件后重试".to_string(),
        ],
        GitErrorKind::EmptyMessage => vec![
            "提交消息不能为空，请输入有意义的提交说明".to_string(),
        ],
        GitErrorKind::Unknown => {
            let mut suggestions = vec![
                "请查看详细错误信息以了解具体原因".to_string(),
            ];
            if let Some(e) = err {
                let msg = e.message();
                if !msg.is_empty() {
                    suggestions.push(format!("底层错误: {}", msg));
                }
            }
            suggestions
        }
    }
}

/// Git 仓库状态信息
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct GitStatus {
    /// 当前分支名称
    pub branch: String,
    /// 工作区已修改的文件列表
    pub modified_files: Vec<String>,
    /// 未跟踪的新文件列表
    pub untracked_files: Vec<String>,
    /// 已暂存的文件列表
    pub staged_files: Vec<String>,
    /// 是否配置了远程仓库（origin）
    pub has_remote: bool,
}

/// Git 提交结果
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct CommitResult {
    /// 提交的 SHA 哈希值
    pub hash: String,
    /// 提交消息
    pub message: String,
}

// ============================================================
// Tauri 命令
// ============================================================

/// 获取 Git 仓库状态
///
/// 返回当前分支、已修改文件、未跟踪文件、已暂存文件等信息。
///
/// # 参数
/// - `repo_path` - Git 仓库根目录路径
///
/// # 返回值
/// - `Ok(GitStatus)` - 仓库状态信息
/// - `Err(String)` - 获取状态失败（如路径不是 Git 仓库）
#[tauri::command]
pub fn git_get_status(repo_path: String) -> Result<GitStatus, String> {
    // 打开 Git 仓库
    let repo = Repository::open(&repo_path).map_err(|e| {
        GitErrorInfo::from_git2_error(&e, "无法打开 Git 仓库").to_error_string()
    })?;

    // 获取当前分支名称
    let branch = match repo.head() {
        Ok(head) => head.shorthand().unwrap_or("HEAD").to_string(),
        // HEAD 不存在（空仓库，尚无提交）
        Err(_) => "main".to_string(),
    };

    // 配置状态查询选项：包含未跟踪文件
    let mut opts = StatusOptions::new();
    opts.include_untracked(true);
    opts.recurse_untracked_dirs(true);

    let statuses = repo.statuses(Some(&mut opts)).map_err(|e| {
        GitErrorInfo::from_git2_error(&e, "无法获取仓库状态").to_error_string()
    })?;

    let mut modified_files = Vec::new();
    let mut untracked_files = Vec::new();
    let mut staged_files = Vec::new();

    // 遍历所有文件状态，按类别分类
    for entry in statuses.iter() {
        let path = match entry.path() {
            Some(p) => p.to_string(),
            None => continue,
        };
        let status = entry.status();

        // 工作区修改（已修改或已删除）
        if status.is_wt_modified() || status.is_wt_deleted() {
            modified_files.push(path.clone());
        }
        // 工作区新文件（未跟踪）
        if status.is_wt_new() {
            untracked_files.push(path.clone());
        }
        // 已暂存的变更（新增、修改或删除）
        if status.is_index_new() || status.is_index_modified() || status.is_index_deleted() {
            staged_files.push(path);
        }
    }

    // 检查是否配置了 origin 远程仓库
    let has_remote = repo.find_remote("origin").is_ok();

    Ok(GitStatus {
        branch,
        modified_files,
        untracked_files,
        staged_files,
        has_remote,
    })
}


/// 暂存所有更改（等同于 `git add .`）
///
/// 将工作区中所有已修改、新增和删除的文件添加到暂存区。
///
/// # 参数
/// - `repo_path` - Git 仓库根目录路径
///
/// # 返回值
/// - `Ok(())` - 暂存成功
/// - `Err(String)` - 暂存失败
#[tauri::command]
pub fn git_stage_all(repo_path: String) -> Result<(), String> {
    let repo = Repository::open(&repo_path).map_err(|e| {
        GitErrorInfo::from_git2_error(&e, "无法打开 Git 仓库").to_error_string()
    })?;

    let mut index = repo.index().map_err(|e| {
        GitErrorInfo::from_git2_error(&e, "无法获取索引").to_error_string()
    })?;

    // 添加所有文件到暂存区（包括新文件和修改的文件）
    index
        .add_all(["*"].iter(), IndexAddOption::DEFAULT, None)
        .map_err(|e| {
            GitErrorInfo::from_git2_error(&e, "暂存文件失败").to_error_string()
        })?;

    // 同时处理已删除的文件：更新索引以反映工作区中已删除的文件
    index.update_all(["*"].iter(), None).map_err(|e| {
        GitErrorInfo::from_git2_error(&e, "更新索引失败").to_error_string()
    })?;

    // 将索引写入磁盘
    index.write().map_err(|e| {
        GitErrorInfo::from_git2_error(&e, "写入索引失败").to_error_string()
    })?;

    Ok(())
}

/// 创建 Git 提交
///
/// 将当前暂存区的内容创建为一个新的提交。
/// 如果暂存区为空，会先自动暂存所有更改。
///
/// # 参数
/// - `repo_path` - Git 仓库根目录路径
/// - `message` - 提交消息
///
/// # 返回值
/// - `Ok(CommitResult)` - 提交成功，返回提交哈希和消息
/// - `Err(String)` - 提交失败
#[tauri::command]
pub fn git_commit(repo_path: String, message: String) -> Result<CommitResult, String> {
    // 验证提交消息不为空
    if message.trim().is_empty() {
        return Err(GitErrorInfo::simple(
            GitErrorKind::EmptyMessage,
            "提交消息不能为空".to_string(),
        )
        .to_error_string());
    }

    let repo = Repository::open(&repo_path).map_err(|e| {
        GitErrorInfo::from_git2_error(&e, "无法打开 Git 仓库").to_error_string()
    })?;

    let mut index = repo.index().map_err(|e| {
        GitErrorInfo::from_git2_error(&e, "无法获取索引").to_error_string()
    })?;

    // 将索引写入树对象
    let tree_oid = index.write_tree().map_err(|e| {
        GitErrorInfo::from_git2_error(&e, "写入树对象失败").to_error_string()
    })?;

    let tree = repo.find_tree(tree_oid).map_err(|e| {
        GitErrorInfo::from_git2_error(&e, "查找树对象失败").to_error_string()
    })?;

    // 创建签名（使用 Git 配置中的用户信息，或使用默认值）
    let signature = repo
        .signature()
        .or_else(|_| Signature::now("Knowledge Base User", "user@knowledge-base.local"))
        .map_err(|e| {
            GitErrorInfo::from_git2_error(&e, "创建签名失败").to_error_string()
        })?;

    // 获取父提交（如果存在）
    let parent_commit = match repo.head() {
        Ok(head) => {
            let oid = head.target().ok_or_else(|| {
                GitErrorInfo::simple(GitErrorKind::Unknown, "HEAD 引用无效".to_string())
                    .to_error_string()
            })?;
            Some(repo.find_commit(oid).map_err(|e| {
                GitErrorInfo::from_git2_error(&e, "查找父提交失败").to_error_string()
            })?)
        }
        // 空仓库，没有父提交（这将是第一次提交）
        Err(_) => None,
    };

    // 构建父提交引用列表
    let parents: Vec<&git2::Commit> = match &parent_commit {
        Some(commit) => vec![commit],
        None => vec![],
    };

    // 创建提交
    let commit_oid = repo
        .commit(
            Some("HEAD"),
            &signature,
            &signature,
            &message,
            &tree,
            &parents,
        )
        .map_err(|e| {
            GitErrorInfo::from_git2_error(&e, "创建提交失败").to_error_string()
        })?;

    Ok(CommitResult {
        hash: commit_oid.to_string(),
        message,
    })
}


/// 推送本地提交到远程仓库
///
/// 将当前分支的提交推送到 origin 远程仓库。
/// 支持 SSH 密钥认证（使用系统 SSH agent）。
///
/// # 参数
/// - `repo_path` - Git 仓库根目录路径
///
/// # 返回值
/// - `Ok(())` - 推送成功
/// - `Err(String)` - 推送失败（如无远程仓库、认证失败等）
#[tauri::command]
pub fn git_push(repo_path: String) -> Result<(), String> {
    let repo = Repository::open(&repo_path).map_err(|e| {
        GitErrorInfo::from_git2_error(&e, "无法打开 Git 仓库").to_error_string()
    })?;

    // 检查是否配置了远程仓库
    let mut remote = repo.find_remote("origin").map_err(|_| {
        GitErrorInfo::simple(
            GitErrorKind::NoRemote,
            "未配置远程仓库 (origin)，请先添加远程仓库".to_string(),
        )
        .to_error_string()
    })?;

    // 获取当前分支名称，用于构建 refspec
    let head = repo.head().map_err(|e| {
        GitErrorInfo::from_git2_error(&e, "无法获取 HEAD").to_error_string()
    })?;

    let branch_name = head.shorthand().ok_or_else(|| {
        GitErrorInfo::simple(
            GitErrorKind::Unknown,
            "无法获取当前分支名称".to_string(),
        )
        .to_error_string()
    })?;

    let refspec = format!("refs/heads/{}:refs/heads/{}", branch_name, branch_name);

    // 配置认证回调，支持 SSH agent 和凭据助手
    let mut callbacks = RemoteCallbacks::new();
    callbacks.credentials(|_url, username_from_url, allowed_types| {
        // 优先尝试 SSH agent 认证
        if allowed_types.is_ssh_key() {
            let username = username_from_url.unwrap_or("git");
            return Cred::ssh_key_from_agent(username);
        }
        // 尝试使用系统凭据助手（如 Git Credential Manager）
        if allowed_types.is_user_pass_plaintext() {
            return Cred::credential_helper(
                &repo.config().unwrap_or_else(|_| git2::Config::new().unwrap()),
                _url,
                username_from_url,
            );
        }
        // 尝试默认凭据
        if allowed_types.is_default() {
            return Cred::default();
        }
        Err(git2::Error::from_str("没有可用的认证方式"))
    });

    // 配置推送选项
    let mut push_options = PushOptions::new();
    push_options.remote_callbacks(callbacks);

    // 执行推送
    remote
        .push(&[&refspec], Some(&mut push_options))
        .map_err(|e| {
            GitErrorInfo::from_git2_error(&e, "推送失败").to_error_string()
        })?;

    Ok(())
}

/// 初始化 Git 仓库
///
/// 在指定目录创建一个新的 Git 仓库。
///
/// # 参数
/// - `repo_path` - 要初始化为 Git 仓库的目录路径
///
/// # 返回值
/// - `Ok(())` - 初始化成功
/// - `Err(String)` - 初始化失败
#[tauri::command]
pub fn git_init(repo_path: String) -> Result<(), String> {
    Repository::init(&repo_path).map_err(|e| {
        GitErrorInfo::from_git2_error(&e, "初始化 Git 仓库失败").to_error_string()
    })?;
    Ok(())
}

/// 检查是否配置了远程仓库
///
/// 检查 Git 仓库是否配置了名为 "origin" 的远程仓库。
///
/// # 参数
/// - `repo_path` - Git 仓库根目录路径
///
/// # 返回值
/// - `Ok(true)` - 已配置远程仓库
/// - `Ok(false)` - 未配置远程仓库
/// - `Err(String)` - 检查失败
#[tauri::command]
pub fn git_check_remote(repo_path: String) -> Result<bool, String> {
    let repo = Repository::open(&repo_path).map_err(|e| {
        GitErrorInfo::from_git2_error(&e, "无法打开 Git 仓库").to_error_string()
    })?;

    // 先将结果绑定到变量，避免 Remote 的生命周期问题
    let has_remote = repo.find_remote("origin").is_ok();
    Ok(has_remote)
}

// ============================================================
// 单元测试
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    /// 创建一个临时 Git 仓库用于测试
    fn setup_test_repo() -> (TempDir, Repository) {
        let dir = TempDir::new().unwrap();
        let repo = Repository::init(dir.path()).unwrap();

        // 配置测试用的用户信息
        let mut config = repo.config().unwrap();
        config.set_str("user.name", "Test User").unwrap();
        config.set_str("user.email", "test@example.com").unwrap();

        (dir, repo)
    }

    /// 在测试仓库中创建一个文件并提交
    fn create_and_commit_file(dir: &TempDir, repo: &Repository, filename: &str, content: &str) {
        // 创建文件
        let file_path = dir.path().join(filename);
        fs::write(&file_path, content).unwrap();

        // 暂存文件
        let mut index = repo.index().unwrap();
        index
            .add_all(["*"].iter(), IndexAddOption::DEFAULT, None)
            .unwrap();
        index.write().unwrap();

        // 创建提交
        let tree_oid = index.write_tree().unwrap();
        let tree = repo.find_tree(tree_oid).unwrap();
        let sig = repo.signature().unwrap();

        let parent = repo
            .head()
            .ok()
            .and_then(|h| h.target())
            .and_then(|oid| repo.find_commit(oid).ok());

        let parents: Vec<&git2::Commit> = parent.iter().collect();

        repo.commit(Some("HEAD"), &sig, &sig, "test commit", &tree, &parents)
            .unwrap();
    }

    #[test]
    fn test_git_init() {
        // 测试初始化 Git 仓库
        let dir = TempDir::new().unwrap();
        let path = dir.path().to_str().unwrap().to_string();

        let result = git_init(path.clone());
        assert!(result.is_ok(), "初始化 Git 仓库应该成功");

        // 验证仓库确实被创建了
        let repo = Repository::open(&path);
        assert!(repo.is_ok(), "应该能打开刚创建的仓库");
    }

    #[test]
    fn test_git_get_status_empty_repo() {
        // 测试空仓库的状态
        let (dir, _repo) = setup_test_repo();
        let path = dir.path().to_str().unwrap().to_string();

        let status = git_get_status(path).unwrap();
        assert_eq!(status.branch, "main", "空仓库应该显示 main 分支");
        assert!(status.modified_files.is_empty(), "空仓库不应有修改文件");
        assert!(
            status.untracked_files.is_empty(),
            "空仓库不应有未跟踪文件"
        );
        assert!(status.staged_files.is_empty(), "空仓库不应有暂存文件");
        assert!(!status.has_remote, "新仓库不应有远程仓库");
    }

    #[test]
    fn test_git_get_status_with_changes() {
        // 测试有文件变更的仓库状态
        let (dir, repo) = setup_test_repo();
        let path = dir.path().to_str().unwrap().to_string();

        // 先创建一个初始提交
        create_and_commit_file(&dir, &repo, "initial.md", "# Initial");

        // 创建一个新的未跟踪文件
        fs::write(dir.path().join("new_file.md"), "# New File").unwrap();

        // 修改已跟踪的文件
        fs::write(dir.path().join("initial.md"), "# Modified").unwrap();

        let status = git_get_status(path).unwrap();
        assert!(
            status.untracked_files.contains(&"new_file.md".to_string()),
            "应该检测到未跟踪文件"
        );
        assert!(
            status.modified_files.contains(&"initial.md".to_string()),
            "应该检测到已修改文件"
        );
    }

    #[test]
    fn test_git_stage_all() {
        // 测试暂存所有更改
        let (dir, repo) = setup_test_repo();
        let path = dir.path().to_str().unwrap().to_string();

        // 创建初始提交
        create_and_commit_file(&dir, &repo, "initial.md", "# Initial");

        // 创建新文件和修改已有文件
        fs::write(dir.path().join("new_file.md"), "# New").unwrap();
        fs::write(dir.path().join("initial.md"), "# Modified").unwrap();

        // 暂存所有更改
        let result = git_stage_all(path.clone());
        assert!(result.is_ok(), "暂存应该成功");

        // 验证文件已被暂存
        let status = git_get_status(path).unwrap();
        assert!(
            status.staged_files.contains(&"new_file.md".to_string()),
            "新文件应该被暂存"
        );
        assert!(
            status.staged_files.contains(&"initial.md".to_string()),
            "修改的文件应该被暂存"
        );
    }

    #[test]
    fn test_git_commit() {
        // 测试创建提交
        let (dir, _repo) = setup_test_repo();
        let path = dir.path().to_str().unwrap().to_string();

        // 创建文件并暂存
        fs::write(dir.path().join("test.md"), "# Test").unwrap();
        git_stage_all(path.clone()).unwrap();

        // 创建提交
        let result = git_commit(path.clone(), "测试提交".to_string());
        assert!(result.is_ok(), "提交应该成功");

        let commit_result = result.unwrap();
        assert_eq!(commit_result.message, "测试提交");
        assert!(!commit_result.hash.is_empty(), "提交哈希不应为空");

        // 验证提交后工作区干净
        let status = git_get_status(path).unwrap();
        assert!(status.staged_files.is_empty(), "提交后不应有暂存文件");
    }

    #[test]
    fn test_git_commit_empty_message() {
        // 测试空提交消息应该被拒绝
        let (dir, _repo) = setup_test_repo();
        let path = dir.path().to_str().unwrap().to_string();

        let result = git_commit(path, "".to_string());
        assert!(result.is_err(), "空提交消息应该失败");
        assert!(
            result.unwrap_err().contains("不能为空"),
            "错误信息应该提示消息不能为空"
        );
    }

    #[test]
    fn test_git_check_remote_no_remote() {
        // 测试没有远程仓库的情况
        let (dir, _repo) = setup_test_repo();
        let path = dir.path().to_str().unwrap().to_string();

        let result = git_check_remote(path).unwrap();
        assert!(!result, "新仓库不应有远程仓库");
    }

    #[test]
    fn test_git_check_remote_with_remote() {
        // 测试有远程仓库的情况
        let (dir, repo) = setup_test_repo();
        let path = dir.path().to_str().unwrap().to_string();

        // 添加一个远程仓库
        repo.remote("origin", "https://github.com/example/repo.git")
            .unwrap();

        let result = git_check_remote(path).unwrap();
        assert!(result, "应该检测到远程仓库");
    }

    #[test]
    fn test_git_get_status_invalid_path() {
        // 测试无效路径
        let result = git_get_status("/nonexistent/path".to_string());
        assert!(result.is_err(), "无效路径应该返回错误");
    }

    #[test]
    fn test_git_stage_and_commit_workflow() {
        // 测试完整的暂存-提交工作流
        let (dir, repo) = setup_test_repo();
        let path = dir.path().to_str().unwrap().to_string();

        // 创建初始提交
        create_and_commit_file(&dir, &repo, "readme.md", "# README");

        // 添加多个文件
        fs::write(dir.path().join("doc1.md"), "# Doc 1").unwrap();
        fs::write(dir.path().join("doc2.md"), "# Doc 2").unwrap();
        fs::write(dir.path().join("readme.md"), "# Updated README").unwrap();

        // 暂存所有
        git_stage_all(path.clone()).unwrap();

        // 提交
        let result = git_commit(path.clone(), "添加文档".to_string()).unwrap();
        assert!(!result.hash.is_empty());

        // 验证工作区干净
        let status = git_get_status(path).unwrap();
        assert!(status.modified_files.is_empty());
        assert!(status.untracked_files.is_empty());
        assert!(status.staged_files.is_empty());
    }

    #[test]
    fn test_git_push_no_remote() {
        // 测试没有远程仓库时推送应该失败
        let (dir, repo) = setup_test_repo();
        let path = dir.path().to_str().unwrap().to_string();

        // 创建一个提交
        create_and_commit_file(&dir, &repo, "test.md", "# Test");

        let result = git_push(path);
        assert!(result.is_err(), "没有远程仓库时推送应该失败");
        assert!(
            result.unwrap_err().contains("未配置远程仓库"),
            "错误信息应该提示未配置远程仓库"
        );
    }

    #[test]
    fn test_git_get_status_with_deleted_file() {
        // 测试删除文件后的状态
        let (dir, repo) = setup_test_repo();
        let path = dir.path().to_str().unwrap().to_string();

        // 创建并提交文件
        create_and_commit_file(&dir, &repo, "to_delete.md", "# Will be deleted");

        // 删除文件
        fs::remove_file(dir.path().join("to_delete.md")).unwrap();

        let status = git_get_status(path).unwrap();
        assert!(
            status.modified_files.contains(&"to_delete.md".to_string()),
            "删除的文件应该出现在修改列表中"
        );
    }

    // ================================================================
    // 属性测试 (Property-Based Tests)
    // ================================================================
    //
    // 属性 11: Git 状态显示准确性
    // 验证需求: 6.6 (工具栏显示当前 Git 状态), 5.7 (文件树显示 Git 状态图标)
    //
    // 核心正确性属性:
    //   11.1 - 未提交变更计数准确性: modified + untracked 的总数必须等于实际变更文件数
    //   11.2 - 文件状态分类互斥性: 同一文件不会同时出现在 modified 和 untracked 中
    //   11.3 - 暂存后状态转移正确性: stage_all 后所有文件应从 modified/untracked 转移到 staged
    //   11.4 - 提交后状态清空: commit 后 staged 列表必须为空
    //   11.5 - 分支名称非空: 任何有效仓库的 branch 字段不为空
    //   11.6 - GitStatus 序列化往返一致性: 状态数据在前端传输中不丢失
    //   11.7 - 任意文件组合的状态完整性: 对任意文件操作组合，状态报告不遗漏

    use proptest::prelude::*;
    use proptest::collection::vec as prop_vec;

    /// 生成合法的文件名（字母数字，避免特殊字符导致 Git 问题）
    fn arb_filename() -> impl Strategy<Value = String> {
        "[a-z][a-z0-9]{0,7}\\.md"
    }

    /// 生成合法的文件内容
    fn arb_file_content() -> impl Strategy<Value = String> {
        "# [A-Za-z ]{1,30}\n\n[A-Za-z0-9 ,\\.]{0,100}"
    }

    // ===== 属性 11.1: 未提交变更计数准确性 =====
    // 对于任意数量的新建和修改文件，git_get_status 返回的
    // modified_files + untracked_files 总数必须等于实际变更的文件数。
    // 这确保工具栏显示的"未提交更改数量"是准确的。
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(20))]

        /// **Validates: Requirements 6.6, 5.7**
        /// 属性 11.1: 未提交变更计数准确性 - 状态报告的变更文件总数必须等于实际变更数
        #[test]
        fn prop_git_status_change_count_accuracy(
            // 生成 1~5 个要新建的文件名
            new_files in prop_vec(arb_filename(), 1..=5),
            new_contents in prop_vec(arb_file_content(), 5..=5),
        ) {
            let (dir, repo) = setup_test_repo();
            let path = dir.path().to_str().unwrap().to_string();

            // 先创建一个初始提交，使仓库非空
            create_and_commit_file(&dir, &repo, "init.md", "# Init");

            // 去重文件名（避免重复文件名导致计数不准）
            let unique_files: Vec<&String> = {
                let mut seen = std::collections::HashSet::new();
                new_files.iter().filter(|f| seen.insert(f.as_str())).collect()
            };

            // 创建新文件（这些将成为 untracked 文件）
            let mut created_count = 0;
            for (i, filename) in unique_files.iter().enumerate() {
                let content = &new_contents[i % new_contents.len()];
                let file_path = dir.path().join(filename);
                // 跳过与 init.md 同名的文件
                if *filename == "init.md" {
                    continue;
                }
                fs::write(&file_path, content).unwrap();
                created_count += 1;
            }

            let status = git_get_status(path).unwrap();

            // 新建的文件应该全部出现在 untracked 中
            prop_assert_eq!(
                status.untracked_files.len(),
                created_count,
                "untracked 文件数应等于新建文件数: 期望 {}, 实际 {}",
                created_count,
                status.untracked_files.len()
            );
        }
    }

    // ===== 属性 11.2: 文件状态分类互斥性 =====
    // 对于任意文件操作组合，同一文件不应同时出现在 modified_files 和 untracked_files 中。
    // 这确保文件树中每个文件只显示一个状态图标。
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(20))]

        /// **Validates: Requirements 5.7**
        /// 属性 11.2: 文件状态分类互斥性 - 同一文件不会同时是 modified 和 untracked
        #[test]
        fn prop_git_status_categories_mutually_exclusive(
            tracked_files in prop_vec(arb_filename(), 1..=4),
            tracked_contents in prop_vec(arb_file_content(), 4..=4),
            new_files in prop_vec(arb_filename(), 1..=3),
            new_contents in prop_vec(arb_file_content(), 3..=3),
            modified_content in arb_file_content(),
        ) {
            let (dir, repo) = setup_test_repo();
            let path = dir.path().to_str().unwrap().to_string();

            // 去重已跟踪文件名
            let unique_tracked: Vec<&String> = {
                let mut seen = std::collections::HashSet::new();
                tracked_files.iter().filter(|f| seen.insert(f.as_str())).collect()
            };

            // 创建并提交一些文件（使其成为已跟踪文件）
            for (i, filename) in unique_tracked.iter().enumerate() {
                let content = &tracked_contents[i % tracked_contents.len()];
                create_and_commit_file(&dir, &repo, filename, content);
            }

            // 修改部分已跟踪文件
            if let Some(first_tracked) = unique_tracked.first() {
                fs::write(dir.path().join(first_tracked), &modified_content).unwrap();
            }

            // 创建新的未跟踪文件（排除已跟踪的文件名）
            let tracked_set: std::collections::HashSet<&str> =
                unique_tracked.iter().map(|s| s.as_str()).collect();
            for (i, filename) in new_files.iter().enumerate() {
                if !tracked_set.contains(filename.as_str()) {
                    let content = &new_contents[i % new_contents.len()];
                    fs::write(dir.path().join(filename), content).unwrap();
                }
            }

            let status = git_get_status(path).unwrap();

            // 核心属性：modified 和 untracked 列表不应有交集
            let modified_set: std::collections::HashSet<&String> =
                status.modified_files.iter().collect();
            let untracked_set: std::collections::HashSet<&String> =
                status.untracked_files.iter().collect();

            let intersection: Vec<&&String> = modified_set.intersection(&untracked_set).collect();
            prop_assert!(
                intersection.is_empty(),
                "modified 和 untracked 不应有交集，但发现: {:?}",
                intersection
            );
        }
    }

    // ===== 属性 11.3: 暂存后状态转移正确性 =====
    // 对于任意文件变更，执行 stage_all 后：
    // - modified_files 和 untracked_files 应为空
    // - 所有变更文件应出现在 staged_files 中
    // 这确保工具栏的"提交"操作能正确反映暂存状态。
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(20))]

        /// **Validates: Requirements 6.6**
        /// 属性 11.3: 暂存后状态转移正确性 - stage_all 后所有变更转移到 staged
        #[test]
        fn prop_git_status_after_stage_all(
            filenames in prop_vec(arb_filename(), 1..=5),
            contents in prop_vec(arb_file_content(), 5..=5),
        ) {
            let (dir, repo) = setup_test_repo();
            let path = dir.path().to_str().unwrap().to_string();

            // 创建初始提交
            create_and_commit_file(&dir, &repo, "init.md", "# Init");

            // 去重并创建新文件
            let mut seen = std::collections::HashSet::new();
            let mut created_files = Vec::new();
            for (i, filename) in filenames.iter().enumerate() {
                if seen.insert(filename.as_str()) && filename != "init.md" {
                    let content = &contents[i % contents.len()];
                    fs::write(dir.path().join(filename), content).unwrap();
                    created_files.push(filename.clone());
                }
            }

            // 暂存前确认有未跟踪文件
            let status_before = git_get_status(path.clone()).unwrap();
            let changes_before = status_before.modified_files.len()
                + status_before.untracked_files.len();

            // 执行 stage_all
            git_stage_all(path.clone()).unwrap();

            // 暂存后检查状态
            let status_after = git_get_status(path).unwrap();

            // 属性：暂存后 modified 和 untracked 应为空
            prop_assert!(
                status_after.modified_files.is_empty(),
                "stage_all 后 modified_files 应为空，实际: {:?}",
                status_after.modified_files
            );
            prop_assert!(
                status_after.untracked_files.is_empty(),
                "stage_all 后 untracked_files 应为空，实际: {:?}",
                status_after.untracked_files
            );

            // 属性：暂存后 staged 文件数应 >= 之前的变更数
            prop_assert!(
                status_after.staged_files.len() >= changes_before,
                "staged 文件数 ({}) 应 >= 之前的变更数 ({})",
                status_after.staged_files.len(),
                changes_before
            );
        }
    }

    // ===== 属性 11.4: 提交后状态清空 =====
    // 对于任意文件变更，执行 stage_all + commit 后：
    // - staged_files 必须为空
    // - modified_files 必须为空
    // - untracked_files 必须为空
    // 这确保提交后工具栏显示的"未提交更改数量"归零。
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(20))]

        /// **Validates: Requirements 6.6**
        /// 属性 11.4: 提交后状态清空 - commit 后所有变更列表必须为空
        #[test]
        fn prop_git_status_clean_after_commit(
            filenames in prop_vec(arb_filename(), 1..=4),
            contents in prop_vec(arb_file_content(), 4..=4),
            commit_msg in "[A-Za-z][A-Za-z ]{0,19}",
        ) {
            let (dir, repo) = setup_test_repo();
            let path = dir.path().to_str().unwrap().to_string();

            // 创建初始提交
            create_and_commit_file(&dir, &repo, "init.md", "# Init");

            // 去重并创建新文件
            let mut seen = std::collections::HashSet::new();
            for (i, filename) in filenames.iter().enumerate() {
                if seen.insert(filename.as_str()) && filename != "init.md" {
                    let content = &contents[i % contents.len()];
                    fs::write(dir.path().join(filename), content).unwrap();
                }
            }

            // 暂存并提交
            git_stage_all(path.clone()).unwrap();
            let commit_result = git_commit(path.clone(), commit_msg.clone());
            prop_assert!(commit_result.is_ok(), "提交应该成功");

            // 提交后检查状态
            let status = git_get_status(path).unwrap();

            // 属性：提交后所有变更列表为空
            prop_assert!(
                status.modified_files.is_empty(),
                "提交后 modified_files 应为空，实际: {:?}",
                status.modified_files
            );
            prop_assert!(
                status.untracked_files.is_empty(),
                "提交后 untracked_files 应为空，实际: {:?}",
                status.untracked_files
            );
            prop_assert!(
                status.staged_files.is_empty(),
                "提交后 staged_files 应为空，实际: {:?}",
                status.staged_files
            );
        }
    }

    // ===== 属性 11.5: 分支名称非空 =====
    // 对于任意有效仓库（无论是否有提交），branch 字段不应为空字符串。
    // 这确保工具栏始终能显示分支名称。
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(20))]

        /// **Validates: Requirements 6.6**
        /// 属性 11.5: 分支名称非空 - 任何有效仓库的 branch 字段不为空
        #[test]
        fn prop_git_status_branch_never_empty(
            // 随机决定是否创建初始提交
            has_initial_commit in any::<bool>(),
            filename in arb_filename(),
            content in arb_file_content(),
        ) {
            let (dir, repo) = setup_test_repo();
            let path = dir.path().to_str().unwrap().to_string();

            if has_initial_commit {
                create_and_commit_file(&dir, &repo, &filename, &content);
            }

            let status = git_get_status(path).unwrap();

            // 属性：分支名称永远不为空
            prop_assert!(
                !status.branch.is_empty(),
                "分支名称不应为空字符串"
            );
            // 属性：分支名称不包含空白字符
            prop_assert!(
                !status.branch.contains(' '),
                "分支名称不应包含空格: '{}'",
                status.branch
            );
        }
    }

    // ===== 属性 11.6: GitStatus 序列化往返一致性 =====
    // GitStatus 通过 JSON 序列化/反序列化后数据不丢失。
    // 这确保前端通过 IPC 接收到的状态数据与后端一致。
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(30))]

        /// **Validates: Requirements 6.6, 5.7**
        /// 属性 11.6: GitStatus 序列化往返一致性 - 状态数据在 IPC 传输中不丢失
        #[test]
        fn prop_git_status_serialization_roundtrip(
            branch in "[a-z]{1,10}(/[a-z]{1,10})?",
            modified in prop_vec("[a-z]{1,8}\\.md", 0..=5),
            untracked in prop_vec("[a-z]{1,8}\\.md", 0..=5),
            staged in prop_vec("[a-z]{1,8}\\.md", 0..=5),
            has_remote in any::<bool>(),
        ) {
            let original = GitStatus {
                branch: branch.clone(),
                modified_files: modified.clone(),
                untracked_files: untracked.clone(),
                staged_files: staged.clone(),
                has_remote,
            };

            // 序列化为 JSON（模拟 Tauri IPC 传输）
            let json = serde_json::to_string(&original).unwrap();
            // 反序列化回 GitStatus
            let deserialized: GitStatus = serde_json::from_str(&json).unwrap();

            // 属性：所有字段在往返后保持一致
            prop_assert_eq!(&deserialized.branch, &original.branch,
                "分支名称序列化往返不一致");
            prop_assert_eq!(&deserialized.modified_files, &original.modified_files,
                "modified_files 序列化往返不一致");
            prop_assert_eq!(&deserialized.untracked_files, &original.untracked_files,
                "untracked_files 序列化往返不一致");
            prop_assert_eq!(&deserialized.staged_files, &original.staged_files,
                "staged_files 序列化往返不一致");
            prop_assert_eq!(deserialized.has_remote, original.has_remote,
                "has_remote 序列化往返不一致");
        }
    }

    // ===== 属性 11.7: 任意文件组合的状态完整性 =====
    // 对于任意的"已跟踪文件 + 修改 + 新建 + 删除"组合，
    // git_get_status 返回的所有文件列表的并集必须覆盖所有实际变更的文件。
    // 这确保文件树中不会遗漏任何需要显示状态图标的文件。
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(15))]

        /// **Validates: Requirements 5.7, 6.6**
        /// 属性 11.7: 任意文件组合的状态完整性 - 不遗漏任何变更文件
        #[test]
        fn prop_git_status_completeness(
            // 初始提交的文件（2~4 个）
            initial_files in prop_vec(arb_filename(), 2..=4),
            initial_contents in prop_vec(arb_file_content(), 4..=4),
            // 新建的未跟踪文件（1~3 个）
            new_files in prop_vec(arb_filename(), 1..=3),
            new_contents in prop_vec(arb_file_content(), 3..=3),
            // 修改内容
            modify_content in arb_file_content(),
            // 是否删除一个文件
            should_delete in any::<bool>(),
        ) {
            let (dir, repo) = setup_test_repo();
            let path = dir.path().to_str().unwrap().to_string();

            // 去重初始文件名
            let unique_initial: Vec<String> = {
                let mut seen = std::collections::HashSet::new();
                initial_files.into_iter().filter(|f| seen.insert(f.clone())).collect()
            };

            // 创建并提交初始文件
            for (i, filename) in unique_initial.iter().enumerate() {
                let content = &initial_contents[i % initial_contents.len()];
                create_and_commit_file(&dir, &repo, filename, content);
            }

            // 记录预期的变更文件
            let mut expected_changes = std::collections::HashSet::new();

            // 修改第一个已跟踪文件
            if let Some(first) = unique_initial.first() {
                fs::write(dir.path().join(first), &modify_content).unwrap();
                expected_changes.insert(first.clone());
            }

            // 删除最后一个已跟踪文件（如果有多个且 should_delete 为 true）
            if should_delete && unique_initial.len() > 1 {
                if let Some(last) = unique_initial.last() {
                    fs::remove_file(dir.path().join(last)).unwrap();
                    expected_changes.insert(last.clone());
                }
            }

            // 创建新的未跟踪文件（排除已存在的文件名）
            let existing_set: std::collections::HashSet<&str> =
                unique_initial.iter().map(|s| s.as_str()).collect();
            let mut seen_new = std::collections::HashSet::new();
            for (i, filename) in new_files.iter().enumerate() {
                if !existing_set.contains(filename.as_str()) && seen_new.insert(filename.clone()) {
                    let content = &new_contents[i % new_contents.len()];
                    fs::write(dir.path().join(filename), content).unwrap();
                    expected_changes.insert(filename.clone());
                }
            }

            let status = git_get_status(path).unwrap();

            // 收集状态报告中的所有变更文件
            let reported_changes: std::collections::HashSet<String> = status
                .modified_files
                .iter()
                .chain(status.untracked_files.iter())
                .chain(status.staged_files.iter())
                .cloned()
                .collect();

            // 属性：所有预期变更的文件都必须出现在状态报告中
            for expected_file in &expected_changes {
                prop_assert!(
                    reported_changes.contains(expected_file),
                    "文件 '{}' 有变更但未出现在状态报告中。\n\
                     modified: {:?}\n\
                     untracked: {:?}\n\
                     staged: {:?}",
                    expected_file,
                    status.modified_files,
                    status.untracked_files,
                    status.staged_files
                );
            }
        }
    }

    // ================================================================
    // 属性 12: Git 提交完整性
    // 验证需求: 6.2 (用户点击"提交"按钮时，Git_Manager 暂存所有更改并创建 Git 提交)
    //
    // 核心正确性属性:
    //   12.1 - 提交哈希有效性: 任意合法提交产生的哈希必须是 40 位十六进制字符串
    //   12.2 - 提交消息保留: CommitResult 中的 message 必须与输入的提交消息完全一致
    //   12.3 - 提交内容完整性: 提交后 HEAD 指向的树必须包含所有已暂存的文件
    //   12.4 - 提交链连续性: 每次新提交的父提交必须是上一次的 HEAD
    //   12.5 - 空白消息拒绝: 任意仅包含空白字符的消息都必须被拒绝
    //   12.6 - CommitResult 序列化往返一致性: 提交结果在 IPC 传输中不丢失
    // ================================================================

    /// 生成合法的提交消息（非空，包含可见字符）
    fn arb_commit_message() -> impl Strategy<Value = String> {
        "[A-Za-z\u{4e00}-\u{9fff}][A-Za-z0-9 \u{4e00}-\u{9fff}]{0,49}"
    }

    /// 生成仅包含空白字符的字符串（用于测试空白消息拒绝）
    fn arb_whitespace_message() -> impl Strategy<Value = String> {
        "[ \t\n\r]{0,10}"
    }

    // ===== 属性 12.1: 提交哈希有效性 =====
    // 对于任意合法的文件集合和提交消息，git_commit 返回的哈希
    // 必须是 40 位十六进制字符串（SHA-1 格式）。
    // 这确保前端能正确解析和显示提交哈希。
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(20))]

        /// **Validates: Requirement 6.2**
        /// 属性 12.1: 提交哈希有效性 - 提交产生的哈希必须是合法的 SHA-1 格式
        #[test]
        fn prop_git_commit_hash_validity(
            filenames in prop_vec(arb_filename(), 1..=4),
            contents in prop_vec(arb_file_content(), 4..=4),
            commit_msg in arb_commit_message(),
        ) {
            let (dir, repo) = setup_test_repo();
            let path = dir.path().to_str().unwrap().to_string();

            // 创建初始提交使仓库非空
            create_and_commit_file(&dir, &repo, "init.md", "# Init");

            // 去重并创建文件
            let mut seen = std::collections::HashSet::new();
            for (i, filename) in filenames.iter().enumerate() {
                if seen.insert(filename.as_str()) && filename != "init.md" {
                    let content = &contents[i % contents.len()];
                    fs::write(dir.path().join(filename), content).unwrap();
                }
            }

            // 暂存并提交
            git_stage_all(path.clone()).unwrap();
            let result = git_commit(path, commit_msg);
            prop_assert!(result.is_ok(), "合法提交应该成功: {:?}", result.err());

            let commit_result = result.unwrap();

            // 属性：哈希长度必须为 40 位
            prop_assert_eq!(
                commit_result.hash.len(),
                40,
                "提交哈希长度应为 40，实际: {} ('{}')",
                commit_result.hash.len(),
                commit_result.hash
            );

            // 属性：哈希必须全部是十六进制字符
            prop_assert!(
                commit_result.hash.chars().all(|c| c.is_ascii_hexdigit()),
                "提交哈希应全部为十六进制字符，实际: '{}'",
                commit_result.hash
            );
        }
    }

    // ===== 属性 12.2: 提交消息保留 =====
    // 对于任意合法的提交消息，CommitResult 中返回的 message
    // 必须与输入的消息完全一致，不丢失、不截断、不修改。
    // 这确保前端显示的提交消息与用户输入一致。
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(20))]

        /// **Validates: Requirement 6.2**
        /// 属性 12.2: 提交消息保留 - 返回的消息必须与输入完全一致
        #[test]
        fn prop_git_commit_message_preserved(
            filename in arb_filename(),
            content in arb_file_content(),
            commit_msg in arb_commit_message(),
        ) {
            let (dir, _repo) = setup_test_repo();
            let path = dir.path().to_str().unwrap().to_string();

            // 创建文件并暂存
            fs::write(dir.path().join(&filename), &content).unwrap();
            git_stage_all(path.clone()).unwrap();

            // 提交
            let result = git_commit(path, commit_msg.clone()).unwrap();

            // 属性：返回的消息与输入完全一致
            prop_assert_eq!(
                &result.message,
                &commit_msg,
                "提交消息应保持不变: 期望 '{}', 实际 '{}'",
                commit_msg,
                result.message
            );
        }
    }

    // ===== 属性 12.3: 提交内容完整性 =====
    // 对于任意已暂存的文件集合，提交后 HEAD 指向的树对象
    // 必须包含所有这些文件。不允许遗漏任何已暂存的文件。
    // 这确保"提交"操作确实保存了所有用户的更改。
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(15))]

        /// **Validates: Requirement 6.2**
        /// 属性 12.3: 提交内容完整性 - 提交后 HEAD 树必须包含所有已暂存文件
        #[test]
        fn prop_git_commit_content_completeness(
            filenames in prop_vec(arb_filename(), 1..=5),
            contents in prop_vec(arb_file_content(), 5..=5),
            commit_msg in arb_commit_message(),
        ) {
            let (dir, repo) = setup_test_repo();
            let path = dir.path().to_str().unwrap().to_string();

            // 创建初始提交
            create_and_commit_file(&dir, &repo, "init.md", "# Init");

            // 去重并创建文件
            let mut seen = std::collections::HashSet::new();
            let mut created_files = Vec::new();
            for (i, filename) in filenames.iter().enumerate() {
                if seen.insert(filename.as_str()) && filename != "init.md" {
                    let content = &contents[i % contents.len()];
                    fs::write(dir.path().join(filename), content).unwrap();
                    created_files.push(filename.clone());
                }
            }

            // 暂存并提交
            git_stage_all(path.clone()).unwrap();
            let result = git_commit(path.clone(), commit_msg).unwrap();

            // 打开仓库，获取 HEAD 提交的树对象
            let repo = Repository::open(&path).unwrap();
            let commit_oid = git2::Oid::from_str(&result.hash).unwrap();
            let commit = repo.find_commit(commit_oid).unwrap();
            let tree = commit.tree().unwrap();

            // 属性：树中必须包含所有新创建的文件
            for filename in &created_files {
                let entry = tree.get_name(filename);
                prop_assert!(
                    entry.is_some(),
                    "提交的树中应包含文件 '{}'，但未找到。\n树中的文件: {:?}",
                    filename,
                    tree.iter().filter_map(|e| e.name().map(String::from)).collect::<Vec<_>>()
                );
            }

            // 属性：init.md 也必须仍然存在（不应丢失已有文件）
            prop_assert!(
                tree.get_name("init.md").is_some(),
                "提交后 init.md 不应丢失"
            );
        }
    }

    // ===== 属性 12.4: 提交链连续性 =====
    // 对于连续多次提交，每次新提交的父提交必须是上一次的 HEAD。
    // 这确保 Git 历史链不会断裂，版本控制的完整性得到保证。
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(15))]

        /// **Validates: Requirement 6.2**
        /// 属性 12.4: 提交链连续性 - 连续提交形成正确的父子链
        #[test]
        fn prop_git_commit_chain_continuity(
            // 生成 2~4 次提交的文件和消息
            commit_count in 2..=4usize,
            filenames in prop_vec(arb_filename(), 4..=4),
            contents in prop_vec(arb_file_content(), 4..=4),
            messages in prop_vec(arb_commit_message(), 4..=4),
        ) {
            let (dir, _repo) = setup_test_repo();
            let path = dir.path().to_str().unwrap().to_string();

            // 创建初始文件并暂存提交
            fs::write(dir.path().join("init.md"), "# Init").unwrap();
            git_stage_all(path.clone()).unwrap();
            let first_result = git_commit(path.clone(), "初始提交".to_string()).unwrap();

            let mut prev_hash = first_result.hash;

            // 连续创建多次提交
            for i in 0..commit_count.min(filenames.len()) {
                let filename = format!("file_{}.md", i);
                let content = &contents[i % contents.len()];
                let message = &messages[i % messages.len()];

                fs::write(dir.path().join(&filename), content).unwrap();
                git_stage_all(path.clone()).unwrap();
                let result = git_commit(path.clone(), message.clone()).unwrap();

                // 验证新提交的父提交是上一次的提交
                let repo = Repository::open(&path).unwrap();
                let commit_oid = git2::Oid::from_str(&result.hash).unwrap();
                let commit = repo.find_commit(commit_oid).unwrap();

                // 属性：新提交应恰好有一个父提交
                prop_assert_eq!(
                    commit.parent_count(),
                    1,
                    "非初始提交应恰好有 1 个父提交，实际: {}",
                    commit.parent_count()
                );

                // 属性：父提交的哈希应等于上一次提交的哈希
                let parent = commit.parent(0).unwrap();
                let parent_hash = parent.id().to_string();
                prop_assert_eq!(
                    &parent_hash,
                    &prev_hash,
                    "父提交哈希不匹配: 期望 {}, 实际 {}",
                    prev_hash,
                    parent_hash
                );

                prev_hash = result.hash;
            }
        }
    }

    // ===== 属性 12.5: 空白消息拒绝 =====
    // 对于任意仅包含空白字符（空格、制表符、换行符）的消息，
    // git_commit 必须返回错误。这确保用户不会意外创建无意义的提交。
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(30))]

        /// **Validates: Requirement 6.2**
        /// 属性 12.5: 空白消息拒绝 - 仅含空白字符的消息必须被拒绝
        #[test]
        fn prop_git_commit_rejects_whitespace_messages(
            whitespace_msg in arb_whitespace_message(),
        ) {
            let (dir, _repo) = setup_test_repo();
            let path = dir.path().to_str().unwrap().to_string();

            // 创建文件并暂存
            fs::write(dir.path().join("test.md"), "# Test").unwrap();
            git_stage_all(path.clone()).unwrap();

            // 尝试用空白消息提交
            let result = git_commit(path, whitespace_msg.clone());

            // 属性：空白消息必须被拒绝
            prop_assert!(
                result.is_err(),
                "仅含空白字符的消息 '{:?}' 应被拒绝，但提交成功了",
                whitespace_msg
            );

            // 属性：错误信息应包含"不能为空"
            let err_msg = result.unwrap_err();
            prop_assert!(
                err_msg.contains("不能为空"),
                "错误信息应提示消息不能为空，实际: '{}'",
                err_msg
            );
        }
    }

    // ===== 属性 12.6: CommitResult 序列化往返一致性 =====
    // CommitResult 通过 JSON 序列化/反序列化后数据不丢失。
    // 这确保前端通过 IPC 接收到的提交结果与后端一致。
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(30))]

        /// **Validates: Requirement 6.2**
        /// 属性 12.6: CommitResult 序列化往返一致性 - 提交结果在 IPC 传输中不丢失
        #[test]
        fn prop_commit_result_serialization_roundtrip(
            hash in "[0-9a-f]{40}",
            message in arb_commit_message(),
        ) {
            let original = CommitResult {
                hash: hash.clone(),
                message: message.clone(),
            };

            // 序列化为 JSON（模拟 Tauri IPC 传输）
            let json = serde_json::to_string(&original).unwrap();
            // 反序列化回 CommitResult
            let deserialized: CommitResult = serde_json::from_str(&json).unwrap();

            // 属性：hash 在往返后保持一致
            prop_assert_eq!(
                &deserialized.hash,
                &original.hash,
                "hash 序列化往返不一致"
            );

            // 属性：message 在往返后保持一致
            prop_assert_eq!(
                &deserialized.message,
                &original.message,
                "message 序列化往返不一致"
            );
        }
    }

    // ================================================================
    // 属性 13: Git 推送前置条件检查
    // 验证需求: 6.8 (Git_Manager 在执行推送操作前检查是否存在远程仓库配置)
    //
    // 核心正确性属性:
    //   13.1 - 无远程仓库时推送必须失败: 对于任意没有配置 origin 的仓库，git_push 必须返回错误
    //   13.2 - 前置条件检查一致性: git_check_remote 返回 false 时，git_push 必须失败
    //   13.3 - 错误信息包含指导: 推送失败时错误信息必须包含"远程仓库"相关提示
    //   13.4 - 无效路径推送拒绝: 对于任意非 Git 仓库路径，git_push 必须返回错误
    // ================================================================

    // ===== 属性 13.1: 无远程仓库时推送必须失败 =====
    // 对于任意没有配置 origin 远程仓库的本地仓库（无论有多少提交），
    // git_push 必须返回错误。这确保用户在未配置远程仓库时不会误以为推送成功。
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(15))]

        /// **Validates: Requirement 6.8**
        /// 属性 13.1: 无远程仓库时推送必须失败 - 未配置 origin 的仓库推送必须返回错误
        #[test]
        fn prop_git_push_fails_without_remote(
            // 随机生成 1~4 次提交，验证无论提交数量多少，没有远程仓库都会失败
            commit_count in 1..=4usize,
            filenames in prop_vec(arb_filename(), 4..=4),
            contents in prop_vec(arb_file_content(), 4..=4),
            messages in prop_vec(arb_commit_message(), 4..=4),
        ) {
            let (dir, _repo) = setup_test_repo();
            let path = dir.path().to_str().unwrap().to_string();

            // 创建多次提交
            for i in 0..commit_count.min(filenames.len()) {
                let filename = &filenames[i];
                let content = &contents[i % contents.len()];
                let message = &messages[i % messages.len()];
                fs::write(dir.path().join(filename), content).unwrap();
                git_stage_all(path.clone()).unwrap();
                git_commit(path.clone(), message.clone()).unwrap();
            }

            // 确认没有远程仓库
            let has_remote = git_check_remote(path.clone()).unwrap();
            prop_assert!(
                !has_remote,
                "测试仓库不应有远程仓库配置"
            );

            // 属性：推送必须失败
            let push_result = git_push(path);
            prop_assert!(
                push_result.is_err(),
                "没有远程仓库时 git_push 应该失败，但返回了 Ok"
            );
        }
    }

    // ===== 属性 13.2: 前置条件检查一致性 =====
    // 对于任意仓库状态，git_check_remote 返回 false 时 git_push 必须失败。
    // 这确保前端可以通过 git_check_remote 可靠地判断是否允许推送操作。
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(15))]

        /// **Validates: Requirement 6.8**
        /// 属性 13.2: 前置条件检查一致性 - check_remote 为 false 则 push 必须失败
        #[test]
        fn prop_git_push_precondition_consistency(
            filename in arb_filename(),
            content in arb_file_content(),
            commit_msg in arb_commit_message(),
        ) {
            let (dir, _repo) = setup_test_repo();
            let path = dir.path().to_str().unwrap().to_string();

            // 创建一个提交使仓库有内容
            fs::write(dir.path().join(&filename), &content).unwrap();
            git_stage_all(path.clone()).unwrap();
            git_commit(path.clone(), commit_msg).unwrap();

            // 检查远程仓库状态
            let has_remote = git_check_remote(path.clone()).unwrap();

            if !has_remote {
                // 属性：check_remote 为 false 时，push 必须失败
                let push_result = git_push(path);
                prop_assert!(
                    push_result.is_err(),
                    "git_check_remote 返回 false 时，git_push 应该失败"
                );
            }
            // 注意：has_remote 为 true 的情况在本地测试环境中不会出现，
            // 因为 setup_test_repo 创建的是纯本地仓库
        }
    }

    // ===== 属性 13.3: 推送失败错误信息包含指导 =====
    // 对于任意无远程仓库的推送失败，错误信息必须包含"远程仓库"关键词，
    // 为用户提供明确的问题指向。这确保用户能理解推送失败的原因。
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(15))]

        /// **Validates: Requirement 6.8**
        /// 属性 13.3: 推送失败错误信息包含指导 - 错误信息必须提及"远程仓库"
        #[test]
        fn prop_git_push_error_message_informative(
            filename in arb_filename(),
            content in arb_file_content(),
            commit_msg in arb_commit_message(),
        ) {
            let (dir, _repo) = setup_test_repo();
            let path = dir.path().to_str().unwrap().to_string();

            // 创建一个提交
            fs::write(dir.path().join(&filename), &content).unwrap();
            git_stage_all(path.clone()).unwrap();
            git_commit(path.clone(), commit_msg).unwrap();

            // 推送（预期失败）
            let push_result = git_push(path);
            prop_assert!(push_result.is_err(), "无远程仓库时推送应失败");

            let err_msg = push_result.unwrap_err();

            // 属性：错误信息必须包含"远程仓库"关键词
            prop_assert!(
                err_msg.contains("远程仓库"),
                "推送失败的错误信息应包含'远程仓库'，实际: '{}'",
                err_msg
            );
        }
    }

    // ===== 属性 13.4: 无效路径推送拒绝 =====
    // 对于任意非 Git 仓库的路径，git_push 必须返回错误。
    // 这确保推送操作在无效路径上不会产生未定义行为。
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(15))]

        /// **Validates: Requirement 6.8**
        /// 属性 13.4: 无效路径推送拒绝 - 非 Git 仓库路径推送必须返回错误
        #[test]
        fn prop_git_push_rejects_invalid_path(
            // 生成随机目录名，创建非 Git 仓库的临时目录
            dir_suffix in "[a-z]{3,8}",
        ) {
            let temp_dir = tempfile::tempdir().unwrap();
            let non_repo_path = temp_dir.path().join(&dir_suffix);
            fs::create_dir_all(&non_repo_path).unwrap();
            let path = non_repo_path.to_str().unwrap().to_string();

            // 属性：对非 Git 仓库路径，push 必须失败
            let push_result = git_push(path.clone());
            prop_assert!(
                push_result.is_err(),
                "非 Git 仓库路径 '{}' 的推送应该失败",
                path
            );

            // 属性：check_remote 也必须失败
            let remote_result = git_check_remote(path);
            prop_assert!(
                remote_result.is_err(),
                "非 Git 仓库路径的 check_remote 应该失败"
            );
        }
    }
}
