/**
 * 工具栏和状态栏模型模块
 * 提供工具栏按钮和状态栏项目的数据模型，用于属性测试验证
 *
 * 注意：实际的 UI 渲染在前端 Vue 组件中，
 * 此模块提供按钮/状态项的定义模型，用于验证工具提示完整性和状态栏信息准确性。
 *
 * 需求 8.3: 鼠标悬停在按钮上时显示工具提示
 * 需求 8.7: 使用状态栏显示当前文件路径、字符数、行数等信息
 */

/// 工具栏按钮定义
#[derive(Debug, Clone, PartialEq)]
pub struct ToolbarButton {
    /// 按钮唯一标识
    pub id: String,
    /// 按钮显示名称
    pub label: String,
    /// 工具提示文本（需求 8.3 要求所有按钮都有工具提示）
    pub tooltip: Option<String>,
    /// 是否有 aria-label 属性（无障碍）
    pub aria_label: Option<String>,
}

/// 状态栏项目定义
#[derive(Debug, Clone, PartialEq)]
pub struct StatusBarItem {
    /// 项目唯一标识
    pub id: String,
    /// 显示内容描述
    pub label: String,
    /// 工具提示文本
    pub tooltip: Option<String>,
}

/// 服务器状态枚举
#[derive(Debug, Clone, PartialEq)]
pub enum ServerState {
    Stopped,
    Starting,
    Running,
    Error,
}

/// 验证工具栏按钮是否有工具提示
/// 需求 8.3: 所有按钮都应有工具提示
pub fn has_tooltip(button: &ToolbarButton) -> bool {
    button
        .tooltip
        .as_ref()
        .map_or(false, |t| !t.trim().is_empty())
}

/// 验证工具栏按钮是否有 aria-label（无障碍）
pub fn has_aria_label(button: &ToolbarButton) -> bool {
    button
        .aria_label
        .as_ref()
        .map_or(false, |a| !a.trim().is_empty())
}

/// 验证状态栏项目是否有工具提示
pub fn status_item_has_tooltip(item: &StatusBarItem) -> bool {
    item.tooltip
        .as_ref()
        .map_or(false, |t| !t.trim().is_empty())
}

/// 获取所有工具栏按钮定义
/// 与前端 Toolbar.vue 中的按钮一一对应
pub fn get_toolbar_buttons() -> Vec<ToolbarButton> {
    vec![
        ToolbarButton {
            id: "save".to_string(),
            label: "保存".to_string(),
            tooltip: Some("保存 (Ctrl+S)".to_string()),
            aria_label: Some("保存文件".to_string()),
        },
        ToolbarButton {
            id: "commit".to_string(),
            label: "提交".to_string(),
            tooltip: Some("提交变更".to_string()),
            aria_label: Some("提交变更".to_string()),
        },
        ToolbarButton {
            id: "push".to_string(),
            label: "发布".to_string(),
            tooltip: Some("推送到远程仓库".to_string()),
            aria_label: Some("推送到远程仓库".to_string()),
        },
    ]
}

/// 获取所有状态栏项目定义
/// 与前端 StatusBar.vue 中的项目一一对应
pub fn get_status_bar_items() -> Vec<StatusBarItem> {
    vec![
        StatusBarItem {
            id: "file-path".to_string(),
            label: "文件路径".to_string(),
            tooltip: Some("当前打开的文件路径".to_string()),
        },
        StatusBarItem {
            id: "cursor-position".to_string(),
            label: "光标位置".to_string(),
            tooltip: Some("光标位置".to_string()),
        },
        StatusBarItem {
            id: "file-stats".to_string(),
            label: "文件统计".to_string(),
            tooltip: Some("文件统计信息".to_string()),
        },
        StatusBarItem {
            id: "server-status".to_string(),
            label: "服务器状态".to_string(),
            tooltip: Some("VuePress 开发服务器状态".to_string()),
        },
        StatusBarItem {
            id: "node-version".to_string(),
            label: "Node.js 版本".to_string(),
            tooltip: Some("Node.js 运行时版本".to_string()),
        },
        StatusBarItem {
            id: "package-manager".to_string(),
            label: "包管理器".to_string(),
            tooltip: Some("包管理器版本信息".to_string()),
        },
    ]
}

/// 根据服务器状态生成状态文本
pub fn server_status_text(state: &ServerState) -> &'static str {
    match state {
        ServerState::Running => "预览: 运行中",
        ServerState::Starting => "预览: 启动中",
        ServerState::Error => "预览: 错误",
        ServerState::Stopped => "预览: 已停止",
    }
}

