// ============================================================
// 主题切换模型模块（仅用于属性测试）
//
// 此模块对前端 theme store 的核心逻辑进行 Rust 建模，
// 用于通过 proptest 验证主题切换的正确性属性。
//
// 对应前端文件: src/stores/theme.ts
// 验证需求: 8.4（支持浅色和深色主题）, 8.5（切换主题立即应用到所有界面元素）
// ============================================================

use serde::{Deserialize, Serialize};

/// 主题模式类型
/// 对应前端 ThemeMode = 'light' | 'dark' | 'auto'
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    /// 强制浅色主题
    Light,
    /// 强制深色主题
    Dark,
    /// 跟随系统偏好
    Auto,
}

/// 解析后的实际主题（只有 light 或 dark）
/// 对应前端 resolvedTheme computed 属性
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedTheme {
    Light,
    Dark,
}

/// 主题状态模型
/// 对应前端 useThemeStore 的核心状态
#[derive(Debug, Clone)]
pub struct ThemeState {
    /// 用户选择的主题模式
    pub mode: ThemeMode,
    /// 系统是否偏好深色模式
    pub system_prefers_dark: bool,
    /// DOM 上当前应用的 data-theme 属性值
    pub dom_theme: ResolvedTheme,
    /// DOM 上当前应用的 color-scheme 样式值
    pub dom_color_scheme: ResolvedTheme,
}

/// 所有有效的主题模式列表（用于循环切换）
const THEME_ORDER: [ThemeMode; 3] = [ThemeMode::Light, ThemeMode::Dark, ThemeMode::Auto];

/// 解析主题模式为实际主题
///
/// 当模式为 Auto 时，根据系统偏好决定实际主题；
/// 否则直接使用用户选择的模式。
///
/// 对应前端 resolvedTheme computed 属性的逻辑
pub fn resolve_theme(mode: ThemeMode, system_prefers_dark: bool) -> ResolvedTheme {
    match mode {
        ThemeMode::Light => ResolvedTheme::Light,
        ThemeMode::Dark => ResolvedTheme::Dark,
        ThemeMode::Auto => {
            if system_prefers_dark {
                ResolvedTheme::Dark
            } else {
                ResolvedTheme::Light
            }
        }
    }
}

/// 执行主题循环切换：light → dark → auto → light
///
/// 对应前端 toggleTheme 方法的逻辑
pub fn toggle_theme(current: ThemeMode) -> ThemeMode {
    let current_index = THEME_ORDER
        .iter()
        .position(|m| *m == current)
        .unwrap_or(0);
    let next_index = (current_index + 1) % THEME_ORDER.len();
    THEME_ORDER[next_index]
}

/// 模拟设置主题模式并应用到 DOM
///
/// 返回更新后的完整主题状态。
/// 验证需求 8.5: 切换主题时立即应用新主题到所有界面元素
pub fn apply_theme(mode: ThemeMode, system_prefers_dark: bool) -> ThemeState {
    let resolved = resolve_theme(mode, system_prefers_dark);
    ThemeState {
        mode,
        system_prefers_dark,
        // DOM 上的 data-theme 和 color-scheme 都应与 resolved 一致
        dom_theme: resolved,
        dom_color_scheme: resolved,
    }
}

/// 验证主题状态的全局一致性
///
/// 检查 DOM 上的 data-theme 和 color-scheme 是否与 resolvedTheme 一致。
/// 这是属性 24（主题切换全局性）的核心验证逻辑。
pub fn is_theme_globally_consistent(state: &ThemeState) -> bool {
    let expected = resolve_theme(state.mode, state.system_prefers_dark);
    // data-theme 属性必须与解析后的主题一致
    state.dom_theme == expected
    // color-scheme 样式必须与解析后的主题一致
        && state.dom_color_scheme == expected
}

/// 验证主题模式序列化往返一致性
///
/// 确保主题模式可以正确序列化和反序列化（用于 localStorage 持久化）
pub fn theme_mode_roundtrip(mode: ThemeMode) -> bool {
    let json = serde_json::to_string(&mode).unwrap();
    let restored: ThemeMode = serde_json::from_str(&json).unwrap();
    restored == mode
}

