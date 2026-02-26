# 设计文档：Tauri 知识库管理器

## 概述

Tauri 知识库管理器是一个基于 Tauri 2.0 的跨平台桌面应用程序，为用户提供完整的 VuePress 知识库编辑、预览和发布工作流。应用采用现代化的双窗格设计，左侧为功能丰富的 Markdown 编辑器，右侧通过嵌入式 WebView 提供 VuePress 开发服务器的实时预览。

### 核心特性

- **环境检测**: 自动检测 Node.js、npm/pnpm 环境并显示版本信息
- **项目管理**: 支持创建新 VuePress 项目和打开现有项目
- **智能编辑**: Monaco Editor 提供语法高亮、代码补全和快捷操作
- **实时预览**: 嵌入式 VuePress 开发服务器提供与生产环境一致的预览
- **文件管理**: 树形文件浏览器支持文件操作和 Git 状态显示
- **Git 集成**: 一键保存、提交和发布到远程仓库
- **配置管理**: 图形化界面管理 VuePress Theme Plume 的 30+ Markdown 增强功能
- **响应式布局**: 可调节的分隔条和持久化的布局偏好

### 技术栈

- **前端框架**: Vue 3 + TypeScript + Vite
- **桌面框架**: Tauri 2.0
- **后端语言**: Rust
- **编辑器**: Monaco Editor
- **预览**: Tauri WebView (嵌入 VuePress dev server)
- **UI 组件**: Element Plus / Naive UI
- **状态管理**: Pinia
- **文件监控**: Tauri fs plugin
- **进程管理**: Tauri shell plugin

## 架构设计

### 整体架构

应用采用 Tauri 的前后端分离架构：

```
┌─────────────────────────────────────────────────────────────┐
│                        Tauri Window                          │
│  ┌───────────────────────────────────────────────────────┐  │
│  │                    Vue 3 Frontend                      │  │
│  │  ┌──────────────┐  ┌──────────────┐  ┌─────────────┐ │  │
│  │  │  File Tree   │  │   Editor     │  │   Preview   │ │  │
│  │  │  Component   │  │   Pane       │  │   Pane      │ │  │
│  │  │              │  │  (Monaco)    │  │  (WebView)  │ │  │
│  │  └──────────────┘  └──────────────┘  └─────────────┘ │  │
│  │  ┌──────────────────────────────────────────────────┐ │  │
│  │  │            Toolbar & Status Bar                   │ │  │
│  │  └──────────────────────────────────────────────────┘ │  │
│  └───────────────────────────────────────────────────────┘  │
│                            │                                 │
│                    Tauri IPC (invoke)                        │
│                            │                                 │
│  ┌───────────────────────────────────────────────────────┐  │
│  │                    Rust Backend                        │  │
│  │  ┌──────────┐  ┌──────────┐  ┌──────────┐  ┌────────┐│  │
│  │  │   File   │  │   Git    │  │  Process │  │ Config ││  │
│  │  │  System  │  │ Manager  │  │ Manager  │  │Manager ││  │
│  │  └──────────┘  └──────────┘  └──────────┘  └────────┘│  │
│  └───────────────────────────────────────────────────────┘  │
└─────────────────────────────────────────────────────────────┘
                            │
                ┌───────────┴───────────┐
                │                       │
         ┌──────▼──────┐        ┌──────▼──────┐
         │  File       │        │  VuePress   │
         │  System     │        │  Dev Server │
         └─────────────┘        └─────────────┘
```


### 分层架构

#### 1. 表现层 (Presentation Layer)

**职责**: 用户界面渲染和交互处理

**组件**:
- `WelcomeScreen.vue`: 欢迎界面和项目选择
- `ProjectWizard.vue`: 项目创建向导
- `EditorPane.vue`: Markdown 编辑器容器
- `PreviewPane.vue`: WebView 预览容器
- `FileTree.vue`: 文件树导航
- `Toolbar.vue`: 工具栏和操作按钮
- `StatusBar.vue`: 状态栏信息显示
- `SettingsDialog.vue`: 设置界面
- `ConfigManager.vue`: VuePress 配置管理界面

#### 2. 业务逻辑层 (Business Logic Layer)

**职责**: 应用核心逻辑和状态管理

**Pinia Stores**:
- `useProjectStore`: 项目状态（路径、配置、最近项目）
- `useEditorStore`: 编辑器状态（当前文件、未保存更改）
- `useFileSystemStore`: 文件树状态和操作
- `useGitStore`: Git 状态和操作
- `usePreviewStore`: 预览服务器状态
- `useConfigStore`: 应用配置和偏好设置
- `useEnvironmentStore`: 环境检测结果（Node.js、npm/pnpm 版本）

#### 3. 服务层 (Service Layer)

**职责**: 封装 Tauri IPC 调用和业务逻辑

**TypeScript Services**:
- `EnvironmentService`: 环境检测和版本查询
- `ProjectService`: 项目创建和验证
- `FileService`: 文件读写和监控
- `GitService`: Git 操作封装
- `ProcessService`: VuePress 服务器进程管理
- `ConfigService`: 配置文件解析和修改

#### 4. Tauri 后端层 (Backend Layer)

**职责**: 系统级操作和资源管理

**Rust Commands**:
- `environment`: 环境检测模块
  - `check_nodejs()`
  - `get_nodejs_version()`
  - `check_package_manager()`
- `project`: 项目管理模块
  - `create_vuepress_project()`
  - `validate_project()`
  - `get_recent_projects()`
- `filesystem`: 文件系统模块
  - `read_file()`
  - `write_file()`
  - `watch_directory()`
  - `get_directory_tree()`
- `git`: Git 操作模块
  - `get_status()`
  - `stage_all()`
  - `commit()`
  - `push()`
  - `init_repo()`
- `process`: 进程管理模块
  - `start_dev_server()`
  - `stop_dev_server()`
  - `get_server_status()`
- `config`: 配置管理模块
  - `parse_vuepress_config()`
  - `update_markdown_config()`
  - `get_plume_config_items()`

## 组件设计

### 前端组件

#### WelcomeScreen 组件

**功能**: 首次启动或未配置项目时显示的欢迎界面

**Props**: 无

**State**:
```typescript
interface WelcomeScreenState {
  recentProjects: RecentProject[]
  isLoading: boolean
}
```

**主要方法**:
- `handleCreateProject()`: 打开项目创建向导
- `handleOpenProject()`: 打开文件夹选择对话框
- `handleOpenRecentProject(path: string)`: 打开最近的项目
- `loadRecentProjects()`: 加载最近项目列表

**UI 布局**:
```
┌─────────────────────────────────────────┐
│           Tauri 知识库管理器             │
│                                         │
│  ┌───────────────────────────────────┐ │
│  │   [图标] 欢迎使用                  │ │
│  │                                   │ │
│  │   ┌─────────────────────────┐    │ │
│  │   │  创建新的 VuePress 项目  │    │ │
│  │   └─────────────────────────┘    │ │
│  │                                   │ │
│  │   ┌─────────────────────────┐    │ │
│  │   │    打开现有项目          │    │ │
│  │   └─────────────────────────┘    │ │
│  │                                   │ │
│  │   最近打开的项目：                │ │
│  │   • 项目 A  (/path/to/a)         │ │
│  │   • 项目 B  (/path/to/b)         │ │
│  └───────────────────────────────────┘ │
└─────────────────────────────────────────┘
```


#### ProjectWizard 组件

**功能**: 引导用户创建新的 VuePress 项目，通过内嵌交互式终端让用户直接与 CLI 交互

**Props**:
```typescript
interface ProjectWizardProps {
  visible: boolean
}
```

**State**:
```typescript
interface ProjectWizardState {
  /** 当前步骤：1=选择配置, 2=终端交互 */
  currentStep: number
  /** 选择的包管理器 */
  packageManager: 'npm' | 'pnpm'
  /** 项目目标目录（父目录） */
  targetDir: string
  /** 包管理器校验警告信息 */
  packageManagerWarning: string | null
  /** PTY 进程是否正在运行 */
  ptyRunning: boolean
  /** PTY 进程 ID（用于后端管理） */
  ptyId: number | null
  /** 进程退出码 */
  exitCode: number | null
  /** 错误信息 */
  error: string | null
}
```

**主要方法**:
- `handlePackageManagerChange(value: 'npm' | 'pnpm')`: 切换包管理器并校验是否已安装
- `handleBrowseDirectory()`: 打开文件夹选择对话框选择目标目录
- `handleCreate()`: 调用后端 `spawn_pty_process` 启动交互式终端进程
- `handlePtyData(data: string)`: 接收后端 PTY 输出并写入 xterm.js 终端
- `handlePtyInput(data: string)`: 将用户在 xterm.js 中的键盘输入发送到后端 PTY 进程
- `handlePtyExit(exitCode: number)`: 处理 PTY 进程退出，判断成功/失败
- `handleOpenCreatedProject()`: 扫描目标目录下新创建的项目并自动打开
- `handleRetry()`: 重置终端状态并允许重新创建
- `initXterm()`: 初始化 xterm.js 终端实例和 fit addon
- `disposeXterm()`: 销毁 xterm.js 实例和清理事件监听

**步骤流程**:
1. 选择配置（包管理器选择 + 目标目录选择）
2. 终端交互（内嵌 xterm.js 终端，用户直接与 CLI 交互完成项目配置）

**技术实现**:
- 前端使用 `@xterm/xterm` + `@xterm/addon-fit` 渲染终端界面
- 后端使用 `portable-pty` crate 创建伪终端（PTY），支持完整的交互式 CLI
- 前后端通过 Tauri 事件通信：
  - `pty-data` 事件：后端 → 前端，传输终端输出数据
  - `pty-exit` 事件：后端 → 前端，通知进程退出及退出码
  - `write_pty_input` 命令：前端 → 后端，发送用户键盘输入
  - `spawn_pty_process` 命令：前端 → 后端，启动 PTY 进程
  - `kill_pty_process` 命令：前端 → 后端，终止 PTY 进程

**UI 布局**:
```
┌─────────────────────────────────────────────────────┐
│  创建新的 VuePress 项目                              │
│                                                     │
│  步骤 1: 选择配置                                    │
│  ┌─────────────────────────────────────────────┐   │
│  │ 包管理器:  (●) pnpm  (○) npm               │   │
│  │ [✓ pnpm 已安装 v9.x.x]                     │   │
│  │                                             │   │
│  │ 项目目录:  [/path/to/dir        ] [浏览]    │   │
│  └─────────────────────────────────────────────┘   │
│                                                     │
│  步骤 2: 终端交互（点击创建后显示）                    │
│  ┌─────────────────────────────────────────────┐   │
│  │ $ pnpm create vuepress-theme-plume@latest   │   │
│  │                                             │   │
│  │ ◆ Project name: my-blog                     │   │
│  │ ◆ Select language: 简体中文                  │   │
│  │ ◆ Use TypeScript? Yes                       │   │
│  │ ...                                         │   │
│  │ (xterm.js 终端 - 用户直接交互)               │   │
│  └─────────────────────────────────────────────┘   │
│                                                     │
│  [取消]                                [创建]       │
└─────────────────────────────────────────────────────┘
```

