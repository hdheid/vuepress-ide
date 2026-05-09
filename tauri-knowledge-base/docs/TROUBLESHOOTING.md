# 故障排除指南

本文档汇总了 **Tauri 知识库管理器** 在使用过程中可能遇到的常见问题及解决方案。若以下内容未能帮助你解决问题，请通过仓库 Issue 反馈并附上错误日志（查看方式见文末）。

---

## 目录

1. [Node.js 未检测到](#1-nodejs-未检测到)
2. [包管理器问题（npm / pnpm）](#2-包管理器问题npm--pnpm)
3. [项目创建失败 / 内嵌终端异常（PTY）](#3-项目创建失败--内嵌终端异常pty)
4. [VuePress 开发服务器启动失败](#4-vuepress-开发服务器启动失败)
5. [Git 推送 / 提交失败](#5-git-推送--提交失败)
6. [权限问题（文件 / 路径 / 系统）](#6-权限问题文件--路径--系统)
7. [预览不刷新或样式异常](#7-预览不刷新或样式异常)
8. [编辑器异常（卡顿 / 内容丢失）](#8-编辑器异常卡顿--内容丢失)
9. [配置解析失败](#9-配置解析失败)
10. [如何收集日志与反馈](#10-如何收集日志与反馈)

---

## 1. Node.js 未检测到

**现象：** 启动应用后弹出“未检测到 Node.js”模态框，无法进入主界面。

**可能原因：**

- 系统未安装 Node.js。
- Node.js 已安装但未加入 `PATH`（例如通过压缩包或 nvm 安装后未刷新环境变量）。
- Windows 上使用管理员模式安装的 Node.js，而应用以普通用户运行，导致环境变量不共享。

**解决方法：**

1. 在终端执行 `node -v`：
   - 无输出或提示“命令找不到” → 未安装，点击对话框中的 Node.js 官网链接，下载 LTS 版本安装。
   - 有输出但应用仍提示未检测到 → 说明应用进程未能读取到相同的 `PATH`。
2. Windows：重启应用；若仍失败，退出所有窗口后重新打开，或注销/重启系统让环境变量生效。
3. macOS / Linux：确认 `~/.zshrc` 或 `~/.bashrc` 中包含 Node.js / nvm 的初始化脚本；从**终端**启动应用以继承 shell 环境。
4. 使用 nvm：确保当前 shell 已 `nvm use <version>`，建议在 `~/.zprofile` 中固化默认版本。
5. 确认无误后，对话框点击“重新检测”。

---

## 2. 包管理器问题（npm / pnpm）

**现象：**

- 状态栏未显示包管理器版本。
- 创建项目向导选择 pnpm / npm 后提示“未安装”。
- 调用脚本时提示 `'pnpm' is not recognized` 之类错误。

**可能原因：**

- 包管理器未安装或未加入 `PATH`。
- pnpm 通过 Corepack 启用但未执行 `corepack enable`。
- 全局路径不在 `PATH` 中（例如 Windows 的 `%APPDATA%\npm`、macOS 的 `~/.npm-global/bin`）。

**解决方法：**

1. 检查版本：`npm -v`、`pnpm -v`。
2. 安装 pnpm：
   - 推荐：`npm install -g pnpm`。
   - 或使用 Corepack：`corepack enable` 后执行 `corepack prepare pnpm@latest --activate`。
3. 修复 `PATH`：
   - Windows：`系统属性 → 环境变量`，将 `%APPDATA%\npm` 加入 `PATH`。
   - macOS / Linux：在 `~/.zshrc` 或 `~/.bashrc` 追加 `export PATH="$HOME/.npm-global/bin:$PATH"` 后 `source` 生效。
4. 重启应用，使用“设置 → 包管理器”重新切换并验证。

---

## 3. 项目创建失败 / 内嵌终端异常（PTY）

**现象：**

- 内嵌终端一直黑屏或无法接收键盘输入。
- CLI 交互中光标位置错乱、回车无响应。
- 进程异常退出，终端下方显示错误。

**可能原因：**

- 杀毒软件或 EDR 拦截 PTY 进程（Windows 常见，`conhost.exe` / `conpty` 相关）。
- 目标目录路径含有特殊字符、空格或受限权限位置（例如 `C:\Program Files\`）。
- 当前磁盘空间不足或网络不通，`create-vuepress-theme-plume` 下载失败。
- 镜像源配置异常导致包下载超时。

**解决方法：**

1. 换一个普通用户可读写、路径不含空格/中文的目录再次尝试（例如 `D:\projects\`）。
2. 暂时关闭或允许杀毒软件放行应用。
3. 在系统终端单独执行一次命令确认是否可以联网：
   - pnpm：`pnpm create vuepress-theme-plume@latest`
   - npm：`npm create vuepress-theme-plume@latest`
4. 若是网络问题，配置国内镜像：
   - `npm config set registry https://registry.npmmirror.com`
   - `pnpm config set registry https://registry.npmmirror.com`
5. 在终端内按 `Ctrl + C` 取消进程，点击“重试”重新创建；创建前清空之前生成的残留目录。
6. 若 xterm 显示乱码，尝试在设置中切换字体或重启应用重新初始化终端。

---

## 4. VuePress 开发服务器启动失败

**现象：**

- 预览窗格提示“服务器启动失败”或长时间停留在“启动中”。
- 状态栏显示错误状态。
- 日志中出现 `EADDRINUSE`、`Cannot find module`、`command not found` 等。

**可能原因：**

- 项目依赖未安装（缺少 `node_modules`）。
- 启动脚本名称与设置中的命令不一致（默认 `npm run docs:dev`，但项目 `package.json` 使用 `dev` 或 `start`）。
- 端口被占用（常见 8080 / 5173 / 3000）。
- Node.js 版本过低（Theme Plume 通常要求 Node 18+）。
- `.vuepress/config.ts` 语法错误导致启动失败。

**解决方法：**

1. 在项目目录执行 `pnpm install` 或 `npm install` 安装依赖。
2. 打开设置 → 预览服务器，确认“启动命令”与 `package.json` 中的脚本一致。常见写法：
   ```json
   {
     "scripts": {
       "docs:dev": "vuepress dev docs",
       "docs:build": "vuepress build docs"
     }
   }
   ```
3. 端口占用：
   - 设置中将端口改为 0（自动分配）或指定其他端口。
   - Windows：`netstat -ano | findstr :<port>` 找到 PID，再 `taskkill /F /PID <PID>`。
   - macOS / Linux：`lsof -i :<port>` 后 `kill -9 <PID>`。
4. 升级 Node.js 至 LTS 版本。
5. 查看状态栏或“预览日志”面板输出，定位具体错误；针对 `.vuepress/config.ts` 语法错误，参见 [配置解析失败](#9-配置解析失败)。
6. 必要时点击工具栏“重启服务器”。

---

## 5. Git 推送 / 提交失败

**现象：**

- 点击“提交”报错：`nothing to commit`、`user.name not set`。
- 点击“发布”报错：`Authentication failed`、`could not read Username`、`non-fast-forward`、`no upstream`。

**可能原因与处理：**

1. **未配置用户信息**：
   ```bash
   git config --global user.name "Your Name"
   git config --global user.email "you@example.com"
   ```
2. **未设置远程仓库**：
   ```bash
   git remote add origin <repo-url>
   git push -u origin main
   ```
3. **认证失败**：
   - HTTPS：使用 GitHub Token、GitLab Access Token 替代密码。
   - SSH：配置 SSH 公钥（`ssh-keygen -t ed25519` 后将 `~/.ssh/id_ed25519.pub` 添加到托管平台）。
   - 可先在系统终端执行 `git push` 通过凭据管理器登录一次。
4. **冲突 / 非快进**：远端有你不曾拉取的提交。
   ```bash
   git pull --rebase
   # 解决冲突后
   git rebase --continue
   git push
   ```
5. **大文件或超时**：检查是否提交了大文件；使用 `git lfs` 或 `.gitignore` 排除。

> 应用界面会展示 Git 原始错误信息。遇到复杂冲突时，建议切换到命令行或图形化 Git 客户端处理完毕后再返回应用继续工作。

---

## 6. 权限问题（文件 / 路径 / 系统）

**现象：**

- 创建/保存文件提示 `Permission denied` 或 `EACCES`。
- 启动开发服务器提示监听端口权限不足。
- Tauri 插件提示权限未授权。

**解决方法：**

1. **文件权限**：
   - Windows：右键文件夹 → 属性 → 安全，授予当前用户“完全控制”权限；或将项目移出 `C:\Program Files\`、`C:\Windows\` 等受限目录。
   - macOS / Linux：`ls -l` 查看归属，使用 `chown`/`chmod` 调整。
2. **杀毒软件 / 受控文件夹访问**：Windows 的“受控文件夹访问”可能阻止写入文档目录，暂时关闭或把应用加入白名单。
3. **端口 < 1024**：Linux 默认不允许普通用户监听 1024 以下端口，使用 3000、5173、8080 等高位端口。
4. **Tauri 权限**：若自定义构建或升级后出现权限错误，确认 `src-tauri/capabilities/default.json` 包含必要权限：
   ```json
   {
     "permissions": [
       "core:default",
       "opener:default",
       "process:default",
       "dialog:default",
       "fs:default",
       "shell:default"
     ]
   }
   ```
5. **系统只读介质**：确认项目不在只读磁盘（例如挂载为只读的 NTFS、CD-ROM）。

---

## 7. 预览不刷新或样式异常

**现象：**

- 保存 Markdown 后预览未更新。
- 预览页面白屏，或样式错乱。

**解决方法：**

1. 检查状态栏：服务器是否仍在运行；若已停止，点击“启动”或“重启”。
2. 手动刷新：在预览窗格右键选择“重新加载”（或点击工具栏的刷新按钮）。
3. 清除 VuePress 缓存：
   ```bash
   rm -rf docs/.vuepress/.cache docs/.vuepress/.temp
   ```
   Windows 可直接删除对应文件夹。
4. 检查防抖设置是否过长（默认 300ms 左右）。
5. WebView2（Windows）或 webkit2gtk（Linux）版本过旧可能导致渲染问题，建议升级系统组件。

---

## 8. 编辑器异常（卡顿 / 内容丢失）

**现象：**

- 打开大文件（>5MB）明显卡顿。
- 切换文件后原内容未保存。
- 偶发性光标跳动或输入延迟。

**解决方法：**

1. 若文件过大，考虑拆分为多个文档。Monaco 对单文件 10MB 以上会显著降速。
2. 切换文件前确认保存指示；开启“自动保存”作为兜底。
3. 若怀疑内容丢失：
   - 查看编辑器的“崩溃恢复”提示（重启应用会询问是否恢复缓存）。
   - 到备份目录查找自动备份文件（查看错误日志中的路径）。
4. 插件或主题冲突时，尝试切换回默认浅色主题观察是否缓解。

---

## 9. 配置解析失败

**现象：**

- VuePress 配置面板显示“解析失败”并列出错误详情。
- 开关切换后保存失败。

**可能原因：**

- `.vuepress/config.ts` 使用了非标准语法（例如通过变量间接传入 `markdown` 配置）。
- 文件被外部工具格式化后破坏了结构。
- 注释或多层嵌套对象超出解析器支持范围。

**解决方法：**

1. 点击“手动编辑配置文件”，在代码编辑器中检查语法错误。
2. 保持 `defineUserConfig` / `plumeTheme` 调用的顶层结构，`theme.markdown` 直接写为对象字面量：
   ```ts
   export default defineUserConfig({
     theme: plumeTheme({
       markdown: {
         math: { type: 'katex' },
         mermaid: true,
         codeTabs: true
       }
     })
   })
   ```
3. 修正后在配置面板点击“重新解析”。
4. 若仍解析失败，可删除 `.vuepress/.cache` 后重启服务器；必要时将原始配置备份后从 Theme Plume 官方模板复制一份重新填入。

---

## 10. 如何收集日志与反馈

- 错误日志文件位置与查看方法参见 [`如何查看错误日志.md`](./如何查看错误日志.md) 与 [`错误日志系统使用说明.md`](./错误日志系统使用说明.md)。
- 反馈 Issue 时建议附上：
  1. 操作系统与版本（Windows 11 / macOS 14 / Ubuntu 22.04 等）。
  2. Node.js、包管理器版本（状态栏可见）。
  3. 复现步骤与期望/实际表现。
  4. 相关日志文件或截图。
- 涉及安全凭据的内容（token、密码）请在提交前脱敏。

若问题紧急或影响写作流程，可先在命令行完成对应操作（如 `git push`、`pnpm run docs:dev`）确认项目本身是否正常，再回到应用定位具体集成问题。
