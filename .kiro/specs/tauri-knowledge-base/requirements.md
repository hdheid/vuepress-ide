# 需求文档

## 简介

Tauri 知识库管理器是一个桌面应用程序，为用户提供高效的 Markdown 文档编辑、预览和版本控制功能。该应用采用双窗格界面设计，左侧为 Markdown 编辑器，右侧为实时预览窗口，并集成 Git 版本控制功能，使用户能够轻松管理和发布知识库内容。

## 术语表

- **Application**: Tauri 知识库管理器桌面应用程序
- **Editor_Pane**: 左侧的 Markdown 编辑窗格
- **Preview_Pane**: 右侧的实时预览窗格
- **File_Tree**: 文件树导航组件，显示 docs 目录结构
- **Git_Manager**: Git 集成管理模块
- **Markdown_Renderer**: Markdown 渲染引擎（基于 markdown-it）
- **Docs_Directory**: 用户的知识库文档根目录
- **Split_Divider**: 可调节的分隔条，用于调整编辑器和预览窗格的大小
- **Toolbar**: 工具栏，包含 Git 操作按钮
- **Git_State**: Git 仓库状态（已修改、已暂存、未跟踪等）
- **VuePress_Dev_Server**: VuePress 开发服务器进程
- **WebView_Component**: 嵌入式浏览器组件，用于显示 VuePress 预览
- **Config_Manager**: VuePress 配置文件管理模块
- **Plume_Config_Item**: VuePress Theme Plume 的单个 markdown 配置项
- **Package_Manager**: 包管理器（npm 或 pnpm）
- **Welcome_Screen**: 欢迎界面，在未配置项目时显示
- **Project_Wizard**: 项目创建向导界面

## 需求

### 需求 1: 环境检测和初始化

**用户故事:** 作为用户，我希望应用能够自动检测 Node.js 环境并提供清晰的引导，以便快速开始使用应用。

#### 验收标准

1. WHEN 用户启动 Application THEN THE Application SHALL 检测系统中是否安装 Node.js
2. WHEN Node.js 未安装 THEN THE Application SHALL 显示模态对话框提示"当前没有 Node.js 环境，请安装后再打开应用"
3. WHEN Node.js 未安装 THEN THE Application SHALL 在对话框中提供 Node.js 官方下载链接
4. WHEN Node.js 未安装 THEN THE Application SHALL 阻止用户继续使用应用，直到检测到 Node.js
5. WHEN Node.js 已安装 THEN THE Application SHALL 检测 Node.js 版本号
6. WHEN Node.js 版本检测成功 THEN THE Application SHALL 在界面角落（如右下角或状态栏）显示 Node.js 版本信息（如 "Node.js v20.11.0"）
7. THE Application SHALL 在启动时检测系统中是否安装 npm 和 pnpm
8. THE Application SHALL 在界面角落显示当前使用的包管理器类型（npm 或 pnpm）
9. WHEN 用户首次启动且未配置 Docs_Directory THEN THE Application SHALL 显示空白欢迎界面
10. THE Application SHALL 在欢迎界面中央显示两个主要操作选项：
    - "创建新的 VuePress 项目"按钮
    - "打开现有项目"按钮
11. WHEN 用户点击"创建新的 VuePress 项目" THEN THE Application SHALL 显示项目创建向导
12. WHEN 用户点击"打开现有项目" THEN THE Application SHALL 显示文件夹选择对话框
13. THE Application SHALL 在欢迎界面显示快速入门提示和文档链接

### 需求 2: Markdown 编辑功能

**用户故事:** 作为用户，我希望在舒适的编辑器中编辑 Markdown 文件并具有语法高亮功能，以便提高编写效率和可读性。

#### 验收标准

