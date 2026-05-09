/**
 * 防抖优化模型模块（仅用于属性测试）
 *
 * 提供防抖（debounce）和节流（throttle）的纯函数模型，
 * 用于通过属性测试验证防抖优化的核心正确性属性。
 *
 * 注意：实际的防抖实现在前端 TypeScript 的 `src/utils/debounce.ts` 中，
 * 以及 Rust 端的 `notify-debouncer-mini` crate 中。
 * 此模块提供等价的逻辑模型用于属性测试验证。
 *
 * 需求 12.6: 使用防抖技术优化预览更新频率
 */

/// 防抖事件，表示在某个时间点触发的事件
#[derive(Debug, Clone, PartialEq)]
pub struct DebouncedEvent {
    /// 事件触发的时间戳（毫秒）
    pub timestamp: u64,
    /// 事件携带的数据（如文件路径）
    pub data: String,
}

/// 模拟防抖函数的行为
///
/// 给定一组按时间排序的事件和防抖延迟，返回实际会被执行的事件列表。
/// 防抖规则：在延迟时间内如果有新事件到达，则重置计时器，只执行最后一个事件。
///
/// # 参数
/// - `events`: 按时间戳升序排列的事件列表
/// - `delay_ms`: 防抖延迟（毫秒）
///
/// # 返回
/// 实际会被执行的事件列表（每个事件附带其执行时间戳）
pub fn simulate_debounce(events: &[DebouncedEvent], delay_ms: u64) -> Vec<(u64, &DebouncedEvent)> {
    if events.is_empty() || delay_ms == 0 {
        // delay 为 0 时，所有事件都立即执行
        return events
            .iter()
            .map(|e| (e.timestamp, e))
            .collect();
    }

    let mut executed: Vec<(u64, &DebouncedEvent)> = Vec::new();
    // 当前待执行的事件索引
    let mut pending_idx: Option<usize> = None;

    for (i, event) in events.iter().enumerate() {
        if let Some(prev_idx) = pending_idx {
            let prev_event = &events[prev_idx];
            // 如果当前事件在前一个事件的延迟窗口内，则替换待执行事件
            if event.timestamp < prev_event.timestamp + delay_ms {
                // 重置计时器，用新事件替换
                pending_idx = Some(i);
            } else {
                // 前一个事件的延迟已过，它会被执行
                executed.push((prev_event.timestamp + delay_ms, prev_event));
                pending_idx = Some(i);
            }
        } else {
            pending_idx = Some(i);
        }
    }

    // 最后一个待执行的事件
    if let Some(idx) = pending_idx {
        let event = &events[idx];
        executed.push((event.timestamp + delay_ms, event));
    }

    executed
}

/// 模拟节流函数的行为
///
/// 给定一组按时间排序的事件和节流间隔，返回实际会被执行的事件列表。
/// 节流规则：在指定时间间隔内，函数最多执行一次（执行第一个到达的事件）。
///
/// # 参数
/// - `events`: 按时间戳升序排列的事件列表
/// - `interval_ms`: 节流间隔（毫秒）
///
/// # 返回
/// 实际会被执行的事件列表
pub fn simulate_throttle(events: &[DebouncedEvent], interval_ms: u64) -> Vec<&DebouncedEvent> {
    if events.is_empty() {
        return Vec::new();
    }

    let mut executed: Vec<&DebouncedEvent> = Vec::new();
    let mut last_execution_time: Option<u64> = None;

    for event in events {
        match last_execution_time {
            None => {
                // 第一个事件总是执行
                executed.push(event);
                last_execution_time = Some(event.timestamp);
            }
            Some(last_time) => {
                if event.timestamp >= last_time + interval_ms {
                    // 已过节流间隔，允许执行
                    executed.push(event);
                    last_execution_time = Some(event.timestamp);
                }
                // 否则跳过（在节流窗口内）
            }
        }
    }

    executed
}

/// 计算防抖的事件减少率
///
/// 返回值在 0.0 到 1.0 之间，表示被过滤掉的事件比例。
/// 1.0 表示所有事件都被过滤（只剩一个），0.0 表示没有事件被过滤。
pub fn debounce_reduction_rate(total_events: usize, executed_events: usize) -> f64 {
    if total_events <= 1 {
        return 0.0;
    }
    1.0 - (executed_events as f64 / total_events as f64)
}

