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

/// 检查 Node.js 是否已安装
/// 
/// # 返回值
/// - `Ok(true)` - Node.js 已安装
/// - `Ok(false)` - Node.js 未安装
/// - `Err(String)` - 检查过程中出错
#[tauri::command]
pub fn check_nodejs() -> Result<bool, String> {
    // 尝试执行 node --version 命令
    let output = Command::new("node")
        .arg("--version")
        .output()
        .map_err(|e| format!("无法执行 node 命令: {}", e))?;

    // 检查命令是否成功执行
    Ok(output.status.success())
}

/// 获取 Node.js 版本号
/// 
/// # 返回值
/// - `Ok(String)` - Node.js 版本号，格式如 "v20.11.0"
/// - `Err(String)` - 获取版本失败或 Node.js 未安装
#[tauri::command]
pub fn get_nodejs_version() -> Result<String, String> {
    // 执行 node --version 命令
    let output = Command::new("node")
        .arg("--version")
        .output()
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
    let output = Command::new(&manager_name)
        .arg("--version")
        .output();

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