#### EditorPane 组件

**功能**: Markdown 编辑器容器，集成 Monaco Editor

**Props**:
```typescript
interface EditorPaneProps {
  file: FileInfo | null
}
```

**State**:
```typescript
interface EditorPaneState {
  content: string
  isDirty: boolean
  cursorPosition: { line: number; column: number }
  wordCount: number
  charCount: number
}
```

**主要方法**:
- `loadFile(path: string)`: 加载文件内容
- `saveFile()`: 保存文件
- `handleContentChange(value: string)`: 处理内容变化
- `handleCursorChange(position: Position)`: 更新光标位置
- `setupMonaco()`: 初始化 Monaco Editor
- `applyTheme(theme: 'light' | 'dark')`: 应用主题

**Monaco Editor 配置**:
```typescript
const editorOptions: monaco.editor.IStandaloneEditorConstructionOptions = {
  language: 'markdown',
  theme: 'vs-dark', // 或 'vs-light'
  fontSize: 14,
  lineNumbers: 'on',
  minimap: { enabled: true },
  wordWrap: 'on',
  automaticLayout: true,
  scrollBeyondLastLine: false,
  tabSize: 2,
  insertSpaces: true,
}
```

#### PreviewPane 组件

**功能**: 嵌入 VuePress 开发服务器的 WebView 预览

**Props**: 无

**State**:
```typescript
interface PreviewPaneState {
  serverUrl: string | null
  serverStatus: 'stopped' | 'starting' | 'running' | 'error'
  errorMessage: string | null
  isLoading: boolean
}
```

**主要方法**:
- `startPreview()`: 启动预览服务器
- `stopPreview()`: 停止预览服务器
- `restartPreview()`: 重启预览服务器
- `handleServerStatusChange(status: ServerStatus)`: 处理服务器状态变化
- `loadPreviewUrl(url: string)`: 加载预览 URL

**WebView 集成**:
```vue
<template>
  <div class="preview-pane">
    <div v-if="serverStatus === 'starting'" class="loading">
      <n-spin size="large" />
      <p>正在启动 VuePress 开发服务器...</p>
    </div>
    
    <div v-else-if="serverStatus === 'error'" class="error">
      <n-alert type="error" :title="errorMessage">
        <n-button @click="restartPreview">重试</n-button>
      </n-alert>
    </div>
    
    <webview
      v-else-if="serverUrl"
      :src="serverUrl"
      class="preview-webview"
    />
  </div>
</template>
```


#### FileTree 组件

**功能**: 树形文件浏览器，支持文件操作和 Git 状态显示

**Props**:
```typescript
interface FileTreeProps {
  rootPath: string
}
```

**State**:
```typescript
interface FileTreeState {
  treeData: TreeNode[]
  selectedNode: TreeNode | null
  expandedKeys: string[]
  contextMenuVisible: boolean
  contextMenuPosition: { x: number; y: number }
  contextMenuTarget: TreeNode | null
}

interface TreeNode {
  key: string
  label: string
  path: string
  type: 'file' | 'directory'
  children?: TreeNode[]
  gitStatus?: 'modified' | 'untracked' | 'staged' | 'clean'
}
```

**主要方法**:
- `loadTree()`: 加载文件树
- `handleNodeClick(node: TreeNode)`: 处理节点点击
- `handleNodeRightClick(node: TreeNode, event: MouseEvent)`: 显示右键菜单
- `handleCreateFile(parentPath: string)`: 创建新文件
- `handleCreateFolder(parentPath: string)`: 创建新文件夹
- `handleRename(node: TreeNode)`: 重命名文件/文件夹
- `handleDelete(node: TreeNode)`: 删除文件/文件夹
- `refreshTree()`: 刷新文件树
- `updateGitStatus()`: 更新 Git 状态

**右键菜单选项**:
- 新建文件
- 新建文件夹
- 重命名
- 删除
- 在文件管理器中显示
- 复制路径

#### Toolbar 组件

**功能**: 顶部工具栏，包含常用操作按钮

**Props**: 无

**State**:
```typescript
interface ToolbarState {
  gitStatus: GitStatus
  isSaving: boolean
  isCommitting: boolean
  isPushing: boolean
}

interface GitStatus {
  branch: string
  modifiedCount: number
  untrackedCount: number
  hasRemote: boolean
}
```

**主要方法**:
- `handleSave()`: 保存当前文件
- `handleCommit()`: 提交更改
- `handlePush()`: 推送到远程
- `handleOpenSettings()`: 打开设置
- `handleToggleTheme()`: 切换主题
- `updateGitStatus()`: 更新 Git 状态

**按钮布局**:
```
[保存] [提交] [发布] | [设置] [主题切换]
```

#### StatusBar 组件

**功能**: 底部状态栏，显示文件信息和环境信息

**Props**: 无

**State**:
```typescript
interface StatusBarState {
  currentFile: string | null
  lineCount: number
  charCount: number
  cursorPosition: { line: number; column: number }
  nodeVersion: string | null
  packageManager: 'npm' | 'pnpm' | null
  serverStatus: 'stopped' | 'running'
}
```

**显示内容**:
```
[文件路径] | 行: 42, 列: 15 | 字符: 1234 | 行数: 56 | Node.js v20.11.0 | pnpm | 预览: 运行中
```

#### SettingsDialog 组件

**功能**: 应用设置界面

**Props**:
```typescript
interface SettingsDialogProps {
  visible: boolean
}
```

**State**:
```typescript
interface SettingsState {
  config: AppConfig
  isDirty: boolean
}

interface AppConfig {
  docsDirectory: string
  editorFontSize: number
  editorFontFamily: string
  autoSaveInterval: number // 0 表示禁用
  theme: 'light' | 'dark' | 'auto'
  packageManager: 'npm' | 'pnpm'
  devServerPort: number // 0 表示自动检测
  devServerCommand: string
}
```

**主要方法**:
- `loadConfig()`: 加载配置
- `saveConfig()`: 保存配置
- `resetConfig()`: 重置为默认值
- `validateConfig()`: 验证配置
- `handleBrowseDirectory()`: 浏览文件夹

**设置分类**:
1. 项目设置（文档目录）
2. 编辑器设置（字体、自动保存）
3. 外观设置（主题）
4. 环境设置（包管理器、Node.js 版本显示）
5. 预览设置（端口、启动命令）


#### ConfigManager 组件

**功能**: VuePress Theme Plume 配置管理界面

**Props**:
```typescript
interface ConfigManagerProps {
  visible: boolean
  projectPath: string
}
```

**State**:
```typescript
interface ConfigManagerState {
  configItems: PlumeConfigItem[]
  filteredItems: PlumeConfigItem[]
  searchQuery: string
  selectedCategory: string | null
  isDirty: boolean
  isLoading: boolean
}

interface PlumeConfigItem {
  key: string
  name: string
  description: string
  category: 'container' | 'code' | 'embed' | 'chart' | 'other'
  enabled: boolean
  hasOptions?: boolean
  options?: Record<string, any>
}
```

**主要方法**:
- `loadConfig()`: 加载 VuePress 配置
- `toggleItem(key: string)`: 切换配置项
- `saveConfig()`: 保存配置到文件
- `applyChanges()`: 应用更改并重启服务器
- `filterItems(query: string)`: 搜索过滤
- `selectCategory(category: string)`: 按类别过滤

**配置项分类**:
1. **容器类** (Container): hint, alert, tabs, collapse, field, timeline
2. **代码类** (Code): codeTabs, demo, repl, codepen, codeSandbox, jsfiddle
3. **嵌入类** (Embed): pdf, bilibili, youtube, artPlayer, audioReader, caniuse
4. **图表类** (Chart): chartjs, echarts, mermaid, markmap, plantuml, flowchart
5. **其他** (Other): image, math, include, annotation, abbr, mark, icons, plot, fileTree, table, chat, npmTo

**UI 布局**:
```
┌─────────────────────────────────────────────────────┐
│  VuePress Theme Plume 配置管理                       │
│  ┌─────────────────────────────────────────────┐   │
│  │ 搜索: [_________________]  [全部|容器|代码...]│   │
│  └─────────────────────────────────────────────┘   │
│                                                     │
│  容器类                                             │
│  ┌─────────────────────────────────────────────┐   │
│  │ [✓] hint - 提示容器                          │   │
│  │     支持 tip, warning, danger 等提示框       │   │
│  │ [✓] alert - GitHub 风格警告                  │   │
│  │     支持 note, important, warning 等         │   │
│  │ [ ] tabs - 内容标签页                        │   │
│  │     创建多标签页内容容器                     │   │
│  └─────────────────────────────────────────────┘   │
│                                                     │
│  [取消] [保存] [应用更改并重启]                     │
└─────────────────────────────────────────────────────┘
```

### 后端模块

#### Environment 模块

**功能**: 检测系统环境和工具版本

**Rust Commands**:

```rust
#[tauri::command]
async fn check_nodejs() -> Result<bool, String> {
    // 执行 node --version 检查 Node.js 是否安装
}

#[tauri::command]
async fn get_nodejs_version() -> Result<String, String> {
    // 返回 Node.js 版本号，如 "v20.11.0"
}

#[tauri::command]
async fn check_package_manager(manager: String) -> Result<PackageManagerInfo, String> {
    // 检查 npm 或 pnpm 是否安装并返回版本信息
}

struct PackageManagerInfo {
    name: String,
    version: String,
    installed: bool,
}
```

**实现细节**:
- 使用 `std::process::Command` 执行命令
- 解析命令输出获取版本号
- 处理命令执行失败的情况
- 支持跨平台（Windows、macOS、Linux）

#### Project 模块

**功能**: 项目创建（PTY 交互式终端）和验证

**Rust Commands**:

