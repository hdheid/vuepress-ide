use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

/// 创建跨平台兼容的命令
/// Windows 上 npm/pnpm/git 等是 .cmd 脚本，需要通过 cmd /C 执行
/// 同时设置 CREATE_NO_WINDOW 标志，避免弹出控制台窗口
fn create_command(program: &str) -> Command {
    let mut cmd = if cfg!(target_os = "windows") {
        let mut c = Command::new("cmd");
        c.args(["/C", program]);
        c
    } else {
        Command::new(program)
    };

    // Windows 上隐藏控制台窗口，避免闪烁
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }

    cmd
}

/// 最近打开的项目信息结构体
/// 使用 camelCase 序列化以匹配前端 TypeScript 接口
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct RecentProject {
    /// 项目名称
    pub name: String,
    /// 项目路径
    pub path: String,
    /// 最后打开时间（Unix 时间戳，毫秒）
    pub last_opened: i64,
}

/// 最近项目列表的最大数量
const MAX_RECENT_PROJECTS: usize = 10;

/// 获取最近项目配置文件的路径
/// 使用 dirs crate 获取系统数据目录，存储在 tauri-knowledge-base/recent_projects.json
fn get_recent_projects_path() -> Result<PathBuf, String> {
    let data_dir = dirs::data_dir()
        .ok_or_else(|| "无法获取系统数据目录".to_string())?;
    Ok(data_dir.join("tauri-knowledge-base").join("recent_projects.json"))
}

/// 从指定路径读取最近项目列表（内部实现）
fn load_recent_projects(config_path: &Path) -> Result<Vec<RecentProject>, String> {
    // 如果配置文件不存在，返回空列表
    if !config_path.exists() {
        return Ok(Vec::new());
    }

    // 读取并解析 JSON 文件
    let content = std::fs::read_to_string(config_path)
        .map_err(|e| format!("读取最近项目文件失败: {}", e))?;

    let projects: Vec<RecentProject> = serde_json::from_str(&content)
        .map_err(|e| format!("解析最近项目数据失败: {}", e))?;

    Ok(projects)
}

/// 添加项目到指定路径的最近项目列表（内部实现）
fn save_recent_project(config_path: &Path, project: RecentProject) -> Result<(), String> {
    // 读取现有列表（如果文件存在）
    let mut projects: Vec<RecentProject> = if config_path.exists() {
        let content = std::fs::read_to_string(config_path)
            .map_err(|e| format!("读取最近项目文件失败: {}", e))?;
        serde_json::from_str(&content).unwrap_or_default()
    } else {
        Vec::new()
    };

    // 移除已存在的相同路径项目
    projects.retain(|p| p.path != project.path);

    // 将新项目添加到列表开头
    projects.insert(0, project);

    // 截断到最大数量
    projects.truncate(MAX_RECENT_PROJECTS);

    // 确保目录存在
    if let Some(parent) = config_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("创建配置目录失败: {}", e))?;
    }

    // 写入 JSON 文件
    let json = serde_json::to_string_pretty(&projects)
        .map_err(|e| format!("序列化最近项目数据失败: {}", e))?;

    std::fs::write(config_path, json)
        .map_err(|e| format!("写入最近项目文件失败: {}", e))?;

    Ok(())
}

/// 获取最近打开的项目列表
///
/// 从配置文件中读取最近打开的项目列表，按最后打开时间降序排列。
/// 如果配置文件不存在，返回空列表。
///
/// # 返回值
/// - `Ok(Vec<RecentProject>)` - 最近项目列表
/// - `Err(String)` - 读取失败时的错误信息
///
/// # 需求
/// - 4.14: 在欢迎界面显示最近打开的项目列表（最多 10 个）
/// - 4.16: 在项目列表中显示项目名称、路径和最后打开时间
#[tauri::command]
pub async fn get_recent_projects() -> Result<Vec<RecentProject>, String> {
    let config_path = get_recent_projects_path()?;
    load_recent_projects(&config_path)
}

/// 添加项目到最近打开列表
///
/// 将项目添加到最近打开列表的开头。如果列表中已存在相同路径的项目，
/// 先移除旧记录再添加新记录。列表最多保留 10 个项目。
///
/// # 参数
/// - `project` - 要添加的最近项目信息
///
/// # 返回值
/// - `Ok(())` - 添加成功
/// - `Err(String)` - 添加失败时的错误信息
///
/// # 需求
/// - 4.13: 项目打开成功后保存项目路径到最近打开列表
/// - 4.14: 最多保留 10 个最近项目
#[tauri::command]
pub async fn add_recent_project(project: RecentProject) -> Result<(), String> {
    let config_path = get_recent_projects_path()?;
    save_recent_project(&config_path, project)
}

/// 项目验证结果结构体
/// 包含项目的各项验证信息
///
/// 支持两种 VuePress 项目结构：
/// - 标准结构：根目录下 .vuepress/config.ts|js
/// - Theme Plume 结构：docs/.vuepress/config.ts|js（含 plume.config.ts）
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ProjectValidation {
    /// 项目是否为有效的 VuePress 项目
    pub is_valid: bool,
    /// 是否存在 package.json 文件
    pub has_package_json: bool,
    /// 是否存在 VuePress 配置文件（config.ts 或 config.js）
    pub has_vuepress_config: bool,
    /// 是否为 Theme Plume 项目（存在 plume.config.ts）
    pub is_theme_plume: bool,
    /// VuePress 配置文件所在的目录路径（相对于项目根目录）
    /// 例如 ".vuepress" 或 "docs/.vuepress"
    pub vuepress_config_dir: Option<String>,
    /// 文档目录路径（相对于项目根目录）
    /// 例如 "." 或 "docs"
    pub docs_dir: Option<String>,
    /// 项目名称（从 package.json 中读取）
    pub project_name: Option<String>,
}

/// 检查指定目录下是否存在 VuePress 配置文件（config.ts 或 config.js）
///
/// # 参数
/// - `vuepress_dir` - .vuepress 目录的路径
///
/// # 返回值
/// - `true` 如果存在 config.ts 或 config.js
fn has_vuepress_config_in(vuepress_dir: &Path) -> bool {
    let config_ts = vuepress_dir.join("config.ts");
    let config_js = vuepress_dir.join("config.js");
    (config_ts.exists() && config_ts.is_file())
        || (config_js.exists() && config_js.is_file())
}

/// 检查指定 .vuepress 目录下是否存在 plume.config.ts（Theme Plume 标识）
///
/// # 参数
/// - `vuepress_dir` - .vuepress 目录的路径
///
/// # 返回值
/// - `true` 如果存在 plume.config.ts
fn has_plume_config_in(vuepress_dir: &Path) -> bool {
    let plume_config = vuepress_dir.join("plume.config.ts");
    plume_config.exists() && plume_config.is_file()
}