// ============================================================
// 属性测试
// ============================================================
#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    // ===== 自定义策略：生成随机 ThemeMode =====

    /// 生成随机的 ThemeMode 值
    fn arb_theme_mode() -> impl Strategy<Value = ThemeMode> {
        prop_oneof![
            Just(ThemeMode::Light),
            Just(ThemeMode::Dark),
            Just(ThemeMode::Auto),
        ]
    }

    // ===== 属性 24: 主题切换全局性 =====
    proptest! {
        /// **Validates: Requirement 8.5**
        /// 属性 24.1: 任意主题模式 + 系统偏好组合下，DOM 状态始终与 resolvedTheme 一致
        ///
        /// 无论用户选择什么主题模式，也无论系统偏好如何，
        /// 应用主题后 DOM 上的 data-theme 和 color-scheme 必须与解析后的主题一致。
        #[test]
        fn prop_theme_globally_consistent_after_apply(
            mode in arb_theme_mode(),
            system_dark in proptest::bool::ANY,
        ) {
            let state = apply_theme(mode, system_dark);
            prop_assert!(
                is_theme_globally_consistent(&state),
                "主题全局一致性被破坏: mode={:?}, system_dark={}, dom_theme={:?}, dom_color_scheme={:?}",
                mode, system_dark, state.dom_theme, state.dom_color_scheme
            );
        }

        /// **Validates: Requirement 8.5**
        /// 属性 24.2: 循环切换后主题仍然全局一致
        ///
        /// 从任意初始模式开始，执行 toggleTheme 后，
        /// 应用新模式到 DOM 后状态仍然全局一致。
        #[test]
        fn prop_theme_consistent_after_toggle(
            initial_mode in arb_theme_mode(),
            system_dark in proptest::bool::ANY,
        ) {
            let new_mode = toggle_theme(initial_mode);
            let state = apply_theme(new_mode, system_dark);
            prop_assert!(
                is_theme_globally_consistent(&state),
                "切换后主题全局一致性被破坏: {:?} → {:?}, system_dark={}",
                initial_mode, new_mode, system_dark
            );
        }

        /// **Validates: Requirement 8.5**
        /// 属性 24.3: 连续多次切换后主题仍然全局一致
        ///
        /// 模拟用户连续点击主题切换按钮 N 次，
        /// 每次切换后 DOM 状态都必须保持全局一致。
        #[test]
        fn prop_theme_consistent_after_multiple_toggles(
            initial_mode in arb_theme_mode(),
            system_dark in proptest::bool::ANY,
            toggle_count in 1..20_u32,
        ) {
            let mut current_mode = initial_mode;
            for i in 0..toggle_count {
                current_mode = toggle_theme(current_mode);
                let state = apply_theme(current_mode, system_dark);
                prop_assert!(
                    is_theme_globally_consistent(&state),
                    "第 {} 次切换后主题全局一致性被破坏: mode={:?}, system_dark={}",
                    i + 1, current_mode, system_dark
                );
            }
        }

        /// **Validates: Requirement 8.4**
        /// 属性 24.4: Light 和 Dark 模式不受系统偏好影响
        ///
        /// 当用户明确选择 Light 或 Dark 时，
        /// 无论系统偏好如何，解析后的主题都应与用户选择一致。
        #[test]
        fn prop_explicit_mode_ignores_system_preference(
            system_dark in proptest::bool::ANY,
        ) {
            // Light 模式始终解析为 Light
            let light_resolved = resolve_theme(ThemeMode::Light, system_dark);
            prop_assert_eq!(
                light_resolved, ResolvedTheme::Light,
                "Light 模式应始终解析为 Light，但 system_dark={} 时解析为 {:?}",
                system_dark, light_resolved
            );

            // Dark 模式始终解析为 Dark
            let dark_resolved = resolve_theme(ThemeMode::Dark, system_dark);
            prop_assert_eq!(
                dark_resolved, ResolvedTheme::Dark,
                "Dark 模式应始终解析为 Dark，但 system_dark={} 时解析为 {:?}",
                system_dark, dark_resolved
            );
        }

        /// **Validates: Requirement 8.4**
        /// 属性 24.5: Auto 模式正确跟随系统偏好
        ///
        /// 当用户选择 Auto 模式时，
        /// 解析后的主题必须与系统偏好一致。
        #[test]
        fn prop_auto_mode_follows_system_preference(
            system_dark in proptest::bool::ANY,
        ) {
            let resolved = resolve_theme(ThemeMode::Auto, system_dark);
            let expected = if system_dark {
                ResolvedTheme::Dark
            } else {
                ResolvedTheme::Light
            };
            prop_assert_eq!(
                resolved, expected,
                "Auto 模式应跟随系统偏好: system_dark={}, 期望={:?}, 实际={:?}",
                system_dark, expected, resolved
            );
        }

        /// **Validates: Requirement 8.5**
        /// 属性 24.6: 主题切换循环完整性
        ///
        /// 从任意模式开始，连续切换 3 次后必须回到初始模式。
        /// 这验证了 light → dark → auto → light 的循环是完整的。
        #[test]
        fn prop_toggle_cycle_returns_to_start(
            initial_mode in arb_theme_mode(),
        ) {
            let after_1 = toggle_theme(initial_mode);
            let after_2 = toggle_theme(after_1);
            let after_3 = toggle_theme(after_2);

            // 3 次切换后必须回到起点
            prop_assert_eq!(
                after_3, initial_mode,
                "3 次切换后应回到初始模式: {:?} → {:?} → {:?} → {:?}",
                initial_mode, after_1, after_2, after_3
            );
        }

        /// **Validates: Requirement 8.5**
        /// 属性 24.7: 切换后模式必定改变
        ///
        /// 每次 toggleTheme 调用后，模式必须与切换前不同。
        #[test]
        fn prop_toggle_always_changes_mode(
            mode in arb_theme_mode(),
        ) {
            let new_mode = toggle_theme(mode);
            prop_assert_ne!(
                mode, new_mode,
                "切换后模式应该改变: {:?} → {:?}",
                mode, new_mode
            );
        }

        /// **Validates: Requirement 8.5**
        /// 属性 24.8: 主题模式序列化往返一致性
        ///
        /// 确保主题模式可以正确序列化到 JSON 并反序列化回来，
        /// 这对 localStorage 持久化至关重要。
        #[test]
        fn prop_theme_mode_serialization_roundtrip(
            mode in arb_theme_mode(),
        ) {
            prop_assert!(
                theme_mode_roundtrip(mode),
                "主题模式序列化往返失败: {:?}",
                mode
            );
        }

        /// **Validates: Requirement 8.5**
        /// 属性 24.9: 系统偏好变化时 Auto 模式立即响应
        ///
        /// 当系统偏好从浅色切换到深色（或反之），
        /// Auto 模式下的 DOM 状态必须立即更新。
        #[test]
        fn prop_auto_mode_responds_to_system_change(
            _dummy in 0..1_i32,
        ) {
            // 系统偏好为浅色时
            let state_light = apply_theme(ThemeMode::Auto, false);
            prop_assert_eq!(
                state_light.dom_theme, ResolvedTheme::Light,
                "Auto + 系统浅色 → DOM 应为 Light"
            );

            // 系统偏好切换为深色时
            let state_dark = apply_theme(ThemeMode::Auto, true);
            prop_assert_eq!(
                state_dark.dom_theme, ResolvedTheme::Dark,
                "Auto + 系统深色 → DOM 应为 Dark"
            );

            // 两种状态都必须全局一致
            prop_assert!(is_theme_globally_consistent(&state_light));
            prop_assert!(is_theme_globally_consistent(&state_dark));
        }

        /// **Validates: Requirement 8.5**
        /// 属性 24.10: setMode 后 DOM 的 data-theme 和 color-scheme 始终同步
        ///
        /// 无论设置什么模式，DOM 上的两个主题属性必须始终相同，
        /// 不能出现 data-theme=dark 但 color-scheme=light 的不一致情况。
        #[test]
        fn prop_dom_attributes_always_in_sync(
            mode in arb_theme_mode(),
            system_dark in proptest::bool::ANY,
        ) {
            let state = apply_theme(mode, system_dark);
            prop_assert_eq!(
                state.dom_theme, state.dom_color_scheme,
                "DOM 属性不同步: data-theme={:?}, color-scheme={:?}",
                state.dom_theme, state.dom_color_scheme
            );
        }
    }
}