```rust
/// 启动 PTY 交互式进程
/// 在指定目录下通过伪终端启动包管理器的 create 命令
/// 通过 Tauri 事件将终端输出发送到前端
#[tauri::command]
async fn spawn_pty_process(
    app_handle: tauri::AppHandle,
    cwd: String,
    package_manager: String,
) -> Result<u32, String> {
    // 使用 portable-pty 创建伪终端
    // 启动命令: {package_manager} create vuepress-theme-plume@latest
    // 在后台线程中读取 PTY 输出，通过 app_handle.emit("pty-data", data) 发送到前端
    // 监控进程退出，通过 app_handle.emit("pty-exit", exit_code) 通知前端
    // 返回 PTY 进程 ID
}

/// 向 PTY 进程写入用户输入
#[tauri::command]
async fn write_pty_input(pty_id: u32, data: String) -> Result<(), String> {
    // 将用户在 xterm.js 中的键盘输入写入 PTY 的 stdin
}

/// 终止 PTY 进程
#[tauri::command]
async fn kill_pty_process(pty_id: u32) -> Result<(), String> {
    // 终止指定的 PTY 进程并清理资源
}

/// 调整 PTY 终端大小
#[tauri::command]
async fn resize_pty(pty_id: u32, cols: u16, rows: u16) -> Result<(), String> {
    // 当前端 xterm.js 终端大小变化时，同步调整 PTY 大小
}

#[tauri::command]
async fn validate_project(path: String) -> Result<ProjectValidation, String> {
    // 检查是否存在 package.json 和 .vuepress/config.ts
    // 验证是否为有效的 VuePress 项目
}

#[tauri::command]
async fn get_recent_projects() -> Result<Vec<RecentProject>, String> {
    // 从配置文件读取最近打开的项目列表
}

#[tauri::command]
async fn add_recent_project(project: RecentProject) -> Result<(), String> {
    // 添加项目到最近列表（最多保留 10 个）
}

struct ProjectValidation {
    is_valid: bool,
    has_package_json: bool,
    has_vuepress_config: bool,
    project_name: Option<String>,
}

struct RecentProject {
    name: String,
    path: String,
    last_opened: i64, // Unix timestamp
}
```

**PTY 管理实现**:
```rust
use portable_pty::{CommandBuilder, PtySize, native_pty_system};
use std::sync::{Arc, Mutex};
use std::collections::HashMap;
use tauri::Manager;

/// 全局 PTY 进程管理器
/// 使用 Tauri State 管理，存储所有活跃的 PTY 进程
pub struct PtyManager {
    /// PTY writer 映射表，key 为进程 ID
    writers: Arc<Mutex<HashMap<u32, Box<dyn portable_pty::MasterPty + Send>>>>,
    /// 下一个可用的进程 ID
    next_id: Arc<Mutex<u32>>,
}

impl PtyManager {
    pub fn new() -> Self {
        Self {
            writers: Arc::new(Mutex::new(HashMap::new())),
            next_id: Arc::new(Mutex::new(1)),
        }
    }

    /// 启动 PTY 进程
    pub fn spawn(
        &self,
        cwd: &str,
        package_manager: &str,
        app_handle: tauri::AppHandle,
    ) -> Result<u32, String> {
        let pty_system = native_pty_system();

        // 创建 PTY 对，设置初始终端大小
        let pair = pty_system.openpty(PtySize {
            rows: 24,
            cols: 80,
            pixel_width: 0,
            pixel_height: 0,
        }).map_err(|e| e.to_string())?;

        // 构建命令
        let mut cmd = CommandBuilder::new(package_manager);
        cmd.args(["create", "vuepress-theme-plume@latest"]);
        cmd.cwd(cwd);

        // 在 PTY 中启动子进程
        let mut child = pair.slave.spawn_command(cmd)
            .map_err(|e| e.to_string())?;

        // 分配进程 ID
        let pty_id = {
            let mut id = self.next_id.lock().unwrap();
            let current = *id;
            *id += 1;
            current
        };

        // 保存 master PTY 用于后续写入
        let master = pair.master;
        let mut reader = master.try_clone_reader()
            .map_err(|e| e.to_string())?;

        self.writers.lock().unwrap().insert(pty_id, master);

        // 后台线程：读取 PTY 输出并发送到前端
        let app_handle_clone = app_handle.clone();
        std::thread::spawn(move || {
            let mut buf = [0u8; 4096];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break, // EOF
                    Ok(n) => {
                        let data = String::from_utf8_lossy(&buf[..n]).to_string();
                        let _ = app_handle_clone.emit("pty-data", &data);
                    }
                    Err(_) => break,
                }
            }
        });

        // 后台线程：监控进程退出
        let writers = self.writers.clone();
        std::thread::spawn(move || {
            let exit_status = child.wait();
            let exit_code = exit_status
                .map(|s| s.exit_code() as i32)
                .unwrap_or(-1);
            let _ = app_handle.emit("pty-exit", exit_code);
            // 清理 writer
            writers.lock().unwrap().remove(&pty_id);
        });

        Ok(pty_id)
    }

    /// 向 PTY 写入数据
    pub fn write(&self, pty_id: u32, data: &str) -> Result<(), String> {
        let mut writers = self.writers.lock().unwrap();
        if let Some(master) = writers.get_mut(&pty_id) {
            master.write_all(data.as_bytes())
                .map_err(|e| e.to_string())
        } else {
            Err("PTY 进程不存在".to_string())
        }
    }

    /// 调整 PTY 大小
    pub fn resize(&self, pty_id: u32, cols: u16, rows: u16) -> Result<(), String> {
        let writers = self.writers.lock().unwrap();
        if let Some(master) = writers.get(&pty_id) {
            master.resize(PtySize {
                rows, cols,
                pixel_width: 0, pixel_height: 0,
            }).map_err(|e| e.to_string())
        } else {
            Err("PTY 进程不存在".to_string())
        }
    }
}
```

**依赖**:
- Rust: `portable-pty` crate（跨平台 PTY 支持）
- 前端: `@xterm/xterm` + `@xterm/addon-fit`（终端渲染）


#### FileSystem 模块

**功能**: 文件系统操作和监控

**Rust Commands**:

```rust
#[tauri::command]
async fn read_file(path: String) -> Result<String, String> {
    // 读取文件内容并返回字符串
}

#[tauri::command]
async fn write_file(path: String, content: String) -> Result<(), String> {
    // 写入文件内容
}

#[tauri::command]
async fn get_directory_tree(path: String) -> Result<Vec<TreeNode>, String> {
    // 递归读取目录结构并返回树形数据
}

#[tauri::command]
async fn create_file(path: String) -> Result<(), String> {
    // 创建新文件
}

#[tauri::command]
async fn create_directory(path: String) -> Result<(), String> {
    // 创建新目录
}

#[tauri::command]
async fn rename_path(old_path: String, new_path: String) -> Result<(), String> {
    // 重命名文件或目录
}

#[tauri::command]
async fn delete_path(path: String) -> Result<(), String> {
    // 删除文件或目录
}

#[tauri::command]
async fn watch_directory(path: String) -> Result<(), String> {
    // 开始监控目录变化
    // 使用 notify crate 实现文件系统监控
    // 通过 Tauri event 发送变化通知到前端
}
```

**文件监控实现**:
```rust
use notify::{Watcher, RecursiveMode, Event};
use tauri::Manager;

pub fn setup_file_watcher(app_handle: tauri::AppHandle, path: String) {
    let mut watcher = notify::recommended_watcher(move |res: Result<Event, _>| {
        match res {
            Ok(event) => {
                // 发送事件到前端
                app_handle.emit_all("file-changed", event).unwrap();
            }
            Err(e) => eprintln!("Watch error: {:?}", e),
        }
    }).unwrap();
    
    watcher.watch(Path::new(&path), RecursiveMode::Recursive).unwrap();
}
```

#### Git 模块

**功能**: Git 版本控制操作

**Rust Commands**:

```rust
#[tauri::command]
async fn git_get_status(repo_path: String) -> Result<GitStatus, String> {
    // 获取 Git 仓库状态
    // 使用 git2-rs crate
}

#[tauri::command]
async fn git_stage_all(repo_path: String) -> Result<(), String> {
    // 暂存所有更改 (git add .)
}

#[tauri::command]
async fn git_commit(repo_path: String, message: String) -> Result<String, String> {
    // 创建提交并返回 commit hash
}

#[tauri::command]
async fn git_push(repo_path: String) -> Result<(), String> {
    // 推送到远程仓库
}

#[tauri::command]
async fn git_init(repo_path: String) -> Result<(), String> {
    // 初始化 Git 仓库
}

#[tauri::command]
async fn git_check_remote(repo_path: String) -> Result<bool, String> {
    // 检查是否配置了远程仓库
}

struct GitStatus {
    branch: String,
    modified_files: Vec<String>,
    untracked_files: Vec<String>,
    staged_files: Vec<String>,
    has_remote: bool,
}
```

**Git 操作实现**:
```rust
use git2::{Repository, StatusOptions};

pub fn get_git_status(repo_path: &str) -> Result<GitStatus, git2::Error> {
    let repo = Repository::open(repo_path)?;
    let head = repo.head()?;
    let branch = head.shorthand().unwrap_or("HEAD").to_string();
    
    let mut opts = StatusOptions::new();
    opts.include_untracked(true);
    let statuses = repo.statuses(Some(&mut opts))?;
    
    let mut modified = Vec::new();
    let mut untracked = Vec::new();
    let mut staged = Vec::new();
    
    for entry in statuses.iter() {
        let path = entry.path().unwrap().to_string();
        let status = entry.status();
        
        if status.is_wt_modified() || status.is_wt_deleted() {
            modified.push(path.clone());
        }
        if status.is_wt_new() {
            untracked.push(path.clone());
        }
        if status.is_index_new() || status.is_index_modified() {
            staged.push(path);
        }
    }
    
    let has_remote = repo.find_remote("origin").is_ok();
    
    Ok(GitStatus {
        branch,
        modified_files: modified,
        untracked_files: untracked,
        staged_files: staged,
        has_remote,
    })
}
```


#### Process 模块

**功能**: VuePress 开发服务器进程管理

**Rust Commands**:

```rust
#[tauri::command]
async fn start_dev_server(
    project_path: String,
    command: String,
    package_manager: String
) -> Result<ServerInfo, String> {
    // 启动 VuePress 开发服务器
    // 返回服务器 URL 和进程 ID
}

#[tauri::command]
async fn stop_dev_server(pid: u32) -> Result<(), String> {
    // 停止开发服务器进程
}

#[tauri::command]
async fn get_server_status(pid: u32) -> Result<ServerStatus, String> {
    // 检查服务器进程状态
}

#[tauri::command]
async fn find_available_port(start_port: u16) -> Result<u16, String> {
    // 查找可用端口
}

struct ServerInfo {
    pid: u32,
    url: String,
    port: u16,
}

struct ServerStatus {
    running: bool,
    pid: u32,
    uptime: u64, // 秒
}
```