/// 验证指定路径是否为有效的 VuePress 项目
///
/// 支持两种项目结构的检测：
///
/// 1. Theme Plume 结构（优先检测）：
///    - package.json（必需）
///    - docs/.vuepress/config.ts 或 config.js（必需）
///    - docs/.vuepress/plume.config.ts（Theme Plume 标识）
///
/// 2. 标准 VuePress 结构：
///    - package.json（必需）
///    - .vuepress/config.ts 或 .vuepress/config.js（必需）
///
/// # 参数
/// - `path` - 项目目录的绝对路径
///
/// # 返回值
/// - `Ok(ProjectValidation)` - 验证结果
/// - `Err(String)` - 验证过程中出错（如路径不存在）
///
/// # 需求
/// - 4.11: 验证文件夹是否为有效的 VuePress 项目
/// - 3.1: 项目创建向导的验证上下文
/// - 13.1: 检测 package.json 和 VuePress 配置文件
#[tauri::command]
pub async fn validate_project(path: String) -> Result<ProjectValidation, String> {
    let project_path = Path::new(&path);

    // 检查路径是否存在
    if !project_path.exists() {
        return Err(format!("路径不存在: {}", path));
    }

    // 检查路径是否为目录
    if !project_path.is_dir() {
        return Err(format!("路径不是一个目录: {}", path));
    }

    // 检查 package.json 是否存在
    let package_json_path = project_path.join("package.json");
    let has_package_json = package_json_path.exists() && package_json_path.is_file();

    // 优先检测 Theme Plume 结构：docs/.vuepress/
    let docs_vuepress_dir = project_path.join("docs").join(".vuepress");
    // 其次检测标准结构：.vuepress/
    let root_vuepress_dir = project_path.join(".vuepress");

    // 确定配置文件位置和项目类型
    let (has_vuepress_config, is_theme_plume, vuepress_config_dir, docs_dir) =
        if docs_vuepress_dir.is_dir() && has_vuepress_config_in(&docs_vuepress_dir) {
            // Theme Plume 结构：docs/.vuepress/config.ts|js
            let is_plume = has_plume_config_in(&docs_vuepress_dir);
            (
                true,
                is_plume,
                Some("docs/.vuepress".to_string()),
                Some("docs".to_string()),
            )
        } else if root_vuepress_dir.is_dir() && has_vuepress_config_in(&root_vuepress_dir) {
            // 标准结构：.vuepress/config.ts|js
            let is_plume = has_plume_config_in(&root_vuepress_dir);
            (
                true,
                is_plume,
                Some(".vuepress".to_string()),
                Some(".".to_string()),
            )
        } else {
            // 未找到任何 VuePress 配置
            (false, false, None, None)
        };

    // 尝试从 package.json 中读取项目名称
    let project_name = if has_package_json {
        read_project_name(&package_json_path)
    } else {
        None
    };

    // 判断项目是否有效：必须同时存在 package.json 和 VuePress 配置文件
    let is_valid = has_package_json && has_vuepress_config;

    Ok(ProjectValidation {
        is_valid,
        has_package_json,
        has_vuepress_config,
        is_theme_plume,
        vuepress_config_dir,
        docs_dir,
        project_name,
    })
}

/// 从 package.json 文件中读取项目名称
///
/// # 参数
/// - `package_json_path` - package.json 文件的路径
///
/// # 返回值
/// - `Some(String)` - 成功读取到项目名称
/// - `None` - 读取失败或 name 字段不存在
fn read_project_name(package_json_path: &Path) -> Option<String> {
    // 读取文件内容
    let content = std::fs::read_to_string(package_json_path).ok()?;

    // 解析 JSON
    let json: serde_json::Value = serde_json::from_str(&content).ok()?;

    // 提取 name 字段
    json.get("name")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
}

/// 列出指定目录下的所有直接子目录名称
///
/// 用于项目创建向导中，在 PTY 进程启动前后对比目录变化，
/// 从而识别新创建的项目目录。
///
/// # 参数
/// - `path` - 要扫描的父目录路径
///
/// # 返回值
/// - 成功时返回子目录名称列表（仅目录名，非完整路径）
/// - 失败时返回错误信息
///
/// 需求: 3.11 - 项目创建成功后自动检测新创建的项目目录
#[tauri::command]
pub async fn list_subdirectories(path: String) -> Result<Vec<String>, String> {
    let dir_path = Path::new(&path);

    // 检查路径是否存在且为目录
    if !dir_path.exists() {
        return Err(format!("路径不存在: {}", path));
    }
    if !dir_path.is_dir() {
        return Err(format!("路径不是目录: {}", path));
    }

    // 读取目录内容，仅保留子目录
    let mut subdirs = Vec::new();
    let entries = std::fs::read_dir(dir_path)
        .map_err(|e| format!("读取目录失败: {}", e))?;

    for entry in entries {
        let entry = entry.map_err(|e| format!("读取目录项失败: {}", e))?;
        let file_type = entry.file_type()
            .map_err(|e| format!("获取文件类型失败: {}", e))?;

        if file_type.is_dir() {
            if let Some(name) = entry.file_name().to_str() {
                // 跳过隐藏目录（以 . 开头）
                if !name.starts_with('.') {
                    subdirs.push(name.to_string());
                }
            }
        }
    }

    Ok(subdirs)
}

/// 项目创建配置结构体
/// 包含创建 VuePress 项目所需的所有配置信息
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ProjectCreationConfig {
    /// 项目保存的父目录
    pub parent_dir: String,
    /// 项目名称/目录名
    pub project_name: String,
    /// 站点名称
    pub site_name: String,
    /// 站点描述
    pub site_description: String,
    /// 是否使用多语言
    pub use_multi_language: bool,
    /// 默认语言
    pub default_language: String,
    /// 是否使用 TypeScript
    pub use_type_script: bool,
    /// 打包工具 (vite / webpack)
    pub bundler: String,
    /// 部署方式
    pub deployment: String,
    /// 是否初始化 Git 仓库
    pub init_git: bool,
    /// 是否自动安装依赖
    pub auto_install: bool,
    /// 包管理器 (npm / pnpm)
    pub package_manager: String,
}

/// 项目创建结果结构体
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ProjectCreationResult {
    /// 是否创建成功
    pub success: bool,
    /// 创建的项目路径
    pub project_path: String,
    /// 输出日志
    pub logs: Vec<String>,
    /// 错误信息（如果失败）
    pub error: Option<String>,
}

/// 根据配置构建 VuePress Theme Plume 创建命令的参数
///
/// 使用 `create vuepress-theme-plume@latest` 命令，
/// 通过 `--` 传递非交互模式参数。
///
/// # 参数
/// - `config` - 项目创建配置
///
/// # 返回值
/// 命令参数列表
pub fn build_creation_args(config: &ProjectCreationConfig) -> Vec<String> {
    let mut args = Vec::new();

    // 基础命令：create vuepress-theme-plume@latest
    args.push("create".to_string());
    args.push("vuepress-theme-plume@latest".to_string());

    // 项目目录名
    args.push(config.project_name.clone());

    // 注意：create-vuepress-theme-plume CLI 使用 @clack/prompts 交互式提示，
    // 不支持通过命令行参数传递 --name、--description 等配置。
    // 只传递项目目录名，其余配置由 CLI 使用默认值。

    args
}