1. WHEN 用户打开一个 Markdown 文件 THEN THE Editor_Pane SHALL 显示文件内容并应用 Markdown 语法高亮
2. WHEN 用户在 Editor_Pane 中输入文本 THEN THE Application SHALL 实时捕获输入内容
3. WHEN 用户使用快捷键（Ctrl+S 或 Cmd+S）THEN THE Application SHALL 保存当前文件到磁盘
4. WHEN 用户修改文件内容 THEN THE Application SHALL 在文件标签或标题栏显示未保存状态指示器
5. THE Editor_Pane SHALL 支持常见的文本编辑操作（撤销、重做、复制、粘贴、查找、替换）

### 需求 2: VuePress 实时预览功能

**用户故事:** 作为用户，我希望通过嵌入式 VuePress 开发服务器查看实时预览，以便获得与最终发布完全一致的渲染效果。

#### 验收标准

1. WHEN 用户首次打开预览 THEN THE Application SHALL 检测 Docs_Directory 中是否存在 VuePress 项目
2. WHEN VuePress 项目存在 THEN THE Application SHALL 自动启动 VuePress_Dev_Server
3. THE Application SHALL 在 Preview_Pane 中使用 WebView_Component 嵌入 VuePress 开发服务器的 URL（如 http://localhost:5173）
4. WHEN 用户在 Editor_Pane 中保存文件 THEN THE VuePress_Dev_Server SHALL 通过热重载自动更新 Preview_Pane
5. WHEN VuePress_Dev_Server 启动失败 THEN THE Application SHALL 显示错误信息并提供故障排除建议
6. THE Application SHALL 在应用关闭时自动停止 VuePress_Dev_Server 进程
7. THE Application SHALL 显示 VuePress_Dev_Server 的启动状态（启动中、运行中、已停止、错误）
8. WHEN 用户手动停止预览 THEN THE Application SHALL 终止 VuePress_Dev_Server 进程并释放端口

### 需求 3: 项目创建和管理

**用户故事:** 作为用户，我希望能够轻松创建新的 VuePress 项目或打开现有项目，以便快速开始编辑文档。

#### 验收标准

1. WHEN 用户在欢迎界面点击"创建新的 VuePress 项目" THEN THE Application SHALL 显示项目创建向导
2. THE Application SHALL 在项目创建向导中分两步收集配置信息：
   - 步骤一：选择包管理器（npm 或 pnpm），并校验所选包管理器是否已安装
   - 步骤二：选择新建项目的目标目录（父目录）
3. WHEN 用户选择包管理器 THEN THE Application SHALL 调用后端检测该包管理器是否已安装
4. WHEN 所选包管理器未安装 THEN THE Application SHALL 显示警告提示并阻止进入下一步
5. WHEN 用户点击"创建"按钮 THEN THE Application SHALL 在向导中显示一个内嵌的交互式终端界面
6. THE Application SHALL 在内嵌终端中自动执行以下命令：
   - 使用 pnpm: `pnpm create vuepress-theme-plume@latest`
   - 使用 npm: `npm create vuepress-theme-plume@latest`
7. THE Application SHALL 通过 Rust 后端的 PTY（伪终端）模块启动交互式进程，支持完整的终端交互能力
8. THE Application SHALL 在前端使用 xterm.js 渲染终端界面，实时显示命令输出
9. THE Application SHALL 支持用户在内嵌终端中通过键盘交互选择 CLI 提供的配置选项（如项目名称、语言、打包工具等）
10. THE Application SHALL 监控 PTY 进程的退出状态，当进程正常退出（exit code 0）时判定为创建成功
11. WHEN 项目创建成功 THEN THE Application SHALL 自动检测新创建的项目目录并打开该项目
12. WHEN 项目创建失败（进程异常退出）THEN THE Application SHALL 在终端下方显示错误提示并提供重试选项
13. WHEN 用户点击"打开现有项目" THEN THE Application SHALL 显示文件夹选择对话框
14. WHEN 用户选择文件夹 THEN THE Application SHALL 验证该文件夹是否为有效的 VuePress 项目（检查 package.json 和 .vuepress 目录）
15. WHEN 文件夹不是有效的 VuePress 项目 THEN THE Application SHALL 显示警告并询问用户是否仍要打开
16. WHEN 项目打开成功 THEN THE Application SHALL 保存项目路径到最近打开列表
17. THE Application SHALL 在欢迎界面显示最近打开的项目列表（最多 10 个）
18. WHEN 用户点击最近项目 THEN THE Application SHALL 直接打开该项目
19. THE Application SHALL 在项目列表中显示项目名称、路径和最后打开时间

