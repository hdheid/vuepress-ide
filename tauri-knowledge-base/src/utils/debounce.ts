/**
 * 防抖与节流工具函数
 * 用于优化高频触发的操作，如预览更新、自动保存、窗口滚动等
 *
 * 需求 12.6: 使用防抖技术优化预览更新频率
 *
 * 本模块提供三类频率控制策略，供预览更新链路组合使用：
 * - debounce:             尾部触发，合并连续事件，只在"静默"后执行最后一次
 * - throttle:             节流，在给定间隔内最多执行一次
 * - debounceWithMaxWait:  防抖 + 最大等待上界，兼顾响应性与频率控制
 *
 * 预览更新推荐组合：
 * - 编辑器输入 → 自动保存：debounce（用户停止输入后再保存，VuePress HMR 会自动刷新预览）
 * - permalink 快速切换  → debounceWithMaxWait（合并连续切换，同时保证最长 N 秒必有一次刷新）
 * - 手动刷新按钮连点    → throttle（避免 iframe 频繁重置）
 */

// ============================================================
// 公共类型
// ============================================================

/**
 * 带控制能力的防抖/节流函数
 * 除了可以像普通函数一样调用之外，还提供：
 * - cancel(): 取消待执行的调用（如组件卸载时清理）
 * - flush():  立即执行待处理的调用（如保存前强制刷新）
 */
export interface Controllable<T extends (...args: unknown[]) => unknown> {
  (...args: Parameters<T>): void
  /** 取消所有待执行的调用 */
  cancel: () => void
  /** 立即执行待处理的调用（如果有） */
  flush: () => void
}

// ============================================================
// debounce
// ============================================================

/**
 * 创建一个防抖函数
 * 在指定延迟时间内，如果函数被多次调用，只执行最后一次
 *
 * @param fn - 要防抖的函数
 * @param delay - 延迟时间（毫秒）
 * @returns 带 cancel / flush 的防抖函数
 *
 * @example
 * ```typescript
 * const debouncedSave = debounce(async () => {
 *   await saveFile()
 * }, 300)
 *
 * // 多次快速调用，只会在最后一次调用后 300ms 执行
 * debouncedSave()
 * debouncedSave()
 * debouncedSave()
 *
 * // 组件卸载时清理
 * debouncedSave.cancel()
 * ```
 */
export function debounce<T extends (...args: unknown[]) => unknown>(
  fn: T,
  delay: number
): Controllable<T> {
  let timeoutId: ReturnType<typeof setTimeout> | null = null
  // 记录最近一次调用的上下文与参数，flush 时使用
  let lastThis: unknown = null
  let lastArgs: Parameters<T> | null = null

  const invoke = () => {
    timeoutId = null
    if (lastArgs !== null) {
      const args = lastArgs
      const ctx = lastThis
      lastArgs = null
      lastThis = null
      fn.apply(ctx, args)
    }
  }

  const debounced = function (this: unknown, ...args: Parameters<T>) {
    lastThis = this
    lastArgs = args
    if (timeoutId !== null) {
      clearTimeout(timeoutId)
    }
    timeoutId = setTimeout(invoke, delay)
  } as Controllable<T>

  debounced.cancel = () => {
    if (timeoutId !== null) {
      clearTimeout(timeoutId)
      timeoutId = null
    }
    lastArgs = null
    lastThis = null
  }

  debounced.flush = () => {
    if (timeoutId !== null) {
      clearTimeout(timeoutId)
      invoke()
    }
  }

  return debounced
}

// ============================================================
// throttle
// ============================================================

/**
 * 创建一个节流函数
 * 在指定时间间隔内，函数最多执行一次
 *
 * 语义说明：
 * - 首次调用立即执行（leading）
 * - 节流窗口内的调用会被保留为"待处理"，在窗口结束时执行最后一次（trailing）
 * - 这样既保证首次响应迅速，又不丢失最终状态
 *
 * @param fn - 要节流的函数
 * @param interval - 时间间隔（毫秒）
 * @returns 带 cancel / flush 的节流函数
 *
 * @example
 * ```typescript
 * const throttledRefresh = throttle(() => refreshIframe(), 500)
 *
 * // 即使快速连点，每 500ms 最多执行一次，但最后一次一定会被执行
 * throttledRefresh()
 * throttledRefresh()
 * throttledRefresh()
 * ```
 */