**进程管理实现**:
```rust
use std::process::{Command, Child, Stdio};
use std::sync::{Arc, Mutex};
use tauri::Manager;

pub struct DevServerManager {
    process: Arc<Mutex<Option<Child>>>,
}

impl DevServerManager {
    pub fn start(
        &self,
        project_path: &str,
        command: &str,
        package_manager: &str,
        app_handle: tauri::AppHandle,
    ) -> Result<ServerInfo, String> {
        // 构建命令
        let cmd = format!("{} run {}", package_manager, command);
        
        // 启动进程
        let mut child = Command::new(package_manager)
            .args(&["run", command])
            .current_dir(project_path)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        
        let pid = child.id();
        
        // 监控输出以获取服务器 URL
        let stdout = child.stdout.take().unwrap();
        let app_handle_clone = app_handle.clone();
        
        std::thread::spawn(move || {
            use std::io::{BufRead, BufReader};
            let reader = BufReader::new(stdout);
            
            for line in reader.lines() {
                if let Ok(line) = line {
                    // 发送日志到前端
                    app_handle_clone.emit_all("server-log", &line).unwrap();
                    
                    // 解析 URL
                    if line.contains("http://localhost:") {
                        // 提取 URL 并发送到前端
                        if let Some(url) = extract_url(&line) {
                            app_handle_clone.emit_all("server-ready", url).unwrap();
                        }
                    }
                }
            }
        });
        
        // 保存进程引用
        *self.process.lock().unwrap() = Some(child);
        
        Ok(ServerInfo {
            pid,
            url: String::new(), // 将通过事件异步返回
            port: 0,
        })
    }
    
    pub fn stop(&self) -> Result<(), String> {
        let mut process = self.process.lock().unwrap();
        if let Some(mut child) = process.take() {
            child.kill().map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

fn extract_url(line: &str) -> Option<String> {
    // 从日志行中提取 URL
    // 例如: "  ➜  Local:   http://localhost:5173/"
    if let Some(start) = line.find("http://") {
        if let Some(end) = line[start..].find(char::is_whitespace) {
            return Some(line[start..start + end].to_string());
        }
        return Some(line[start..].trim().to_string());
    }
    None
}
```

#### Config 模块

**功能**: VuePress 配置文件解析和修改

**Rust Commands**:

```rust
#[tauri::command]
async fn parse_vuepress_config(config_path: String) -> Result<VuePressConfig, String> {
    // 解析 .vuepress/config.ts 文件
    // 提取 theme.markdown 配置
}

#[tauri::command]
async fn update_markdown_config(
    config_path: String,
    updates: HashMap<String, bool>
) -> Result<(), String> {
    // 更新 markdown 配置项
    // 保持文件格式和其他配置不变
}

#[tauri::command]
async fn get_plume_config_items() -> Result<Vec<PlumeConfigItem>, String> {
    // 返回所有可配置的 Plume 配置项
}

struct VuePressConfig {
    markdown: HashMap<String, serde_json::Value>,
}
```

**配置解析实现**:
```rust
use swc_ecma_parser::{Parser, StringInput, Syntax, TsConfig};
use swc_ecma_ast::*;

pub fn parse_config(config_path: &str) -> Result<VuePressConfig, String> {
    // 读取文件
    let content = std::fs::read_to_string(config_path)
        .map_err(|e| e.to_string())?;
    
    // 使用 SWC 解析 TypeScript
    let syntax = Syntax::Typescript(TsConfig {
        tsx: false,
        decorators: false,
        ..Default::default()
    });
    
    // 解析 AST
    // 查找 theme.markdown 对象
    // 提取配置项
    
    // 简化实现：使用正则表达式
    let markdown_config = extract_markdown_config(&content)?;
    
    Ok(VuePressConfig {
        markdown: markdown_config,
    })
}

pub fn update_config(
    config_path: &str,
    updates: HashMap<String, bool>
) -> Result<(), String> {
    let content = std::fs::read_to_string(config_path)
        .map_err(|e| e.to_string())?;
    
    let mut new_content = content.clone();
    
    // 对每个更新项，替换配置值
    for (key, value) in updates {
        let pattern = format!(r"{}: (true|false)", key);
        let replacement = format!("{}: {}", key, value);
        new_content = regex::Regex::new(&pattern)
            .unwrap()
            .replace(&new_content, replacement.as_str())
            .to_string();
    }
    
    // 写回文件
    std::fs::write(config_path, new_content)
        .map_err(|e| e.to_string())?;
    
    Ok(())
}
```


## 数据模型

### 前端数据模型

#### Project 模型

```typescript
interface Project {
  name: string
  path: string
  configPath: string
  docsPath: string
  isValid: boolean
  lastOpened: number
}

interface ProjectConfig {
  /** 选择的包管理器 */
  packageManager: 'npm' | 'pnpm'
  /** 项目目标目录（父目录） */
  targetDir: string
}
```

#### File 模型

```typescript
interface FileInfo {
  path: string
  name: string
  type: 'file' | 'directory'
  size: number
  modified: number
  gitStatus?: GitFileStatus
}

type GitFileStatus = 'modified' | 'untracked' | 'staged' | 'clean' | 'deleted'

interface TreeNode {
  key: string
  label: string
  path: string
  type: 'file' | 'directory'
  children?: TreeNode[]
  gitStatus?: GitFileStatus
  isExpanded?: boolean
}
```

#### Editor 模型

```typescript
interface EditorState {
  currentFile: FileInfo | null
  content: string
  isDirty: boolean
  cursorPosition: Position
  selection: Selection | null
  history: EditorHistory
}

interface Position {
  line: number
  column: number
}

interface Selection {
  start: Position
  end: Position
}

interface EditorHistory {
  undoStack: string[]
  redoStack: string[]
  maxSize: number
}
```

#### Git 模型

```typescript
interface GitStatus {
  branch: string
  modifiedFiles: string[]
  untrackedFiles: string[]
  stagedFiles: string[]
  hasRemote: boolean
  ahead: number
  behind: number
}

interface GitCommit {
  hash: string
  message: string
  author: string
  date: number
}

interface GitOperation {
  type: 'stage' | 'commit' | 'push' | 'pull'
  status: 'pending' | 'running' | 'success' | 'error'
  error?: string
}
```

#### Preview 模型

```typescript
interface PreviewState {
  serverUrl: string | null
  serverPid: number | null
  status: ServerStatus
  port: number
  logs: string[]
  error: string | null
}

type ServerStatus = 'stopped' | 'starting' | 'running' | 'error'

interface ServerInfo {
  pid: number
  url: string
  port: number
  startTime: number
}
```

#### Config 模型

```typescript
interface AppConfig {
  docsDirectory: string
  editor: EditorConfig
  appearance: AppearanceConfig
  environment: EnvironmentConfig
  preview: PreviewConfig
  recentProjects: RecentProject[]
}

interface EditorConfig {
  fontSize: number
  fontFamily: string
  tabSize: number
  insertSpaces: boolean
  wordWrap: boolean
  minimap: boolean
  autoSave: boolean
  autoSaveInterval: number
}

interface AppearanceConfig {
  theme: 'light' | 'dark' | 'auto'
  language: 'zh-CN' | 'en-US'
}

interface EnvironmentConfig {
  nodeVersion: string | null
  packageManager: 'npm' | 'pnpm'
  packageManagerVersion: string | null
}

interface PreviewConfig {
  port: number
  command: string
  autoStart: boolean
}

interface RecentProject {
  name: string
  path: string
  lastOpened: number
}
```

#### VuePress Config 模型

```typescript
interface VuePressConfig {
  markdown: MarkdownConfig
}

interface MarkdownConfig {
  [key: string]: boolean | object
}

interface PlumeConfigItem {
  key: string
  name: string
  description: string
  category: ConfigCategory
  enabled: boolean
  hasOptions?: boolean
  options?: Record<string, any>
}

type ConfigCategory = 'container' | 'code' | 'embed' | 'chart' | 'other'

// 所有 Plume 配置项
const PLUME_CONFIG_ITEMS: PlumeConfigItem[] = [
  // 容器类
  { key: 'hint', name: '提示容器', description: '支持 tip, warning, danger 等提示框', category: 'container', enabled: true },
  { key: 'alert', name: 'GitHub 风格警告', description: '支持 note, important, warning 等', category: 'container', enabled: true },
  { key: 'tabs', name: '内容标签页', description: '创建多标签页内容容器', category: 'container', enabled: true },
  { key: 'codeTabs', name: '代码标签页', description: '创建多标签页代码容器', category: 'code', enabled: true },
  { key: 'collapse', name: '折叠面板', description: '可折叠的内容面板', category: 'container', enabled: true },
  { key: 'field', name: '字段容器', description: '显示字段信息', category: 'container', enabled: true },
  { key: 'timeline', name: '时间线', description: '时间线布局', category: 'container', enabled: true },
  
  // 代码类
  { key: 'demo', name: '演示容器', description: '代码演示容器', category: 'code', enabled: true },
  { key: 'repl', name: 'REPL 容器', description: '交互式代码执行', category: 'code', enabled: true },
  { key: 'codepen', name: 'CodePen 嵌入', description: '嵌入 CodePen 示例', category: 'code', enabled: false },
  { key: 'codeSandbox', name: 'CodeSandbox 嵌入', description: '嵌入 CodeSandbox 项目', category: 'code', enabled: false },
  { key: 'jsfiddle', name: 'JSFiddle 嵌入', description: '嵌入 JSFiddle 示例', category: 'code', enabled: false },
  
  // 嵌入类
  { key: 'pdf', name: 'PDF 嵌入', description: '嵌入 PDF 文档', category: 'embed', enabled: false },
  { key: 'bilibili', name: 'Bilibili 视频', description: '嵌入 Bilibili 视频', category: 'embed', enabled: false },
  { key: 'youtube', name: 'YouTube 视频', description: '嵌入 YouTube 视频', category: 'embed', enabled: false },
  { key: 'artPlayer', name: 'ArtPlayer 视频', description: '使用 ArtPlayer 播放视频', category: 'embed', enabled: false },
  { key: 'audioReader', name: '音频播放器', description: '音频文件播放器', category: 'embed', enabled: false },
  { key: 'caniuse', name: 'Can I Use 嵌入', description: '嵌入浏览器兼容性表格', category: 'embed', enabled: false },
  
  // 图表类
  { key: 'chartjs', name: 'Chart.js 图表', description: '使用 Chart.js 创建图表', category: 'chart', enabled: false },
  { key: 'echarts', name: 'ECharts 图表', description: '使用 ECharts 创建图表', category: 'chart', enabled: false },
  { key: 'mermaid', name: 'Mermaid 图表', description: '使用 Mermaid 创建流程图', category: 'chart', enabled: true },
  { key: 'markmap', name: 'Markmap 思维导图', description: '创建思维导图', category: 'chart', enabled: false },
  { key: 'plantuml', name: 'PlantUML 图表', description: '使用 PlantUML 创建 UML 图', category: 'chart', enabled: false },
  { key: 'flowchart', name: 'Flowchart 流程图', description: '创建流程图', category: 'chart', enabled: false },
  
  // 其他
  { key: 'image', name: '图片增强', description: '图片懒加载、缩放等功能', category: 'other', enabled: true },
  { key: 'math', name: '数学公式', description: '支持 LaTeX 数学公式', category: 'other', enabled: true },
  { key: 'include', name: '文件包含', description: '包含其他 Markdown 文件', category: 'other', enabled: true },
  { key: 'annotation', name: '内容注释', description: '添加注释和批注', category: 'other', enabled: false },
  { key: 'abbr', name: '缩写', description: '缩写定义和提示', category: 'other', enabled: false },
  { key: 'mark', name: '标记文本', description: '高亮标记文本', category: 'other', enabled: true },
  { key: 'icons', name: '图标支持', description: '使用图标库', category: 'other', enabled: true },
  { key: 'plot', name: '隐藏文本', description: '可展开的隐藏文本', category: 'other', enabled: false },
  { key: 'fileTree', name: '文件树', description: '显示文件树结构', category: 'other', enabled: true },
  { key: 'table', name: '表格增强', description: '增强的表格功能', category: 'other', enabled: true },
  { key: 'chat', name: '聊天记录', description: '聊天对话样式', category: 'other', enabled: false },
  { key: 'npmTo', name: 'npm 包容器', description: '显示 npm 包信息', category: 'other', enabled: false },
]
```

