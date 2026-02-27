/**
 * 布局约束模块
 * 提供窗格宽度约束的纯函数，供属性测试验证
 *
 * 注意：实际的布局状态管理在前端 TypeScript 的 layout store 中，
 * 此模块提供相同的约束逻辑用于属性测试验证。
 *
 * 需求 7.2: 实时调整两个窗格的宽度
 * 需求 7.3: 限制每个窗格的最小宽度为 300 像素
 * 需求 7.4: 保存布局偏好设置
 * 需求 7.5: 重新启动时恢复上次保存的窗格大小配置
 */

/// 窗格最小宽度（像素）
pub const MIN_PANE_WIDTH: f64 = 300.0;

/// 文件树最小宽度（像素）
pub const MIN_FILE_TREE_WIDTH: f64 = 180.0;

/// 文件树最大宽度（像素）
pub const MAX_FILE_TREE_WIDTH: f64 = 400.0;

/// 文件树默认宽度（像素）
pub const DEFAULT_FILE_TREE_WIDTH: f64 = 240.0;

/// 布局配置（与前端 LayoutConfig 对应）
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutConfig {
    /// 文件树宽度
    pub file_tree_width: f64,
    /// 编辑器 flex-grow 值
    pub editor_flex: f64,
    /// 预览 flex-grow 值
    pub preview_flex: f64,
}

impl Default for LayoutConfig {
    fn default() -> Self {
        Self {
            file_tree_width: DEFAULT_FILE_TREE_WIDTH,
            editor_flex: 1.0,
            preview_flex: 1.0,
        }
    }
}

/// 约束文件树宽度到有效范围
pub fn clamp_file_tree_width(current_width: f64, delta: f64) -> f64 {
    let new_width = current_width + delta;
    new_width.min(MAX_FILE_TREE_WIDTH).max(MIN_FILE_TREE_WIDTH)
}

/// 计算拖动编辑器/预览分隔条后的新 flex 值
///
/// # 参数
/// - `editor_w`: 编辑器当前实际宽度
/// - `preview_w`: 预览当前实际宽度
/// - `delta`: 鼠标移动差值（正值=编辑器变宽）
///
/// # 返回
/// (new_editor_flex, new_preview_flex)
pub fn compute_new_flex(editor_w: f64, preview_w: f64, delta: f64) -> (f64, f64) {
    let total = editor_w + preview_w;
    if total <= 0.0 {
        return (1.0, 1.0);
    }

    // 如果总宽度不足以容纳两个最小窗格，按当前比例返回
    if total < 2.0 * MIN_PANE_WIDTH {
        let ratio = editor_w / total;
        return (ratio.max(0.01) * 2.0, (1.0 - ratio).max(0.01) * 2.0);
    }

    let mut new_editor = editor_w + delta;
    let mut new_preview = preview_w - delta;

    // 约束最小宽度
    if new_editor < MIN_PANE_WIDTH {
        new_editor = MIN_PANE_WIDTH;
        new_preview = total - MIN_PANE_WIDTH;
    }
    if new_preview < MIN_PANE_WIDTH {
        new_preview = MIN_PANE_WIDTH;
        new_editor = total - MIN_PANE_WIDTH;
    }

    let sum = new_editor + new_preview;
    (new_editor / sum * 2.0, new_preview / sum * 2.0)
}

/// 验证布局配置是否有效
pub fn is_valid_config(config: &LayoutConfig) -> bool {
    config.file_tree_width >= MIN_FILE_TREE_WIDTH
        && config.file_tree_width <= MAX_FILE_TREE_WIDTH
        && config.editor_flex > 0.0
        && config.preview_flex > 0.0
}

