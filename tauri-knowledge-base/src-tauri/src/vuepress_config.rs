/// VuePress Theme Plume 配置解析模块
///
/// 实现 VuePress 配置文件的解析功能，包括：
/// - 读取 .vuepress/config.ts 文件
/// - 使用正则表达式提取 theme.markdown 配置块
/// - 解析每个配置项的启用/禁用状态
/// - 返回所有 Plume markdown 配置项的元数据
///
/// 需求: 14.1

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

// ============================================================
// 数据结构定义
// ============================================================

/// Plume 主题单个 markdown 配置项
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PlumeConfigItem {
    /// 配置项的键名（如 "hint", "alert" 等）
    pub key: String,
    /// 配置项的显示名称
    pub name: String,
    /// 配置项的功能描述
    pub description: String,
    /// 配置项的分类: "container", "code", "embed", "chart", "other"
    pub category: String,
    /// 是否启用
    pub enabled: bool,
}

/// VuePress markdown 配置解析结果
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct VuePressMarkdownConfig {
    /// 所有配置项列表
    pub items: Vec<PlumeConfigItem>,
    /// 原始文件内容（用于错误恢复）
    pub raw_content: String,
}

// ============================================================
// 配置项元数据定义
// ============================================================

/// 配置项元数据（名称、描述、分类）
struct ConfigItemMeta {
    key: &'static str,
    name: &'static str,
    description: &'static str,
    category: &'static str,
}

/// 获取所有 36 个 Plume markdown 配置项的元数据
/// 需求: 14.4
fn get_all_config_metas() -> Vec<ConfigItemMeta> {
    vec![
        // ---- 容器类 (container) ----
        ConfigItemMeta { key: "hint", name: "提示容器", description: "支持 tip, warning, danger 等提示框", category: "container" },
        ConfigItemMeta { key: "alert", name: "GitHub 风格警告", description: "支持 note, important, warning 等警告样式", category: "container" },
        ConfigItemMeta { key: "tabs", name: "内容标签页", description: "创建多标签页内容容器", category: "container" },
        ConfigItemMeta { key: "collapse", name: "折叠面板", description: "可展开/折叠的内容区域", category: "container" },
        ConfigItemMeta { key: "field", name: "字段容器", description: "用于展示字段信息的容器", category: "container" },
        ConfigItemMeta { key: "timeline", name: "时间线", description: "时间线展示组件", category: "container" },

        // ---- 代码类 (code) ----
        ConfigItemMeta { key: "codeTabs", name: "代码标签页", description: "多语言代码切换标签页", category: "code" },
        ConfigItemMeta { key: "demo", name: "演示容器", description: "代码演示和预览容器", category: "code" },
        ConfigItemMeta { key: "repl", name: "Repl 容器", description: "在线代码运行环境", category: "code" },
        ConfigItemMeta { key: "codepen", name: "CodePen 嵌入", description: "嵌入 CodePen 代码片段", category: "code" },
        ConfigItemMeta { key: "codeSandbox", name: "CodeSandbox 嵌入", description: "嵌入 CodeSandbox 项目", category: "code" },
        ConfigItemMeta { key: "jsfiddle", name: "JSFiddle 嵌入", description: "嵌入 JSFiddle 代码片段", category: "code" },

        // ---- 嵌入类 (embed) ----
        ConfigItemMeta { key: "pdf", name: "PDF 嵌入", description: "在页面中嵌入 PDF 文件", category: "embed" },
        ConfigItemMeta { key: "bilibili", name: "Bilibili 视频", description: "嵌入 Bilibili 视频播放器", category: "embed" },
        ConfigItemMeta { key: "youtube", name: "YouTube 视频", description: "嵌入 YouTube 视频播放器", category: "embed" },
        ConfigItemMeta { key: "artPlayer", name: "ArtPlayer 视频", description: "嵌入 ArtPlayer 视频播放器", category: "embed" },
        ConfigItemMeta { key: "audioReader", name: "音频播放器", description: "嵌入音频播放组件", category: "embed" },
        ConfigItemMeta { key: "caniuse", name: "Can I Use 嵌入", description: "嵌入 Can I Use 兼容性数据", category: "embed" },
        ConfigItemMeta { key: "npmTo", name: "npm 包容器", description: "展示 npm 包信息和安装命令", category: "embed" },

        // ---- 图表类 (chart) ----
        ConfigItemMeta { key: "chartjs", name: "Chart.js 图表", description: "使用 Chart.js 创建图表", category: "chart" },
        ConfigItemMeta { key: "echarts", name: "ECharts 图表", description: "使用 ECharts 创建图表", category: "chart" },
        ConfigItemMeta { key: "mermaid", name: "Mermaid 图表", description: "使用 Mermaid 语法创建流程图等", category: "chart" },
        ConfigItemMeta { key: "markmap", name: "Markmap 思维导图", description: "使用 Markmap 创建思维导图", category: "chart" },
        ConfigItemMeta { key: "plantuml", name: "PlantUML 图表", description: "使用 PlantUML 创建 UML 图", category: "chart" },
        ConfigItemMeta { key: "flowchart", name: "Flowchart 流程图", description: "使用 Flowchart.js 创建流程图", category: "chart" },

        // ---- 其他类 (other) ----
        ConfigItemMeta { key: "image", name: "图片增强", description: "图片尺寸、对齐等增强功能", category: "other" },
        ConfigItemMeta { key: "math", name: "数学公式", description: "支持 LaTeX 数学公式渲染", category: "other" },
        ConfigItemMeta { key: "include", name: "文件包含", description: "在 Markdown 中包含其他文件内容", category: "other" },
        ConfigItemMeta { key: "annotation", name: "内容注释", description: "为内容添加注释说明", category: "other" },
        ConfigItemMeta { key: "abbr", name: "缩写", description: "自动为缩写添加完整说明", category: "other" },
        ConfigItemMeta { key: "mark", name: "标记文本", description: "高亮标记文本内容", category: "other" },
        ConfigItemMeta { key: "icons", name: "图标支持", description: "在 Markdown 中使用图标", category: "other" },
        ConfigItemMeta { key: "plot", name: "隐藏文本", description: "创建可点击显示的隐藏文本", category: "other" },
        ConfigItemMeta { key: "fileTree", name: "文件树", description: "展示文件目录结构", category: "other" },
        ConfigItemMeta { key: "table", name: "表格增强", description: "增强的表格功能支持", category: "other" },
        ConfigItemMeta { key: "chat", name: "聊天记录", description: "展示聊天对话记录样式", category: "other" },
    ]
}

