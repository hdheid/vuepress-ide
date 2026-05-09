/**
 * Monaco Editor 大文件性能优化工具
 *
 * 需求 12.4: 支持打开和编辑最大 10MB 的 Markdown 文件
 *
 * 设计说明：
 * - Monaco Editor 自身已经内置了视口级虚拟滚动，只渲染可见行，
 *   因此不需要额外实现虚拟滚动层。
 * - 本模块通过根据文件内容大小动态选择 Monaco 配置，在中/大文件
 *   场景下关闭高开销的装饰、布局和语义分析功能，保证打开和编辑
 *   最大 10MB 的 Markdown 文件时仍然保持流畅。
 */
import type * as monaco from 'monaco-editor'

/**
 * 判定为「大文件」的最小字节阈值（0.5 MB）
 *
 * 超过此阈值会关闭小地图、粘性滚动、括号对着色、缩进引导等
 * 中等开销的可视化功能。
 */
export const LARGE_FILE_THRESHOLD_BYTES = 512 * 1024

/**
 * 判定为「超大文件」的字节阈值（2 MB）
 *
 * 超过此阈值会在 LARGE 的基础上进一步关闭代码折叠、自动换行、
 * 空白符渲染、选中高亮、光标平滑动画等重开销功能。
 */
export const HUGE_FILE_THRESHOLD_BYTES = 2 * 1024 * 1024

/** 小文件场景下的恢复快照防抖延迟（毫秒） */
export const RECOVERY_DEBOUNCE_SMALL_MS = 2000
/** 大文件场景下的恢复快照防抖延迟（毫秒）
 *  延长间隔以减少磁盘写入压力，避免大文件频繁全量写入造成卡顿 */
export const RECOVERY_DEBOUNCE_LARGE_MS = 5000

/**
 * Monaco 默认的单行最大 tokenization 长度为 20000 字符，
 * 针对大 Markdown 文件中可能出现的超长行（例如序列化后的 JSON 片段）
 * 收紧此值，避免单行语法高亮占用过多 CPU。
 */
export const MAX_TOKENIZATION_LINE_LENGTH_LARGE = 10000
export const MAX_TOKENIZATION_LINE_LENGTH_HUGE = 5000

/** 文件规模等级 */
export type FileScale = 'small' | 'large' | 'huge'

/**
 * 根据文件内容长度判断规模等级
 *
 * 注：此处使用字符串长度（UTF-16 code units）作为字节数的近似值。
 * 对于纯 ASCII 的 Markdown 文件，两者一致；对于中文等多字节字符，
 * 实际字节数会更大，但以字符长度为准同样能正确触发优化策略。
 *
 * @param contentLength - 内容长度（字符串长度或字节长度均可）
 * @returns 文件规模等级
 */
export function classifyFileScale(contentLength: number): FileScale {
  if (contentLength >= HUGE_FILE_THRESHOLD_BYTES) return 'huge'
  if (contentLength >= LARGE_FILE_THRESHOLD_BYTES) return 'large'
  return 'small'
}

/**
 * 根据文件规模返回 Monaco Editor 的性能相关配置覆盖项
 *
 * 不同规模会禁用不同级别的高开销功能：
 * - small：保留默认功能（小地图、折叠、换行、括号对着色等）
 * - large：关闭小地图、粘性滚动、括号对着色、缩进引导、装饰渲染
 * - huge：在 large 的基础上继续关闭代码折叠、自动换行、
 *   选中高亮、空白符渲染、平滑滚动、光标平滑动画，并进一步
 *   收紧 tokenization 限制
 *
 * @param scale - 文件规模等级
 * @returns Monaco 配置覆盖项，可直接传入 `editor.create` 或 `updateOptions`
 */
export function getPerformanceOptions(
  scale: FileScale,
): monaco.editor.IEditorOptions & monaco.editor.IGlobalEditorOptions {
  const isLargeOrAbove = scale === 'large' || scale === 'huge'
  const isHuge = scale === 'huge'

  return {
    // Monaco 内置的大文件优化总开关：
    // 当模型达到内部阈值时会自动禁用 tokenization、括号匹配等
    largeFileOptimizations: true,

    // 单行最大 tokenization 长度：
    // 超过此长度的行将跳过语法高亮，防止超长行卡住渲染线程
    maxTokenizationLineLength: isHuge
      ? MAX_TOKENIZATION_LINE_LENGTH_HUGE
      : isLargeOrAbove
        ? MAX_TOKENIZATION_LINE_LENGTH_LARGE
        : 20000,

    // 小地图：中/大文件禁用（小地图需要额外渲染一张缩略图，代价不低）
    minimap: {
      enabled: !isLargeOrAbove,
    },

    // 粘性滚动：中/大文件禁用（需持续计算顶部"钉住"的作用域）
    stickyScroll: {
      enabled: !isLargeOrAbove,
    },

    // 括号对着色：基于 AST 计算，大文件下开销较大
    bracketPairColorization: {
      enabled: !isLargeOrAbove,
    },

    // 缩进 / 括号引导线：关闭可减少每帧装饰渲染
    guides: {
      indentation: !isLargeOrAbove,
      bracketPairs: !isLargeOrAbove,
    },

    // 代码折叠：超大文件禁用
    // 折叠区域计算需要遍历整个文档，对 10MB 级别的文件性能较差
    folding: !isHuge,

    // 自动换行：超大文件禁用
    // 换行需要对每行重新布局，超大文件下重排开销显著
    wordWrap: isHuge ? 'off' : 'on',

    // 选中词高亮：超大文件禁用（需要全文档扫描相同词）
    occurrencesHighlight: isHuge ? 'off' : 'singleFile',
    selectionHighlight: !isHuge,

    // 空白字符渲染：超大文件强制关闭
    renderWhitespace: isHuge ? 'none' : 'selection',

    // 装饰层渲染（错误、警告等装饰）：超大文件降级
    renderValidationDecorations: isHuge ? 'off' : 'on',

    // 光标平滑动画：超大文件关闭以减少每帧渲染
    cursorSmoothCaretAnimation: isHuge ? 'off' : 'on',
    smoothScrolling: !isHuge,
  }
}

/**
 * 根据文件规模返回推荐的恢复快照防抖延迟（毫秒）
 *
 * 大文件下延长防抖间隔，减少频繁的全量磁盘写入。
 *
 * @param scale - 文件规模等级
 * @returns 防抖延迟（毫秒）
 */
export function getRecoveryDebounceMs(scale: FileScale): number {
  return scale === 'small' ? RECOVERY_DEBOUNCE_SMALL_MS : RECOVERY_DEBOUNCE_LARGE_MS
}