/// 根据服务器状态生成工具提示
pub fn server_status_tooltip(state: &ServerState, url: Option<&str>, error: Option<&str>) -> String {
    match state {
        ServerState::Running => {
            format!(
                "VuePress 开发服务器运行中 ({})",
                url.unwrap_or("未知地址")
            )
        }
        ServerState::Starting => "VuePress 开发服务器正在启动...".to_string(),
        ServerState::Error => {
            format!("服务器错误: {}", error.unwrap_or("未知错误"))
        }
        ServerState::Stopped => "VuePress 开发服务器未启动".to_string(),
    }
}

/// 格式化状态栏文件统计信息
pub fn format_file_stats(char_count: usize, line_count: usize) -> String {
    format!("{} 字符 · {} 行", char_count, line_count)
}

/// 格式化状态栏光标位置
pub fn format_cursor_position(line: usize, column: usize) -> String {
    format!("行 {}, 列 {}", line, column)
}

// ============================================================
// 属性测试
// ============================================================
#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    // ===== 属性 25: 工具提示显示完整性 =====

    /// **Validates: Requirements 8.3**
    /// 属性 25.1: 所有工具栏按钮都有工具提示
    #[test]
    fn prop_all_toolbar_buttons_have_tooltips() {
        let buttons = get_toolbar_buttons();
        assert!(!buttons.is_empty(), "工具栏按钮列表不应为空");

        for button in &buttons {
            assert!(
                has_tooltip(button),
                "按钮 '{}' ({}) 缺少工具提示",
                button.label,
                button.id
            );
        }
    }

    /// **Validates: Requirements 8.3**
    /// 属性 25.2: 所有工具栏按钮都有 aria-label（无障碍）
    #[test]
    fn prop_all_toolbar_buttons_have_aria_labels() {
        let buttons = get_toolbar_buttons();

        for button in &buttons {
            assert!(
                has_aria_label(button),
                "按钮 '{}' ({}) 缺少 aria-label",
                button.label,
                button.id
            );
        }
    }

    /// **Validates: Requirements 8.3**
    /// 属性 25.3: 所有状态栏项目都有工具提示
    #[test]
    fn prop_all_status_bar_items_have_tooltips() {
        let items = get_status_bar_items();
        assert!(!items.is_empty(), "状态栏项目列表不应为空");

        for item in &items {
            assert!(
                status_item_has_tooltip(item),
                "状态栏项目 '{}' ({}) 缺少工具提示",
                item.label,
                item.id
            );
        }
    }

    proptest! {
        /// **Validates: Requirements 8.3**
        /// 属性 25.4: 任意非空字符串作为工具提示都能通过验证
        #[test]
        fn prop_nonempty_tooltip_always_valid(
            tooltip in "[a-zA-Z\u{4e00}-\u{9fff}]{1,50}"
        ) {
            let button = ToolbarButton {
                id: "test".to_string(),
                label: "测试".to_string(),
                tooltip: Some(tooltip.clone()),
                aria_label: Some("测试".to_string()),
            };
            prop_assert!(
                has_tooltip(&button),
                "非空工具提示 '{}' 应通过验证",
                tooltip
            );
        }

        /// **Validates: Requirements 8.3**
        /// 属性 25.5: 空字符串或纯空白工具提示不通过验证
        #[test]
        fn prop_empty_tooltip_always_invalid(
            spaces in "\\s{0,10}"
        ) {
            let button = ToolbarButton {
                id: "test".to_string(),
                label: "测试".to_string(),
                tooltip: Some(spaces.clone()),
                aria_label: Some("测试".to_string()),
            };
            prop_assert!(
                !has_tooltip(&button),
                "空白工具提示 '{}' 不应通过验证",
                spaces
            );
        }

        /// **Validates: Requirements 8.3**
        /// 属性 25.6: None 工具提示不通过验证
        #[test]
        fn prop_none_tooltip_always_invalid(_dummy in 0..1_i32) {
            let button = ToolbarButton {
                id: "test".to_string(),
                label: "测试".to_string(),
                tooltip: None,
                aria_label: Some("测试".to_string()),
            };
            prop_assert!(!has_tooltip(&button), "None 工具提示不应通过验证");
        }

        /// **Validates: Requirements 8.3**
        /// 属性 25.7: 工具栏按钮 ID 唯一性
        #[test]
        fn prop_toolbar_button_ids_unique(_dummy in 0..1_i32) {
            let buttons = get_toolbar_buttons();
            let mut ids: Vec<&str> = buttons.iter().map(|b| b.id.as_str()).collect();
            let original_len = ids.len();
            ids.sort();
            ids.dedup();
            prop_assert!(
                ids.len() == original_len,
                "工具栏按钮 ID 存在重复"
            );
        }
    }

    // ===== 属性 26: 状态栏信息准确性 =====

    proptest! {
        /// **Validates: Requirements 8.7**
        /// 属性 26.1: 文件统计格式化正确性
        #[test]
        fn prop_file_stats_format(
            char_count in 0..1_000_000_usize,
            line_count in 1..100_000_usize,
        ) {
            let result = format_file_stats(char_count, line_count);
            prop_assert!(
                result.contains("字符"),
                "文件统计应包含 '字符': {}",
                result
            );
            prop_assert!(
                result.contains("行"),
                "文件统计应包含 '行': {}",
                result
            );
            prop_assert!(
                result.contains(&char_count.to_string()),
                "文件统计应包含字符数 {}: {}",
                char_count,
                result
            );
            prop_assert!(
                result.contains(&line_count.to_string()),
                "文件统计应包含行数 {}: {}",
                line_count,
                result
            );
        }

        /// **Validates: Requirements 8.7**
        /// 属性 26.2: 光标位置格式化正确性
        #[test]
        fn prop_cursor_position_format(
            line in 1..100_000_usize,
            column in 1..10_000_usize,
        ) {
            let result = format_cursor_position(line, column);
            prop_assert!(
                result.contains("行"),
                "光标位置应包含 '行': {}",
                result
            );
            prop_assert!(
                result.contains("列"),
                "光标位置应包含 '列': {}",
                result
            );
            prop_assert!(
                result.contains(&line.to_string()),
                "光标位置应包含行号 {}: {}",
                line,
                result
            );
            prop_assert!(
                result.contains(&column.to_string()),
                "光标位置应包含列号 {}: {}",
                column,
                result
            );
        }

        /// **Validates: Requirements 8.7, 3.7**
        /// 属性 26.3: 服务器状态文本非空
        #[test]
        fn prop_server_status_text_nonempty(state_idx in 0..4_usize) {
            let state = match state_idx {
                0 => ServerState::Stopped,
                1 => ServerState::Starting,
                2 => ServerState::Running,
                _ => ServerState::Error,
            };
            let text = server_status_text(&state);
            prop_assert!(!text.is_empty(), "服务器状态文本不应为空");
            prop_assert!(
                text.contains("预览"),
                "服务器状态文本应包含 '预览': {}",
                text
            );
        }

        /// **Validates: Requirements 8.7, 3.7**
        /// 属性 26.4: 服务器状态工具提示非空
        #[test]
        fn prop_server_status_tooltip_nonempty(state_idx in 0..4_usize) {
            let state = match state_idx {
                0 => ServerState::Stopped,
                1 => ServerState::Starting,
                2 => ServerState::Running,
                _ => ServerState::Error,
            };
            let tooltip = server_status_tooltip(&state, Some("http://localhost:5173"), None);
            prop_assert!(!tooltip.is_empty(), "服务器状态工具提示不应为空");
        }

        /// **Validates: Requirements 8.7**
        /// 属性 26.5: 运行中的服务器工具提示包含 URL
        #[test]
        fn prop_running_server_tooltip_contains_url(
            port in 1024..65535_u16,
        ) {
            let url = format!("http://localhost:{}", port);
            let tooltip = server_status_tooltip(
                &ServerState::Running,
                Some(&url),
                None,
            );
            prop_assert!(
                tooltip.contains(&url),
                "运行中服务器的工具提示应包含 URL '{}': {}",
                url,
                tooltip
            );
        }

        /// **Validates: Requirements 8.7**
        /// 属性 26.6: 错误状态的服务器工具提示包含错误信息
        #[test]
        fn prop_error_server_tooltip_contains_error(
            error_msg in "[a-zA-Z0-9 ]{1,50}"
        ) {
            let tooltip = server_status_tooltip(
                &ServerState::Error,
                None,
                Some(&error_msg),
            );
            prop_assert!(
                tooltip.contains(&error_msg),
                "错误状态的工具提示应包含错误信息 '{}': {}",
                error_msg,
                tooltip
            );
        }
    }
}
