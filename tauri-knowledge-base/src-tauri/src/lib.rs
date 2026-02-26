// 环境检测模块
mod environment;
// 项目管理模块
mod project;
// PTY（伪终端）管理模块
mod pty;

use environment::{check_nodejs, get_nodejs_version, check_package_manager};
use project::{validate_project, get_recent_projects, add_recent_project, create_vuepress_project, list_subdirectories};
use pty::{spawn_pty_process, write_pty_input, kill_pty_process, resize_pty, PtyManager};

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
        .invoke_handler(tauri::generate_handler![
            greet,
            check_nodejs,
            get_nodejs_version,
            check_package_manager,
            validate_project,
            get_recent_projects,
            add_recent_project,
            create_vuepress_project,
            list_subdirectories,
            // PTY 终端管理命令
            spawn_pty_process,
            write_pty_input,
            kill_pty_process,
            resize_pty
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