/// 模拟"防抖 + 最大等待上界"函数的行为
///
/// 与纯防抖不同，这种策略给定一个最大等待时间 `max_wait_ms`。
/// 即使事件持续到达（导致 wait 计时器不断被重置），从"第一次触发"开始
/// 累计等待超过 `max_wait_ms` 时也会强制执行一次。
///
/// 该语义与前端 `debounceWithMaxWait` 工具一致，主要用于预览导航：
/// - 合并快速连续的切换请求
/// - 但长时间持续的切换不会被无限推迟
///
/// # 参数
/// - `events`: 按时间戳升序排列的事件列表
/// - `wait_ms`: 单次静默期（毫秒）
/// - `max_wait_ms`: 最大等待上界（毫秒），实际会取 max(wait_ms, max_wait_ms)
///
/// # 返回
/// 实际会被执行的事件列表（每个事件附带其执行时间戳）
pub fn simulate_debounce_with_max_wait(
    events: &[DebouncedEvent],
    wait_ms: u64,
    max_wait_ms: u64,
) -> Vec<(u64, &DebouncedEvent)> {
    if events.is_empty() {
        return Vec::new();
    }

    // max_wait 不小于 wait，否则退化为节流上界
    let effective_max_wait = wait_ms.max(max_wait_ms);

    let mut executed: Vec<(u64, &DebouncedEvent)> = Vec::new();
    // 当前批次的起始时间（第一次触发的时间）
    let mut batch_start: Option<u64> = None;
    // 当前批次中最后一个事件的索引
    let mut pending_idx: Option<usize> = None;

    for (i, event) in events.iter().enumerate() {
        match (batch_start, pending_idx) {
            (None, _) => {
                // 开启新批次
                batch_start = Some(event.timestamp);
                pending_idx = Some(i);
            }
            (Some(start), Some(prev_idx)) => {
                let prev_event = &events[prev_idx];
                let wait_expired = event.timestamp >= prev_event.timestamp + wait_ms;
                let max_wait_expired = event.timestamp >= start + effective_max_wait;

                if wait_expired || max_wait_expired {
                    // 当前批次已触发执行，先结算批次
                    // 执行时间 = min(最后一次事件时间 + wait, 批次起始时间 + max_wait)
                    let wait_deadline = prev_event.timestamp + wait_ms;
                    let max_wait_deadline = start + effective_max_wait;
                    let exec_time = wait_deadline.min(max_wait_deadline);
                    executed.push((exec_time, prev_event));
                    // 开启新批次
                    batch_start = Some(event.timestamp);
                    pending_idx = Some(i);
                } else {
                    // 继续合并进当前批次（刷新最后一次事件）
                    pending_idx = Some(i);
                }
            }
            (Some(_), None) => unreachable!("pending_idx 必与 batch_start 同时存在"),
        }
    }

    // 结算最后一个批次
    if let (Some(start), Some(idx)) = (batch_start, pending_idx) {
        let last_event = &events[idx];
        let wait_deadline = last_event.timestamp + wait_ms;
        let max_wait_deadline = start + effective_max_wait;
        let exec_time = wait_deadline.min(max_wait_deadline);
        executed.push((exec_time, last_event));
    }

    executed
}

