use serde::{Deserialize, Serialize};
use std::process::Command;

/// 包管理器信息结构体
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PackageManagerInfo {
    /// 包管理器名称 (npm 或 pnpm)
    pub name: String,
    /// 包管理器版本号
    pub version: String,
    /// 是否已安装
    pub installed: bool,
}

/// 跨平台执行命令的辅助函数
///
/// 在 Windows 上通过 `cmd /C` 执行命令，确保能正确继承系统 PATH 环境变量，
/// 找到 node、npm、pnpm 等全局安装的命令。
/// 同时设置 CREATE_NO_WINDOW 标志，避免弹出控制台窗口。
/// 在 macOS/Linux 上直接执行命令。
///
/// # 参数
/// - `program` - 要执行的程序名称（如 "node"、"npm"、"pnpm"）
/// - `args` - 命令参数列表
///
/// # 返回值
/// - `Ok(Output)` - 命令执行结果
/// - `Err(std::io::Error)` - 命令执行失败
fn run_command(program: &str, args: &[&str]) -> std::io::Result<std::process::Output> {
    let mut cmd = if cfg!(target_os = "windows") {
        // Windows 上通过 cmd /C 执行，确保能找到 PATH 中的命令
        let mut c = Command::new("cmd");
        let mut cmd_args: Vec<&str> = vec!["/C", program];
        cmd_args.extend_from_slice(args);
        c.args(&cmd_args);
        c
    } else {
        // macOS/Linux 直接执行
        let mut c = Command::new(program);
        c.args(args);
        c
    };

    // Windows 上隐藏控制台窗口，避免闪烁
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }

    cmd.output()
}

/// 检查 Node.js 是否已安装
///
/// # 返回值
/// - `Ok(true)` - Node.js 已安装
/// - `Ok(false)` - Node.js 未安装
/// - `Err(String)` - 检查过程中出错
#[tauri::command]
pub fn check_nodejs() -> Result<bool, String> {
    // 尝试执行 node --version 命令
    match run_command("node", &["--version"]) {
        Ok(output) => Ok(output.status.success()),
        Err(_) => {
            // 命令未找到，Node.js 未安装
            Ok(false)
        }
    }
}

/// 获取 Node.js 版本号
///
/// # 返回值
/// - `Ok(String)` - Node.js 版本号，格式如 "v20.11.0"
/// - `Err(String)` - 获取版本失败或 Node.js 未安装
#[tauri::command]
pub fn get_nodejs_version() -> Result<String, String> {
    // 执行 node --version 命令
    let output = run_command("node", &["--version"])
        .map_err(|e| format!("无法执行 node 命令: {}", e))?;

    // 检查命令是否成功
    if !output.status.success() {
        return Err("Node.js 未安装或无法访问".to_string());
    }

    // 解析输出并返回版本号
    let version = String::from_utf8(output.stdout)
        .map_err(|e| format!("无法解析版本输出: {}", e))?
        .trim()
        .to_string();

    Ok(version)
}

