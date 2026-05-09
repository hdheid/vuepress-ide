# Tauri 知识库管理器

一个基于 **Tauri + Vue 3 + TypeScript** 的跨平台桌面应用，为 VuePress（Theme Plume）知识库提供一站式的编辑、预览、版本控制和配置管理能力。

> 目标：让“写文档 → 看效果 → 提交发布”这条链路在一个窗口里完成，不再需要频繁切换编辑器、终端和浏览器。

---

## 核心特性

- **一体化工作台**：Monaco 编辑器、VuePress 实时预览、Git 工具栏、文件树同屏协作。
- **开箱即用的项目向导**：内嵌 xterm.js 终端，通过 PTY 直接驱动 `create vuepress-theme-plume`，完整保留交互式 CLI 体验。
- **VuePress 开发服务器托管**：自动检测可用端口、启动/停止/重启服务器、捕获日志并同步到状态栏。
- **Theme Plume 配置可视化**：解析 `.vuepress/config.ts` 中的 `theme.markdown`，将几十项 Markdown 扩展通过开关管理，修改时保持其他配置不变。
- **Git 一键流**：保存、提交、推送三个按钮搞定常用版本控制操作；文件树带 Git 状态图标。
- **环境感知**：启动时自动检测 Node.js、npm、pnpm，缺失时给出引导，状态栏显示当前版本。
- **数据安全**：自动保存、崩溃恢复、破坏性操作备份、关闭前未保存提醒，多重保护避免丢稿。
- **响应式布局**：可拖动分隔条、窗格大小记忆、浅色/深色主题一键切换。

## 界面与功能概览

应用主界面由四个核心区域组成：

| 区域 | 作用 |
| --- | --- |
| 左侧 **文件树** | 浏览 Docs 目录结构、右键创建/重命名/删除、显示 Git 状态图标 |
| 中部 **编辑器窗格** | 基于 Monaco 的 Markdown 编辑器，自动保存、撤销/重做、快捷键齐全 |
| 右侧 **预览窗格** | 内嵌 VuePress 开发服务器的 WebView，支持热重载 |
| 顶部 **工具栏** / 底部 **状态栏** | 保存、提交、发布、主题切换；文件信息、光标位置、环境版本、服务器状态 |

未打开项目时会显示欢迎界面，包含“创建新项目”“打开现有项目”“最近项目列表”。

## 技术栈

**前端**

- Vue 3 (`<script setup>`) + TypeScript + Vite
- Pinia 状态管理
- Naive UI 组件库
- Monaco Editor（Markdown 编辑）
- xterm.js + `@xterm/addon-fit`（内嵌终端）

**桌面端 / 后端**

- Tauri 2 (Rust)
- 官方插件：`plugin-fs`、`plugin-dialog`、`plugin-shell`、`plugin-opener`、`plugin-process`
- `portable-pty`：交互式进程管理
- `notify` + `notify-debouncer-mini`：文件系统监控
- `git2`：Git 操作
- `regex`：VuePress 配置解析
- `simplelog` + `log` + `chrono`：错误日志系统

**测试**

- `proptest`（Rust 属性测试）
- `tempfile` / `tokio`（异步与临时目录支持）

## 环境要求