### 需求 4: 文件管理功能

**用户故事:** 作为用户，我希望在树形结构中浏览和组织知识库文件，以便快速定位和管理文档。

#### 验收标准

1. WHEN 用户启动 Application 且已配置 Docs_Directory THEN THE File_Tree SHALL 显示 Docs_Directory 的完整目录结构
2. WHEN 用户点击 File_Tree 中的文件 THEN THE Application SHALL 在 Editor_Pane 中打开该文件
3. WHEN 用户在 File_Tree 中右键点击 THEN THE Application SHALL 显示上下文菜单（新建文件、新建文件夹、重命名、删除）
4. WHEN 用户创建新文件或文件夹 THEN THE File_Tree SHALL 立即更新显示新项目
5. WHEN 用户删除文件或文件夹 THEN THE Application SHALL 显示确认对话框并在确认后执行删除操作
6. THE File_Tree SHALL 支持文件夹的展开和折叠操作
7. THE File_Tree SHALL 显示文件的 Git_State 状态图标（已修改、未跟踪等）

### 需求 5: Git 集成功能

**用户故事:** 作为用户，我希望通过一键操作保存、提交和发布更改到 Git，以便简化版本控制流程。

#### 验收标准

1. WHEN 用户点击"保存"按钮 THEN THE Git_Manager SHALL 保存所有已修改的文件到磁盘
2. WHEN 用户点击"提交"按钮 THEN THE Git_Manager SHALL 暂存所有更改并创建一个 Git 提交
3. WHEN 创建提交时 THEN THE Application SHALL 提示用户输入提交消息
4. WHEN 用户点击"发布"按钮 THEN THE Git_Manager SHALL 将本地提交推送到远程仓库
5. WHEN Git 操作失败 THEN THE Application SHALL 显示错误消息并提供详细的错误信息
6. THE Toolbar SHALL 显示当前 Git_State（分支名称、未提交更改数量）
7. WHEN Docs_Directory 不是 Git 仓库 THEN THE Application SHALL 提供初始化 Git 仓库的选项
8. THE Git_Manager SHALL 在执行推送操作前检查是否存在远程仓库配置

### 需求 6: 响应式布局功能

**用户故事:** 作为用户，我希望能够调整编辑器和预览窗格的大小，以便根据需要优化工作空间。

#### 验收标准

1. THE Application SHALL 显示一个可拖动的 Split_Divider 在 Editor_Pane 和 Preview_Pane 之间
2. WHEN 用户拖动 Split_Divider THEN THE Application SHALL 实时调整两个窗格的宽度
3. THE Application SHALL 限制每个窗格的最小宽度为 300 像素
4. WHEN 用户调整窗格大小 THEN THE Application SHALL 保存布局偏好设置
5. WHEN 用户重新启动 Application THEN THE Application SHALL 恢复上次保存的窗格大小配置

### 需求 7: 用户界面和体验

**用户故事:** 作为用户，我希望使用清晰、专业的界面进行文档工作，以便提高工作效率和舒适度。

#### 验收标准

1. THE Application SHALL 使用清晰、专业的视觉设计风格
2. THE Toolbar SHALL 显示在应用程序顶部并包含常用操作按钮
3. WHEN 用户将鼠标悬停在按钮上 THEN THE Application SHALL 显示工具提示说明按钮功能
4. THE Application SHALL 支持浅色和深色主题模式
5. WHEN 用户切换主题 THEN THE Application SHALL 立即应用新主题到所有界面元素
6. THE Application SHALL 在执行长时间操作时显示加载指示器
7. THE Application SHALL 使用状态栏显示当前文件路径、字符数、行数等信息

### 需求 8: 文件系统监控

