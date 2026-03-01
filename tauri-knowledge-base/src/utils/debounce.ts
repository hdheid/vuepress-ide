/**
 * 防抖工具函数
 * 用于优化高频触发的操作，如预览更新、自动保存等
 *
 * 需求 12.6: 使用防抖技术优化预览更新频率
 */

/**
 * 创建一个防抖函数
 * 在指定延迟时间内，如果函数被多次调用，只执行最后一次
 *
 * @param fn - 要防抖的函数
 * @param delay - 延迟时间（毫秒）
 * @returns 防抖后的函数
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
 * ```
 */
export function debounce<T extends (...args: unknown[]) => unknown>(
  fn: T,
  delay: number
): (...args: Parameters<T>) => void {
  let timeoutId: ReturnType<typeof setTimeout> | null = null

  return function (this: unknown, ...args: Parameters<T>) {
    // 清除之前的定时器
    if (timeoutId !== null) {
      clearTimeout(timeoutId)
    }

    // 设置新的定时器
    timeoutId = setTimeout(() => {
      fn.apply(this, args)
      timeoutId = null
    }, delay)
  }
}

/**
 * 创建一个节流函数
 * 在指定时间间隔内，函数最多执行一次
 *
 * @param fn - 要节流的函数
 * @param interval - 时间间隔（毫秒）
 * @returns 节流后的函数
 *
 * @example
 * ```typescript
 * const throttledScroll = throttle(() => {
 *   console.log('Scrolling...')
 * }, 100)
 *
 * // 即使快速滚动，每 100ms 最多执行一次
 * window.addEventListener('scroll', throttledScroll)
 * ```
 */
export function throttle<T extends (...args: unknown[]) => unknown>(
  fn: T,
  interval: number
): (...args: Parameters<T>) => void {
  let lastTime = 0

  return function (this: unknown, ...args: Parameters<T>) {
    const now = Date.now()

    if (now - lastTime >= interval) {
      lastTime = now
      fn.apply(this, args)
    }
  }
}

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