// ============================================================
// 属性测试
// ============================================================
#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    // ===== 属性 22: 窗格宽度约束 =====
    proptest! {
        /// **Validates: Requirements 7.3**
        /// 属性 22.1: 文件树宽度始终在有效范围内
        #[test]
        fn prop_file_tree_width_always_in_range(
            current_w in MIN_FILE_TREE_WIDTH..MAX_FILE_TREE_WIDTH,
            delta in -500.0..500.0_f64,
        ) {
            let result = clamp_file_tree_width(current_w, delta);
            prop_assert!(
                result >= MIN_FILE_TREE_WIDTH && result <= MAX_FILE_TREE_WIDTH,
                "文件树宽度 {} 超出范围 [{}, {}]",
                result, MIN_FILE_TREE_WIDTH, MAX_FILE_TREE_WIDTH
            );
        }

        /// **Validates: Requirements 7.3**
        /// 属性 22.2: 拖动后编辑器和预览都不小于最小宽度
        #[test]
        fn prop_flex_resize_respects_minimum(
            editor_w in MIN_PANE_WIDTH..1500.0_f64,
            preview_w in MIN_PANE_WIDTH..1500.0_f64,
            delta in -2000.0..2000.0_f64,
        ) {
            let (ef, pf) = compute_new_flex(editor_w, preview_w, delta);
            let total = editor_w + preview_w;

            // 只在总宽度足够容纳两个最小窗格时验证
            prop_assume!(total >= 2.0 * MIN_PANE_WIDTH);

            // flex 值必须为正
            prop_assert!(ef > 0.0, "编辑器 flex {} <= 0", ef);
            prop_assert!(pf > 0.0, "预览 flex {} <= 0", pf);

            // 通过 flex 比例反算实际宽度，验证最小宽度约束
            let ratio = ef / (ef + pf);
            let actual_editor = total * ratio;
            let actual_preview = total * (1.0 - ratio);

            prop_assert!(
                actual_editor >= MIN_PANE_WIDTH - 1.0,
                "编辑器实际宽度 {} 小于最小值 {}",
                actual_editor, MIN_PANE_WIDTH
            );
            prop_assert!(
                actual_preview >= MIN_PANE_WIDTH - 1.0,
                "预览实际宽度 {} 小于最小值 {}",
                actual_preview, MIN_PANE_WIDTH
            );
        }

        /// **Validates: Requirements 7.3**
        /// 属性 22.3: flex 值始终为正数
        #[test]
        fn prop_flex_always_positive(
            editor_w in 100.0..2000.0_f64,
            preview_w in 100.0..2000.0_f64,
            delta in -3000.0..3000.0_f64,
        ) {
            let (ef, pf) = compute_new_flex(editor_w, preview_w, delta);
            prop_assert!(ef > 0.0, "编辑器 flex {} <= 0", ef);
            prop_assert!(pf > 0.0, "预览 flex {} <= 0", pf);
        }
    }

    // ===== 属性 23: 布局调整实时性 =====
    proptest! {
        /// **Validates: Requirements 7.2**
        /// 属性 23.1: 拖动方向一致性（文件树）
        #[test]
        fn prop_file_tree_drag_direction(
            current_w in (MIN_FILE_TREE_WIDTH + 10.0)..(MAX_FILE_TREE_WIDTH - 10.0),
            delta in 1.0..100.0_f64,
        ) {
            let result_positive = clamp_file_tree_width(current_w, delta);
            let result_negative = clamp_file_tree_width(current_w, -delta);

            prop_assert!(
                result_positive >= current_w,
                "正向拖动应增加宽度: current={}, result={}",
                current_w, result_positive
            );
            prop_assert!(
                result_negative <= current_w,
                "负向拖动应减少宽度: current={}, result={}",
                current_w, result_negative
            );
        }

        /// **Validates: Requirements 7.2**
        /// 属性 23.2: 零 delta 不改变宽度
        #[test]
        fn prop_zero_delta_no_change(
            current_w in MIN_FILE_TREE_WIDTH..MAX_FILE_TREE_WIDTH,
        ) {
            let result = clamp_file_tree_width(current_w, 0.0);
            prop_assert!(
                (result - current_w).abs() < f64::EPSILON,
                "零 delta 不应改变宽度: current={}, result={}",
                current_w, result
            );
        }

        /// **Validates: Requirements 7.2**
        /// 属性 23.3: 编辑器/预览拖动方向一致性
        /// 正向 delta 应增加编辑器 flex，减少预览 flex
        #[test]
        fn prop_editor_preview_drag_direction(
            editor_w in (MIN_PANE_WIDTH + 50.0)..1000.0_f64,
            preview_w in (MIN_PANE_WIDTH + 50.0)..1000.0_f64,
            delta in 1.0..50.0_f64,
        ) {
            let (ef_pos, pf_pos) = compute_new_flex(editor_w, preview_w, delta);
            let (ef_neg, pf_neg) = compute_new_flex(editor_w, preview_w, -delta);

            // 正向 delta: 编辑器 flex 应 >= 负向 delta 的编辑器 flex
            prop_assert!(
                ef_pos >= ef_neg,
                "正向拖动应增加编辑器 flex: pos={}, neg={}",
                ef_pos, ef_neg
            );
            // 正向 delta: 预览 flex 应 <= 负向 delta 的预览 flex
            prop_assert!(
                pf_pos <= pf_neg,
                "正向拖动应减少预览 flex: pos={}, neg={}",
                pf_pos, pf_neg
            );
        }

        /// **Validates: Requirements 7.2**
        /// 属性 23.4: 零 delta 不改变 flex 比例
        #[test]
        fn prop_zero_delta_flex_unchanged(
            editor_w in MIN_PANE_WIDTH..1500.0_f64,
            preview_w in MIN_PANE_WIDTH..1500.0_f64,
        ) {
            let (ef, pf) = compute_new_flex(editor_w, preview_w, 0.0);
            let original_ratio = editor_w / (editor_w + preview_w);
            let new_ratio = ef / (ef + pf);

            prop_assert!(
                (new_ratio - original_ratio).abs() < 0.001,
                "零 delta 不应改变比例: original={}, new={}",
                original_ratio, new_ratio
            );
        }
    }

    // ===== 属性 18: 配置持久化往返一致性（布局部分） =====
    proptest! {
        /// **Validates: Requirements 7.4, 7.5**
        /// 属性 18.1: LayoutConfig 序列化往返一致性
        #[test]
        fn prop_layout_config_serialization_roundtrip(
            file_tree_w in MIN_FILE_TREE_WIDTH..MAX_FILE_TREE_WIDTH,
            editor_f in 0.1..5.0_f64,
            preview_f in 0.1..5.0_f64,
        ) {
            let config = LayoutConfig {
                file_tree_width: file_tree_w,
                editor_flex: editor_f,
                preview_flex: preview_f,
            };

            let json = serde_json::to_string(&config).unwrap();
            let restored: LayoutConfig = serde_json::from_str(&json).unwrap();

            prop_assert!(
                (restored.file_tree_width - config.file_tree_width).abs() < 1e-10,
                "文件树宽度不一致: 原始={}, 恢复={}",
                config.file_tree_width, restored.file_tree_width
            );
            prop_assert!(
                (restored.editor_flex - config.editor_flex).abs() < 1e-10,
                "编辑器 flex 不一致: 原始={}, 恢复={}",
                config.editor_flex, restored.editor_flex
            );
            prop_assert!(
                (restored.preview_flex - config.preview_flex).abs() < 1e-10,
                "预览 flex 不一致: 原始={}, 恢复={}",
                config.preview_flex, restored.preview_flex
            );
        }

        /// **Validates: Requirements 7.4, 7.5**
        /// 属性 18.2: 有效配置验证一致性
        #[test]
        fn prop_valid_config_always_accepted(
            file_tree_w in MIN_FILE_TREE_WIDTH..=MAX_FILE_TREE_WIDTH,
            editor_f in 0.01..10.0_f64,
            preview_f in 0.01..10.0_f64,
        ) {
            let config = LayoutConfig {
                file_tree_width: file_tree_w,
                editor_flex: editor_f,
                preview_flex: preview_f,
            };
            prop_assert!(
                is_valid_config(&config),
                "有效配置被拒绝: {:?}",
                config
            );
        }

        /// **Validates: Requirements 7.4, 7.5**
        /// 属性 18.3: 无效文件树宽度被拒绝
        #[test]
        fn prop_invalid_file_tree_width_rejected(
            file_tree_w in (MAX_FILE_TREE_WIDTH + 1.0)..1000.0_f64,
            editor_f in 0.01..10.0_f64,
            preview_f in 0.01..10.0_f64,
        ) {
            let config = LayoutConfig {
                file_tree_width: file_tree_w,
                editor_flex: editor_f,
                preview_flex: preview_f,
            };
            prop_assert!(
                !is_valid_config(&config),
                "无效配置被接受: {:?}",
                config
            );
        }

        /// **Validates: Requirements 7.4, 7.5**
        /// 属性 18.4: 默认配置有效性
        #[test]
        fn prop_default_config_always_valid(_dummy in 0..1_i32) {
            let config = LayoutConfig::default();
            prop_assert!(
                is_valid_config(&config),
                "默认配置无效: {:?}",
                config
            );
        }

        /// **Validates: Requirements 7.4, 7.5**
        /// 属性 18.5: JSON 字段名使用 camelCase（与前端一致）
        #[test]
        fn prop_json_uses_camel_case(
            file_tree_w in MIN_FILE_TREE_WIDTH..MAX_FILE_TREE_WIDTH,
            editor_f in 0.1..5.0_f64,
            preview_f in 0.1..5.0_f64,
        ) {
            let config = LayoutConfig {
                file_tree_width: file_tree_w,
                editor_flex: editor_f,
                preview_flex: preview_f,
            };
            let json = serde_json::to_string(&config).unwrap();
            prop_assert!(json.contains("fileTreeWidth"), "缺少 camelCase 字段 fileTreeWidth");
            prop_assert!(json.contains("editorFlex"), "缺少 camelCase 字段 editorFlex");
            prop_assert!(json.contains("previewFlex"), "缺少 camelCase 字段 previewFlex");
        }
    }
}
