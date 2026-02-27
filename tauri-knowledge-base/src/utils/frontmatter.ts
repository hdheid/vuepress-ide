/**
 * Frontmatter 解析工具
 * 从 Markdown 文件内容中提取 YAML frontmatter 的 permalink 字段
 */

/**
 * 从 Markdown 内容中提取 frontmatter 的 permalink 字段
 *
 * 支持的格式：
 * ---
 * title: 文章标题
 * permalink: /blog/be2rgtx2/
 * ---
 *
 * @param content - Markdown 文件内容
 * @returns permalink 路径，如 "/blog/be2rgtx2/"；未找到则返回 null
 */
export function extractPermalink(content: string): string | null {
  // 匹配 --- 包裹的 frontmatter 块
  const match = content.match(/^---\s*\n([\s\S]*?)\n---/)
  if (!match) return null

  // 从 frontmatter 中提取 permalink 字段
  const permalinkMatch = match[1].match(/^permalink:\s*(.+)$/m)
  if (!permalinkMatch) return null

  return permalinkMatch[1].trim()
}