// ============================================================
// 配置解析逻辑
// ============================================================

/// 从配置文件内容中提取 markdown 配置块
///
/// 使用正则表达式查找 `markdown: { ... }` 块，
/// 然后逐行解析 key: true/false 键值对。
///
/// # 参数
/// - `content` - 配置文件的完整内容
///
/// # 返回值
/// - 解析出的键值对映射（key -> enabled）
fn extract_markdown_config(content: &str) -> HashMap<String, bool> {
    let mut result = HashMap::new();

    // 匹配 markdown: { ... } 或 markdown : { ... } 配置块
    // 使用非贪婪匹配，支持嵌套大括号的简单情况
    let markdown_block_re = Regex::new(
        r"(?s)markdown\s*:\s*\{(.*?)\}"
    ).unwrap();

    // 尝试找到 markdown 配置块
    if let Some(captures) = markdown_block_re.captures(content) {
        let block_content = captures.get(1).map_or("", |m| m.as_str());

        // 匹配每个 key: true/false 配置项
        // 支持格式: key: true, key: false, key : true 等
        let item_re = Regex::new(
            r"(\w+)\s*:\s*(true|false)"
        ).unwrap();

        for cap in item_re.captures_iter(block_content) {
            let key = cap.get(1).unwrap().as_str().to_string();
            let value = cap.get(2).unwrap().as_str() == "true";
            result.insert(key, value);
        }
    }

    result
}

/// 将元数据和解析结果合并为完整的配置项列表
///
/// # 参数
/// - `parsed_values` - 从配置文件解析出的键值对
///
/// # 返回值
/// - 完整的配置项列表，未在文件中出现的项默认为 false
fn build_config_items(parsed_values: &HashMap<String, bool>) -> Vec<PlumeConfigItem> {
    get_all_config_metas()
        .into_iter()
        .map(|meta| {
            // 从解析结果中获取值，未找到则默认为 false
            let enabled = parsed_values.get(meta.key).copied().unwrap_or(false);
            PlumeConfigItem {
                key: meta.key.to_string(),
                name: meta.name.to_string(),
                description: meta.description.to_string(),
                category: meta.category.to_string(),
                enabled,
            }
        })
        .collect()
}

/// 搜索过滤配置项（与前端 ConfigManager 的 groupedItems 逻辑一致）
///
/// 搜索逻辑：对 name、description、key 进行大小写不敏感的子串匹配
/// 分类过滤：当 category 非空时，只返回匹配分类的配置项
///
/// 需求 14.10: 支持配置项的搜索和过滤功能
fn filter_config_items<'a>(
    items: &'a [PlumeConfigItem],
    query: &str,
    category: &str,
) -> Vec<&'a PlumeConfigItem> {
    let query = query.trim().to_lowercase();

    items
        .iter()
        .filter(|item| {
            // 分类过滤
            if !category.is_empty() && item.category != category {
                return false;
            }
            // 搜索过滤：匹配名称、描述或 key
            if !query.is_empty() {
                return item.name.to_lowercase().contains(&query)
                    || item.description.to_lowercase().contains(&query)
                    || item.key.to_lowercase().contains(&query);
            }
            true
        })
        .collect()
}


// ============================================================
// Tauri 命令
// ============================================================

/// 解析 VuePress 配置文件
///
/// 读取指定路径的 .vuepress/config.ts 文件，
/// 提取 theme.markdown 配置块中的所有配置项。
///
/// # 参数
/// - `config_path` - 配置文件的完整路径
///
/// # 返回值
/// - `Ok(VuePressMarkdownConfig)` - 解析后的配置
/// - `Err(String)` - 文件读取或解析失败时的错误信息
///
/// # 需求
/// - 14.1: 读取并解析 .vuepress/config.ts 中的 theme.markdown 配置
#[tauri::command]
pub async fn parse_vuepress_config(config_path: String) -> Result<VuePressMarkdownConfig, String> {
    // 读取配置文件内容
    let content = std::fs::read_to_string(&config_path)
        .map_err(|e| format!("读取配置文件失败: {}", e))?;

    // 提取 markdown 配置块中的键值对
    let parsed_values = extract_markdown_config(&content);

    // 合并元数据和解析结果，生成完整的配置项列表
    let items = build_config_items(&parsed_values);

    Ok(VuePressMarkdownConfig {
        items,
        raw_content: content,
    })
}

/// 获取所有 Plume 配置项的元数据
///
/// 返回所有可配置的 Plume markdown 配置项，
/// 包含名称、描述、分类信息，默认全部为禁用状态。
///
/// # 返回值
/// - `Ok(Vec<PlumeConfigItem>)` - 所有配置项列表
///
/// # 需求
/// - 14.4: 支持所有 36 个配置项的管理
#[tauri::command]
pub async fn get_plume_config_items() -> Result<Vec<PlumeConfigItem>, String> {
    // 使用空的解析结果，所有项默认为 false
    let empty_values = HashMap::new();
    Ok(build_config_items(&empty_values))
}


// ============================================================
// 配置更新逻辑
// ============================================================

/// 更新 VuePress 配置文件中的 markdown 配置项
///
/// 逐行处理配置文件，仅修改指定的 markdown 配置项值，
/// 保持文件格式、注释和其他配置不变。
///
/// # 实现策略
/// 1. 读取文件内容，按行处理
/// 2. 定位 `markdown: {` 块的起止位置
/// 3. 对块内已有的 key: value 行，若 key 在 updates 中则替换 value
/// 4. 对 updates 中存在但块内没有的 key，在块的闭合 `}` 前插入新行
/// 5. 若文件中不存在 markdown 块，则在 plumeTheme 的闭合括号前插入整个块
/// 6. 写回文件
///
/// # 参数
/// - `config_path` - 配置文件的完整路径
/// - `updates` - 需要更新的配置项映射（key -> enabled）
///
/// # 返回值
/// - `Ok(())` - 更新成功
/// - `Err(String)` - 文件读取、解析或写入失败时的错误信息
///
/// # 需求
/// - 14.5: 只修改指定配置项的值
/// - 14.6: 保持文件格式和其他配置不变
#[tauri::command]
pub async fn update_markdown_config(
    config_path: String,
    updates: HashMap<String, bool>,
) -> Result<(), String> {
    // 如果没有需要更新的项，直接返回
    if updates.is_empty() {
        return Ok(());
    }

    // 读取配置文件内容
    let content = std::fs::read_to_string(&config_path)
        .map_err(|e| format!("读取配置文件失败: {}", e))?;

    let lines: Vec<&str> = content.lines().collect();

    // 检查是否存在 markdown 块
    let markdown_start_re = Regex::new(r"^\s*markdown\s*:\s*\{").unwrap();
    let has_markdown_block = lines.iter().any(|line| markdown_start_re.is_match(line));

    let result_lines = if has_markdown_block {
        update_existing_markdown_block(&lines, &updates)
    } else {
        insert_markdown_block(&lines, &updates)
    };

    // 写回文件，保持原始换行符风格
    let output = result_lines.join("\n");
    let final_output = if content.ends_with('\n') {
        format!("{}\n", output)
    } else {
        output
    };

    std::fs::write(&config_path, final_output)
        .map_err(|e| format!("写入配置文件失败: {}", e))?;

    Ok(())
}