### 后端数据模型

#### Rust Structs

```rust
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Serialize, Deserialize)]
pub struct PackageManagerInfo {
    pub name: String,
    pub version: String,
    pub installed: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ProjectConfig {
    pub parent_dir: String,
    pub project_name: String,
    pub site_name: String,
    pub site_description: String,
    pub use_multi_language: bool,
    pub default_language: String,
    pub use_typescript: bool,
    pub bundler: String,
    pub deployment: String,
    pub init_git: bool,
    pub auto_install: bool,
    pub template: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ProjectValidation {
    pub is_valid: bool,
    pub has_package_json: bool,
    pub has_vuepress_config: bool,
    pub project_name: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RecentProject {
    pub name: String,
    pub path: String,
    pub last_opened: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TreeNode {
    pub key: String,
    pub label: String,
    pub path: String,
    pub node_type: String, // "file" or "directory"
    pub children: Option<Vec<TreeNode>>,
    pub git_status: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GitStatus {
    pub branch: String,
    pub modified_files: Vec<String>,
    pub untracked_files: Vec<String>,
    pub staged_files: Vec<String>,
    pub has_remote: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ServerInfo {
    pub pid: u32,
    pub url: String,
    pub port: u16,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ServerStatus {
    pub running: bool,
    pub pid: u32,
    pub uptime: u64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct VuePressConfig {
    pub markdown: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PlumeConfigItem {
    pub key: String,
    pub name: String,
    pub description: String,
    pub category: String,
    pub enabled: bool,
    pub has_options: Option<bool>,
    pub options: Option<HashMap<String, serde_json::Value>>,
}
```


## API 设计

### Tauri IPC API

#### Environment API

```typescript
// 检查 Node.js 是否安装
invoke<boolean>('check_nodejs')

// 获取 Node.js 版本
invoke<string>('get_nodejs_version')

// 检查包管理器
invoke<PackageManagerInfo>('check_package_manager', { manager: 'npm' | 'pnpm' })
```

#### Project API

```typescript
// 创建 VuePress 项目
invoke<ProjectCreationResult>('create_vuepress_project', { config: ProjectConfig })

// 验证项目
invoke<ProjectValidation>('validate_project', { path: string })

// 获取最近项目
invoke<RecentProject[]>('get_recent_projects')

// 添加最近项目
invoke<void>('add_recent_project', { project: RecentProject })
```

#### FileSystem API

```typescript
// 读取文件
invoke<string>('read_file', { path: string })

// 写入文件
invoke<void>('write_file', { path: string, content: string })

// 获取目录树
invoke<TreeNode[]>('get_directory_tree', { path: string })

// 创建文件
invoke<void>('create_file', { path: string })

// 创建目录
invoke<void>('create_directory', { path: string })

// 重命名
invoke<void>('rename_path', { oldPath: string, newPath: string })

// 删除
invoke<void>('delete_path', { path: string })

// 监控目录
invoke<void>('watch_directory', { path: string })
```

#### Git API

```typescript
// 获取 Git 状态
invoke<GitStatus>('git_get_status', { repoPath: string })

// 暂存所有更改
invoke<void>('git_stage_all', { repoPath: string })

// 提交
invoke<string>('git_commit', { repoPath: string, message: string })

// 推送
invoke<void>('git_push', { repoPath: string })

// 初始化仓库
invoke<void>('git_init', { repoPath: string })

// 检查远程仓库
invoke<boolean>('git_check_remote', { repoPath: string })
```

#### Process API

```typescript
// 启动开发服务器
invoke<ServerInfo>('start_dev_server', {
  projectPath: string,
  command: string,
  packageManager: string
})

// 停止开发服务器
invoke<void>('stop_dev_server', { pid: number })

// 获取服务器状态
invoke<ServerStatus>('get_server_status', { pid: number })

// 查找可用端口
invoke<number>('find_available_port', { startPort: number })
```

#### Config API

```typescript
// 解析 VuePress 配置
invoke<VuePressConfig>('parse_vuepress_config', { configPath: string })

// 更新 Markdown 配置
invoke<void>('update_markdown_config', {
  configPath: string,
  updates: Record<string, boolean>
})

// 获取 Plume 配置项
invoke<PlumeConfigItem[]>('get_plume_config_items')
```

### Tauri Event API

#### 文件系统事件

```typescript
// 监听文件变化
listen<FileChangeEvent>('file-changed', (event) => {
  console.log('File changed:', event.payload)
})

interface FileChangeEvent {
  path: string
  type: 'created' | 'modified' | 'deleted' | 'renamed'
}
```

#### 服务器事件

```typescript
// 监听服务器日志
listen<string>('server-log', (event) => {
  console.log('Server log:', event.payload)
})

// 监听服务器就绪
listen<string>('server-ready', (event) => {
  console.log('Server ready at:', event.payload)
})

// 监听服务器错误
listen<string>('server-error', (event) => {
  console.error('Server error:', event.payload)
})
```

### 前端 Service API

#### EnvironmentService

```typescript
class EnvironmentService {
  async checkEnvironment(): Promise<EnvironmentInfo>
  async getNodeVersion(): Promise<string>
  async getPackageManager(): Promise<PackageManagerInfo>
  async validateEnvironment(): Promise<ValidationResult>
}
```

#### ProjectService

```typescript
class ProjectService {
  async createProject(config: ProjectConfig): Promise<Project>
  async openProject(path: string): Promise<Project>
  async validateProject(path: string): Promise<ProjectValidation>
  async getRecentProjects(): Promise<RecentProject[]>
  async addRecentProject(project: RecentProject): Promise<void>
}
```

#### FileService

```typescript
class FileService {
  async readFile(path: string): Promise<string>
  async writeFile(path: string, content: string): Promise<void>
  async getDirectoryTree(path: string): Promise<TreeNode[]>
  async createFile(path: string): Promise<void>
  async createDirectory(path: string): Promise<void>
  async rename(oldPath: string, newPath: string): Promise<void>
  async delete(path: string): Promise<void>
  async watchDirectory(path: string): Promise<void>
}
```

#### GitService

```typescript
class GitService {
  async getStatus(repoPath: string): Promise<GitStatus>
  async stageAll(repoPath: string): Promise<void>
  async commit(repoPath: string, message: string): Promise<string>
  async push(repoPath: string): Promise<void>
  async init(repoPath: string): Promise<void>
  async checkRemote(repoPath: string): Promise<boolean>
}
```

#### ProcessService

```typescript
class ProcessService {
  async startDevServer(
    projectPath: string,
    command: string,
    packageManager: string
  ): Promise<ServerInfo>
  async stopDevServer(pid: number): Promise<void>
  async getServerStatus(pid: number): Promise<ServerStatus>
  async findAvailablePort(startPort: number): Promise<number>
}
```

#### ConfigService

```typescript
class ConfigService {
  async parseVuePressConfig(configPath: string): Promise<VuePressConfig>
  async updateMarkdownConfig(
    configPath: string,
    updates: Record<string, boolean>
  ): Promise<void>
  async getPlumeConfigItems(): Promise<PlumeConfigItem[]>
  async loadAppConfig(): Promise<AppConfig>
  async saveAppConfig(config: AppConfig): Promise<void>
}
```

## 状态管理

### Pinia Stores

#### useProjectStore

```typescript
export const useProjectStore = defineStore('project', {
  state: () => ({
    currentProject: null as Project | null,
    recentProjects: [] as RecentProject[],
    isLoading: false,
    error: null as string | null,
  }),
  
  getters: {
    hasProject: (state) => state.currentProject !== null,
    projectPath: (state) => state.currentProject?.path,
    projectName: (state) => state.currentProject?.name,
  },
  
  actions: {
    async createProject(config: ProjectConfig) {
      this.isLoading = true
      try {
        const project = await ProjectService.createProject(config)
        this.currentProject = project
        await this.addRecentProject(project)
      } catch (error) {
        this.error = error.message
        throw error
      } finally {
        this.isLoading = false
      }
    },
    
    async openProject(path: string) {
      this.isLoading = true
      try {
        const project = await ProjectService.openProject(path)
        this.currentProject = project
        await this.addRecentProject(project)
      } catch (error) {
        this.error = error.message
        throw error
      } finally {
        this.isLoading = false
      }
    },
    
    async loadRecentProjects() {
      this.recentProjects = await ProjectService.getRecentProjects()
    },
    
    async addRecentProject(project: Project) {
      const recent: RecentProject = {
        name: project.name,
        path: project.path,
        lastOpened: Date.now(),
      }
      await ProjectService.addRecentProject(recent)
      await this.loadRecentProjects()
    },
  },
})
```

#### useEditorStore

```typescript
export const useEditorStore = defineStore('editor', {
  state: () => ({
    currentFile: null as FileInfo | null,
    content: '',
    isDirty: false,
    cursorPosition: { line: 1, column: 1 },
    selection: null as Selection | null,
    history: {
      undoStack: [],
      redoStack: [],
      maxSize: 100,
    },
  }),
  
  getters: {
    hasUnsavedChanges: (state) => state.isDirty,
    canUndo: (state) => state.history.undoStack.length > 0,
    canRedo: (state) => state.history.redoStack.length > 0,
  },
  
  actions: {
    async loadFile(path: string) {
      const content = await FileService.readFile(path)
      this.content = content
      this.currentFile = { path, name: path.split('/').pop()!, type: 'file', size: 0, modified: 0 }
      this.isDirty = false
    },
    
    async saveFile() {
      if (!this.currentFile) return
      await FileService.writeFile(this.currentFile.path, this.content)
      this.isDirty = false
    },
    
    updateContent(content: string) {
      this.content = content
      this.isDirty = true
    },
    
    updateCursorPosition(position: Position) {
      this.cursorPosition = position
    },
  },
})
```


#### useFileSystemStore