/// 检查指定的包管理器是否已安装
///
/// # 参数
/// - `manager` - 包管理器名称 ("npm" 或 "pnpm")
///
/// # 返回值
/// - `Ok(PackageManagerInfo)` - 包管理器信息
/// - `Err(String)` - 检查过程中出错
#[tauri::command]
pub fn check_package_manager(manager: String) -> Result<PackageManagerInfo, String> {
    // 验证包管理器名称
    let manager_name = match manager.as_str() {
        "npm" | "pnpm" => manager,
        _ => return Err(format!("不支持的包管理器: {}", manager)),
    };

    // 执行版本检查命令
    let output = run_command(&manager_name, &["--version"]);

    // 处理命令执行结果
    match output {
        Ok(output) => {
            // 检查命令是否成功
            if !output.status.success() {
                return Ok(PackageManagerInfo {
                    name: manager_name,
                    version: String::new(),
                    installed: false,
                });
            }

            // 解析版本号
            let version = String::from_utf8(output.stdout)
                .map_err(|e| format!("无法解析版本输出: {}", e))?
                .trim()
                .to_string();

            Ok(PackageManagerInfo {
                name: manager_name,
                version,
                installed: true,
            })
        }
        Err(_) => {
            // 命令未找到或无法执行，返回未安装状态
            Ok(PackageManagerInfo {
                name: manager_name,
                version: String::new(),
                installed: false,
            })
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    /// 测试 check_nodejs 函数
    /// 验证 Node.js 检测的基本功能
    #[test]
    fn test_check_nodejs() {
        // 由于 Node.js 应该在开发环境中安装，这个测试应该返回 true
        let result = check_nodejs();
        assert!(result.is_ok(), "check_nodejs 应该成功执行");
        
        // 如果 Node.js 已安装，结果应该是 true
        if let Ok(installed) = result {
            assert!(installed, "Node.js 应该已安装在开发环境中");
        }
    }

    /// 测试 get_nodejs_version 函数
    /// 验证版本号获取的正确性
    #[test]
    fn test_get_nodejs_version() {
        let result = get_nodejs_version();
        assert!(result.is_ok(), "get_nodejs_version 应该成功执行");
        
        if let Ok(version) = result {
            // 版本号应该以 'v' 开头
            assert!(version.starts_with('v'), "Node.js 版本号应该以 'v' 开头，得到: {}", version);
            // 版本号应该包含至少一个点
            assert!(version.contains('.'), "Node.js 版本号应该包含点号，得到: {}", version);
        }
    }

    /// 测试 check_package_manager 函数 - npm
    /// 验证 npm 包管理器检测
    #[test]
    fn test_check_package_manager_npm() {
        let result = check_package_manager("npm".to_string());
        
        // 函数应该总是返回 Ok，即使 npm 未安装
        assert!(result.is_ok(), "check_package_manager 应该总是返回 Ok");
        
        if let Ok(info) = result {
            assert_eq!(info.name, "npm", "包管理器名称应该是 npm");
            // 如果 npm 已安装，版本号不应该为空
            if info.installed {
                assert!(!info.version.is_empty(), "npm 版本号不应该为空");
            }
        }
    }

    /// 测试 check_package_manager 函数 - 无效的包管理器
    /// 验证对无效包管理器名称的处理
    #[test]
    fn test_check_package_manager_invalid() {
        let result = check_package_manager("invalid_manager".to_string());
        assert!(result.is_err(), "无效的包管理器应该返回错误");
    }

    /// 测试 PackageManagerInfo 结构体的序列化
    /// 验证数据结构能正确序列化为 JSON
    #[test]
    fn test_package_manager_info_serialization() {
        let info = PackageManagerInfo {
            name: "npm".to_string(),
            version: "10.2.0".to_string(),
            installed: true,
        };
        
        let json = serde_json::to_string(&info);
        assert!(json.is_ok(), "PackageManagerInfo 应该能序列化为 JSON");
        
        if let Ok(json_str) = json {
            assert!(json_str.contains("npm"), "JSON 应该包含包管理器名称");
            assert!(json_str.contains("10.2.0"), "JSON 应该包含版本号");
        }
    }
}

#[cfg(test)]
mod property_tests {
    use super::*;

    /// 属性 1: Node.js 检测一致性
    /// 
    /// **验证需求: 1.1, 1.5**
    /// 
    /// 这个属性测试验证 Node.js 检测的一致性。具体来说：
    /// - 需求 1.1: 应用启动时应检测系统中是否安装 Node.js
    /// - 需求 1.5: Node.js 已安装时应检测 Node.js 版本号
    /// 
    /// 属性定义：
    /// 对于任何有效的 Node.js 环境，多次调用 check_nodejs() 和 get_nodejs_version() 
    /// 应该返回一致的结果。如果 check_nodejs() 返回 true，那么 get_nodejs_version() 
    /// 应该返回一个有效的版本号；如果 check_nodejs() 返回 false，那么 get_nodejs_version() 
    /// 应该返回错误。
    #[test]
    fn property_nodejs_detection_consistency() {
        // 执行多次检测以验证一致性
        let mut check_results = Vec::new();
        let mut version_results = Vec::new();
        
        // 进行 5 次检测
        for _ in 0..5 {
            check_results.push(check_nodejs());
            version_results.push(get_nodejs_version());
        }
        
        // 验证 check_nodejs 的一致性
        // 所有调用应该返回相同的结果（都是 Ok 或都是 Err）
        let first_check = &check_results[0];
        for (i, result) in check_results.iter().enumerate() {
            match (first_check, result) {
                (Ok(first_val), Ok(current_val)) => {
                    assert_eq!(
                        first_val, current_val,
                        "第 {} 次检测的 Node.js 安装状态应该与第一次相同",
                        i + 1
                    );
                }
                (Err(_), Err(_)) => {
                    // 两次都失败，这是一致的
                }
                _ => {
                    panic!("Node.js 检测结果不一致：第一次 {:?}，第 {} 次 {:?}", 
                           first_check, i + 1, result);
                }
            }
        }
        
        // 验证 check_nodejs 和 get_nodejs_version 的一致性
        // 如果 check_nodejs 返回 true，get_nodejs_version 应该返回 Ok
        // 如果 check_nodejs 返回 false，get_nodejs_version 应该返回 Err
        if let Ok(true) = check_results[0] {
            for (i, version_result) in version_results.iter().enumerate() {
                assert!(
                    version_result.is_ok(),
                    "第 {} 次：check_nodejs 返回 true，但 get_nodejs_version 返回错误",
                    i + 1
                );
                
                if let Ok(version) = version_result {
                    // 版本号应该以 'v' 开头
                    assert!(
                        version.starts_with('v'),
                        "第 {} 次：版本号应该以 'v' 开头，得到: {}",
                        i + 1,
                        version
                    );
                    // 版本号应该包含点号
                    assert!(
                        version.contains('.'),
                        "第 {} 次：版本号应该包含点号，得到: {}",
                        i + 1,
                        version
                    );
                }
            }
        } else if let Ok(false) = check_results[0] {
            // 如果 Node.js 未安装，版本检测可能返回错误或返回空字符串
            // 这取决于实现，但应该是一致的
            for (i, version_result) in version_results.iter().enumerate() {
                match version_result {
                    Ok(version) => {
                        // 如果返回 Ok，版本号应该为空或表示未安装
                        assert!(
                            version.is_empty() || version.contains("未安装"),
                            "第 {} 次：Node.js 未安装时，版本号应该为空或包含'未安装'，得到: {}",
                            i + 1,
                            version
                        );
                    }
                    Err(_) => {
                        // 返回错误也是可以接受的
                    }
                }
            }
        }
    }

    /// 属性 2: 包管理器检测一致性
    /// 
    /// 这个属性测试验证包管理器检测的一致性。
    /// 对于相同的包管理器名称，多次调用 check_package_manager() 应该返回一致的结果。
    #[test]
    fn property_package_manager_detection_consistency() {
        let managers = vec!["npm", "pnpm"];
        
        for manager in managers {
            let mut results = Vec::new();
            
            // 进行 3 次检测
            for _ in 0..3 {
                results.push(check_package_manager(manager.to_string()));
            }
            
            // 验证一致性
            let first_result = &results[0];
            for (i, result) in results.iter().enumerate() {
                match (first_result, result) {
                    (Ok(first_info), Ok(current_info)) => {
                        assert_eq!(
                            first_info.name, current_info.name,
                            "包管理器 {} 的第 {} 次检测名称应该一致",
                            manager, i + 1
                        );
                        assert_eq!(
                            first_info.installed, current_info.installed,
                            "包管理器 {} 的第 {} 次检测安装状态应该一致",
                            manager, i + 1
                        );
                        // 如果已安装，版本号应该一致
                        if first_info.installed {
                            assert_eq!(
                                first_info.version, current_info.version,
                                "包管理器 {} 的第 {} 次检测版本号应该一致",
                                manager, i + 1
                            );
                        }
                    }
                    (Err(_), Err(_)) => {
                        // 两次都失败，这是一致的
                    }
                    _ => {
                        panic!(
                            "包管理器 {} 的检测结果不一致：第一次 {:?}，第 {} 次 {:?}",
                            manager, first_result, i + 1, result
                        );
                    }
                }
            }
        }
    }

    /// 属性 2: 版本信息显示完整性
    /// 
    /// **验证需求: 1.6, 1.8**
    /// 
    /// 这个属性测试验证版本信息的完整性和正确格式。具体来说：
    /// - 需求 1.6: 显示 Node.js 版本信息（如 "Node.js v20.11.0"）
    /// - 需求 1.8: 显示当前使用的包管理器类型（npm 或 pnpm）
    /// 
    /// 属性定义：
    /// 对于任何已安装的工具（Node.js 或包管理器），返回的版本信息应该：
    /// 1. 不为空
    /// 2. 符合语义化版本格式（vX.Y.Z 或 X.Y.Z）
    /// 3. 包含至少一个数字和一个点号
    /// 4. 可以被正确序列化为 JSON
    #[test]
    fn property_version_info_completeness() {
        // 测试 Node.js 版本信息的完整性
        if let Ok(nodejs_version) = get_nodejs_version() {
            // 版本号不应该为空
            assert!(
                !nodejs_version.is_empty(),
                "Node.js 版本号不应该为空"
            );
            
            // 版本号应该以 'v' 开头
            assert!(
                nodejs_version.starts_with('v'),
                "Node.js 版本号应该以 'v' 开头，得到: {}",
                nodejs_version
            );
            
            // 版本号应该包含点号（语义化版本格式）
            assert!(
                nodejs_version.contains('.'),
                "Node.js 版本号应该包含点号，得到: {}",
                nodejs_version
            );
            
            // 版本号应该包含数字
            assert!(
                nodejs_version.chars().any(|c| c.is_numeric()),
                "Node.js 版本号应该包含数字，得到: {}",
                nodejs_version
            );
            
            // 验证版本号格式：vX.Y.Z 或 vX.Y.Z-prerelease
            let version_without_v = &nodejs_version[1..];
            let parts: Vec<&str> = version_without_v.split('.').collect();
            assert!(
                parts.len() >= 2,
                "Node.js 版本号应该至少包含主版本号和次版本号，得到: {}",
                nodejs_version
            );
        }
        
        // 测试包管理器版本信息的完整性
        let managers = vec!["npm", "pnpm"];
        
        for manager_name in managers {
            if let Ok(manager_info) = check_package_manager(manager_name.to_string()) {
                // 包管理器名称应该正确
                assert_eq!(
                    manager_info.name, manager_name,
                    "包管理器名称应该是 {}",
                    manager_name
                );
                
                // 如果已安装，版本号应该不为空
                if manager_info.installed {
                    assert!(
                        !manager_info.version.is_empty(),
                        "已安装的 {} 版本号不应该为空",
                        manager_name
                    );
                    
                    // 版本号应该包含点号（语义化版本格式）
                    assert!(
                        manager_info.version.contains('.'),
                        "{} 版本号应该包含点号，得到: {}",
                        manager_name,
                        manager_info.version
                    );
                    
                    // 版本号应该包含数字
                    assert!(
                        manager_info.version.chars().any(|c| c.is_numeric()),
                        "{} 版本号应该包含数字，得到: {}",
                        manager_name,
                        manager_info.version
                    );
                }
            }
        }
    }

    /// 属性 3: PackageManagerInfo 数据完整性
    /// 
    /// 这个属性测试验证 PackageManagerInfo 结构体的数据完整性。
    /// 对于任何有效的 PackageManagerInfo，序列化和反序列化应该保持数据一致。
    #[test]
    fn property_package_manager_info_integrity() {
        let test_cases = vec![
            PackageManagerInfo {
                name: "npm".to_string(),
                version: "10.2.0".to_string(),
                installed: true,
            },
            PackageManagerInfo {
                name: "pnpm".to_string(),
                version: "8.15.0".to_string(),
                installed: true,
            },
            PackageManagerInfo {
                name: "npm".to_string(),
                version: String::new(),
                installed: false,
            },
        ];
        
        for original in test_cases {
            // 序列化
            let json = serde_json::to_string(&original)
                .expect("序列化应该成功");
            
            // 反序列化
            let deserialized: PackageManagerInfo = serde_json::from_str(&json)
                .expect("反序列化应该成功");
            
            // 验证数据一致性
            assert_eq!(
                original.name, deserialized.name,
                "包管理器名称应该在序列化/反序列化后保持一致"
            );
            assert_eq!(
                original.version, deserialized.version,
                "包管理器版本号应该在序列化/反序列化后保持一致"
            );
            assert_eq!(
                original.installed, deserialized.installed,
                "包管理器安装状态应该在序列化/反序列化后保持一致"
            );
        }
    }
}