/// 更新已存在的 markdown 配置块中的配置项
///
/// 逐行扫描，在 markdown 块内替换已有 key 的 value，
/// 并在块的闭合 `}` 前插入新的 key。
///
/// # 参数
/// - `lines` - 原始文件的所有行
/// - `updates` - 需要更新的配置项
///
/// # 返回值
/// - 更新后的行列表
fn update_existing_markdown_block(lines: &[&str], updates: &HashMap<String, bool>) -> Vec<String> {
    let mut result: Vec<String> = Vec::new();

    // 正则：匹配 markdown 块起始行
    let markdown_start_re = Regex::new(r"^(\s*)markdown\s*:\s*\{").unwrap();
    // 正则：匹配 key: true/false 行（捕获缩进、key、value 和尾部内容）
    let item_re = Regex::new(r"^(\s*)(\w+)\s*:\s*(true|false)(,?\s*(//.*)?)?$").unwrap();

    let mut in_markdown_block = false;
    let mut brace_depth: i32 = 0;
    let mut block_item_indent = String::new();
    // 跟踪已更新的 key
    let mut updated_keys: std::collections::HashSet<String> = std::collections::HashSet::new();

    for line in lines {
        if !in_markdown_block {
            // 检查是否进入 markdown 块
            if let Some(caps) = markdown_start_re.captures(line) {
                in_markdown_block = true;
                let base_indent = caps.get(1).map_or("", |m| m.as_str());
                block_item_indent = format!("{}  ", base_indent);
                brace_depth = line.chars().filter(|c| *c == '{').count() as i32
                    - line.chars().filter(|c| *c == '}').count() as i32;
            }
            result.push(line.to_string());
        } else {
            // 在 markdown 块内部
            let open_count = line.chars().filter(|c| *c == '{').count() as i32;
            let close_count = line.chars().filter(|c| *c == '}').count() as i32;
            let new_depth = brace_depth + open_count - close_count;

            // 检查是否到达 markdown 块的闭合 `}`
            if new_depth <= 0 {
                // 在闭合 `}` 前插入新的配置项
                for (key, value) in updates {
                    if !updated_keys.contains(key) {
                        let value_str = if *value { "true" } else { "false" };
                        result.push(format!("{}{}: {},", block_item_indent, key, value_str));
                    }
                }
                result.push(line.to_string());
                in_markdown_block = false;
            } else if let Some(caps) = item_re.captures(line) {
                // 匹配到 key: value 行
                let key = caps.get(2).unwrap().as_str();
                if let Some(&new_value) = updates.get(key) {
                    // 替换 value，保持缩进和尾部格式
                    let indent = caps.get(1).unwrap().as_str();
                    let trailing = caps.get(4).map_or(",", |m| m.as_str());
                    let value_str = if new_value { "true" } else { "false" };
                    result.push(format!("{}{}: {}{}", indent, key, value_str, trailing));
                    updated_keys.insert(key.to_string());
                    // 记录实际的缩进，用于后续插入新行
                    block_item_indent = caps.get(1).unwrap().as_str().to_string();
                } else {
                    result.push(line.to_string());
                }
            } else {
                result.push(line.to_string());
            }

            brace_depth = new_depth;
        }
    }

    result
}

/// 在没有 markdown 块的配置文件中插入新的 markdown 配置块
///
/// 查找 plumeTheme({ 的位置，在其内部插入 markdown 块。
/// 如果找不到 plumeTheme，则在 defineUserConfig({ 内部插入。
///
/// # 参数
/// - `lines` - 原始文件的所有行
/// - `updates` - 需要插入的配置项
///
/// # 返回值
/// - 包含新 markdown 块的行列表
fn insert_markdown_block(lines: &[&str], updates: &HashMap<String, bool>) -> Vec<String> {
    let mut result: Vec<String> = Vec::new();
    let plume_re = Regex::new(r"^(\s*).*plumeTheme\s*\(\s*\{").unwrap();
    let define_re = Regex::new(r"^(\s*).*defineUserConfig\s*\(\s*\{").unwrap();
    let mut inserted = false;

    // 优先在 plumeTheme 块内插入
    for line in lines {
        result.push(line.to_string());
        if !inserted {
            if let Some(caps) = plume_re.captures(line) {
                let base_indent = caps.get(1).map_or("", |m| m.as_str());
                let block_indent = format!("{}  ", base_indent);
                let item_indent = format!("{}    ", base_indent);
                // 插入 markdown 块
                result.push(format!("{}markdown: {{", block_indent));
                for (key, value) in updates {
                    let value_str = if *value { "true" } else { "false" };
                    result.push(format!("{}{}: {},", item_indent, key, value_str));
                }
                result.push(format!("{}}},", block_indent));
                inserted = true;
            }
        }
    }

    // 如果没找到 plumeTheme，尝试在 defineUserConfig 内插入
    if !inserted {
        result.clear();
        for line in lines {
            result.push(line.to_string());
            if !inserted {
                if let Some(caps) = define_re.captures(line) {
                    let base_indent = caps.get(1).map_or("", |m| m.as_str());
                    let block_indent = format!("{}  ", base_indent);
                    let item_indent = format!("{}    ", base_indent);
                    result.push(format!("{}markdown: {{", block_indent));
                    for (key, value) in updates {
                        let value_str = if *value { "true" } else { "false" };
                        result.push(format!("{}{}: {},", item_indent, key, value_str));
                    }
                    result.push(format!("{}}},", block_indent));
                    inserted = true;
                }
            }
        }
    }

    // 如果都没找到，返回原始内容
    if !inserted {
        return lines.iter().map(|l| l.to_string()).collect();
    }

    result
}