```typescript
export const useFileSystemStore = defineStore('fileSystem', {
  state: () => ({
    treeData: [] as TreeNode[],
    selectedNode: null as TreeNode | null,
    expandedKeys: [] as string[],
    isLoading: false,
  }),
  
  getters: {
    selectedPath: (state) => state.selectedNode?.path,
  },
  
  actions: {
    async loadTree(path: string) {
      this.isLoading = true
      try {
        this.treeData = await FileService.getDirectoryTree(path)
      } finally {
        this.isLoading = false
      }
    },
    
    async createFile(parentPath: string, name: string) {
      const path = `${parentPath}/${name}`
      await FileService.createFile(path)
      await this.refreshTree()
    },
    
    async createDirectory(parentPath: string, name: string) {
      const path = `${parentPath}/${name}`
      await FileService.createDirectory(path)
      await this.refreshTree()
    },
    
    async rename(oldPath: string, newPath: string) {
      await FileService.rename(oldPath, newPath)
      await this.refreshTree()
    },
    
    async delete(path: string) {
      await FileService.delete(path)
      await this.refreshTree()
    },
    
    async refreshTree() {
      const projectStore = useProjectStore()
      if (projectStore.projectPath) {
        await this.loadTree(projectStore.projectPath)
      }
    },
    
    selectNode(node: TreeNode) {
      this.selectedNode = node
    },
    
    toggleExpanded(key: string) {
      const index = this.expandedKeys.indexOf(key)
      if (index > -1) {
        this.expandedKeys.splice(index, 1)
      } else {
        this.expandedKeys.push(key)
      }
    },
  },
})
```

#### useGitStore

```typescript
export const useGitStore = defineStore('git', {
  state: () => ({
    status: null as GitStatus | null,
    isOperating: false,
    currentOperation: null as GitOperation | null,
  }),
  
  getters: {
    hasChanges: (state) => {
      if (!state.status) return false
      return state.status.modifiedFiles.length > 0 || 
             state.status.untrackedFiles.length > 0
    },
    changeCount: (state) => {
      if (!state.status) return 0
      return state.status.modifiedFiles.length + 
             state.status.untrackedFiles.length
    },
  },
  
  actions: {
    async loadStatus() {
      const projectStore = useProjectStore()
      if (!projectStore.projectPath) return
      
      try {
        this.status = await GitService.getStatus(projectStore.projectPath)
      } catch (error) {
        console.error('Failed to load git status:', error)
      }
    },
    
    async stageAll() {
      const projectStore = useProjectStore()
      if (!projectStore.projectPath) return
      
      this.isOperating = true
      this.currentOperation = { type: 'stage', status: 'running' }
      
      try {
        await GitService.stageAll(projectStore.projectPath)
        await this.loadStatus()
        this.currentOperation.status = 'success'
      } catch (error) {
        this.currentOperation.status = 'error'
        this.currentOperation.error = error.message
        throw error
      } finally {
        this.isOperating = false
      }
    },
    
    async commit(message: string) {
      const projectStore = useProjectStore()
      if (!projectStore.projectPath) return
      
      this.isOperating = true
      this.currentOperation = { type: 'commit', status: 'running' }
      
      try {
        await this.stageAll()
        const hash = await GitService.commit(projectStore.projectPath, message)
        await this.loadStatus()
        this.currentOperation.status = 'success'
        return hash
      } catch (error) {
        this.currentOperation.status = 'error'
        this.currentOperation.error = error.message
        throw error
      } finally {
        this.isOperating = false
      }
    },
    
    async push() {
      const projectStore = useProjectStore()
      if (!projectStore.projectPath) return
      
      this.isOperating = true
      this.currentOperation = { type: 'push', status: 'running' }
      
      try {
        await GitService.push(projectStore.projectPath)
        await this.loadStatus()
        this.currentOperation.status = 'success'
      } catch (error) {
        this.currentOperation.status = 'error'
        this.currentOperation.error = error.message
        throw error
      } finally {
        this.isOperating = false
      }
    },
    
    async init() {
      const projectStore = useProjectStore()
      if (!projectStore.projectPath) return
      
      await GitService.init(projectStore.projectPath)
      await this.loadStatus()
    },
  },
})
```

#### usePreviewStore

```typescript
export const usePreviewStore = defineStore('preview', {
  state: () => ({
    serverInfo: null as ServerInfo | null,
    status: 'stopped' as ServerStatus,
    logs: [] as string[],
    error: null as string | null,
  }),
  
  getters: {
    isRunning: (state) => state.status === 'running',
    serverUrl: (state) => state.serverInfo?.url,
  },
  
  actions: {
    async startServer() {
      const projectStore = useProjectStore()
      const configStore = useConfigStore()
      
      if (!projectStore.projectPath) return
      
      this.status = 'starting'
      this.error = null
      this.logs = []
      
      try {
        const info = await ProcessService.startDevServer(
          projectStore.projectPath,
          configStore.config.preview.command,
          configStore.config.environment.packageManager
        )
        
        this.serverInfo = info
        this.status = 'running'
      } catch (error) {
        this.status = 'error'
        this.error = error.message
        throw error
      }
    },
    
    async stopServer() {
      if (!this.serverInfo) return
      
      try {
        await ProcessService.stopDevServer(this.serverInfo.pid)
        this.serverInfo = null
        this.status = 'stopped'
      } catch (error) {
        console.error('Failed to stop server:', error)
      }
    },
    
    async restartServer() {
      await this.stopServer()
      await this.startServer()
    },
    
    addLog(line: string) {
      this.logs.push(line)
      if (this.logs.length > 1000) {
        this.logs.shift()
      }
    },
    
    handleServerReady(url: string) {
      if (this.serverInfo) {
        this.serverInfo.url = url
      }
      this.status = 'running'
    },
    
    handleServerError(error: string) {
      this.status = 'error'
      this.error = error
    },
  },
})
```

#### useConfigStore

```typescript
export const useConfigStore = defineStore('config', {
  state: () => ({
    config: {
      docsDirectory: '',
      editor: {
        fontSize: 14,
        fontFamily: 'Monaco, Consolas, monospace',
        tabSize: 2,
        insertSpaces: true,
        wordWrap: true,
        minimap: true,
        autoSave: false,
        autoSaveInterval: 5,
      },
      appearance: {
        theme: 'auto' as 'light' | 'dark' | 'auto',
        language: 'zh-CN' as 'zh-CN' | 'en-US',
      },
      environment: {
        nodeVersion: null as string | null,
        packageManager: 'npm' as 'npm' | 'pnpm',
        packageManagerVersion: null as string | null,
      },
      preview: {
        port: 0,
        command: 'docs:dev',
        autoStart: true,
      },
      recentProjects: [] as RecentProject[],
    } as AppConfig,
  }),
  
  actions: {
    async loadConfig() {
      try {
        this.config = await ConfigService.loadAppConfig()
      } catch (error) {
        console.error('Failed to load config:', error)
      }
    },
    
    async saveConfig() {
      try {
        await ConfigService.saveAppConfig(this.config)
      } catch (error) {
        console.error('Failed to save config:', error)
        throw error
      }
    },
    
    updateEditorConfig(updates: Partial<EditorConfig>) {
      Object.assign(this.config.editor, updates)
    },
    
    updateAppearanceConfig(updates: Partial<AppearanceConfig>) {
      Object.assign(this.config.appearance, updates)
    },
    
    updatePreviewConfig(updates: Partial<PreviewConfig>) {
      Object.assign(this.config.preview, updates)
    },
  },
})
```

#### useEnvironmentStore

```typescript
export const useEnvironmentStore = defineStore('environment', {
  state: () => ({
    nodeVersion: null as string | null,
    npmInfo: null as PackageManagerInfo | null,
    pnpmInfo: null as PackageManagerInfo | null,
    isChecking: false,
  }),
  
  getters: {
    hasNodeJs: (state) => state.nodeVersion !== null,
    hasNpm: (state) => state.npmInfo?.installed ?? false,
    hasPnpm: (state) => state.pnpmInfo?.installed ?? false,
    availablePackageManagers: (state) => {
      const managers: string[] = []
      if (state.npmInfo?.installed) managers.push('npm')
      if (state.pnpmInfo?.installed) managers.push('pnpm')
      return managers
    },
  },
  
  actions: {
    async checkEnvironment() {
      this.isChecking = true
      
      try {
        // 检查 Node.js
        const hasNode = await EnvironmentService.checkEnvironment()
        if (hasNode) {
          this.nodeVersion = await EnvironmentService.getNodeVersion()
        }
        
        // 检查包管理器
        this.npmInfo = await EnvironmentService.getPackageManager('npm')
        this.pnpmInfo = await EnvironmentService.getPackageManager('pnpm')
      } catch (error) {
        console.error('Failed to check environment:', error)
      } finally {
        this.isChecking = false
      }
    },
  },
})
```


## 正确性属性

*属性是一种特征或行为，应该在系统的所有有效执行中保持为真——本质上是关于系统应该做什么的形式化陈述。属性作为人类可读规范和机器可验证正确性保证之间的桥梁。*

### 环境检测属性

**属性 1: Node.js 检测一致性**
*对于任何*系统环境状态，Node.js 检测结果应该与实际的 Node.js 安装状态一致
**验证需求: 1.1, 1.5**

**属性 2: 版本信息显示完整性**
*对于任何*已安装的 Node.js 和包管理器，应用应该在界面上显示所有检测到的版本信息
**验证需求: 1.6, 1.8**

**属性 3: 包管理器验证正确性**
*对于任何*选择的包管理器，如果该包管理器未安装，应用应该阻止使用并显示警告
**验证需求: 1.4, 10.11**

### 文件操作属性

**属性 4: 文件读写往返一致性**
*对于任何*有效的文件内容，保存后再读取应该得到相同的内容
**验证需求: 2.3**

**属性 5: 文件树更新及时性**
*对于任何*文件系统操作（创建、删除、重命名），文件树应该立即反映这些更改
**验证需求: 5.4, 9.5**

**属性 6: 文件监控检测完整性**
*对于任何*外部文件修改事件，应用应该检测到并通知用户
**验证需求: 9.1, 9.3**

**属性 7: 未保存状态指示准确性**
*对于任何*编辑器内容修改，应用应该正确显示未保存状态，保存后应该清除该状态
**验证需求: 2.4**

### 项目管理属性

**属性 8: 项目验证准确性**
*对于任何*目录路径，项目验证应该正确识别该目录是否为有效的 VuePress 项目（检查 package.json 和 .vuepress/config.ts）
**验证需求: 3.1, 4.11, 13.1**

**属性 9: 最近项目列表持久化**
*对于任何*打开的项目，该项目应该被添加到最近项目列表中，并在应用重启后仍然存在
**验证需求: 4.13, 4.14**

**属性 10: 项目创建命令正确性**
*对于任何*项目配置，应用应该根据选择的包管理器构建正确的创建命令
**验证需求: 4.4, 4.5**

### Git 操作属性

**属性 11: Git 状态显示准确性**
*对于任何*Git 仓库状态，应用显示的状态信息（分支、修改文件数、未跟踪文件数）应该与实际的 Git 状态一致
**验证需求: 6.6, 5.7**

**属性 12: Git 提交完整性**
*对于任何*一组文件更改，执行提交操作应该暂存所有更改并创建一个包含这些更改的提交
**验证需求: 6.2**

**属性 13: Git 推送前置条件检查**
*对于任何*推送操作，应用应该先检查是否存在远程仓库配置，如果不存在则阻止推送
**验证需求: 6.8**

### 进程管理属性

**属性 14: 服务器生命周期管理**
*对于任何*VuePress 开发服务器进程，应用关闭时应该自动终止该进程
**验证需求: 3.6, 13.8**