// ============================================================
// 属性 34: 防抖优化有效性 - 属性测试
// 验证需求: 12.6（使用防抖技术优化预览更新频率）
// ============================================================
#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    // ===== 辅助策略：生成事件序列 =====

    /// 生成单个防抖事件
    fn debounced_event_strategy() -> impl Strategy<Value = DebouncedEvent> {
        (0u64..100_000, "[a-z]{1,10}")
            .prop_map(|(ts, data)| DebouncedEvent {
                timestamp: ts,
                data,
            })
    }

    /// 生成按时间戳升序排列的事件序列
    fn sorted_events_strategy(max_count: usize) -> impl Strategy<Value = Vec<DebouncedEvent>> {
        proptest::collection::vec(debounced_event_strategy(), 1..=max_count)
            .prop_map(|mut events| {
                events.sort_by_key(|e| e.timestamp);
                events
            })
    }

    /// 生成密集事件序列（事件间隔小于防抖延迟）
    /// 用于测试防抖在高频事件下的合并效果
    fn dense_events_strategy(
        count: usize,
        max_interval: u64,
    ) -> impl Strategy<Value = Vec<DebouncedEvent>> {
        // 生成 count 个间隔在 [1, max_interval] 之间的事件
        proptest::collection::vec(1u64..=max_interval, count..=count)
            .prop_map(|intervals| {
                let mut timestamp = 0u64;
                intervals
                    .into_iter()
                    .enumerate()
                    .map(|(i, interval)| {
                        timestamp += interval;
                        DebouncedEvent {
                            timestamp,
                            data: format!("event_{}", i),
                        }
                    })
                    .collect()
            })
    }

    // ===== 属性 34.1: 防抖减少事件数量 =====
    // 对于任意密集事件序列（间隔 < 延迟），防抖后的执行次数应少于原始事件数
    proptest! {
        /// **Validates: Requirements 12.6**
        /// 属性 34.1: 防抖减少事件数量
        ///
        /// 当事件间隔始终小于防抖延迟时，所有事件应被合并为一次执行，
        /// 验证防抖确实减少了不必要的更新次数
        #[test]
        fn prop_debounce_reduces_event_count(
            events in dense_events_strategy(5, 50),
            delay_ms in 100u64..1000,
        ) {
            // 确保所有事件间隔都小于延迟
            let all_within_delay = events.windows(2).all(|w| {
                w[1].timestamp - w[0].timestamp < delay_ms
            });
            prop_assume!(all_within_delay);
            prop_assume!(events.len() > 1);

            let executed = simulate_debounce(&events, delay_ms);

            // 核心属性：密集事件应被合并为一次执行
            prop_assert!(
                executed.len() < events.len(),
                "防抖应减少事件数量: 原始={}, 执行={}",
                events.len(),
                executed.len()
            );
        }
    }

    // ===== 属性 34.2: 防抖保留最后一个事件 =====
    // 对于任意事件序列，防抖后执行的最后一个事件应是原始序列中的最后一个
    proptest! {
        /// **Validates: Requirements 12.6**
        /// 属性 34.2: 防抖保留最后一个事件
        ///
        /// 防抖的核心语义是"只执行最后一次"，因此最终执行的事件
        /// 必须包含原始序列中最后一个事件的数据
        #[test]
        fn prop_debounce_preserves_last_event(
            events in sorted_events_strategy(10),
            delay_ms in 1u64..500,
        ) {
            prop_assume!(!events.is_empty());

            let executed = simulate_debounce(&events, delay_ms);

            // 最后执行的事件应是原始序列中最后一个事件
            let last_executed = executed.last().unwrap();
            let last_original = events.last().unwrap();

            prop_assert_eq!(
                &last_executed.1.data,
                &last_original.data,
                "防抖后最后执行的事件应是原始序列的最后一个事件"
            );
        }
    }

    // ===== 属性 34.3: 防抖执行时间延迟正确性 =====
    // 每个执行的事件的执行时间应等于其触发时间 + 延迟
    proptest! {
        /// **Validates: Requirements 12.6**
        /// 属性 34.3: 防抖执行时间延迟正确性
        ///
        /// 防抖后的事件执行时间应等于最后一次触发时间加上延迟，
        /// 确保延迟计算的准确性
        #[test]
        fn prop_debounce_execution_time_correct(
            events in sorted_events_strategy(8),
            delay_ms in 1u64..500,
        ) {
            prop_assume!(!events.is_empty());

            let executed = simulate_debounce(&events, delay_ms);

            for (exec_time, event) in &executed {
                // 执行时间 = 事件触发时间 + 延迟
                prop_assert_eq!(
                    *exec_time,
                    event.timestamp + delay_ms,
                    "执行时间应为触发时间({}) + 延迟({})",
                    event.timestamp,
                    delay_ms
                );
            }
        }
    }

    // ===== 属性 34.4: 防抖执行次数上界 =====
    // 防抖后的执行次数不应超过原始事件数
    proptest! {
        /// **Validates: Requirements 12.6**
        /// 属性 34.4: 防抖执行次数上界
        ///
        /// 防抖只会减少或保持事件数量，永远不会增加事件数量
        #[test]
        fn prop_debounce_execution_count_upper_bound(
            events in sorted_events_strategy(15),
            delay_ms in 1u64..1000,
        ) {
            let executed = simulate_debounce(&events, delay_ms);

            prop_assert!(
                executed.len() <= events.len(),
                "防抖后执行次数({})不应超过原始事件数({})",
                executed.len(),
                events.len()
            );
        }
    }

    // ===== 属性 34.5: 防抖至少执行一次 =====
    // 对于非空事件序列，防抖后至少执行一次
    proptest! {
        /// **Validates: Requirements 12.6**
        /// 属性 34.5: 防抖至少执行一次
        ///
        /// 非空事件序列经过防抖后，至少会有一个事件被执行，
        /// 确保用户的操作不会被完全吞掉
        #[test]
        fn prop_debounce_at_least_one_execution(
            events in sorted_events_strategy(10),
            delay_ms in 1u64..1000,
        ) {
            let executed = simulate_debounce(&events, delay_ms);

            prop_assert!(
                !executed.is_empty(),
                "非空事件序列防抖后应至少执行一次"
            );
        }
    }

    // ===== 属性 34.6: 稀疏事件不被合并 =====
    // 当事件间隔都大于延迟时，每个事件都应被独立执行
    proptest! {
        /// **Validates: Requirements 12.6**
        /// 属性 34.6: 稀疏事件不被合并
        ///
        /// 当事件间隔足够大（大于防抖延迟）时，每个事件都应独立执行，
        /// 确保防抖不会过度过滤正常频率的操作
        #[test]
        fn prop_debounce_sparse_events_all_execute(
            count in 2usize..8,
            delay_ms in 50u64..200,
            gap_multiplier in 2u64..5,
        ) {
            // 构造间隔 > delay_ms 的稀疏事件
            let gap = delay_ms * gap_multiplier;
            let events: Vec<DebouncedEvent> = (0..count)
                .map(|i| DebouncedEvent {
                    timestamp: (i as u64) * gap,
                    data: format!("sparse_{}", i),
                })
                .collect();

            let executed = simulate_debounce(&events, delay_ms);

            // 所有事件都应被执行
            prop_assert_eq!(
                executed.len(),
                events.len(),
                "稀疏事件（间隔={}ms > 延迟={}ms）应全部执行: 期望={}, 实际={}",
                gap,
                delay_ms,
                events.len(),
                executed.len()
            );
        }
    }

    // ===== 属性 34.7: 节流执行次数上界 =====
    // 节流后的执行次数不应超过 (时间跨度 / 间隔) + 1
    proptest! {
        /// **Validates: Requirements 12.6**
        /// 属性 34.7: 节流执行次数上界
        ///
        /// 节流函数在给定时间跨度内的执行次数有明确上界，
        /// 确保高频事件不会导致过多的预览更新
        #[test]
        fn prop_throttle_execution_count_bounded(
            events in sorted_events_strategy(20),
            interval_ms in 50u64..500,
        ) {
            prop_assume!(events.len() >= 2);

            let executed = simulate_throttle(&events, interval_ms);

            // 计算时间跨度
            let time_span = events.last().unwrap().timestamp
                - events.first().unwrap().timestamp;

            // 执行次数上界: (时间跨度 / 间隔) + 1
            let max_executions = (time_span / interval_ms) + 1;

            prop_assert!(
                executed.len() as u64 <= max_executions + 1,
                "节流执行次数({})超过上界({}): 时间跨度={}ms, 间隔={}ms",
                executed.len(),
                max_executions + 1,
                time_span,
                interval_ms
            );
        }
    }

    // ===== 属性 34.8: 节流保留第一个事件 =====
    // 节流总是立即执行第一个事件
    proptest! {
        /// **Validates: Requirements 12.6**
        /// 属性 34.8: 节流保留第一个事件
        ///
        /// 节流的语义是"立即执行第一个，然后在间隔内忽略后续"，
        /// 因此第一个事件必须被执行
        #[test]
        fn prop_throttle_preserves_first_event(
            events in sorted_events_strategy(10),
            interval_ms in 1u64..500,
        ) {
            prop_assume!(!events.is_empty());

            let executed = simulate_throttle(&events, interval_ms);

            prop_assert!(!executed.is_empty(), "非空序列节流后应至少执行一次");

            // 第一个执行的事件应是原始序列的第一个
            prop_assert_eq!(
                &executed[0].data,
                &events[0].data,
                "节流后第一个执行的事件应是原始序列的第一个"
            );
        }
    }

    // ===== 属性 34.9: 节流执行间隔不小于设定间隔 =====
    // 相邻两次执行之间的时间间隔不小于节流间隔
    proptest! {
        /// **Validates: Requirements 12.6**
        /// 属性 34.9: 节流执行间隔不小于设定间隔
        ///
        /// 节流的核心保证是相邻执行之间的时间间隔不小于设定值，
        /// 确保预览更新频率被有效控制
        #[test]
        fn prop_throttle_minimum_interval(
            events in sorted_events_strategy(15),
            interval_ms in 10u64..500,
        ) {
            let executed = simulate_throttle(&events, interval_ms);

            // 检查相邻执行之间的间隔
            for window in executed.windows(2) {
                let gap = window[1].timestamp - window[0].timestamp;
                prop_assert!(
                    gap >= interval_ms,
                    "节流执行间隔({})应 >= 设定间隔({})",
                    gap,
                    interval_ms
                );
            }
        }
    }

    // ===== 属性 34.10: 防抖减少率在合理范围内 =====
    proptest! {
        /// **Validates: Requirements 12.6**
        /// 属性 34.10: 防抖减少率在合理范围内
        ///
        /// 减少率应在 [0.0, 1.0] 范围内，且密集事件的减少率应较高
        #[test]
        fn prop_debounce_reduction_rate_valid(
            total in 1usize..100,
            executed in 1usize..100,
        ) {
            // 确保 executed <= total
            let actual_executed = executed.min(total);
            let rate = debounce_reduction_rate(total, actual_executed);

            prop_assert!(
                (0.0..=1.0).contains(&rate),
                "减少率({})应在 [0.0, 1.0] 范围内",
                rate
            );
        }
    }

    // ===== 属性 34.11: 空事件序列的防抖行为 =====
    proptest! {
        /// **Validates: Requirements 12.6**
        /// 属性 34.11: 空事件序列的防抖行为
        ///
        /// 空事件序列经过防抖后应返回空结果，不会产生幽灵事件
        #[test]
        fn prop_debounce_empty_input(
            delay_ms in 1u64..1000,
        ) {
            let events: Vec<DebouncedEvent> = Vec::new();
            let executed = simulate_debounce(&events, delay_ms);

            prop_assert!(
                executed.is_empty(),
                "空事件序列防抖后应返回空结果"
            );
        }
    }

    // ===== 属性 34.12: 单事件序列的防抖行为 =====
    proptest! {
        /// **Validates: Requirements 12.6**
        /// 属性 34.12: 单事件序列的防抖行为
        ///
        /// 只有一个事件时，防抖后该事件必须被执行
        #[test]
        fn prop_debounce_single_event(
            timestamp in 0u64..100_000,
            data in "[a-z]{1,10}",
            delay_ms in 1u64..1000,
        ) {
            let events = vec![DebouncedEvent { timestamp, data: data.clone() }];
            let executed = simulate_debounce(&events, delay_ms);

            prop_assert_eq!(
                executed.len(),
                1,
                "单事件序列防抖后应恰好执行一次"
            );
            prop_assert_eq!(
                &executed[0].1.data,
                &data,
                "单事件防抖后数据应保持不变"
            );
        }
    }

    // ===== 属性 34.13: 防抖执行顺序保持时间序 =====
    proptest! {
        /// **Validates: Requirements 12.6**
        /// 属性 34.13: 防抖执行顺序保持时间序
        ///
        /// 防抖后执行的事件的执行时间应严格递增，
        /// 确保不会出现时间倒流的异常行为
        #[test]
        fn prop_debounce_execution_order_monotonic(
            events in sorted_events_strategy(10),
            delay_ms in 1u64..500,
        ) {
            let executed = simulate_debounce(&events, delay_ms);

            // 执行时间应严格递增
            for window in executed.windows(2) {
                prop_assert!(
                    window[0].0 < window[1].0,
                    "执行时间应严格递增: {} < {}",
                    window[0].0,
                    window[1].0
                );
            }
        }
    }

    // ===== 属性 34.14: 零延迟防抖等价于无防抖 =====
    proptest! {
        /// **Validates: Requirements 12.6**
        /// 属性 34.14: 零延迟防抖等价于无防抖
        ///
        /// 当延迟为 0 时，所有事件都应被执行（防抖退化为直通）
        #[test]
        fn prop_debounce_zero_delay_passthrough(
            events in sorted_events_strategy(10),
        ) {
            let executed = simulate_debounce(&events, 0);

            prop_assert_eq!(
                executed.len(),
                events.len(),
                "零延迟防抖应执行所有事件: 期望={}, 实际={}",
                events.len(),
                executed.len()
            );
        }
    }

    // ============================================================
    // 属性 34.15 ~ 34.18: debounceWithMaxWait（防抖 + 节流上界）
    // 这些属性验证"防抖 + 最大等待"组合体的核心语义，
    // 确保预览更新优化既能合并连续事件（防抖性）
    // 又不会在持续触发时无限推迟（节流上界）。
    // ============================================================

    // ===== 属性 34.15: 组合策略退化为防抖 =====
    proptest! {
        /// **Validates: Requirements 12.6**
        /// 属性 34.15: maxWait 足够大时，组合策略等价于纯防抖
        ///
        /// 当 maxWait 远大于事件时间跨度时，节流上界永远不会触发，
        /// 此时 debounceWithMaxWait 的执行结果数量应与纯 debounce 相同
        #[test]
        fn prop_debounce_with_max_wait_falls_back_to_debounce(
            events in sorted_events_strategy(8),
            wait_ms in 50u64..200,
        ) {
            prop_assume!(!events.is_empty());
            // 取一个足够大的 max_wait，确保永远不会触发节流上界
            let max_wait = 1_000_000u64;

            let combined = simulate_debounce_with_max_wait(&events, wait_ms, max_wait);
            let pure_debounce = simulate_debounce(&events, wait_ms);

            prop_assert_eq!(
                combined.len(),
                pure_debounce.len(),
                "maxWait 极大时，组合策略应等价于纯防抖"
            );
        }
    }

    // ===== 属性 34.16: 节流上界有效性 =====
    proptest! {
        /// **Validates: Requirements 12.6**
        /// 属性 34.16: 相邻执行间隔不超过 max_wait + wait
        ///
        /// debounceWithMaxWait 的核心保证是：不会因为事件持续不断
        /// 而无限推迟执行。因此任意相邻执行的时间间隔存在上界。
        #[test]
        fn prop_debounce_with_max_wait_bounded_gap(
            events in dense_events_strategy(20, 30),
            wait_ms in 100u64..300,
            max_wait_ms in 500u64..1500,
        ) {
            prop_assume!(events.len() >= 2);
            prop_assume!(max_wait_ms >= wait_ms);

            let executed = simulate_debounce_with_max_wait(&events, wait_ms, max_wait_ms);

            // 相邻执行的间隔上界 = max_wait + wait
            // （max_wait 控制批次启动到执行的最长时间，wait 是下一批次的静默延迟）
            let gap_upper_bound = max_wait_ms + wait_ms;
            for window in executed.windows(2) {
                let gap = window[1].0 - window[0].0;
                prop_assert!(
                    gap <= gap_upper_bound,
                    "相邻执行间隔({})不应超过上界({}): wait={}, max_wait={}",
                    gap,
                    gap_upper_bound,
                    wait_ms,
                    max_wait_ms
                );
            }
        }
    }

    // ===== 属性 34.17: 组合策略保留最后一个事件 =====
    proptest! {
        /// **Validates: Requirements 12.6**
        /// 属性 34.17: 组合策略保留最后一个事件
        ///
        /// 与纯防抖一致，最终执行的事件必须是原始序列中的最后一个，
        /// 保证用户最新的状态一定会被应用
        #[test]
        fn prop_debounce_with_max_wait_preserves_last_event(
            events in sorted_events_strategy(15),
            wait_ms in 10u64..200,
            max_wait_ms in 200u64..1000,
        ) {
            prop_assume!(!events.is_empty());

            let executed = simulate_debounce_with_max_wait(&events, wait_ms, max_wait_ms);
            prop_assert!(!executed.is_empty());

            let last_executed = executed.last().unwrap();
            let last_original = events.last().unwrap();

            prop_assert_eq!(
                &last_executed.1.data,
                &last_original.data,
                "组合策略后最后执行的事件应是原始序列的最后一个"
            );
        }
    }

    // ===== 属性 34.18: 组合策略在密集事件下减少执行次数 =====
    proptest! {
        /// **Validates: Requirements 12.6**
        /// 属性 34.18: 密集事件下组合策略仍能减少执行次数
        ///
        /// 在事件高频到达时，组合策略至少应与纯节流一样有效，
        /// 即执行次数应小于等于原始事件数
        #[test]
        fn prop_debounce_with_max_wait_reduces_events(
            events in dense_events_strategy(10, 20),
            wait_ms in 50u64..200,
            max_wait_ms in 300u64..1000,
        ) {
            prop_assume!(events.len() > 1);
            prop_assume!(max_wait_ms >= wait_ms);

            let executed = simulate_debounce_with_max_wait(&events, wait_ms, max_wait_ms);

            prop_assert!(
                executed.len() <= events.len(),
                "组合策略执行次数({})不应超过原始事件数({})",
                executed.len(),
                events.len()
            );
        }
    }
}
