/// 应用配置模块
///
/// 实现应用配置的读写和持久化，包括：
/// - 编辑器设置（字体大小、字体系列）
/// - 自动保存设置
/// - 主题设置
/// - 包管理器选择
/// - VuePress 开发服务器设置
///
/// 配置文件存储在系统数据目录下：
/// - Windows: %APPDATA%/tauri-knowledge-base/config.json
/// - macOS: ~/Library/Application Support/tauri-knowledge-base/config.json
/// - Linux: ~/.local/share/tauri-knowledge-base/config.json
///
/// 需求: 10.1, 10.6, 10.7

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// 应用配置数据结构
/// 使用 camelCase 序列化以匹配前端 TypeScript 接口
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    /// 编辑器字体大小（像素），范围 10-30
    #[serde(default = "default_font_size")]
    pub editor_font_size: u32,

    /// 编辑器字体系列
    #[serde(default = "default_font_family")]
    pub editor_font_family: String,

    /// 自动保存间隔（秒），0 表示禁用，范围 0 或 1-60
    #[serde(default = "default_auto_save_interval")]
    pub auto_save_interval: u32,

    /// 主题模式: "light", "dark", "auto"
    #[serde(default = "default_theme")]
    pub theme: String,

    /// 包管理器: "npm" 或 "pnpm"
    #[serde(default = "default_package_manager")]
    pub package_manager: String,

    /// VuePress 开发服务器端口，0 表示自动检测
    #[serde(default = "default_dev_server_port")]
    pub dev_server_port: u16,

    /// VuePress 开发服务器启动命令
    #[serde(default = "default_dev_server_command")]
    pub dev_server_command: String,
}

// ============================================================
// 默认值函数（用于 serde 反序列化缺失字段时的默认值）
// ============================================================

fn default_font_size() -> u32 { 14 }
fn default_font_family() -> String { "Consolas, 'Courier New', monospace".to_string() }
fn default_auto_save_interval() -> u32 { 0 }
fn default_theme() -> String { "auto".to_string() }
fn default_package_manager() -> String { "npm".to_string() }
fn default_dev_server_port() -> u16 { 0 }
fn default_dev_server_command() -> String { "docs:dev".to_string() }

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            editor_font_size: default_font_size(),
            editor_font_family: default_font_family(),
            auto_save_interval: default_auto_save_interval(),
            theme: default_theme(),
            package_manager: default_package_manager(),
            dev_server_port: default_dev_server_port(),
            dev_server_command: default_dev_server_command(),
        }
    }
}

/// 配置验证结果
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ConfigValidation {
    /// 配置是否有效
    pub is_valid: bool,
    /// 验证错误列表
    pub errors: Vec<String>,
}

impl AppConfig {
    /// 验证配置值是否在合法范围内
    ///
    /// 需求: 10.1 - 配置验证
    pub fn validate(&self) -> ConfigValidation {
        let mut errors = Vec::new();

        // 验证字体大小范围
        if self.editor_font_size < 10 || self.editor_font_size > 30 {
            errors.push(format!(
                "编辑器字体大小必须在 10-30 之间，当前值: {}",
                self.editor_font_size
            ));
        }

        // 验证字体系列不为空
        if self.editor_font_family.trim().is_empty() {
            errors.push("编辑器字体系列不能为空".to_string());
        }

        // 验证自动保存间隔
        if self.auto_save_interval > 60 {
            errors.push(format!(
                "自动保存间隔必须在 0-60 秒之间，当前值: {}",
                self.auto_save_interval
            ));
        }

        // 验证主题值
        if !["light", "dark", "auto"].contains(&self.theme.as_str()) {
            errors.push(format!(
                "主题必须是 light、dark 或 auto，当前值: {}",
                self.theme
            ));
        }

        // 验证包管理器值
        if !["npm", "pnpm"].contains(&self.package_manager.as_str()) {
            errors.push(format!(
                "包管理器必须是 npm 或 pnpm，当前值: {}",
                self.package_manager
            ));
        }

        // 验证开发服务器命令不为空
        if self.dev_server_command.trim().is_empty() {
            errors.push("开发服务器启动命令不能为空".to_string());
        }

        ConfigValidation {
            is_valid: errors.is_empty(),
            errors,
        }
    }
}