**属性 15: 服务器状态同步**
*对于任何*服务器进程状态变化，应用界面显示的状态应该与实际进程状态保持同步
**验证需求: 3.7, 13.6**

**属性 16: 端口释放完整性**
*对于任何*停止的服务器进程，应用应该确保该进程占用的端口被释放
**验证需求: 3.8**

**属性 17: 服务器切换原子性**
*对于任何*项目切换操作，应用应该先停止当前服务器再启动新服务器，不应该同时运行多个服务器
**验证需求: 13.10**

### 配置管理属性

**属性 18: 配置持久化往返一致性**
*对于任何*应用配置更改，保存后重启应用应该恢复相同的配置
**验证需求: 10.6, 10.7, 7.4, 7.5**

**属性 19: VuePress 配置修改隔离性**
*对于任何*单个 Markdown 配置项的修改，应该只影响该配置项的值，不应该改变其他配置项或文件格式
**验证需求: 14.5, 14.6**

**属性 20: 配置项分类完整性**
*对于所有* Plume 配置项，每个配置项应该被分配到一个类别（容器、代码、嵌入、图表、其他），并且可以按类别过滤
**验证需求: 14.11**

**属性 21: 配置搜索准确性**
*对于任何*搜索查询，返回的配置项应该在名称或描述中包含查询关键词
**验证需求: 14.10**

### 布局和 UI 属性

**属性 22: 窗格宽度约束**
*对于任何*分隔条拖动操作，编辑器和预览窗格的宽度都应该不小于 300 像素
**验证需求: 7.3**

**属性 23: 布局调整实时性**
*对于任何*分隔条拖动操作，两个窗格的宽度应该实时更新
**验证需求: 7.2**

**属性 24: 主题切换全局性**
*对于任何*主题切换操作，所有界面元素应该立即应用新主题
**验证需求: 8.5**

**属性 25: 工具提示显示完整性**
*对于任何*工具栏按钮，鼠标悬停时应该显示该按钮功能的工具提示
**验证需求: 8.3**

**属性 26: 状态栏信息准确性**
*对于任何*编辑器状态变化（文件路径、光标位置、字符数），状态栏应该显示准确的当前信息
**验证需求: 8.7**

### 错误处理属性

**属性 27: 文件操作失败保护**
*对于任何*文件写入失败，应用应该保留编辑器中的内容不丢失
**验证需求: 11.2**

**属性 28: 关闭前未保存检查**
*对于任何*应用关闭操作，如果存在未保存的更改，应用应该提示用户确认
**验证需求: 11.4**

**属性 29: 破坏性操作备份**
*对于任何*破坏性操作（删除文件），应用应该在执行前创建备份
**验证需求: 11.6**

### 编辑器功能属性

**属性 30: 编辑操作支持完整性**
*对于任何*常见的文本编辑操作（撤销、重做、复制、粘贴、查找、替换），编辑器应该正确执行
**验证需求: 2.5**

**属性 31: 文件内容加载准确性**
*对于任何*打开的 Markdown 文件，编辑器应该显示该文件的完整内容并应用语法高亮
**验证需求: 2.1**

**属性 32: 输入捕获实时性**
*对于任何*用户输入，编辑器应该实时捕获并更新内容
**验证需求: 2.2**

### 自动化功能属性

**属性 33: 自动保存间隔准确性**
*对于任何*启用自动保存的配置，应用应该按照配置的间隔自动保存文件
**验证需求: 10.5**

**属性 34: 防抖优化有效性**
*对于任何*快速连续的内容修改，预览更新应该使用防抖技术减少更新频率
**验证需求: 12.6**


## 错误处理

### 错误分类

#### 1. 环境错误

**Node.js 未安装**
- 检测: 启动时执行 `node --version` 命令失败
- 处理: 显示模态对话框，提供下载链接，阻止应用继续使用
- 恢复: 用户安装 Node.js 后重启应用

**包管理器未安装**
- 检测: 执行 `npm --version` 或 `pnpm --version` 失败
- 处理: 在设置界面显示警告，提供安装指南
- 恢复: 用户安装包管理器后可以使用相关功能

#### 2. 文件系统错误

**文件读取失败**
- 原因: 文件不存在、权限不足、文件被锁定
- 处理: 显示错误消息，记录详细错误日志
- 恢复: 提示用户检查文件权限或重试

**文件写入失败**
- 原因: 磁盘空间不足、权限不足、文件被锁定
- 处理: 显示错误消息，保留编辑器内容不丢失
- 恢复: 提示用户解决问题后重试保存

**目录访问失败**
- 原因: 目录不存在、权限不足
- 处理: 显示错误消息，提供选择其他目录的选项
- 恢复: 用户选择有效目录

**文件监控失败**
- 原因: 系统资源不足、权限问题
- 处理: 记录警告日志，降级为手动刷新模式
- 恢复: 提供手动刷新按钮

#### 3. Git 操作错误

**Git 未初始化**
- 检测: 目录中不存在 .git 文件夹
- 处理: 提供初始化 Git 仓库的选项
- 恢复: 用户点击初始化按钮

**Git 提交失败**
- 原因: 没有更改、提交消息为空、冲突未解决
- 处理: 显示具体错误原因，提供解决建议
- 恢复: 用户根据提示解决问题后重试

**Git 推送失败**
- 原因: 无远程仓库、网络问题、认证失败、冲突
- 处理: 显示详细错误信息，提供故障排除步骤
- 恢复: 用户解决网络或认证问题后重试

**Git 冲突**
- 检测: Git 操作返回冲突状态
- 处理: 显示冲突文件列表，提供冲突解决指导
- 恢复: 用户手动解决冲突后重新提交

#### 4. 进程管理错误

**VuePress 服务器启动失败**
- 原因: 端口被占用、依赖未安装、配置错误
- 处理: 显示错误日志，提供故障排除建议
- 恢复: 
  - 端口被占用: 自动尝试其他端口
  - 依赖未安装: 提示用户运行 `npm install`
  - 配置错误: 提供配置验证和修复建议

**VuePress 服务器崩溃**
- 检测: 进程意外退出
- 处理: 显示错误信息，提供重启选项
- 恢复: 用户点击重启按钮

**进程终止失败**
- 原因: 进程已经退出、权限不足
- 处理: 记录警告日志，尝试强制终止
- 恢复: 如果强制终止失败，提示用户手动终止进程

#### 5. 项目管理错误

**项目创建失败**
- 原因: 目录已存在、权限不足、网络问题、命令执行失败
- 处理: 显示详细错误信息，保留用户输入的配置
- 恢复: 提供重试或修改配置的选项

**项目验证失败**
- 原因: 缺少必要文件、配置文件格式错误
- 处理: 显示验证结果，询问用户是否仍要打开
- 恢复: 用户确认后以降级模式打开（部分功能不可用）

**项目打开失败**
- 原因: 目录不存在、权限不足
- 处理: 显示错误消息，从最近项目列表中移除该项目
- 恢复: 用户选择其他项目

#### 6. 配置管理错误

**配置文件解析失败**
- 原因: 文件格式错误、语法错误
- 处理: 显示错误位置，提供手动编辑选项
- 恢复: 用户手动修复配置文件或恢复默认配置

**配置文件写入失败**
- 原因: 权限不足、文件被锁定
- 处理: 显示错误消息，保留用户的配置更改
- 恢复: 提示用户解决问题后重试

**配置验证失败**
- 原因: 配置值无效、类型错误
- 处理: 显示验证错误，阻止保存无效配置
- 恢复: 用户修正配置值

### 错误处理策略

#### 1. 分层错误处理

```typescript
// 服务层捕获并转换错误
class FileService {
  async readFile(path: string): Promise<string> {
    try {
      return await invoke('read_file', { path })
    } catch (error) {
      throw new FileReadError(path, error)
    }
  }
}

// Store 层处理业务逻辑错误
export const useEditorStore = defineStore('editor', {
  actions: {
    async loadFile(path: string) {
      try {
        this.content = await FileService.readFile(path)
      } catch (error) {
        if (error instanceof FileReadError) {
          this.error = `无法读取文件: ${error.message}`
          // 记录日志
          console.error('File read error:', error)
        }
        throw error
      }
    }
  }
})

// 组件层显示用户友好的错误消息
async function handleOpenFile(path: string) {
  try {
    await editorStore.loadFile(path)
  } catch (error) {
    if (error instanceof FileReadError) {
      ElMessage.error({
        message: '文件读取失败，请检查文件权限',
        duration: 5000,
      })
    } else {
      ElMessage.error('发生未知错误')
    }
  }
}
```

#### 2. 错误恢复机制

**自动重试**
- 适用场景: 网络请求、临时性错误
- 策略: 指数退避重试（1s, 2s, 4s）
- 最大重试次数: 3 次

**降级处理**
- 文件监控失败 → 手动刷新模式
- 预览服务器失败 → 仅编辑模式
- Git 功能失败 → 仅文件编辑功能

**数据保护**
- 编辑器内容自动保存到本地存储
- 配置更改失败时保留内存中的配置
- 文件操作失败时不修改原文件

#### 3. 错误日志

**日志级别**
- ERROR: 导致功能失败的错误
- WARN: 不影响核心功能的警告
- INFO: 重要操作的信息记录
- DEBUG: 调试信息

**日志内容**
- 时间戳
- 错误类型
- 错误消息
- 堆栈跟踪
- 用户操作上下文

**日志存储**
- 位置: 应用数据目录 `~/.tauri-kb/logs/`
- 文件名: `app-YYYY-MM-DD.log`
- 轮转策略: 每天一个文件，保留最近 7 天

#### 4. 用户通知

**错误消息设计原则**
- 清晰: 使用简单易懂的语言
- 具体: 说明具体的错误原因
- 可操作: 提供解决建议或操作按钮
- 友好: 避免技术术语和责备语气

**通知类型**
- 模态对话框: 阻塞性错误（如 Node.js 未安装）
- Toast 消息: 非阻塞性错误（如文件保存失败）
- 内联提示: 表单验证错误
- 状态栏提示: 后台操作状态


## 测试策略

### 测试方法

本应用采用**双重测试方法**：单元测试和基于属性的测试相结合，以确保全面的代码覆盖和正确性验证。

#### 单元测试

**用途**:
- 验证特定示例和边缘情况
- 测试组件集成点
- 验证错误条件处理

**重点领域**:
- UI 组件的特定交互场景
- 错误处理逻辑
- 边缘情况（空输入、大文件、特殊字符）
- 集成点（Tauri IPC 调用）

**注意**: 避免编写过多的单元测试。基于属性的测试已经通过随机化覆盖了大量输入，单元测试应该专注于特定场景。

#### 基于属性的测试

**用途**:
- 验证在所有输入下都成立的通用属性
- 通过随机化实现全面的输入覆盖
- 发现边缘情况和意外行为

**配置**:
- 测试库: 
  - 前端 (TypeScript): `fast-check`
  - 后端 (Rust): `proptest` 或 `quickcheck`