export function throttle<T extends (...args: unknown[]) => unknown>(
  fn: T,
  interval: number
): Controllable<T> {
  let lastExecTime = 0
  let trailingTimer: ReturnType<typeof setTimeout> | null = null
  let lastThis: unknown = null
  let lastArgs: Parameters<T> | null = null

  const invoke = (args: Parameters<T>, ctx: unknown) => {
    lastExecTime = Date.now()
    lastArgs = null
    lastThis = null
    fn.apply(ctx, args)
  }

  const throttled = function (this: unknown, ...args: Parameters<T>) {
    const now = Date.now()
    const remaining = interval - (now - lastExecTime)
    lastThis = this
    lastArgs = args

    if (remaining <= 0) {
      // 已过节流窗口，立即执行并清除待执行定时器
      if (trailingTimer !== null) {
        clearTimeout(trailingTimer)
        trailingTimer = null
      }
      invoke(args, this)
    } else if (trailingTimer === null) {
      // 在节流窗口内，安排一个 trailing 执行以保证最后一次状态不丢失
      trailingTimer = setTimeout(() => {
        trailingTimer = null
        if (lastArgs !== null) {
          invoke(lastArgs, lastThis)
        }
      }, remaining)
    }
  } as Controllable<T>

  throttled.cancel = () => {
    if (trailingTimer !== null) {
      clearTimeout(trailingTimer)
      trailingTimer = null
    }
    lastExecTime = 0
    lastArgs = null
    lastThis = null
  }

  throttled.flush = () => {
    if (trailingTimer !== null) {
      clearTimeout(trailingTimer)
      trailingTimer = null
      if (lastArgs !== null) {
        invoke(lastArgs, lastThis)
      }
    }
  }

  return throttled
}

// ============================================================
// debounceImmediate
// ============================================================

/**
 * 创建一个带有立即执行选项的防抖函数
 * 可以选择在第一次调用时立即执行，然后在延迟时间内忽略后续调用
 *
 * @param fn - 要防抖的函数
 * @param delay - 延迟时间（毫秒）
 * @param immediate - 是否立即执行第一次调用
 * @returns 防抖后的函数
 */
export function debounceImmediate<T extends (...args: unknown[]) => unknown>(
  fn: T,
  delay: number,
  immediate = false
): (...args: Parameters<T>) => void {
  let timeoutId: ReturnType<typeof setTimeout> | null = null

  return function (this: unknown, ...args: Parameters<T>) {
    const callNow = immediate && timeoutId === null

    if (timeoutId !== null) {
      clearTimeout(timeoutId)
    }

    timeoutId = setTimeout(() => {
      timeoutId = null
      if (!immediate) {
        fn.apply(this, args)
      }
    }, delay)

    if (callNow) {
      fn.apply(this, args)
    }
  }
}

// ============================================================
// debounceWithMaxWait（防抖 + 最大等待上界）
// ============================================================

/**
 * 创建一个带最大等待上界的防抖函数
 *
 * 语义：
 * - 和普通 debounce 一样：每次调用重置延迟计时器
 * - 但从"第一次调用"开始计时，一旦累计等待超过 maxWait，就强制执行一次
 *   （即使中途还在不断有新调用）
 *
 * 这是防抖和节流的组合体：
 * - 防抖保证：连续快速调用被合并
 * - 节流上界保证：长时间持续调用也不会无限推迟执行
 *
 * 典型应用场景：预览更新、自动保存——既要合并连续事件，
 * 又不能让用户一直输入时完全看不到更新。
 *
 * 需求 12.6: 使用防抖技术优化预览更新频率
 *
 * @param fn - 要包装的函数
 * @param wait - 防抖延迟（毫秒），单次调用后的静默期
 * @param maxWait - 最大等待时间（毫秒），必须 >= wait
 * @returns 带 cancel / flush 的函数
 *
 * @example
 * ```typescript
 * // 预览导航：快速连续切换文件时合并请求，但最多延迟 1 秒必然刷新一次
 * const scheduleNavigate = debounceWithMaxWait(
 *   (path: string) => previewStore.navigateTo(path),
 *   200,
 *   1000
 * )
 * ```
 */
export function debounceWithMaxWait<T extends (...args: unknown[]) => unknown>(
  fn: T,
  wait: number,
  maxWait: number
): Controllable<T> {
  // maxWait 必须不小于 wait，否则等价于纯节流
  const effectiveMaxWait = Math.max(wait, maxWait)

  let waitTimer: ReturnType<typeof setTimeout> | null = null
  let maxTimer: ReturnType<typeof setTimeout> | null = null
  let lastThis: unknown = null
  let lastArgs: Parameters<T> | null = null

  const clearTimers = () => {
    if (waitTimer !== null) {
      clearTimeout(waitTimer)
      waitTimer = null
    }
    if (maxTimer !== null) {
      clearTimeout(maxTimer)
      maxTimer = null
    }
  }

  const invoke = () => {
    clearTimers()
    if (lastArgs !== null) {
      const args = lastArgs
      const ctx = lastThis
      lastArgs = null
      lastThis = null
      fn.apply(ctx, args)
    }
  }

  const wrapped = function (this: unknown, ...args: Parameters<T>) {
    lastThis = this
    lastArgs = args

    // 每次调用都重置 wait 计时器（防抖）
    if (waitTimer !== null) {
      clearTimeout(waitTimer)
    }
    waitTimer = setTimeout(invoke, wait)

    // 第一次调用时启动 maxWait 计时器（节流上界）
    if (maxTimer === null) {
      maxTimer = setTimeout(invoke, effectiveMaxWait)
    }
  } as Controllable<T>

  wrapped.cancel = () => {
    clearTimers()
    lastArgs = null
    lastThis = null
  }

  wrapped.flush = () => {
    if (waitTimer !== null || maxTimer !== null) {
      invoke()
    }
  }

  return wrapped
}