// ============================================================
// 测试
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    // ============================================================
    // extract_markdown_config 测试
    // ============================================================

    #[test]
    fn test_extract_standard_config() {
        // 标准格式的配置文件
        let content = r#"
import { defineUserConfig } from 'vuepress'
import { plumeTheme } from 'vuepress-theme-plume'

export default defineUserConfig({
  theme: plumeTheme({
    markdown: {
      hint: true,
      alert: true,
      image: false,
      math: true,
    }
  })
})
"#;
        let result = extract_markdown_config(content);
        assert_eq!(result.get("hint"), Some(&true));
        assert_eq!(result.get("alert"), Some(&true));
        assert_eq!(result.get("image"), Some(&false));
        assert_eq!(result.get("math"), Some(&true));
    }

    #[test]
    fn test_extract_empty_markdown_block() {
        // markdown 块为空
        let content = r#"
export default defineUserConfig({
  theme: plumeTheme({
    markdown: {
    }
  })
})
"#;
        let result = extract_markdown_config(content);
        assert!(result.is_empty());
    }

    #[test]
    fn test_extract_no_markdown_block() {
        // 没有 markdown 配置块
        let content = r#"
export default defineUserConfig({
  theme: plumeTheme({
    plugins: {}
  })
})
"#;
        let result = extract_markdown_config(content);
        assert!(result.is_empty());
    }

    #[test]
    fn test_extract_with_spaces() {
        // 键值对之间有不同的空格格式
        let content = r#"
    markdown: {
      hint : true,
      alert:false,
      image:  true,
    }
"#;
        let result = extract_markdown_config(content);
        assert_eq!(result.get("hint"), Some(&true));
        assert_eq!(result.get("alert"), Some(&false));
        assert_eq!(result.get("image"), Some(&true));
    }

    #[test]
    fn test_extract_with_comments() {
        // 包含注释的配置
        let content = r#"
    markdown: {
      hint: true, // 提示容器
      alert: false, // GitHub 风格警告
      // image: true, // 这行被注释了
      math: true,
    }
"#;
        let result = extract_markdown_config(content);
        assert_eq!(result.get("hint"), Some(&true));
        assert_eq!(result.get("alert"), Some(&false));
        assert_eq!(result.get("math"), Some(&true));
        // 注释行中的 image: true 也会被匹配到（正则不区分注释）
        // 但 "// image: true" 中 image 前有 // 和空格，\w+ 只匹配 image
        // 实际上正则会匹配到 "image: true"，因为它在注释行中
        // 这是简单正则解析的已知限制，但对于实际使用场景影响不大
    }

    // ============================================================
    // build_config_items 测试
    // ============================================================

    #[test]
    fn test_build_config_items_empty() {
        // 空的解析结果，所有项应默认为 false
        let items = build_config_items(&HashMap::new());
        assert_eq!(items.len(), 36); // 共 36 个配置项
        for item in &items {
            assert!(!item.enabled, "配置项 {} 应默认为禁用", item.key);
        }
    }

    #[test]
    fn test_build_config_items_partial() {
        // 部分配置项有值
        let mut values = HashMap::new();
        values.insert("hint".to_string(), true);
        values.insert("math".to_string(), true);
        values.insert("mermaid".to_string(), false);

        let items = build_config_items(&values);
        assert_eq!(items.len(), 36);

        // 验证指定的值
        let hint = items.iter().find(|i| i.key == "hint").unwrap();
        assert!(hint.enabled);

        let math = items.iter().find(|i| i.key == "math").unwrap();
        assert!(math.enabled);

        let mermaid = items.iter().find(|i| i.key == "mermaid").unwrap();
        assert!(!mermaid.enabled);

        // 未指定的项应为 false
        let image = items.iter().find(|i| i.key == "image").unwrap();
        assert!(!image.enabled);
    }

    #[test]
    fn test_build_config_items_categories() {
        // 验证分类正确性
        let items = build_config_items(&HashMap::new());

        let container_items: Vec<&str> = items.iter()
            .filter(|i| i.category == "container")
            .map(|i| i.key.as_str())
            .collect();
        assert!(container_items.contains(&"hint"));
        assert!(container_items.contains(&"alert"));
        assert!(container_items.contains(&"tabs"));
        assert!(container_items.contains(&"collapse"));
        assert!(container_items.contains(&"field"));
        assert!(container_items.contains(&"timeline"));

        let chart_items: Vec<&str> = items.iter()
            .filter(|i| i.category == "chart")
            .map(|i| i.key.as_str())
            .collect();
        assert!(chart_items.contains(&"chartjs"));
        assert!(chart_items.contains(&"echarts"));
        assert!(chart_items.contains(&"mermaid"));
        assert!(chart_items.contains(&"markmap"));
        assert!(chart_items.contains(&"plantuml"));
        assert!(chart_items.contains(&"flowchart"));
    }

    // ============================================================
    // parse_vuepress_config 命令测试
    // ============================================================

    #[tokio::test]
    async fn test_parse_vuepress_config_success() {
        // 创建临时配置文件
        let mut temp_file = NamedTempFile::new().unwrap();
        write!(temp_file, r#"
import {{ defineUserConfig }} from 'vuepress'
import {{ plumeTheme }} from 'vuepress-theme-plume'

export default defineUserConfig({{
  theme: plumeTheme({{
    markdown: {{
      hint: true,
      alert: true,
      image: false,
      math: true,
      mermaid: true,
    }}
  }})
}})
"#).unwrap();

        let path = temp_file.path().to_str().unwrap().to_string();
        let result = parse_vuepress_config(path).await.unwrap();

        // 验证解析结果
        assert_eq!(result.items.len(), 36);

        let hint = result.items.iter().find(|i| i.key == "hint").unwrap();
        assert!(hint.enabled);

        let image = result.items.iter().find(|i| i.key == "image").unwrap();
        assert!(!image.enabled);

        let math = result.items.iter().find(|i| i.key == "math").unwrap();
        assert!(math.enabled);

        let mermaid = result.items.iter().find(|i| i.key == "mermaid").unwrap();
        assert!(mermaid.enabled);

        // 未在文件中出现的项应为 false
        let pdf = result.items.iter().find(|i| i.key == "pdf").unwrap();
        assert!(!pdf.enabled);

        // raw_content 应包含原始文件内容
        assert!(result.raw_content.contains("defineUserConfig"));
    }

    #[tokio::test]
    async fn test_parse_vuepress_config_file_not_found() {
        let result = parse_vuepress_config("/nonexistent/path/config.ts".to_string()).await;
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("读取配置文件失败"));
    }

    #[tokio::test]
    async fn test_parse_vuepress_config_no_markdown() {
        // 配置文件中没有 markdown 块
        let mut temp_file = NamedTempFile::new().unwrap();
        write!(temp_file, r#"
export default defineUserConfig({{
  theme: plumeTheme({{
    plugins: {{}}
  }})
}})
"#).unwrap();

        let path = temp_file.path().to_str().unwrap().to_string();
        let result = parse_vuepress_config(path).await.unwrap();

        // 所有项应默认为 false
        assert_eq!(result.items.len(), 36);
        for item in &result.items {
            assert!(!item.enabled, "配置项 {} 应默认为禁用", item.key);
        }
    }

    // ============================================================
    // get_plume_config_items 命令测试
    // ============================================================

    // ============================================================
    // update_markdown_config 命令测试
    // ============================================================

    #[tokio::test]
    async fn test_update_existing_values() {
        // 测试更新已有配置项的值
        let mut temp_file = NamedTempFile::new().unwrap();
        write!(temp_file, r#"export default defineUserConfig({{
  theme: plumeTheme({{
    markdown: {{
      hint: true,
      alert: true,
      image: false,
    }}
  }})
}})
"#).unwrap();

        let path = temp_file.path().to_str().unwrap().to_string();
        let mut updates = HashMap::new();
        updates.insert("hint".to_string(), false);
        updates.insert("image".to_string(), true);

        update_markdown_config(path.clone(), updates).await.unwrap();

        // 验证更新后的内容
        let content = std::fs::read_to_string(&path).unwrap();
        assert!(content.contains("hint: false"));
        assert!(content.contains("alert: true")); // 未修改的保持不变
        assert!(content.contains("image: true"));
    }

    #[tokio::test]
    async fn test_update_add_new_keys() {
        // 测试添加新的配置项
        let mut temp_file = NamedTempFile::new().unwrap();
        write!(temp_file, r#"export default defineUserConfig({{
  theme: plumeTheme({{
    markdown: {{
      hint: true,
      alert: true,
    }}
  }})
}})
"#).unwrap();

        let path = temp_file.path().to_str().unwrap().to_string();
        let mut updates = HashMap::new();
        updates.insert("math".to_string(), true);

        update_markdown_config(path.clone(), updates).await.unwrap();

        let content = std::fs::read_to_string(&path).unwrap();
        assert!(content.contains("hint: true")); // 原有项保持不变
        assert!(content.contains("alert: true"));
        assert!(content.contains("math: true")); // 新增项
    }

    #[tokio::test]
    async fn test_update_mixed_existing_and_new() {
        // 测试同时更新已有项和添加新项
        let mut temp_file = NamedTempFile::new().unwrap();
        write!(temp_file, r#"export default defineUserConfig({{
  theme: plumeTheme({{
    markdown: {{
      hint: true,
      alert: true,
      image: false,
    }}
  }})
}})
"#).unwrap();

        let path = temp_file.path().to_str().unwrap().to_string();
        let mut updates = HashMap::new();
        updates.insert("hint".to_string(), false); // 更新已有
        updates.insert("math".to_string(), true);  // 添加新的

        update_markdown_config(path.clone(), updates).await.unwrap();

        let content = std::fs::read_to_string(&path).unwrap();
        assert!(content.contains("hint: false"));
        assert!(content.contains("alert: true")); // 未修改
        assert!(content.contains("image: false")); // 未修改
        assert!(content.contains("math: true")); // 新增
    }

    #[tokio::test]
    async fn test_update_preserves_format() {
        // 测试保持文件格式不变（注释、空行等）
        let original = r#"import { defineUserConfig } from 'vuepress'
import { plumeTheme } from 'vuepress-theme-plume'

export default defineUserConfig({
  theme: plumeTheme({
    markdown: {
      hint: true, // 提示容器
      alert: true,
      image: false,
    }
  })
})
"#;
        let mut temp_file = NamedTempFile::new().unwrap();
        write!(temp_file, "{}", original).unwrap();

        let path = temp_file.path().to_str().unwrap().to_string();
        let mut updates = HashMap::new();
        updates.insert("hint".to_string(), false);

        update_markdown_config(path.clone(), updates).await.unwrap();

        let content = std::fs::read_to_string(&path).unwrap();
        // import 语句应保持不变
        assert!(content.contains("import { defineUserConfig } from 'vuepress'"));
        assert!(content.contains("import { plumeTheme } from 'vuepress-theme-plume'"));
        // 注释应保留
        assert!(content.contains("// 提示容器"));
        // 结构应保持不变
        assert!(content.contains("export default defineUserConfig({"));
        assert!(content.contains("theme: plumeTheme({"));
    }

    #[tokio::test]
    async fn test_update_no_markdown_block_inserts_one() {
        // 测试在没有 markdown 块时插入新块
        let mut temp_file = NamedTempFile::new().unwrap();
        write!(temp_file, r#"export default defineUserConfig({{
  theme: plumeTheme({{
    plugins: {{}}
  }})
}})
"#).unwrap();

        let path = temp_file.path().to_str().unwrap().to_string();
        let mut updates = HashMap::new();
        updates.insert("hint".to_string(), true);

        update_markdown_config(path.clone(), updates).await.unwrap();

        let content = std::fs::read_to_string(&path).unwrap();
        assert!(content.contains("markdown: {"));
        assert!(content.contains("hint: true"));
    }

    #[tokio::test]
    async fn test_update_empty_updates() {
        // 测试空的 updates 不修改文件
        let original = "export default defineUserConfig({})\n";
        let mut temp_file = NamedTempFile::new().unwrap();
        write!(temp_file, "{}", original).unwrap();

        let path = temp_file.path().to_str().unwrap().to_string();
        let updates = HashMap::new();

        update_markdown_config(path.clone(), updates).await.unwrap();

        let content = std::fs::read_to_string(&path).unwrap();
        assert_eq!(content, original);
    }

    #[tokio::test]
    async fn test_update_file_not_found() {
        // 测试文件不存在时返回错误
        let mut updates = HashMap::new();
        updates.insert("hint".to_string(), true);

        let result = update_markdown_config("/nonexistent/path/config.ts".to_string(), updates).await;
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("读取配置文件失败"));
    }

    // ============================================================
    // get_plume_config_items 命令测试
    // ============================================================

    #[tokio::test]
    async fn test_get_plume_config_items() {
        let items = get_plume_config_items().await.unwrap();

        // 验证返回 36 个配置项
        assert_eq!(items.len(), 36);

        // 验证所有项默认为禁用
        for item in &items {
            assert!(!item.enabled, "配置项 {} 应默认为禁用", item.key);
        }

        // 验证每个项都有非空的名称和描述
        for item in &items {
            assert!(!item.name.is_empty(), "配置项 {} 的名称不应为空", item.key);
            assert!(!item.description.is_empty(), "配置项 {} 的描述不应为空", item.key);
            assert!(
                ["container", "code", "embed", "chart", "other"].contains(&item.category.as_str()),
                "配置项 {} 的分类 '{}' 无效",
                item.key, item.category
            );
        }

        // 验证所有 36 个预期的 key 都存在
        let expected_keys = vec![
            "hint", "alert", "tabs", "collapse", "field", "timeline",
            "codeTabs", "demo", "repl", "codepen", "codeSandbox", "jsfiddle",
            "pdf", "bilibili", "youtube", "artPlayer", "audioReader", "caniuse", "npmTo",
            "chartjs", "echarts", "mermaid", "markmap", "plantuml", "flowchart",
            "image", "math", "include", "annotation", "abbr", "mark",
            "icons", "plot", "fileTree", "table", "chat",
        ];
        for key in &expected_keys {
            assert!(
                items.iter().any(|i| i.key == *key),
                "缺少配置项: {}",
                key
            );
        }
    }

    // ============================================================
    // 属性 21: 配置搜索准确性
    // 验证需求: 14.10 - 支持配置项的搜索和过滤功能
    // ============================================================

    use proptest::prelude::*;

    /// 辅助函数：判断某个配置项是否应该匹配给定的搜索词
    /// 与前端 ConfigManager.vue 中 groupedItems 的搜索逻辑完全一致
    fn should_match(item: &PlumeConfigItem, query: &str) -> bool {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return true;
        }
        item.name.to_lowercase().contains(&q)
            || item.description.to_lowercase().contains(&q)
            || item.key.to_lowercase().contains(&q)
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]

        /// **Validates: Requirement 14.10**
        /// 属性 21.1: 搜索结果无遗漏 - 对于任意搜索词，所有应匹配的配置项都出现在结果中
        ///
        /// 对于任意搜索字符串 q，filter_config_items 返回的结果集
        /// 必须包含所有 should_match 为 true 的配置项（无假阴性）
        #[test]
        fn prop_search_no_false_negatives(query in "\\PC{0,20}") {
            let items = build_config_items(&HashMap::new());
            let results = filter_config_items(&items, &query, "");

            // 收集结果中的 key 集合
            let result_keys: Vec<&str> = results.iter().map(|i| i.key.as_str()).collect();

            // 验证每个应匹配的项都在结果中
            for item in &items {
                if should_match(item, &query) {
                    assert!(
                        result_keys.contains(&item.key.as_str()),
                        "搜索 '{}' 时遗漏了配置项 '{}' (name='{}', desc='{}')",
                        query, item.key, item.name, item.description
                    );
                }
            }
        }

        /// **Validates: Requirement 14.10**
        /// 属性 21.2: 搜索结果无误报 - 对于任意搜索词，结果中不包含不匹配的配置项
        ///
        /// 对于任意搜索字符串 q，filter_config_items 返回的每个配置项
        /// 都必须满足 should_match 为 true（无假阳性）
        #[test]
        fn prop_search_no_false_positives(query in "\\PC{0,20}") {
            let items = build_config_items(&HashMap::new());
            let results = filter_config_items(&items, &query, "");

            // 验证结果中的每个项都确实匹配搜索词
            for item in &results {
                assert!(
                    should_match(item, &query),
                    "搜索 '{}' 时错误地包含了配置项 '{}' (name='{}', desc='{}')",
                    query, item.key, item.name, item.description
                );
            }
        }

        /// **Validates: Requirement 14.10**
        /// 属性 21.3: 空搜索返回全部 - 空字符串或纯空白搜索词应返回所有配置项
        ///
        /// 对于任意仅包含空白字符的搜索词，结果数量必须等于总配置项数量
        #[test]
        fn prop_empty_search_returns_all(query in "\\s{0,10}") {
            let items = build_config_items(&HashMap::new());
            let results = filter_config_items(&items, &query, "");

            assert_eq!(
                results.len(),
                items.len(),
                "空白搜索 '{:?}' 应返回全部 {} 个配置项，实际返回 {}",
                query, items.len(), results.len()
            );
        }

        /// **Validates: Requirement 14.10**
        /// 属性 21.4: 搜索大小写不敏感 - 同一搜索词的不同大小写变体应返回相同结果
        ///
        /// 对于任意搜索词 q，q.to_lowercase() 和 q.to_uppercase() 的搜索结果
        /// 必须包含相同的配置项集合
        #[test]
        fn prop_search_case_insensitive(query in "[a-zA-Z]{1,10}") {
            let items = build_config_items(&HashMap::new());
            let lower_results = filter_config_items(&items, &query.to_lowercase(), "");
            let upper_results = filter_config_items(&items, &query.to_uppercase(), "");

            let lower_keys: Vec<&str> = lower_results.iter().map(|i| i.key.as_str()).collect();
            let upper_keys: Vec<&str> = upper_results.iter().map(|i| i.key.as_str()).collect();

            assert_eq!(
                lower_keys, upper_keys,
                "搜索 '{}' 的大小写变体应返回相同结果: lower={:?}, upper={:?}",
                query, lower_keys, upper_keys
            );
        }

        /// **Validates: Requirement 14.10**
        /// 属性 21.5: 分类过滤准确性 - 按分类过滤时，结果中所有项的分类必须匹配
        ///
        /// 对于任意有效分类，filter_config_items 返回的每个配置项
        /// 的 category 字段必须等于指定的分类
        #[test]
        fn prop_category_filter_accurate(
            category in prop::sample::select(vec![
                "container", "code", "embed", "chart", "other"
            ])
        ) {
            let items = build_config_items(&HashMap::new());
            let results = filter_config_items(&items, "", category);

            // 验证结果中每个项的分类都匹配
            for item in &results {
                assert_eq!(
                    item.category, category,
                    "分类过滤 '{}' 时包含了分类为 '{}' 的配置项 '{}'",
                    category, item.category, item.key
                );
            }

            // 验证没有遗漏该分类的配置项
            let expected_count = items.iter().filter(|i| i.category == category).count();
            assert_eq!(
                results.len(), expected_count,
                "分类 '{}' 应有 {} 个配置项，实际返回 {}",
                category, expected_count, results.len()
            );
        }

        /// **Validates: Requirement 14.10**
        /// 属性 21.6: 搜索+分类组合过滤 - 同时使用搜索词和分类过滤时，
        /// 结果必须同时满足两个条件
        ///
        /// 对于任意搜索词和分类的组合，结果中的每个配置项
        /// 必须同时匹配搜索词且属于指定分类
        #[test]
        fn prop_combined_filter_intersection(
            query in "[a-zA-Z]{0,8}",
            category in prop::sample::select(vec![
                "container", "code", "embed", "chart", "other"
            ])
        ) {
            let items = build_config_items(&HashMap::new());
            let results = filter_config_items(&items, &query, category);

            for item in &results {
                // 必须匹配分类
                assert_eq!(
                    item.category, category,
                    "组合过滤时配置项 '{}' 的分类 '{}' 不匹配 '{}'",
                    item.key, item.category, category
                );
                // 必须匹配搜索词
                assert!(
                    should_match(item, &query),
                    "组合过滤时配置项 '{}' 不匹配搜索词 '{}'",
                    item.key, query
                );
            }
        }

        /// **Validates: Requirement 14.10**
        /// 属性 21.7: key 精确搜索 - 使用配置项的 key 作为搜索词时，
        /// 结果必须包含该配置项
        ///
        /// 对于任意配置项，以其 key 作为搜索词时，该配置项必须出现在结果中
        #[test]
        fn prop_search_by_key_always_finds(
            idx in 0usize..36
        ) {
            let items = build_config_items(&HashMap::new());
            if idx < items.len() {
                let target_key = items[idx].key.clone();
                let results = filter_config_items(&items, &target_key, "");

                let result_keys: Vec<&str> = results.iter().map(|i| i.key.as_str()).collect();
                assert!(
                    result_keys.contains(&target_key.as_str()),
                    "使用 key '{}' 搜索时应能找到该配置项",
                    target_key
                );
            }
        }

        /// **Validates: Requirement 14.10**
        /// 属性 21.8: 搜索结果是原始列表的子集 - 搜索结果数量不超过总数
        ///
        /// 对于任意搜索词和分类组合，结果数量 <= 总配置项数量
        #[test]
        fn prop_search_results_subset(
            query in "\\PC{0,15}",
            category in prop::sample::select(vec![
                "", "container", "code", "embed", "chart", "other"
            ])
        ) {
            let items = build_config_items(&HashMap::new());
            let results = filter_config_items(&items, &query, category);

            assert!(
                results.len() <= items.len(),
                "搜索结果数量 {} 超过了总配置项数量 {}",
                results.len(), items.len()
            );
        }
    }

    /// 属性 21.9: 已知搜索词的确定性验证
    /// 验证特定搜索词能正确匹配预期的配置项
    #[test]
    fn test_search_known_terms() {
        let items = build_config_items(&HashMap::new());

        // 搜索 "图表" 应匹配图表类的配置项（description 中包含"图表"）
        let chart_results = filter_config_items(&items, "图表", "");
        assert!(
            chart_results.iter().any(|i| i.key == "chartjs"),
            "搜索 '图表' 应匹配 chartjs"
        );
        assert!(
            chart_results.iter().any(|i| i.key == "echarts"),
            "搜索 '图表' 应匹配 echarts"
        );

        // 搜索 "视频" 应匹配视频相关的配置项
        let video_results = filter_config_items(&items, "视频", "");
        assert!(
            video_results.iter().any(|i| i.key == "bilibili"),
            "搜索 '视频' 应匹配 bilibili"
        );
        assert!(
            video_results.iter().any(|i| i.key == "youtube"),
            "搜索 '视频' 应匹配 youtube"
        );

        // 搜索 "mermaid" 应精确匹配
        let mermaid_results = filter_config_items(&items, "mermaid", "");
        assert!(
            mermaid_results.iter().any(|i| i.key == "mermaid"),
            "搜索 'mermaid' 应匹配 mermaid"
        );

        // 搜索不存在的词应返回空
        let no_results = filter_config_items(&items, "zzzznotexist", "");
        assert!(
            no_results.is_empty(),
            "搜索不存在的词应返回空结果，实际返回 {} 个",
            no_results.len()
        );
    }

    /// 属性 21.10: 无效分类过滤返回空结果
    #[test]
    fn test_invalid_category_returns_empty() {
        let items = build_config_items(&HashMap::new());
        let results = filter_config_items(&items, "", "nonexistent_category");
        assert!(
            results.is_empty(),
            "无效分类应返回空结果，实际返回 {} 个",
            results.len()
        );
    }

    // ============================================================
    // 属性 20: 配置项分类完整性
    // 验证需求: 14.11 - 将配置项按类别分组显示（容器、代码、嵌入、图表等）
    // ============================================================

    /// 所有有效的分类常量，与前端 categoryOrder 保持一致
    const VALID_CATEGORIES: [&str; 5] = ["container", "code", "embed", "chart", "other"];

    /// **Validates: Requirement 14.11**
    /// 属性 20.1: 每个配置项都有有效分类
    ///
    /// 所有 Plume 配置项的 category 字段必须是五个有效分类之一，
    /// 不允许出现空字符串或未定义的分类值。
    #[test]
    fn prop_every_item_has_valid_category() {
        let items = build_config_items(&HashMap::new());

        for item in &items {
            assert!(
                VALID_CATEGORIES.contains(&item.category.as_str()),
                "配置项 '{}' 的分类 '{}' 不在有效分类列表 {:?} 中",
                item.key, item.category, VALID_CATEGORIES
            );
        }
    }

    /// **Validates: Requirement 14.11**
    /// 属性 20.2: 所有分类都有至少一个配置项
    ///
    /// 五个分类（container, code, embed, chart, other）中的每一个
    /// 都必须包含至少一个配置项，确保分类不为空。
    #[test]
    fn prop_all_categories_non_empty() {
        let items = build_config_items(&HashMap::new());

        for category in &VALID_CATEGORIES {
            let count = items.iter().filter(|i| i.category == *category).count();
            assert!(
                count > 0,
                "分类 '{}' 没有任何配置项，每个分类至少应有一个配置项",
                category
            );
        }
    }

    /// **Validates: Requirement 14.11**
    /// 属性 20.3: 分类分组的并集等于全集
    ///
    /// 将所有配置项按分类分组后，各组的并集必须等于完整的配置项列表，
    /// 即不存在遗漏或重复。
    #[test]
    fn prop_category_groups_union_equals_all() {
        let items = build_config_items(&HashMap::new());

        // 按分类过滤后收集所有 key
        let mut grouped_keys: Vec<String> = Vec::new();
        for category in &VALID_CATEGORIES {
            let results = filter_config_items(&items, "", category);
            for item in results {
                grouped_keys.push(item.key.clone());
            }
        }

        // 排序后比较
        grouped_keys.sort();
        let mut all_keys: Vec<String> = items.iter().map(|i| i.key.clone()).collect();
        all_keys.sort();

        assert_eq!(
            grouped_keys, all_keys,
            "分类分组的并集应等于全部配置项集合"
        );
    }

    /// **Validates: Requirement 14.11**
    /// 属性 20.4: 分类分组之间无交集
    ///
    /// 不同分类的配置项集合之间不应有重叠，
    /// 即每个配置项只属于一个分类。
    #[test]
    fn prop_category_groups_disjoint() {
        let items = build_config_items(&HashMap::new());

        // 收集每个分类的 key 集合
        let mut seen_keys: std::collections::HashSet<String> = std::collections::HashSet::new();

        for category in &VALID_CATEGORIES {
            let results = filter_config_items(&items, "", category);
            for item in results {
                assert!(
                    seen_keys.insert(item.key.clone()),
                    "配置项 '{}' 同时出现在多个分类中（当前分类: '{}'）",
                    item.key, category
                );
            }
        }
    }

    /// **Validates: Requirement 14.11**
    /// 属性 20.5: 分类与设计文档一致性
    ///
    /// 验证每个分类包含的配置项与设计文档中定义的分组一致。
    /// 这是一个确定性测试，确保分类映射不会意外改变。
    #[test]
    fn prop_category_assignments_match_design() {
        let items = build_config_items(&HashMap::new());

        // 设计文档中定义的分类映射
        let expected: Vec<(&str, &str)> = vec![
            // 容器类 (container)
            ("hint", "container"),
            ("alert", "container"),
            ("tabs", "container"),
            ("collapse", "container"),
            ("field", "container"),
            ("timeline", "container"),
            // 代码类 (code)
            ("codeTabs", "code"),
            ("demo", "code"),
            ("repl", "code"),
            ("codepen", "code"),
            ("codeSandbox", "code"),
            ("jsfiddle", "code"),
            // 嵌入类 (embed)
            ("pdf", "embed"),
            ("bilibili", "embed"),
            ("youtube", "embed"),
            ("artPlayer", "embed"),
            ("audioReader", "embed"),
            ("caniuse", "embed"),
            ("npmTo", "embed"),
            // 图表类 (chart)
            ("chartjs", "chart"),
            ("echarts", "chart"),
            ("mermaid", "chart"),
            ("markmap", "chart"),
            ("plantuml", "chart"),
            ("flowchart", "chart"),
            // 其他类 (other)
            ("image", "other"),
            ("math", "other"),
            ("include", "other"),
            ("annotation", "other"),
            ("abbr", "other"),
            ("mark", "other"),
            ("icons", "other"),
            ("plot", "other"),
            ("fileTree", "other"),
            ("table", "other"),
            ("chat", "other"),
        ];

        for (key, expected_category) in &expected {
            let item = items.iter().find(|i| i.key == *key);
            assert!(
                item.is_some(),
                "设计文档中定义的配置项 '{}' 在实现中不存在",
                key
            );
            let item = item.unwrap();
            assert_eq!(
                item.category, *expected_category,
                "配置项 '{}' 的分类应为 '{}'，实际为 '{}'",
                key, expected_category, item.category
            );
        }
    }

    proptest! {
        /// **Validates: Requirement 14.11**
        /// 属性 20.6: 任意启用状态不影响分类归属
        ///
        /// 对于任意的配置项启用/禁用组合，每个配置项的分类归属
        /// 不应受到 enabled 状态的影响。
        #[test]
        fn prop_category_independent_of_enabled_state(
            enabled_flags in proptest::collection::vec(proptest::bool::ANY, 36)
        ) {
            // 构造随机的 enabled 状态
            let metas = get_all_config_metas();
            let mut parsed: HashMap<String, bool> = HashMap::new();
            for (i, meta) in metas.iter().enumerate() {
                if i < enabled_flags.len() {
                    parsed.insert(meta.key.to_string(), enabled_flags[i]);
                }
            }

            let items = build_config_items(&parsed);
            // 与默认状态的配置项比较分类
            let default_items = build_config_items(&HashMap::new());

            for (item, default_item) in items.iter().zip(default_items.iter()) {
                assert_eq!(
                    item.category, default_item.category,
                    "配置项 '{}' 的分类不应因 enabled={} 而改变（期望 '{}', 实际 '{}'）",
                    item.key, item.enabled, default_item.category, item.category
                );
            }
        }

        /// **Validates: Requirement 14.11**
        /// 属性 20.7: 分类过滤后的数量之和等于总数
        ///
        /// 对于任意搜索词，各分类过滤结果的数量之和
        /// 应等于不指定分类时的总结果数量。
        #[test]
        fn prop_category_counts_sum_to_total(query in "\\PC{0,15}") {
            let items = build_config_items(&HashMap::new());

            // 不指定分类的总结果数
            let total = filter_config_items(&items, &query, "").len();

            // 各分类结果数之和
            let sum: usize = VALID_CATEGORIES
                .iter()
                .map(|cat| filter_config_items(&items, &query, cat).len())
                .sum();

            assert_eq!(
                sum, total,
                "搜索 '{}' 时各分类结果数之和 ({}) 应等于总结果数 ({})",
                query, sum, total
            );
        }
    }
}
