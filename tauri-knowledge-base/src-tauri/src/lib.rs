// 环境检测模块
mod environment;
// VuePress 开发服务器管理模块
mod devserver;
// 文件系统操作模块
mod filesystem;
// Git 版本控制模块
mod git;
// 项目管理模块
mod project;
// PTY（伪终端）管理模块
mod pty;
// 应用配置管理模块
mod config;
// VuePress 配置解析模块
mod vuepress_config;
// 布局约束模块（仅用于属性测试）
mod layout;
// 工具栏和状态栏模型模块（仅用于属性测试）
mod toolbar;
// 主题切换模型模块（仅用于属性测试）
mod theme;
// 防抖优化模型模块（仅用于属性测试）
mod debounce;
// 错误日志系统模块
mod error_log;
// 文件备份模块
mod backup;
// 崩溃恢复模块
mod recovery;

use devserver::{start_dev_server, stop_dev_server, get_server_status, find_available_port, DevServerManager};
use environment::{check_nodejs, get_nodejs_version, check_package_manager};
use config::{load_app_config, save_app_config, validate_app_config, reset_app_config};
use vuepress_config::{parse_vuepress_config, get_plume_config_items, update_markdown_config};
use filesystem::{
    read_file, write_file, get_directory_tree, get_directory_children,
    create_file, create_directory, rename_path, delete_path,
    watch_directory, unwatch_directory, FileWatcherManager,
};
use git::{git_get_status, git_stage_all, git_commit, git_push, git_init, git_check_remote};
use project::{validate_project, get_recent_projects, add_recent_project, list_subdirectories};
use pty::{spawn_pty_process, write_pty_input, kill_pty_process, resize_pty, PtyManager};
use error_log::{log_error, get_recent_logs, get_error_log_dir, ErrorLogManager};
use backup::{create_backup, list_backups, restore_backup};
use recovery::{save_recovery_data, load_recovery_data, clear_recovery_data};

// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_dialog::init())
        // 注册 PtyManager 为全局状态，所有 PTY 命令共享此实例
        .manage(PtyManager::new())
        // 注册 FileWatcherManager 为全局状态，所有文件监控命令共享此实例
        .manage(FileWatcherManager::new())
        // 注册 DevServerManager 为全局状态，管理 VuePress 开发服务器生命周期
        .manage(DevServerManager::new())
        // 注册 ErrorLogManager 为全局状态，管理错误日志
        .manage({
            let manager = ErrorLogManager::new();
            let _ = manager.init();
            manager
        })
        .invoke_handler(tauri::generate_handler![
            greet,
            check_nodejs,
            get_nodejs_version,
            check_package_manager,
            validate_project,
            get_recent_projects,
            add_recent_project,
            list_subdirectories,
            // PTY 终端管理命令
            spawn_pty_process,
            write_pty_input,
            kill_pty_process,
            resize_pty,
            // 文件系统操作命令
            read_file,
            write_file,
            get_directory_tree,
            get_directory_children,
            create_file,
            create_directory,
            rename_path,
            delete_path,
            // 文件系统监控命令
            watch_directory,
            unwatch_directory,
            // Git 版本控制命令
            git_get_status,
            git_stage_all,
            git_commit,
            git_push,
            git_init,
            git_check_remote,
            // VuePress 开发服务器管理命令
            start_dev_server,
            stop_dev_server,
            get_server_status,
            find_available_port,
            // 应用配置管理命令
            load_app_config,
            save_app_config,
            validate_app_config,
            reset_app_config,
            // VuePress 配置解析命令
            parse_vuepress_config,
            get_plume_config_items,
            update_markdown_config,
            // 错误日志命令
            log_error,
            get_recent_logs,
            get_error_log_dir,
            // 文件备份命令
            create_backup,
            list_backups,
            restore_backup,
            // 崩溃恢复命令
            save_recovery_data,
            load_recovery_data,
            clear_recovery_data
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