// ============================================================
// 配置文件路径和读写
// ============================================================

/// 获取应用配置文件的路径
/// 存储在系统数据目录下的 tauri-knowledge-base/config.json
fn get_config_path() -> Result<PathBuf, String> {
    let data_dir = dirs::data_dir()
        .ok_or_else(|| "无法获取系统数据目录".to_string())?;
    Ok(data_dir.join("tauri-knowledge-base").join("config.json"))
}

/// 从指定路径加载配置（内部实现，方便测试）
fn load_config_from(config_path: &Path) -> Result<AppConfig, String> {
    // 如果配置文件不存在，返回默认配置
    if !config_path.exists() {
        return Ok(AppConfig::default());
    }

    // 读取并解析 JSON 文件
    let content = std::fs::read_to_string(config_path)
        .map_err(|e| format!("读取配置文件失败: {}", e))?;

    // 使用 serde 反序列化，缺失字段会使用默认值
    let config: AppConfig = serde_json::from_str(&content)
        .map_err(|e| format!("解析配置文件失败: {}", e))?;

    Ok(config)
}

/// 将配置保存到指定路径（内部实现，方便测试）
fn save_config_to(config_path: &Path, config: &AppConfig) -> Result<(), String> {
    // 确保目录存在
    if let Some(parent) = config_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("创建配置目录失败: {}", e))?;
    }

    // 序列化为格式化的 JSON
    let json = serde_json::to_string_pretty(config)
        .map_err(|e| format!("序列化配置失败: {}", e))?;

    // 写入文件
    std::fs::write(config_path, json)
        .map_err(|e| format!("写入配置文件失败: {}", e))?;

    Ok(())
}

// ============================================================
// Tauri 命令
// ============================================================

/// 加载应用配置
///
/// 从配置文件读取应用配置。如果文件不存在，返回默认配置。
///
/// # 返回值
/// - `Ok(AppConfig)` - 应用配置
/// - `Err(String)` - 读取失败时的错误信息
///
/// # 需求
/// - 10.7: 重新启动时加载并应用保存的配置
#[tauri::command]
pub async fn load_app_config() -> Result<AppConfig, String> {
    let config_path = get_config_path()?;
    load_config_from(&config_path)
}

/// 保存应用配置
///
/// 验证配置后将其保存到配置文件。
///
/// # 参数
/// - `config` - 要保存的应用配置
///
/// # 返回值
/// - `Ok(())` - 保存成功
/// - `Err(String)` - 验证失败或写入失败时的错误信息
///
/// # 需求
/// - 10.6: 将所有配置保存到本地配置文件
#[tauri::command]
pub async fn save_app_config(config: AppConfig) -> Result<(), String> {
    // 先验证配置
    let validation = config.validate();
    if !validation.is_valid {
        return Err(format!("配置验证失败: {}", validation.errors.join("; ")));
    }

    let config_path = get_config_path()?;
    save_config_to(&config_path, &config)
}

/// 验证应用配置
///
/// 检查配置值是否在合法范围内，不保存到文件。
///
/// # 参数
/// - `config` - 要验证的应用配置
///
/// # 返回值
/// - `Ok(ConfigValidation)` - 验证结果
#[tauri::command]
pub async fn validate_app_config(config: AppConfig) -> Result<ConfigValidation, String> {
    Ok(config.validate())
}

/// 重置应用配置为默认值
///
/// 将默认配置保存到配置文件并返回。
///
/// # 返回值
/// - `Ok(AppConfig)` - 默认配置
/// - `Err(String)` - 保存失败时的错误信息
#[tauri::command]
pub async fn reset_app_config() -> Result<AppConfig, String> {
    let default_config = AppConfig::default();
    let config_path = get_config_path()?;
    save_config_to(&config_path, &default_config)?;
    Ok(default_config)
}