**用户故事:** 作为用户，我希望应用程序能够检测外部文件更改，以便保持文件内容同步。

#### 验收标准

1. WHEN Docs_Directory 中的文件被外部程序修改 THEN THE Application SHALL 检测到更改
2. WHEN 当前打开的文件被外部修改 THEN THE Application SHALL 提示用户重新加载文件
3. WHEN 用户选择重新加载文件 THEN THE Application SHALL 更新 Editor_Pane 内容
4. WHEN 用户在文件被外部修改后也进行了本地修改 THEN THE Application SHALL 警告用户存在冲突
5. THE File_Tree SHALL 在检测到文件系统更改时自动刷新显示

### 需求 9: 配置和偏好设置

**用户故事:** 作为用户，我希望能够自定义应用程序设置，以便根据个人偏好调整工作环境。

#### 验收标准

1. THE Application SHALL 提供设置界面用于配置应用程序选项
2. THE Application SHALL 允许用户配置 Docs_Directory 路径
3. THE Application SHALL 允许用户配置编辑器字体大小和字体系列
4. THE Application SHALL 允许用户配置自动保存间隔（禁用或 1-60 秒）
5. WHEN 用户启用自动保存 THEN THE Application SHALL 按配置的间隔自动保存文件
6. THE Application SHALL 将所有配置保存到本地配置文件
7. WHEN 用户重新启动 Application THEN THE Application SHALL 加载并应用保存的配置
8. THE Application SHALL 允许用户配置 VuePress_Dev_Server 的端口号（默认自动检测）
9. THE Application SHALL 允许用户配置 VuePress_Dev_Server 的启动命令（默认 `npm run docs:dev`）
10. THE Application SHALL 提供包管理器选择选项（npm 或 pnpm）
11. WHEN 用户选择包管理器 THEN THE Application SHALL 验证该包管理器是否已安装
12. WHEN 选择的包管理器未安装 THEN THE Application SHALL 显示警告并提供安装指南
13. THE Application SHALL 在设置界面显示当前检测到的 Node.js 版本
14. THE Application SHALL 在设置界面显示当前可用的包管理器列表及其版本

### 需求 10: 错误处理和数据安全

**用户故事:** 作为用户，我希望应用程序能够妥善处理错误并保护我的数据，以便避免数据丢失。

#### 验收标准

1. WHEN 文件读取失败 THEN THE Application SHALL 显示错误消息并记录详细错误信息
2. WHEN 文件写入失败 THEN THE Application SHALL 显示错误消息并保留编辑器中的内容
3. WHEN 应用程序崩溃 THEN THE Application SHALL 在重启时恢复未保存的编辑器内容
4. THE Application SHALL 在关闭前检查未保存的更改
5. WHEN 存在未保存的更改 THEN THE Application SHALL 提示用户保存、放弃或取消关闭操作
6. THE Application SHALL 创建文件备份在执行破坏性操作（如删除）之前
7. WHEN Git 操作产生冲突 THEN THE Application SHALL 提供清晰的冲突解决指导

### 需求 11: 性能要求

**用户故事:** 作为用户，我希望应用程序响应迅速，以便流畅地编辑和预览文档。

#### 验收标准

1. WHEN 用户打开小于 1MB 的文件 THEN THE Application SHALL 在 200 毫秒内显示内容
2. WHEN 用户输入文本 THEN THE Editor_Pane SHALL 在 50 毫秒内响应输入
3. WHEN 用户修改内容 THEN THE Preview_Pane SHALL 在 500 毫秒内完成渲染更新
4. THE Application SHALL 支持打开和编辑最大 10MB 的 Markdown 文件
5. THE File_Tree SHALL 在 1 秒内加载包含最多 1000 个文件的目录结构
6. THE Application SHALL 使用防抖技术优化预览更新频率

### 需求 13: VuePress 开发服务器管理

**用户故事:** 作为用户，我希望应用程序能够自动管理 VuePress 开发服务器的生命周期，以便无缝地使用实时预览功能。

#### 验收标准