- 每个属性测试最少运行 100 次迭代
- 每个测试必须引用设计文档中的属性

**标签格式**:
```typescript
// Feature: tauri-knowledge-base, Property 4: 文件读写往返一致性
test('file read-write round trip', () => {
  fc.assert(
    fc.property(fc.string(), async (content) => {
      const path = '/tmp/test.md'
      await writeFile(path, content)
      const readContent = await readFile(path)
      expect(readContent).toBe(content)
    }),
    { numRuns: 100 }
  )
})
```

### 测试覆盖范围

#### 前端测试

**1. 组件测试 (Vitest + Vue Test Utils)**

```typescript
// WelcomeScreen.spec.ts
describe('WelcomeScreen', () => {
  it('should display create and open project buttons', () => {
    const wrapper = mount(WelcomeScreen)
    expect(wrapper.find('[data-test="create-project"]').exists()).toBe(true)
    expect(wrapper.find('[data-test="open-project"]').exists()).toBe(true)
  })
  
  it('should display recent projects list', async () => {
    const recentProjects = [
      { name: 'Project A', path: '/path/a', lastOpened: Date.now() }
    ]
    const wrapper = mount(WelcomeScreen, {
      global: {
        plugins: [createTestingPinia({
          initialState: {
            project: { recentProjects }
          }
        })]
      }
    })
    expect(wrapper.text()).toContain('Project A')
  })
})

// EditorPane.spec.ts
describe('EditorPane', () => {
  it('should load file content', async () => {
    const wrapper = mount(EditorPane)
    await wrapper.vm.loadFile('/test.md')
    expect(wrapper.vm.content).toBeDefined()
  })
  
  it('should mark as dirty when content changes', async () => {
    const wrapper = mount(EditorPane)
    await wrapper.vm.loadFile('/test.md')
    wrapper.vm.updateContent('new content')
    expect(wrapper.vm.isDirty).toBe(true)
  })
})
```

**2. Store 测试 (Pinia Testing)**

```typescript
// projectStore.spec.ts
describe('useProjectStore', () => {
  it('should add project to recent list after opening', async () => {
    const store = useProjectStore(createPinia())
    await store.openProject('/path/to/project')
    expect(store.recentProjects).toHaveLength(1)
    expect(store.recentProjects[0].path).toBe('/path/to/project')
  })
  
  // Feature: tauri-knowledge-base, Property 9: 最近项目列表持久化
  it('property: recent projects persist across restarts', async () => {
    await fc.assert(
      fc.asyncProperty(
        fc.array(fc.record({
          name: fc.string(),
          path: fc.string(),
          lastOpened: fc.integer()
        })),
        async (projects) => {
          const store = useProjectStore(createPinia())
          for (const project of projects) {
            await store.addRecentProject(project)
          }
          
          // Simulate restart
          const newStore = useProjectStore(createPinia())
          await newStore.loadRecentProjects()
          
          expect(newStore.recentProjects).toEqual(
            expect.arrayContaining(projects.slice(-10)) // Keep last 10
          )
        }
      ),
      { numRuns: 100 }
    )
  })
})

// editorStore.spec.ts
describe('useEditorStore', () => {
  // Feature: tauri-knowledge-base, Property 4: 文件读写往返一致性
  it('property: file content round trip', async () => {
    await fc.assert(
      fc.asyncProperty(fc.string(), async (content) => {
        const store = useEditorStore(createPinia())
        store.content = content
        store.currentFile = { path: '/tmp/test.md', name: 'test.md', type: 'file', size: 0, modified: 0 }
        
        await store.saveFile()
        await store.loadFile('/tmp/test.md')
        
        expect(store.content).toBe(content)
      }),
      { numRuns: 100 }
    )
  })
})
```

**3. Service 测试**

```typescript
// FileService.spec.ts
describe('FileService', () => {
  // Feature: tauri-knowledge-base, Property 5: 文件树更新及时性
  it('property: file tree reflects all file operations', async () => {
    await fc.assert(
      fc.asyncProperty(
        fc.array(fc.oneof(
          fc.record({ op: fc.constant('create'), path: fc.string() }),
          fc.record({ op: fc.constant('delete'), path: fc.string() }),
          fc.record({ op: fc.constant('rename'), oldPath: fc.string(), newPath: fc.string() })
        )),
        async (operations) => {
          const initialTree = await FileService.getDirectoryTree('/test')
          
          for (const op of operations) {
            if (op.op === 'create') {
              await FileService.createFile(op.path)
            } else if (op.op === 'delete') {
              await FileService.delete(op.path)
            } else if (op.op === 'rename') {
              await FileService.rename(op.oldPath, op.newPath)
            }
          }
          
          const updatedTree = await FileService.getDirectoryTree('/test')
          
          // Verify tree reflects all operations
          // (具体验证逻辑根据操作类型)
        }
      ),
      { numRuns: 100 }
    )
  })
})

// GitService.spec.ts
describe('GitService', () => {
  // Feature: tauri-knowledge-base, Property 12: Git 提交完整性
  it('property: commit includes all staged changes', async () => {
    await fc.assert(
      fc.asyncProperty(
        fc.array(fc.record({
          path: fc.string(),
          content: fc.string()
        })),
        async (changes) => {
          // Create changes
          for (const change of changes) {
            await FileService.writeFile(change.path, change.content)
          }
          
          // Stage and commit
          await GitService.stageAll('/test/repo')
          const commitHash = await GitService.commit('/test/repo', 'Test commit')
          
          // Verify all changes are in commit
          const status = await GitService.getStatus('/test/repo')
          expect(status.modifiedFiles).toHaveLength(0)
          expect(status.untrackedFiles).toHaveLength(0)
        }
      ),
      { numRuns: 100 }
    )
  })
})
```

#### 后端测试 (Rust)

**1. Command 测试**

```rust
// environment.rs
#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_check_nodejs() {
        let result = check_nodejs();
        assert!(result.is_ok());
    }
    
    #[test]
    fn test_get_nodejs_version() {
        let version = get_nodejs_version().unwrap();
        assert!(version.starts_with("v"));
    }
}

// filesystem.rs
#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    
    // Feature: tauri-knowledge-base, Property 4: 文件读写往返一致性
    proptest! {
        #[test]
        fn property_file_read_write_round_trip(content in ".*") {
            let path = "/tmp/test_file.txt";
            write_file(path.to_string(), content.clone()).unwrap();
            let read_content = read_file(path.to_string()).unwrap();
            prop_assert_eq!(content, read_content);
        }
    }
    
    // Feature: tauri-knowledge-base, Property 8: 项目验证准确性
    proptest! {
        #[test]
        fn property_project_validation_accuracy(
            has_package_json in proptest::bool::ANY,
            has_vuepress_config in proptest::bool::ANY
        ) {
            let temp_dir = create_temp_dir();
            
            if has_package_json {
                create_file(&format!("{}/package.json", temp_dir)).unwrap();
            }
            if has_vuepress_config {
                create_directory(&format!("{}/.vuepress", temp_dir)).unwrap();
                create_file(&format!("{}/.vuepress/config.ts", temp_dir)).unwrap();
            }
            
            let validation = validate_project(temp_dir.clone()).unwrap();
            
            prop_assert_eq!(validation.has_package_json, has_package_json);
            prop_assert_eq!(validation.has_vuepress_config, has_vuepress_config);
            prop_assert_eq!(validation.is_valid, has_package_json && has_vuepress_config);
        }
    }
}

// git.rs
#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    
    // Feature: tauri-knowledge-base, Property 11: Git 状态显示准确性
    proptest! {
        #[test]
        fn property_git_status_accuracy(
            modified_count in 0..10usize,
            untracked_count in 0..10usize
        ) {
            let repo_path = create_test_repo();
            
            // Create modified files
            for i in 0..modified_count {
                let path = format!("{}/file{}.txt", repo_path, i);
                std::fs::write(&path, "modified").unwrap();
            }
            
            // Create untracked files
            for i in 0..untracked_count {
                let path = format!("{}/new{}.txt", repo_path, i);
                std::fs::write(&path, "new").unwrap();
            }
            
            let status = git_get_status(repo_path).unwrap();
            
            prop_assert_eq!(status.modified_files.len(), modified_count);
            prop_assert_eq!(status.untracked_files.len(), untracked_count);
        }
    }
}
```

**2. 配置解析测试**

```rust
// config.rs
#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    
    // Feature: tauri-knowledge-base, Property 19: VuePress 配置修改隔离性
    proptest! {
        #[test]
        fn property_config_modification_isolation(
            key in "[a-z]+",
            value in proptest::bool::ANY
        ) {
            let config_path = create_test_config();
            let original_config = parse_vuepress_config(config_path.clone()).unwrap();
            
            let mut updates = HashMap::new();
            updates.insert(key.clone(), value);
            
            update_markdown_config(config_path.clone(), updates).unwrap();
            
            let updated_config = parse_vuepress_config(config_path).unwrap();
            
            // Verify only the specified key changed
            for (k, v) in original_config.markdown.iter() {
                if k != &key {
                    prop_assert_eq!(
                        updated_config.markdown.get(k),
                        Some(v)
                    );
                }
            }
            
            // Verify the key was updated
            prop_assert_eq!(
                updated_config.markdown.get(&key),
                Some(&serde_json::Value::Bool(value))
            );
        }
    }
}
```

### 集成测试

**端到端测试场景**:

1. **完整工作流测试**
   - 启动应用 → 创建项目 → 编辑文件 → 预览 → 提交 → 推送

2. **项目切换测试**
   - 打开项目 A → 编辑文件 → 切换到项目 B → 验证服务器切换

3. **错误恢复测试**
   - 模拟文件系统错误 → 验证错误处理 → 验证恢复机制

4. **配置管理测试**
   - 修改配置 → 重启应用 → 验证配置持久化

### 性能测试

**基准测试**:
- 文件加载时间（< 200ms for < 1MB files）
- 编辑器响应时间（< 50ms）
- 文件树加载时间（< 1s for 1000 files）
- 预览更新时间（< 500ms）

**压力测试**:
- 大文件处理（10MB Markdown 文件）
- 大量文件（1000+ 文件的目录）
- 长时间运行（24 小时稳定性测试）

### 测试工具和框架

**前端**:
- 测试框架: Vitest
- 组件测试: Vue Test Utils
- 状态管理测试: Pinia Testing
- 属性测试: fast-check
- E2E 测试: Playwright

**后端**:
- 测试框架: Rust 内置 `cargo test`
- 属性测试: proptest
- Mock: mockall

### 持续集成

**CI 流程**:
1. 代码检查（ESLint, Clippy）
2. 单元测试
3. 属性测试
4. 集成测试
5. 构建验证
6. 性能基准测试

**测试覆盖率目标**:
- 单元测试覆盖率: > 80%
- 属性测试: 所有设计文档中的属性都有对应测试
- 集成测试: 覆盖所有主要用户流程