// ============================================================
// 测试
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    /// 创建临时目录用于测试
    fn create_temp_dir() -> TempDir {
        tempfile::tempdir().expect("创建临时目录失败")
    }

    /// 获取临时配置文件路径
    fn temp_config_path(temp_dir: &TempDir) -> PathBuf {
        temp_dir.path().join("config.json")
    }

    // ============================================================
    // 默认值测试
    // ============================================================

    #[test]
    fn test_default_config() {
        let config = AppConfig::default();
        assert_eq!(config.editor_font_size, 14);
        assert_eq!(config.editor_font_family, "Consolas, 'Courier New', monospace");
        assert_eq!(config.auto_save_interval, 0);
        assert_eq!(config.theme, "auto");
        assert_eq!(config.package_manager, "npm");
        assert_eq!(config.dev_server_port, 0);
        assert_eq!(config.dev_server_command, "docs:dev");
    }

    // ============================================================
    // 验证测试
    // ============================================================

    #[test]
    fn test_validate_default_config() {
        let config = AppConfig::default();
        let result = config.validate();
        assert!(result.is_valid);
        assert!(result.errors.is_empty());
    }

    #[test]
    fn test_validate_font_size_too_small() {
        let mut config = AppConfig::default();
        config.editor_font_size = 5;
        let result = config.validate();
        assert!(!result.is_valid);
        assert!(result.errors.iter().any(|e| e.contains("字体大小")));
    }

    #[test]
    fn test_validate_font_size_too_large() {
        let mut config = AppConfig::default();
        config.editor_font_size = 50;
        let result = config.validate();
        assert!(!result.is_valid);
    }

    #[test]
    fn test_validate_empty_font_family() {
        let mut config = AppConfig::default();
        config.editor_font_family = "  ".to_string();
        let result = config.validate();
        assert!(!result.is_valid);
        assert!(result.errors.iter().any(|e| e.contains("字体系列")));
    }

    #[test]
    fn test_validate_auto_save_too_large() {
        let mut config = AppConfig::default();
        config.auto_save_interval = 120;
        let result = config.validate();
        assert!(!result.is_valid);
        assert!(result.errors.iter().any(|e| e.contains("自动保存")));
    }

    #[test]
    fn test_validate_invalid_theme() {
        let mut config = AppConfig::default();
        config.theme = "blue".to_string();
        let result = config.validate();
        assert!(!result.is_valid);
        assert!(result.errors.iter().any(|e| e.contains("主题")));
    }

    #[test]
    fn test_validate_invalid_package_manager() {
        let mut config = AppConfig::default();
        config.package_manager = "yarn".to_string();
        let result = config.validate();
        assert!(!result.is_valid);
        assert!(result.errors.iter().any(|e| e.contains("包管理器")));
    }

    #[test]
    fn test_validate_empty_dev_server_command() {
        let mut config = AppConfig::default();
        config.dev_server_command = "".to_string();
        let result = config.validate();
        assert!(!result.is_valid);
        assert!(result.errors.iter().any(|e| e.contains("启动命令")));
    }

    #[test]
    fn test_validate_multiple_errors() {
        let mut config = AppConfig::default();
        config.editor_font_size = 0;
        config.theme = "invalid".to_string();
        config.package_manager = "yarn".to_string();
        let result = config.validate();
        assert!(!result.is_valid);
        assert_eq!(result.errors.len(), 3);
    }

    // ============================================================
    // 持久化测试
    // ============================================================

    #[test]
    fn test_load_config_no_file() {
        let temp_dir = create_temp_dir();
        let path = temp_config_path(&temp_dir);
        let config = load_config_from(&path).unwrap();
        // 文件不存在时应返回默认配置
        assert_eq!(config, AppConfig::default());
    }

    #[test]
    fn test_save_and_load_config() {
        let temp_dir = create_temp_dir();
        let path = temp_config_path(&temp_dir);

        let mut config = AppConfig::default();
        config.editor_font_size = 18;
        config.theme = "dark".to_string();
        config.package_manager = "pnpm".to_string();
        config.auto_save_interval = 30;

        // 保存
        save_config_to(&path, &config).unwrap();

        // 加载并验证
        let loaded = load_config_from(&path).unwrap();
        assert_eq!(loaded, config);
    }

    #[test]
    fn test_save_creates_directory() {
        let temp_dir = create_temp_dir();
        let path = temp_dir.path().join("subdir").join("config.json");

        let config = AppConfig::default();
        save_config_to(&path, &config).unwrap();

        assert!(path.exists());
    }

    #[test]
    fn test_load_partial_config_uses_defaults() {
        let temp_dir = create_temp_dir();
        let path = temp_config_path(&temp_dir);

        // 写入只包含部分字段的 JSON
        let partial_json = r#"{"editorFontSize": 20}"#;
        std::fs::write(&path, partial_json).unwrap();

        let config = load_config_from(&path).unwrap();
        // 指定的字段应该被加载
        assert_eq!(config.editor_font_size, 20);
        // 缺失的字段应该使用默认值
        assert_eq!(config.theme, "auto");
        assert_eq!(config.package_manager, "npm");
    }

    #[test]
    fn test_load_invalid_json() {
        let temp_dir = create_temp_dir();
        let path = temp_config_path(&temp_dir);

        std::fs::write(&path, "not valid json").unwrap();

        let result = load_config_from(&path);
        assert!(result.is_err());
    }

    #[test]
    fn test_config_serialization_camel_case() {
        let config = AppConfig::default();
        let json = serde_json::to_string(&config).unwrap();

        // 验证使用 camelCase 序列化
        assert!(json.contains("editorFontSize"));
        assert!(json.contains("editorFontFamily"));
        assert!(json.contains("autoSaveInterval"));
        assert!(json.contains("packageManager"));
        assert!(json.contains("devServerPort"));
        assert!(json.contains("devServerCommand"));

        // 验证不使用 snake_case
        assert!(!json.contains("editor_font_size"));
    }

    // ============================================================
    // 属性测试 - 配置持久化往返一致性
    // ============================================================

    mod prop_tests {
        use super::*;
        use proptest::prelude::*;

        /// 属性 18: 配置持久化往返一致性
        /// 验证需求: 10.6, 10.7
        ///
        /// 任何有效的配置保存后再加载，应该得到完全相同的配置
        proptest! {
            #[test]
            fn prop_config_roundtrip(
                font_size in 10u32..=30,
                font_family in "[a-zA-Z][a-zA-Z0-9, '-]{0,50}",
                auto_save in prop::sample::select(vec![0u32, 1, 5, 10, 30, 60]),
                theme in prop::sample::select(vec!["light", "dark", "auto"]),
                pkg_mgr in prop::sample::select(vec!["npm", "pnpm"]),
                port in prop::sample::select(vec![0u16, 3000, 5173, 8080]),
                command in "[a-z][a-z0-9:_-]{0,20}",
            ) {
                let temp_dir = create_temp_dir();
                let path = temp_config_path(&temp_dir);

                let config = AppConfig {
                    editor_font_size: font_size,
                    editor_font_family: font_family,
                    auto_save_interval: auto_save,
                    theme: theme.to_string(),
                    package_manager: pkg_mgr.to_string(),
                    dev_server_port: port,
                    dev_server_command: command,
                };

                // 保存
                save_config_to(&path, &config).unwrap();

                // 加载
                let loaded = load_config_from(&path).unwrap();

                // 验证往返一致性
                prop_assert_eq!(&loaded, &config);
            }
        }

        /// 属性: 默认配置始终通过验证
        proptest! {
            #[test]
            fn prop_default_config_always_valid(_dummy in 0..100u32) {
                let config = AppConfig::default();
                let result = config.validate();
                prop_assert!(result.is_valid);
            }
        }

        /// 属性 3: 包管理器验证正确性
        /// 验证需求: 1.4, 10.11
        ///
        /// 只有 "npm" 和 "pnpm" 是有效的包管理器值
        proptest! {
            #[test]
            fn prop_package_manager_validation(
                manager in "[a-z]{1,10}"
            ) {
                let mut config = AppConfig::default();
                config.package_manager = manager.clone();
                let result = config.validate();

                if manager == "npm" || manager == "pnpm" {
                    // 有效的包管理器不应产生包管理器相关的错误
                    prop_assert!(
                        !result.errors.iter().any(|e| e.contains("包管理器")),
                        "有效的包管理器 '{}' 不应产生错误",
                        manager
                    );
                } else {
                    // 无效的包管理器应产生错误
                    prop_assert!(
                        result.errors.iter().any(|e| e.contains("包管理器")),
                        "无效的包管理器 '{}' 应产生错误",
                        manager
                    );
                }
            }
        }

        /// 属性 33: 自动保存间隔准确性
        /// 验证需求: 10.5
        ///
        /// 自动保存间隔的验证规则：
        /// - 0 表示禁用自动保存，是合法值
        /// - 1-60 秒是合法的自动保存间隔
        /// - 大于 60 的值不合法，应产生验证错误
        /// 该属性确保配置层面对自动保存间隔的约束正确，
        /// 从而保证前端定时器使用的间隔值始终在合理范围内
        proptest! {
            #[test]
            fn prop_auto_save_interval_accuracy(
                interval in 0u32..=200
            ) {
                let mut config = AppConfig::default();
                config.auto_save_interval = interval;
                let result = config.validate();

                if interval <= 60 {
                    // 0（禁用）和 1-60（有效间隔）都不应产生自动保存相关的错误
                    prop_assert!(
                        !result.errors.iter().any(|e| e.contains("自动保存")),
                        "合法的自动保存间隔 {} 不应产生错误",
                        interval
                    );
                } else {
                    // 大于 60 的值应产生验证错误
                    prop_assert!(
                        result.errors.iter().any(|e| e.contains("自动保存")),
                        "非法的自动保存间隔 {} 应产生错误",
                        interval
                    );
                    // 验证错误信息包含当前值，方便用户定位问题
                    prop_assert!(
                        result.errors.iter().any(|e| e.contains(&interval.to_string())),
                        "错误信息应包含当前非法值 {}",
                        interval
                    );
                }
            }
        }

        /// 属性 33 补充: 自动保存间隔持久化准确性
        /// 验证需求: 10.5
        ///
        /// 合法的自动保存间隔值经过保存和加载后应保持不变，
        /// 确保用户配置的间隔不会在持久化过程中丢失或变形
        proptest! {
            #[test]
            fn prop_auto_save_interval_roundtrip(
                interval in prop::sample::select(vec![0u32, 1, 2, 5, 10, 15, 20, 30, 45, 60])
            ) {
                let temp_dir = create_temp_dir();
                let path = temp_config_path(&temp_dir);

                let mut config = AppConfig::default();
                config.auto_save_interval = interval;

                // 保存配置
                save_config_to(&path, &config).unwrap();

                // 重新加载配置
                let loaded = load_config_from(&path).unwrap();

                // 自动保存间隔应完全一致
                prop_assert_eq!(
                    loaded.auto_save_interval,
                    interval,
                    "自动保存间隔 {} 在持久化后应保持不变",
                    interval
                );
            }
        }

        /// 属性 33 补充: 自动保存禁用状态的独立性
        /// 验证需求: 10.5
        ///
        /// 自动保存间隔为 0（禁用）时，不应影响其他配置项的验证结果；
        /// 自动保存间隔为有效值时，也不应影响其他配置项的验证结果
        proptest! {
            #[test]
            fn prop_auto_save_interval_isolation(
                interval in prop::sample::select(vec![0u32, 1, 30, 60]),
                font_size in 10u32..=30,
                theme in prop::sample::select(vec!["light", "dark", "auto"]),
            ) {
                // 构造一个除了自动保存间隔外其他字段都合法的配置
                let mut config = AppConfig::default();
                config.auto_save_interval = interval;
                config.editor_font_size = font_size;
                config.theme = theme.to_string();

                let result = config.validate();

                // 所有字段都合法时，整体验证应通过
                prop_assert!(
                    result.is_valid,
                    "合法配置（自动保存间隔={}，字体大小={}，主题={}）应通过验证",
                    interval, font_size, theme
                );
                prop_assert!(
                    result.errors.is_empty(),
                    "合法配置不应有任何验证错误"
                );
            }
        }
    }
}