| 依赖 | 推荐版本 | 说明 |
| --- | --- | --- |
| Node.js | ≥ 18 LTS（推荐 20+） | 用于运行 VuePress 开发服务器与包管理器 |
| pnpm 或 npm | pnpm ≥ 8 / npm ≥ 9 | 至少安装其中之一，推荐 pnpm |
| Rust | 最新 stable（`rustup`） | 构建 Tauri 后端，仅开发/打包时需要 |
| 系统依赖 | 参考 [Tauri 官方前置条件](https://tauri.app/start/prerequisites/) | Windows 需 WebView2、macOS 需 Xcode CLT、Linux 需 webkit2gtk 等 |

## 安装

### 获取已打包的应用（推荐给最终用户）

打包产物位于 `src-tauri/target/release/bundle/`，根据平台选择：

- Windows：`.msi` 或 `.exe` 安装程序
- macOS：`.dmg`
- Linux：`.AppImage` / `.deb`

> 打包流程见下文“构建与发布”。

### 从源码安装（开发者）

```bash
# 1. 克隆仓库
git clone <repository-url>
cd tauri-knowledge-base

# 2. 安装前端依赖（推荐 pnpm）
pnpm install

# 3. 启动开发模式
pnpm tauri dev
```

首次启动会编译 Rust 工程，耐心等待。应用启动后会自动检测 Node.js / 包管理器环境，若缺失请按照提示安装。

## 快速开始

1. **启动应用**：双击安装后的应用，或在仓库目录执行 `pnpm tauri dev`。
2. **创建项目**：欢迎界面点击“创建新的 VuePress 项目”，选择包管理器与目标目录，在内嵌终端中按照 `create-vuepress-theme-plume` 的提示回答问题（项目名、语言、是否使用 TypeScript 等）。
3. **打开项目**：也可以点击“打开现有项目”，选择一个包含 `package.json` 和 `.vuepress/` 的目录。
4. **编辑文档**：在左侧文件树中点开任意 `.md`，在编辑器窗格中写作，`Ctrl/Cmd + S` 保存。
5. **预览效果**：右侧窗格会自动启动 VuePress 开发服务器，保存后热更新。工具栏可手动启动/停止/重启服务器。
6. **版本控制**：工具栏点击“提交”输入提交消息，点击“发布”推送到远端；首次使用会引导 `git init` 或提示配置远程仓库。
7. **配置 Theme Plume**：设置界面中的“VuePress 配置”面板提供所有 Markdown 扩展开关，按类别分组并支持搜索。
8. **切换主题**：状态栏或设置界面切换浅色/深色主题，编辑器主题同步变化。

更完整的使用方法请阅读 [`docs/USER_GUIDE.md`](docs/USER_GUIDE.md)，常见问题与排查步骤请阅读 [`docs/TROUBLESHOOTING.md`](docs/TROUBLESHOOTING.md)。

## 开发说明

### 常用脚本

```bash
# 前端开发（仅浏览器，无 Tauri）
pnpm dev

# 桌面端开发模式（推荐）
pnpm tauri dev

# 前端产物构建
pnpm build

# Lint / 格式化
pnpm lint
pnpm lint:fix
pnpm format
pnpm format:check
```

### 目录结构

```
tauri-knowledge-base/
├── src/                      # 前端源码（Vue 3 + TypeScript）
│   ├── components/           # UI 组件（编辑器、文件树、对话框等）
│   ├── stores/               # Pinia 状态管理
│   ├── services/             # IPC / 业务封装
│   └── App.vue               # 根组件
├── src-tauri/                # Tauri 后端（Rust）
│   ├── src/                  # Rust 源码（环境检测、PTY、Git、文件系统等模块）
│   ├── capabilities/         # Tauri 权限配置
│   └── Cargo.toml
├── docs/                     # 项目文档（使用指南、故障排除等）
├── package.json
├── vite.config.ts
└── README.md
```

### 构建与发布

```bash
# 跨平台构建（生成当前平台的安装包）
pnpm tauri build
```

产物位于 `src-tauri/target/release/bundle/`，详细的签名、图标与多平台发布配置参见 [Tauri 官方文档](https://tauri.app/distribute/)。

仓库通过 GitHub Actions 提供两条自动化流水线：

- **CI** (`.github/workflows/ci.yml`)：在 push / pull_request 时执行前端 Lint、前端构建、Rust `cargo check` 与 `cargo test`，并在 Ubuntu + Windows 上以 matrix 方式运行。
- **Release** (`.github/workflows/release.yml`)：推送形如 `v0.1.0` 的 tag（或在 Actions 面板手动触发）后，使用 `tauri-apps/tauri-action` 在 Windows、macOS（Intel + Apple Silicon）、Linux 上并行打包，并自动创建 GitHub Release。

完整的发布步骤、所需 Secrets、以及本地发布命令请参考 [`docs/RELEASE.md`](docs/RELEASE.md)。

### 代码规范

- TypeScript / Vue：ESLint + Prettier（`pnpm lint`、`pnpm format`）。
- Rust：推荐启用 `cargo clippy` 与 `cargo fmt`。
- 提交信息建议使用约定式提交（Conventional Commits），便于生成变更日志。

### 测试

```bash
# Rust 属性测试 + 单元测试
cd src-tauri
cargo test
```

部分属性测试运行时间较长，CI 建议单独执行。

## 贡献

欢迎通过 Issue 反馈 Bug / 建议，或通过 Pull Request 贡献代码。提交前请：

1. 确保 `pnpm lint` 与 `cargo test` 通过。
2. 在 PR 描述中说明动机、修改范围与影响面。
3. 若涉及新功能，请同步更新 `docs/USER_GUIDE.md` 或相关说明。

## 许可证

项目源码遵循仓库中的 LICENSE 文件（如缺失请在发布前补充）。第三方依赖的许可证以其各自声明为准。