/// 创建 VuePress 项目
///
/// 使用配置的包管理器执行 `create vuepress-theme-plume@latest` 命令，
/// 在指定的父目录下创建新的 VuePress 项目。
///
/// # 参数
/// - `config` - 项目创建配置
///
/// # 返回值
/// - `Ok(ProjectCreationResult)` - 创建结果（包含成功/失败状态和日志）
/// - `Err(String)` - 创建过程中出错
///
/// # 需求
/// - 4.4: 使用配置的包管理器执行创建命令
/// - 4.5: 以非交互模式传递配置参数
/// - 4.6: 在创建过程中显示实时日志输出
#[tauri::command]
pub async fn create_vuepress_project(
    config: ProjectCreationConfig,
) -> Result<ProjectCreationResult, String> {
    let parent_dir = Path::new(&config.parent_dir);

    // 验证父目录存在
    if !parent_dir.exists() {
        return Err(format!("父目录不存在: {}", config.parent_dir));
    }

    if !parent_dir.is_dir() {
        return Err(format!("路径不是目录: {}", config.parent_dir));
    }

    // 检查目标项目目录是否已存在
    let project_path = parent_dir.join(&config.project_name);
    if project_path.exists() {
        return Err(format!(
            "项目目录已存在: {}",
            project_path.display()
        ));
    }

    let mut logs = Vec::new();
    let package_manager = &config.package_manager;

    // 构建创建命令参数
    let args = build_creation_args(&config);

    logs.push(format!(
        "执行命令: {} {}",
        package_manager,
        args.join(" ")
    ));

    // 执行创建命令
    let output = create_command(package_manager)
        .args(&args)
        .current_dir(parent_dir)
        .output()
        .map_err(|e| format!("执行 {} 命令失败: {}", package_manager, e))?;

    // 收集标准输出
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    if !stdout.is_empty() {
        for line in stdout.lines() {
            logs.push(line.to_string());
        }
    }

    // 收集标准错误输出
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    if !stderr.is_empty() {
        for line in stderr.lines() {
            logs.push(format!("[stderr] {}", line));
        }
    }

    // 检查命令执行结果
    if !output.status.success() {
        let error_msg = if !stderr.is_empty() {
            stderr.trim().to_string()
        } else {
            format!("命令退出码: {:?}", output.status.code())
        };

        return Ok(ProjectCreationResult {
            success: false,
            project_path: project_path.to_string_lossy().to_string(),
            logs,
            error: Some(error_msg),
        });
    }

    // 如果需要安装依赖且创建命令未自动安装
    if config.auto_install && project_path.exists() {
        let node_modules = project_path.join("node_modules");
        if !node_modules.exists() {
            logs.push(format!("正在安装依赖: {} install", package_manager));

            let install_output = create_command(package_manager)
                .arg("install")
                .current_dir(&project_path)
                .output()
                .map_err(|e| format!("安装依赖失败: {}", e))?;

            let install_stdout = String::from_utf8_lossy(&install_output.stdout).to_string();
            if !install_stdout.is_empty() {
                for line in install_stdout.lines() {
                    logs.push(line.to_string());
                }
            }

            if !install_output.status.success() {
                let install_stderr = String::from_utf8_lossy(&install_output.stderr).to_string();
                logs.push(format!("[警告] 依赖安装可能未完成: {}", install_stderr.trim()));
            } else {
                logs.push("依赖安装完成".to_string());
            }
        }
    }

    // 如果需要初始化 Git 仓库
    if config.init_git && project_path.exists() {
        let git_dir = project_path.join(".git");
        if !git_dir.exists() {
            logs.push("正在初始化 Git 仓库...".to_string());

            let git_output = create_command("git")
                .args(["init"])
                .current_dir(&project_path)
                .output();

            match git_output {
                Ok(output) if output.status.success() => {
                    logs.push("Git 仓库初始化完成".to_string());
                }
                Ok(_) => {
                    logs.push("[警告] Git 仓库初始化失败".to_string());
                }
                Err(e) => {
                    logs.push(format!("[警告] 无法执行 git 命令: {}", e));
                }
            }
        }
    }

    Ok(ProjectCreationResult {
        success: true,
        project_path: project_path.to_string_lossy().to_string(),
        logs,
        error: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    /// 辅助函数：创建临时目录用于测试
    fn create_temp_dir() -> TempDir {
        TempDir::new().expect("创建临时目录失败")
    }

    /// 辅助函数：创建临时的最近项目配置文件路径
    fn temp_recent_projects_path(temp_dir: &TempDir) -> PathBuf {
        temp_dir.path().join("recent_projects.json")
    }

    /// 测试：路径不存在时应返回错误
    #[tokio::test]
    async fn test_validate_project_path_not_exists() {
        let result = validate_project("/nonexistent/path/12345".to_string()).await;
        assert!(result.is_err(), "不存在的路径应该返回错误");
        assert!(
            result.unwrap_err().contains("路径不存在"),
            "错误信息应包含'路径不存在'"
        );
    }

    /// 测试：路径是文件而非目录时应返回错误
    #[tokio::test]
    async fn test_validate_project_path_is_file() {
        let temp_dir = create_temp_dir();
        let file_path = temp_dir.path().join("test_file.txt");
        fs::write(&file_path, "test").expect("创建测试文件失败");

        let result = validate_project(file_path.to_string_lossy().to_string()).await;
        assert!(result.is_err(), "文件路径应该返回错误");
        assert!(
            result.unwrap_err().contains("不是一个目录"),
            "错误信息应包含'不是一个目录'"
        );
    }

    /// 测试：空目录应返回无效项目
    #[tokio::test]
    async fn test_validate_project_empty_dir() {
        let temp_dir = create_temp_dir();

        let result = validate_project(temp_dir.path().to_string_lossy().to_string()).await;
        assert!(result.is_ok(), "空目录应该返回 Ok");

        let validation = result.unwrap();
        assert!(!validation.is_valid, "空目录不应该是有效项目");
        assert!(!validation.has_package_json, "空目录不应该有 package.json");
        assert!(!validation.has_vuepress_config, "空目录不应该有 VuePress 配置");
        assert!(!validation.is_theme_plume, "空目录不应该是 Theme Plume 项目");
        assert!(validation.vuepress_config_dir.is_none(), "空目录不应该有配置目录");
        assert!(validation.docs_dir.is_none(), "空目录不应该有文档目录");
        assert!(validation.project_name.is_none(), "空目录不应该有项目名称");
    }

    /// 测试：只有 package.json 时应返回无效项目
    #[tokio::test]
    async fn test_validate_project_only_package_json() {
        let temp_dir = create_temp_dir();
        let package_json = r#"{"name": "test-project", "version": "1.0.0"}"#;
        fs::write(temp_dir.path().join("package.json"), package_json)
            .expect("创建 package.json 失败");

        let result = validate_project(temp_dir.path().to_string_lossy().to_string()).await;
        let validation = result.unwrap();

        assert!(!validation.is_valid, "只有 package.json 不应该是有效项目");
        assert!(validation.has_package_json, "应该检测到 package.json");
        assert!(!validation.has_vuepress_config, "不应该检测到 VuePress 配置");
        assert_eq!(
            validation.project_name,
            Some("test-project".to_string()),
            "应该读取到项目名称"
        );
    }

    /// 测试：完整的 VuePress 项目（config.ts，标准结构）应返回有效
    #[tokio::test]
    async fn test_validate_project_valid_with_config_ts() {
        let temp_dir = create_temp_dir();

        // 创建 package.json
        let package_json = r#"{"name": "my-vuepress-site", "version": "1.0.0"}"#;
        fs::write(temp_dir.path().join("package.json"), package_json)
            .expect("创建 package.json 失败");

        // 创建 .vuepress/config.ts（标准结构）
        let vuepress_dir = temp_dir.path().join(".vuepress");
        fs::create_dir_all(&vuepress_dir).expect("创建 .vuepress 目录失败");
        fs::write(vuepress_dir.join("config.ts"), "export default {}")
            .expect("创建 config.ts 失败");

        let result = validate_project(temp_dir.path().to_string_lossy().to_string()).await;
        let validation = result.unwrap();

        assert!(validation.is_valid, "完整的 VuePress 项目应该是有效的");
        assert!(validation.has_package_json, "应该检测到 package.json");
        assert!(validation.has_vuepress_config, "应该检测到 VuePress 配置");
        assert!(!validation.is_theme_plume, "标准结构不应该是 Theme Plume");
        assert_eq!(validation.vuepress_config_dir, Some(".vuepress".to_string()));
        assert_eq!(validation.docs_dir, Some(".".to_string()));
        assert_eq!(
            validation.project_name,
            Some("my-vuepress-site".to_string())
        );
    }

    /// 测试：Theme Plume 结构（docs/.vuepress/）应返回有效
    #[tokio::test]
    async fn test_validate_project_valid_theme_plume() {
        let temp_dir = create_temp_dir();

        // 创建 package.json
        let package_json = r#"{"name": "my-plume-site", "version": "1.0.0"}"#;
        fs::write(temp_dir.path().join("package.json"), package_json)
            .expect("创建 package.json 失败");

        // 创建 docs/.vuepress/config.ts 和 plume.config.ts（Theme Plume 结构）
        let vuepress_dir = temp_dir.path().join("docs").join(".vuepress");
        fs::create_dir_all(&vuepress_dir).expect("创建 docs/.vuepress 目录失败");
        fs::write(vuepress_dir.join("config.ts"), "export default {}")
            .expect("创建 config.ts 失败");
        fs::write(vuepress_dir.join("plume.config.ts"), "export default {}")
            .expect("创建 plume.config.ts 失败");

        let result = validate_project(temp_dir.path().to_string_lossy().to_string()).await;
        let validation = result.unwrap();

        assert!(validation.is_valid, "Theme Plume 项目应该是有效的");
        assert!(validation.has_vuepress_config, "应该检测到 VuePress 配置");
        assert!(validation.is_theme_plume, "应该检测到 Theme Plume");
        assert_eq!(validation.vuepress_config_dir, Some("docs/.vuepress".to_string()));
        assert_eq!(validation.docs_dir, Some("docs".to_string()));
        assert_eq!(
            validation.project_name,
            Some("my-plume-site".to_string())
        );
    }

    /// 测试：docs/.vuepress/ 结构但没有 plume.config.ts 时，不标记为 Theme Plume
    #[tokio::test]
    async fn test_validate_project_docs_vuepress_without_plume() {
        let temp_dir = create_temp_dir();

        let package_json = r#"{"name": "docs-site", "version": "1.0.0"}"#;
        fs::write(temp_dir.path().join("package.json"), package_json)
            .expect("创建 package.json 失败");

        // 创建 docs/.vuepress/config.ts 但不创建 plume.config.ts
        let vuepress_dir = temp_dir.path().join("docs").join(".vuepress");
        fs::create_dir_all(&vuepress_dir).expect("创建 docs/.vuepress 目录失败");
        fs::write(vuepress_dir.join("config.ts"), "export default {}")
            .expect("创建 config.ts 失败");

        let result = validate_project(temp_dir.path().to_string_lossy().to_string()).await;
        let validation = result.unwrap();

        assert!(validation.is_valid, "项目应该是有效的");
        assert!(!validation.is_theme_plume, "没有 plume.config.ts 不应标记为 Theme Plume");
        assert_eq!(validation.vuepress_config_dir, Some("docs/.vuepress".to_string()));
        assert_eq!(validation.docs_dir, Some("docs".to_string()));
    }

    /// 测试：同时存在两种结构时，优先检测 docs/.vuepress/
    #[tokio::test]
    async fn test_validate_project_docs_vuepress_takes_priority() {
        let temp_dir = create_temp_dir();

        let package_json = r#"{"name": "dual-site", "version": "1.0.0"}"#;
        fs::write(temp_dir.path().join("package.json"), package_json)
            .expect("创建 package.json 失败");

        // 同时创建两种结构
        let root_vuepress = temp_dir.path().join(".vuepress");
        fs::create_dir_all(&root_vuepress).unwrap();
        fs::write(root_vuepress.join("config.ts"), "export default {}").unwrap();

        let docs_vuepress = temp_dir.path().join("docs").join(".vuepress");
        fs::create_dir_all(&docs_vuepress).unwrap();
        fs::write(docs_vuepress.join("config.ts"), "export default {}").unwrap();
        fs::write(docs_vuepress.join("plume.config.ts"), "export default {}").unwrap();

        let result = validate_project(temp_dir.path().to_string_lossy().to_string()).await;
        let validation = result.unwrap();

        assert!(validation.is_valid, "项目应该是有效的");
        assert!(validation.is_theme_plume, "应优先检测到 Theme Plume");
        assert_eq!(validation.vuepress_config_dir, Some("docs/.vuepress".to_string()),
            "应优先使用 docs/.vuepress 路径");
        assert_eq!(validation.docs_dir, Some("docs".to_string()));
    }

    /// 测试：完整的 VuePress 项目（config.js 回退）应返回有效
    #[tokio::test]
    async fn test_validate_project_valid_with_config_js() {
        let temp_dir = create_temp_dir();

        // 创建 package.json
        let package_json = r#"{"name": "my-js-site", "version": "1.0.0"}"#;
        fs::write(temp_dir.path().join("package.json"), package_json)
            .expect("创建 package.json 失败");

        // 创建 .vuepress/config.js（使用 JS 而非 TS）
        let vuepress_dir = temp_dir.path().join(".vuepress");
        fs::create_dir_all(&vuepress_dir).expect("创建 .vuepress 目录失败");
        fs::write(vuepress_dir.join("config.js"), "module.exports = {}")
            .expect("创建 config.js 失败");

        let result = validate_project(temp_dir.path().to_string_lossy().to_string()).await;
        let validation = result.unwrap();

        assert!(validation.is_valid, "使用 config.js 的项目也应该是有效的");
        assert!(validation.has_vuepress_config, "应该检测到 config.js");
    }

    /// 测试：package.json 中没有 name 字段时，project_name 应为 None
    #[tokio::test]
    async fn test_validate_project_no_name_in_package_json() {
        let temp_dir = create_temp_dir();

        // 创建没有 name 字段的 package.json
        let package_json = r#"{"version": "1.0.0", "description": "test"}"#;
        fs::write(temp_dir.path().join("package.json"), package_json)
            .expect("创建 package.json 失败");

        let result = validate_project(temp_dir.path().to_string_lossy().to_string()).await;
        let validation = result.unwrap();

        assert!(validation.has_package_json, "应该检测到 package.json");
        assert!(
            validation.project_name.is_none(),
            "没有 name 字段时 project_name 应为 None"
        );
    }

    /// 测试：package.json 内容无效时，project_name 应为 None
    #[tokio::test]
    async fn test_validate_project_invalid_package_json() {
        let temp_dir = create_temp_dir();

        // 创建无效的 package.json
        fs::write(temp_dir.path().join("package.json"), "这不是有效的 JSON")
            .expect("创建 package.json 失败");

        let result = validate_project(temp_dir.path().to_string_lossy().to_string()).await;
        let validation = result.unwrap();

        assert!(validation.has_package_json, "文件存在，应该检测到 package.json");
        assert!(
            validation.project_name.is_none(),
            "无效 JSON 时 project_name 应为 None"
        );
    }

    /// 测试：ProjectValidation 结构体的序列化/反序列化
    #[test]
    fn test_project_validation_serialization() {
        let validation = ProjectValidation {
            is_valid: true,
            has_package_json: true,
            has_vuepress_config: true,
            is_theme_plume: true,
            vuepress_config_dir: Some("docs/.vuepress".to_string()),
            docs_dir: Some("docs".to_string()),
            project_name: Some("test-project".to_string()),
        };

        // 序列化
        let json = serde_json::to_string(&validation).expect("序列化应该成功");

        // 反序列化
        let deserialized: ProjectValidation =
            serde_json::from_str(&json).expect("反序列化应该成功");

        // 验证数据一致性
        assert_eq!(validation.is_valid, deserialized.is_valid);
        assert_eq!(validation.has_package_json, deserialized.has_package_json);
        assert_eq!(validation.has_vuepress_config, deserialized.has_vuepress_config);
        assert_eq!(validation.is_theme_plume, deserialized.is_theme_plume);
        assert_eq!(validation.vuepress_config_dir, deserialized.vuepress_config_dir);
        assert_eq!(validation.docs_dir, deserialized.docs_dir);
        assert_eq!(validation.project_name, deserialized.project_name);
    }

    // ===== 最近项目管理相关测试 =====

    /// 测试：RecentProject 结构体使用 camelCase 序列化
    #[test]
    fn test_recent_project_serialization_camel_case() {
        let project = RecentProject {
            name: "测试项目".to_string(),
            path: "/home/user/test-project".to_string(),
            last_opened: 1700000000000,
        };

        // 序列化
        let json = serde_json::to_string(&project).expect("序列化应该成功");

        // 验证使用 camelCase（lastOpened 而非 last_opened）
        assert!(json.contains("lastOpened"), "JSON 应使用 camelCase 格式");
        assert!(!json.contains("last_opened"), "JSON 不应使用 snake_case 格式");

        // 反序列化
        let deserialized: RecentProject =
            serde_json::from_str(&json).expect("反序列化应该成功");
        assert_eq!(project.name, deserialized.name);
        assert_eq!(project.path, deserialized.path);
        assert_eq!(project.last_opened, deserialized.last_opened);
    }

    /// 测试：获取最近项目 - 配置文件不存在时返回空列表
    #[test]
    fn test_get_recent_projects_no_file() {
        let temp_dir = create_temp_dir();
        let config_path = temp_recent_projects_path(&temp_dir);
        let result = load_recent_projects(&config_path);
        assert!(result.is_ok(), "获取最近项目应该成功");
        assert!(result.unwrap().is_empty(), "配置文件不存在时应返回空列表");
    }

    /// 测试：添加最近项目并读取
    #[test]
    fn test_add_and_get_recent_projects() {
        let temp_dir = create_temp_dir();
        let config_path = temp_recent_projects_path(&temp_dir);

        let test_project = RecentProject {
            name: "集成测试项目".to_string(),
            path: "/some/test/path".to_string(),
            last_opened: 1700000000000,
        };

        save_recent_project(&config_path, test_project.clone()).expect("添加最近项目应该成功");

        let projects = load_recent_projects(&config_path).expect("获取最近项目应该成功");
        let found = projects.iter().any(|p| p.path == test_project.path);
        assert!(found, "最近项目列表应包含刚添加的项目");
    }

    /// 测试：添加重复路径的项目应更新而非重复
    #[test]
    fn test_add_duplicate_project_updates() {
        let temp_dir = create_temp_dir();
        let config_path = temp_recent_projects_path(&temp_dir);
        let unique_path = "/tmp/test-duplicate-project".to_string();

        let project_v1 = RecentProject {
            name: "项目 V1".to_string(),
            path: unique_path.clone(),
            last_opened: 1700000000000,
        };
        save_recent_project(&config_path, project_v1).expect("第一次添加应成功");

        let project_v2 = RecentProject {
            name: "项目 V2".to_string(),
            path: unique_path.clone(),
            last_opened: 1700000001000,
        };
        save_recent_project(&config_path, project_v2).expect("第二次添加应成功");

        let projects = load_recent_projects(&config_path).expect("获取列表应成功");
        let matching: Vec<_> = projects.iter().filter(|p| p.path == unique_path).collect();
        assert_eq!(matching.len(), 1, "相同路径的项目应该只出现一次");
        assert_eq!(matching[0].name, "项目 V2", "应保留最新添加的项目信息");
    }

    /// 测试：最近项目列表最多保留 10 个
    #[test]
    fn test_recent_projects_max_limit() {
        let temp_dir = create_temp_dir();
        let config_path = temp_recent_projects_path(&temp_dir);

        for i in 0..12 {
            let project = RecentProject {
                name: format!("限制测试项目 {}", i),
                path: format!("/tmp/test-limit-{}", i),
                last_opened: 1700000000000 + i as i64,
            };
            save_recent_project(&config_path, project).expect("添加项目应成功");
        }

        let projects = load_recent_projects(&config_path).expect("获取列表应成功");
        assert!(
            projects.len() <= MAX_RECENT_PROJECTS,
            "最近项目列表不应超过 {} 个，实际: {}",
            MAX_RECENT_PROJECTS,
            projects.len()
        );
    }

    /// 测试：get_recent_projects_path 返回有效路径
    #[test]
    fn test_get_recent_projects_path() {
        let result = get_recent_projects_path();
        assert!(result.is_ok(), "应该能获取到配置文件路径");

        let path = result.unwrap();
        assert!(
            path.to_string_lossy().contains("tauri-knowledge-base"),
            "路径应包含应用名称"
        );
        assert!(
            path.to_string_lossy().ends_with("recent_projects.json"),
            "路径应以 recent_projects.json 结尾"
        );
    }

    /// 属性测试模块：验证 validate_project 函数的正确性
    /// **Validates: Requirements 3.1, 4.11, 13.1**
    mod prop_tests {
        use super::*;
        use proptest::prelude::*;
        use std::fs;
        use tempfile::TempDir;

        /// 辅助函数：创建 tokio 运行时，用于在 proptest 中运行异步函数
        fn rt() -> tokio::runtime::Runtime {
            tokio::runtime::Runtime::new().expect("创建 tokio 运行时失败")
        }

        /// 配置文件类型枚举，用于生成随机的 VuePress 配置组合
        #[derive(Debug, Clone)]
        enum ConfigFileType {
            /// 标准结构：仅 .vuepress/config.ts
            RootTsOnly,
            /// 标准结构：仅 .vuepress/config.js
            RootJsOnly,
            /// 标准结构：同时存在 config.ts 和 config.js
            RootBoth,
            /// Theme Plume 结构：docs/.vuepress/config.ts + plume.config.ts
            DocsPlume,
            /// docs 结构但无 plume：docs/.vuepress/config.ts
            DocsNonPlume,
            /// 不存在任何配置文件
            Neither,
        }

        /// 生成随机的配置文件类型策略
        fn config_file_type_strategy() -> impl Strategy<Value = ConfigFileType> {
            prop_oneof![
                Just(ConfigFileType::RootTsOnly),
                Just(ConfigFileType::RootJsOnly),
                Just(ConfigFileType::RootBoth),
                Just(ConfigFileType::DocsPlume),
                Just(ConfigFileType::DocsNonPlume),
                Just(ConfigFileType::Neither),
            ]
        }

        /// 在临时目录中根据配置类型创建 VuePress 配置文件
        fn setup_vuepress_config(dir: &Path, config_type: &ConfigFileType) {
            match config_type {
                ConfigFileType::RootTsOnly => {
                    let vuepress_dir = dir.join(".vuepress");
                    fs::create_dir_all(&vuepress_dir).unwrap();
                    fs::write(vuepress_dir.join("config.ts"), "export default {}").unwrap();
                }
                ConfigFileType::RootJsOnly => {
                    let vuepress_dir = dir.join(".vuepress");
                    fs::create_dir_all(&vuepress_dir).unwrap();
                    fs::write(vuepress_dir.join("config.js"), "module.exports = {}").unwrap();
                }
                ConfigFileType::RootBoth => {
                    let vuepress_dir = dir.join(".vuepress");
                    fs::create_dir_all(&vuepress_dir).unwrap();
                    fs::write(vuepress_dir.join("config.ts"), "export default {}").unwrap();
                    fs::write(vuepress_dir.join("config.js"), "module.exports = {}").unwrap();
                }
                ConfigFileType::DocsPlume => {
                    // Theme Plume 结构：docs/.vuepress/ 含 plume.config.ts
                    let vuepress_dir = dir.join("docs").join(".vuepress");
                    fs::create_dir_all(&vuepress_dir).unwrap();
                    fs::write(vuepress_dir.join("config.ts"), "export default {}").unwrap();
                    fs::write(vuepress_dir.join("plume.config.ts"), "export default {}").unwrap();
                }
                ConfigFileType::DocsNonPlume => {
                    // docs 结构但无 plume.config.ts
                    let vuepress_dir = dir.join("docs").join(".vuepress");
                    fs::create_dir_all(&vuepress_dir).unwrap();
                    fs::write(vuepress_dir.join("config.ts"), "export default {}").unwrap();
                }
                ConfigFileType::Neither => {
                    // 不创建任何配置文件
                }
            }
        }

        // ===== 属性 1: 有效性一致性属性 =====
        // 对于任意 (has_package_json, has_vuepress_config) 组合，
        // is_valid 必须等于 has_package_json && has_vuepress_config
        proptest! {
            /// **Validates: Requirements 3.1, 4.11, 13.1**
            /// 属性 1: 有效性一致性 - is_valid 必须等于 has_package_json && has_vuepress_config
            #[test]
            fn prop_validity_consistency(
                has_pkg in any::<bool>(),
                config_type in config_file_type_strategy(),
            ) {
                let rt = rt();
                let validation = rt.block_on(async {
                    let temp_dir = TempDir::new().expect("创建临时目录失败");
                    let dir = temp_dir.path();

                    // 根据参数创建 package.json
                    if has_pkg {
                        fs::write(
                            dir.join("package.json"),
                            r#"{"name": "test", "version": "1.0.0"}"#,
                        ).unwrap();
                    }

                    // 根据配置类型创建 VuePress 配置文件
                    setup_vuepress_config(dir, &config_type);

                    // 执行验证
                    let result = validate_project(dir.to_string_lossy().to_string()).await;
                    result.expect("目录验证不应返回错误")
                });

                // 核心不变量：is_valid == has_package_json && has_vuepress_config
                prop_assert_eq!(
                    validation.is_valid,
                    validation.has_package_json && validation.has_vuepress_config,
                    "is_valid 必须等于 has_package_json && has_vuepress_config"
                );

                // 验证 has_package_json 与实际文件一致
                prop_assert_eq!(
                    validation.has_package_json,
                    has_pkg,
                    "has_package_json 应与实际文件存在状态一致"
                );
            }
        }

        // ===== 属性 2: 配置检测完整性属性 =====
        // 如果 .vuepress/config.ts 或 .vuepress/config.js 存在，
        // has_vuepress_config 必须为 true
        proptest! {
            /// **Validates: Requirements 4.11, 13.1**
            /// 属性 2: 配置检测完整性 - 任何 config.ts/config.js 组合都应被正确检测
            #[test]
            fn prop_config_detection_completeness(
                config_type in config_file_type_strategy(),
            ) {
                let rt = rt();
                let validation = rt.block_on(async {
                    let temp_dir = TempDir::new().expect("创建临时目录失败");
                    let dir = temp_dir.path();

                    // 创建 package.json（确保目录有效）
                    fs::write(
                        dir.join("package.json"),
                        r#"{"name": "test", "version": "1.0.0"}"#,
                    ).unwrap();

                    // 根据配置类型创建文件
                    setup_vuepress_config(dir, &config_type);

                    // 执行验证
                    let result = validate_project(dir.to_string_lossy().to_string()).await;
                    result.expect("目录验证不应返回错误")
                });

                // 计算期望值：只要有 ts 或 js 就应该为 true
                let expected_has_config = matches!(
                    config_type,
                    ConfigFileType::RootTsOnly | ConfigFileType::RootJsOnly | ConfigFileType::RootBoth
                    | ConfigFileType::DocsPlume | ConfigFileType::DocsNonPlume
                );

                prop_assert_eq!(
                    validation.has_vuepress_config,
                    expected_has_config,
                    "has_vuepress_config 应正确反映配置文件存在状态，配置类型: {:?}",
                    config_type
                );
            }
        }

        // ===== 属性 3: 项目名称提取属性 =====
        // 对于任何包含 "name" 字段的有效 JSON，project_name 应等于该字段值
        // 对于无效 JSON 或缺少 "name" 字段的 JSON，project_name 应为 None
        proptest! {
            /// **Validates: Requirements 3.1**
            /// 属性 3: 项目名称提取 - 从 package.json 中正确提取项目名称
            #[test]
            fn prop_project_name_extraction(
                // 生成合法的项目名称（字母数字和连字符，模拟 npm 包名）
                name in "[a-z][a-z0-9\\-]{0,20}",
            ) {
                let rt = rt();
                let validation = rt.block_on(async {
                    let temp_dir = TempDir::new().expect("创建临时目录失败");
                    let dir = temp_dir.path();

                    // 使用 serde_json 构建有效的 JSON，避免转义问题
                    let json_value = serde_json::json!({
                        "name": name,
                        "version": "1.0.0"
                    });
                    fs::write(
                        dir.join("package.json"),
                        serde_json::to_string_pretty(&json_value).unwrap(),
                    ).unwrap();

                    // 执行验证
                    let result = validate_project(dir.to_string_lossy().to_string()).await;
                    result.expect("目录验证不应返回错误")
                });

                // 验证项目名称往返一致性
                prop_assert_eq!(
                    validation.project_name.as_deref(),
                    Some(name.as_str()),
                    "project_name 应与 package.json 中的 name 字段一致"
                );
            }

            /// **Validates: Requirements 3.1**
            /// 属性 3b: 缺少 name 字段或无效 JSON 时 project_name 应为 None
            #[test]
            fn prop_project_name_none_for_missing_or_invalid(
                // 生成不包含 "name" 的 JSON 或无效内容
                use_invalid_json in any::<bool>(),
            ) {
                let rt = rt();
                let validation = rt.block_on(async {
                    let temp_dir = TempDir::new().expect("创建临时目录失败");
                    let dir = temp_dir.path();

                    if use_invalid_json {
                        // 写入无效 JSON
                        fs::write(dir.join("package.json"), "这不是有效的JSON{{{").unwrap();
                    } else {
                        // 写入没有 name 字段的有效 JSON
                        let json_value = serde_json::json!({
                            "version": "1.0.0",
                            "description": "no name field"
                        });
                        fs::write(
                            dir.join("package.json"),
                            serde_json::to_string_pretty(&json_value).unwrap(),
                        ).unwrap();
                    }

                    // 执行验证
                    let result = validate_project(dir.to_string_lossy().to_string()).await;
                    result.expect("目录验证不应返回错误")
                });

                prop_assert!(
                    validation.project_name.is_none(),
                    "缺少 name 字段或无效 JSON 时 project_name 应为 None"
                );
            }
        }

        // ===== 属性 4: 非目录路径拒绝属性 =====
        // 对于任何非目录路径（文件或不存在的路径），validate_project 必须返回 Err
        proptest! {
            /// **Validates: Requirements 4.11**
            /// 属性 4: 非目录路径拒绝 - 文件路径或不存在的路径必须返回 Err
            #[test]
            fn prop_non_directory_path_rejection(
                // 生成随机文件名（字母数字，避免特殊字符导致文件系统问题）
                filename in "[a-zA-Z0-9]{1,10}\\.(txt|md|json|rs)",
                test_file_path in any::<bool>(), // true = 测试文件路径, false = 测试不存在路径
            ) {
                let rt = rt();
                let result = rt.block_on(async {
                    let temp_dir = TempDir::new().expect("创建临时目录失败");

                    let path = if test_file_path {
                        // 创建一个实际的文件
                        let file_path = temp_dir.path().join(&filename);
                        fs::write(&file_path, "test content").unwrap();
                        file_path.to_string_lossy().to_string()
                    } else {
                        // 使用一个不存在的路径
                        temp_dir.path().join(&filename).to_string_lossy().to_string()
                    };

                    // 执行验证
                    validate_project(path).await
                });

                // 非目录路径必须返回 Err
                prop_assert!(
                    result.is_err(),
                    "非目录路径（文件或不存在）必须返回 Err"
                );
            }
        }

        // ===== 属性 9: 最近项目列表持久化 =====
        // 对于任何打开的项目，该项目应该被添加到最近项目列表中，并在应用重启后仍然存在
        // **Validates: Requirements 4.13, 4.14**
        //
        // 注意：所有最近项目测试使用隔离的临时目录，
        // 不会污染系统级 recent_projects.json 文件。

        proptest! {
            #![proptest_config(ProptestConfig::with_cases(20))]

            /// **Validates: Requirements 4.13, 4.14**
            /// 属性 9: 最近项目列表持久化 - 综合验证往返持久化、去重、最大数量约束和排序
            #[test]
            fn prop_recent_project_persistence(
                name in "[a-zA-Z][a-zA-Z0-9\\-]{0,15}",
                name2 in "[a-zA-Z][a-zA-Z0-9]{0,10}",
                suffix in "[a-z0-9]{8,12}",
                timestamp in 1_000_000_000_000i64..1_500_000_000_000i64,
                timestamp2 in 1_500_000_000_001i64..2_000_000_000_000i64,
                overflow_count in (MAX_RECENT_PROJECTS + 1)..=(MAX_RECENT_PROJECTS + 3),
            ) {
                // 每次测试使用独立的临时目录，完全隔离
                let temp_dir = TempDir::new().expect("创建临时目录失败");
                let config_path = temp_dir.path().join("recent_projects.json");

                // --- 子属性 9a: 往返持久化 ---
                let project_path = format!("/test/rt-{}", suffix);
                let project = RecentProject {
                    name: name.clone(),
                    path: project_path.clone(),
                    last_opened: timestamp,
                };
                save_recent_project(&config_path, project).expect("添加最近项目应成功");

                let projects = load_recent_projects(&config_path).expect("获取最近项目应成功");
                let found = projects.iter().find(|p| p.path == project_path);
                prop_assert!(found.is_some(), "添加的项目应能在列表中找到");
                let found = found.unwrap();
                prop_assert_eq!(&found.name, &name, "项目名称应与添加时一致");
                prop_assert_eq!(found.last_opened, timestamp, "最后打开时间应与添加时一致");

                // --- 子属性 9b: 路径去重 ---
                let dedup_path = format!("/test/dd-{}", suffix);
                save_recent_project(&config_path, RecentProject {
                    name: name.clone(),
                    path: dedup_path.clone(),
                    last_opened: timestamp,
                }).expect("第一次添加应成功");

                save_recent_project(&config_path, RecentProject {
                    name: name2.clone(),
                    path: dedup_path.clone(),
                    last_opened: timestamp2,
                }).expect("第二次添加应成功");

                let projects = load_recent_projects(&config_path).expect("获取列表应成功");
                let matching: Vec<_> = projects.iter().filter(|p| p.path == dedup_path).collect();
                prop_assert_eq!(matching.len(), 1, "相同路径的项目应只出现一次");
                prop_assert_eq!(&matching[0].name, &name2, "应保留最新添加的项目名称");
                prop_assert_eq!(matching[0].last_opened, timestamp2, "应保留最新添加的时间戳");

                // --- 子属性 9c: 最大数量约束 ---
                // 使用新的临时目录避免前面数据干扰
                let overflow_dir = TempDir::new().expect("创建临时目录失败");
                let overflow_config = overflow_dir.path().join("recent_projects.json");
                for i in 0..overflow_count {
                    let project = RecentProject {
                        name: format!("max-{}", i),
                        path: format!("/test/mx-{}-{}", suffix, i),
                        last_opened: 1_700_000_000_000 + i as i64,
                    };
                    save_recent_project(&overflow_config, project).expect("添加项目应成功");
                }
                let projects = load_recent_projects(&overflow_config).expect("获取列表应成功");
                prop_assert!(
                    projects.len() <= MAX_RECENT_PROJECTS,
                    "列表长度 {} 超过最大限制 {}",
                    projects.len(),
                    MAX_RECENT_PROJECTS
                );

                // --- 子属性 9d: 排序保持 ---
                let order_dir = TempDir::new().expect("创建临时目录失败");
                let order_config = order_dir.path().join("recent_projects.json");
                let mut last_path = String::new();
                for i in 0..3 {
                    let path = format!("/test/ord-{}-{}", suffix, i);
                    let project = RecentProject {
                        name: format!("order-{}", i),
                        path: path.clone(),
                        last_opened: 1_800_000_000_000 + i as i64,
                    };
                    save_recent_project(&order_config, project).expect("添加项目应成功");
                    last_path = path;
                }
                let projects = load_recent_projects(&order_config).expect("获取列表应成功");
                prop_assert!(!projects.is_empty(), "项目列表不应为空");
                prop_assert_eq!(
                    &projects[0].path, &last_path,
                    "最近添加的项目应在列表首位"
                );
            }
        }

        // ===== 属性 10: 项目创建命令正确性 =====
        // 对于任意有效的 ProjectCreationConfig，build_creation_args 应生成正确的命令参数
        // **Validates: Requirements 4.4, 4.5**

        proptest! {
            #![proptest_config(ProptestConfig::with_cases(30))]

            /// **Validates: Requirements 4.4, 4.5**
            /// 属性 10: 项目创建命令正确性 - 验证生成的命令参数包含必要信息
            #[test]
            fn prop_creation_command_correctness(
                project_name in "[a-z][a-z0-9\\-]{1,15}",
                site_name in "[\\p{L}\\w ]{1,20}",
                bundler in prop_oneof![Just("vite".to_string()), Just("webpack".to_string())],
                use_ts in any::<bool>(),
                pkg_manager in prop_oneof![Just("npm".to_string()), Just("pnpm".to_string())],
            ) {
                let config = ProjectCreationConfig {
                    parent_dir: "/tmp/test".to_string(),
                    project_name: project_name.clone(),
                    site_name: site_name.clone(),
                    site_description: "测试描述".to_string(),
                    use_multi_language: false,
                    default_language: "zh-CN".to_string(),
                    use_type_script: use_ts,
                    bundler: bundler.clone(),
                    deployment: "custom".to_string(),
                    init_git: true,
                    auto_install: true,
                    package_manager: pkg_manager.clone(),
                };

                let args = build_creation_args(&config);

                // 属性 10a: 参数列表必须以 "create" 开头
                prop_assert_eq!(
                    &args[0], "create",
                    "第一个参数必须是 'create'"
                );

                // 属性 10b: 第二个参数必须是 vuepress-theme-plume@latest
                prop_assert_eq!(
                    &args[1], "vuepress-theme-plume@latest",
                    "第二个参数必须是 'vuepress-theme-plume@latest'"
                );

                // 属性 10c: 第三个参数必须是项目名称
                prop_assert_eq!(
                    &args[2], &project_name,
                    "第三个参数必须是项目名称"
                );

                // 属性 10d: CLI 不支持额外参数，只应有 3 个参数
                prop_assert_eq!(
                    args.len(), 3,
                    "参数列表应只有 3 个元素（create、包名、项目名），实际: {:?}",
                    args
                );
            }

            /// **Validates: Requirements 4.4**
            /// 属性 10b: 项目目录已存在时应拒绝创建
            #[test]
            fn prop_creation_rejects_existing_dir(
                project_name in "[a-z][a-z0-9]{1,10}",
            ) {
                let rt = rt();
                let result = rt.block_on(async {
                    let temp_dir = TempDir::new().expect("创建临时目录失败");
                    let parent = temp_dir.path();

                    // 预先创建项目目录
                    let project_dir = parent.join(&project_name);
                    fs::create_dir_all(&project_dir).unwrap();

                    let config = ProjectCreationConfig {
                        parent_dir: parent.to_string_lossy().to_string(),
                        project_name: project_name.clone(),
                        site_name: "Test".to_string(),
                        site_description: String::new(),
                        use_multi_language: false,
                        default_language: "zh-CN".to_string(),
                        use_type_script: true,
                        bundler: "vite".to_string(),
                        deployment: "custom".to_string(),
                        init_git: false,
                        auto_install: false,
                        package_manager: "npm".to_string(),
                    };

                    create_vuepress_project(config).await
                });

                // 目录已存在时必须返回错误
                prop_assert!(
                    result.is_err(),
                    "项目目录已存在时应返回 Err"
                );
                let err_msg = result.unwrap_err();
                prop_assert!(
                    err_msg.contains("已存在"),
                    "错误信息应包含'已存在'，实际: {}",
                    err_msg
                );
            }
        }
    }
}