1. WHEN 用户打开预览 THEN THE Application SHALL 检测 Docs_Directory 中是否存在 `package.json` 和 `.vuepress/config.ts` 文件
2. WHEN VuePress 项目不存在 THEN THE Application SHALL 提示用户初始化 VuePress 项目或选择其他目录
3. WHEN 启动 VuePress_Dev_Server THEN THE Application SHALL 执行配置的启动命令（默认 `npm run docs:dev`）
4. THE Application SHALL 自动检测可用端口并启动 VuePress_Dev_Server
5. WHEN VuePress_Dev_Server 启动成功 THEN THE Application SHALL 在 Preview_Pane 中加载对应的 URL
6. THE Application SHALL 监控 VuePress_Dev_Server 的输出日志并在界面中显示状态
7. WHEN VuePress_Dev_Server 崩溃 THEN THE Application SHALL 显示错误信息并提供重启选项
8. THE Application SHALL 在应用退出时自动终止 VuePress_Dev_Server 进程
9. THE Application SHALL 支持手动重启 VuePress_Dev_Server
10. WHEN 用户切换到其他 Docs_Directory THEN THE Application SHALL 停止当前 VuePress_Dev_Server 并启动新的服务器

### 需求 14: VuePress Theme Plume 配置管理

**用户故事:** 作为用户，我希望通过图形界面管理 VuePress Theme Plume 的所有功能配置，以便轻松启用或禁用特定的 Markdown 增强功能。

#### 验收标准

1. WHEN 用户打开设置界面 THEN THE Config_Manager SHALL 读取并解析 `.vuepress/config.ts` 中的 `theme.markdown` 配置
2. THE Application SHALL 在设置界面渲染所有 Plume_Config_Item 为独立的开关列表
3. THE Application SHALL 显示每个 Plume_Config_Item 的名称、描述和当前状态（启用/禁用）
4. THE Application SHALL 支持以下配置项的管理：
   - hint（提示容器）
   - alert（GitHub 风格警告）
   - image（图片增强）
   - math（数学公式）
   - include（文件包含）
   - annotation（内容注释）
   - abbr（缩写）
   - mark（标记文本）
   - codeTabs（代码标签页）
   - tabs（内容标签页）
   - npmTo（npm 包容器）
   - icons（图标支持）
   - plot（隐藏文本）
   - fileTree（文件树）
   - field（字段容器）
   - table（表格增强）
   - timeline（时间线）
   - collapse（折叠面板）
   - chat（聊天记录）
   - demo（演示容器）
   - pdf（PDF 嵌入）
   - bilibili（Bilibili 视频）
   - youtube（YouTube 视频）
   - artPlayer（ArtPlayer 视频）
   - audioReader（音频播放器）
   - codepen（CodePen 嵌入）
   - codeSandbox（CodeSandbox 嵌入）
   - jsfiddle（JSFiddle 嵌入）
   - repl（Repl 容器）
   - caniuse（Can I Use 嵌入）
   - chartjs（Chart.js 图表）
   - echarts（ECharts 图表）
   - mermaid（Mermaid 图表）
   - markmap（Markmap 思维导图）
   - plantuml（PlantUML 图表）
   - flowchart（Flowchart 流程图）
5. WHEN 用户点击某个 Plume_Config_Item 的开关 THEN THE Config_Manager SHALL 只修改该配置项的值（true/false）
6. WHEN 配置项被修改 THEN THE Config_Manager SHALL 更新 `.vuepress/config.ts` 文件并保持文件格式和其他配置不变
7. WHEN 配置文件保存成功 THEN THE Application SHALL 提示用户重启 VuePress_Dev_Server 以应用更改
8. THE Application SHALL 提供"应用更改"按钮，点击后自动重启 VuePress_Dev_Server
9. WHEN 配置文件解析失败 THEN THE Application SHALL 显示错误信息并提供手动编辑选项
10. THE Application SHALL 支持配置项的搜索和过滤功能
11. THE Application SHALL 将配置项按类别分组显示（容器、代码、嵌入、图表等）
