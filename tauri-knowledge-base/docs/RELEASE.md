# 发布流程说明

本文档说明 **Tauri 知识库管理器** 的发布流程、所需 GitHub Secrets，以及如何在本地执行发布构建。正式发布依赖仓库根目录的两个 GitHub Actions 工作流：

- [`.github/workflows/ci.yml`](../../.github/workflows/ci.yml)：每次推送、Pull Request 都会执行 Lint、前端构建、Rust `cargo check` 与 `cargo test`。
- [`.github/workflows/release.yml`](../../.github/workflows/release.yml)：基于 tag（如 `v0.1.0`）或手动触发，使用 [`tauri-apps/tauri-action`](https://github.com/tauri-apps/tauri-action) 跨平台构建 Windows / macOS / Linux 安装包，并自动创建 GitHub Release。

---

## 一、发布前置条件

### 1. 分支与版本号

- 确认要发布的提交已合入 `main` / `master`，且 CI 全部通过。
- 更新以下位置的版本号（建议使用语义化版本 `MAJOR.MINOR.PATCH`）：
  - `tauri-knowledge-base/package.json` 中的 `version`
  - `tauri-knowledge-base/src-tauri/Cargo.toml` 中的 `[package].version`
  - `tauri-knowledge-base/src-tauri/tauri.conf.json` 中的 `version`
- 建议同步更新 CHANGELOG（若尚未建立，可在 Release 描述中说明）。

### 2. 仓库 Secrets

Release 工作流所需的最少配置：

| Secret | 是否必需 | 用途 |
| --- | --- | --- |
| `GITHUB_TOKEN` | 自动提供 | 由 GitHub Actions 注入，用于创建 Release 与上传产物。无需在 Settings 中手动配置 |

可选的签名/公证配置（当前工作流中以**注释形式**预留，启用时在 Secrets 中添加后取消对应 `env` 注释即可）：

| Secret | 适用平台 | 用途 |
| --- | --- | --- |
| `WINDOWS_CERT_BASE64` / `WINDOWS_CERT_PASSWORD` | Windows | Windows 代码签名证书（Base64）及其密码 |
| `APPLE_CERTIFICATE` / `APPLE_CERTIFICATE_PASSWORD` | macOS | Apple Developer ID 证书（Base64）及密码 |
| `APPLE_SIGNING_IDENTITY` | macOS | 证书在钥匙串中的 Common Name（例如 `Developer ID Application: Your Name (TEAMID)`） |
| `APPLE_ID` / `APPLE_APP_SPECIFIC_PASSWORD` / `APPLE_TEAM_ID` | macOS | 公证（notarization）所需 Apple ID、App 专用密码与 Team ID |
| `TAURI_SIGNING_PRIVATE_KEY` / `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | 全部 | 启用 Tauri Updater 自动更新时的签名私钥 |
| `TAURI_SIGNING_PUBLIC_KEY` | 全部 | Updater 对应的公钥，需同步写入 `tauri.conf.json` |

> 未配置代码签名时：Windows 安装包在首次运行时可能触发 SmartScreen 警告，macOS 会被 Gatekeeper 阻止。请在 Release 说明中向用户提示“未签名版本”的解锁方式。

### 3. 平台矩阵

`release.yml` 默认在以下四个 runner 上并行构建：

| Runner | 产物 |
| --- | --- |
| `windows-latest` | `.msi`、NSIS 安装包 |
| `macos-latest` | `.dmg`（Apple Silicon，`aarch64-apple-darwin`） |
| `macos-13` | `.dmg`（Intel，`x86_64-apple-darwin`） |
| `ubuntu-22.04` | `.AppImage`、`.deb` |

若不需要某个平台可以从 `matrix.platform` 中移除；若需要 Linux `.rpm`，在 `tauri.conf.json` 的 `bundle.linux` 中补充配置即可。

---

## 二、通过打 tag 触发发布（推荐）

1. **确保本地 main 分支干净**

   ```bash
   git checkout main
   git pull --ff-only
   ```

2. **更新版本号并提交**

   修改 `package.json`、`Cargo.toml`、`tauri.conf.json` 中的版本号，然后：

   ```bash
   git add tauri-knowledge-base/package.json \
           tauri-knowledge-base/src-tauri/Cargo.toml \
           tauri-knowledge-base/src-tauri/tauri.conf.json
   git commit -m "chore(release): v0.1.0"
   git push
   ```

3. **打 tag 并推送**

   版本号需与前一步保持一致，且以 `v` 开头（工作流按 `v*` 匹配）：

   ```bash
   git tag v0.1.0
   git push origin v0.1.0
   ```

4. **观察 Actions**

   推送 tag 后，`Release` 工作流会自动：

   1. 在 GitHub 上创建一个 Draft Release
   2. 并行在 Windows / macOS（Intel + Apple Silicon）/ Linux 上运行 `tauri build`，把安装包上传到 Draft Release
   3. 所有矩阵任务成功后，把 Draft 转为正式 Release

5. **发布后**

   - 在 Releases 页面完善变更说明
   - 验证每个平台的安装包能正常启动
   - 如需回滚，直接删除对应 Release 与 tag：

     ```bash
     git push --delete origin v0.1.0
     git tag -d v0.1.0
     ```

---

## 三、手动触发发布（用于演练 / 紧急出包）

在 GitHub 仓库 → `Actions` → `Release` → `Run workflow`：

- `tag_name`：例如 `v0.1.0-rc.1`，工作流会以此名称创建 Release
- `prerelease`：是否标记为预发布版本（默认为 `true`）

手动触发的工作流不会自动创建 Git tag。如果希望沉淀为真实版本，请在确认通过后再补打 tag。

---

## 四、本地发布构建

当需要在本地验证打包效果（例如调试签名、图标或安装体验）时：

```bash
cd tauri-knowledge-base

# 安装依赖
pnpm install --frozen-lockfile

# 构建当前平台的发布版本
pnpm tauri build
```

产物位置：

- Windows：`src-tauri/target/release/bundle/msi/`、`.../nsis/`
- macOS：`src-tauri/target/release/bundle/dmg/`、`.../macos/`
- Linux：`src-tauri/target/release/bundle/deb/`、`.../appimage/`

常用选项：

```bash
# 指定打包目标
pnpm tauri build --bundles msi
pnpm tauri build --bundles dmg,deb

# 指定架构（macOS 通用二进制示例）
pnpm tauri build --target universal-apple-darwin
```

### 本地签名（可选）

Windows 示例（需安装 [signtool](https://learn.microsoft.com/windows/win32/seccrypto/signtool) 与 PFX 证书）：

```powershell
$env:TAURI_SIGNING_PRIVATE_KEY     = "$PWD\cert.pfx"
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = "your-pfx-password"
pnpm tauri build
```

macOS 示例：

```bash
export APPLE_SIGNING_IDENTITY="Developer ID Application: Your Name (TEAMID)"
export APPLE_ID="you@example.com"
export APPLE_APP_SPECIFIC_PASSWORD="xxxx-xxxx-xxxx-xxxx"
export APPLE_TEAM_ID="TEAMID"
pnpm tauri build --target universal-apple-darwin
```

---

## 五、故障排查

- **tauri-action 失败且错误涉及前端产物缺失**：确认 `tauri.conf.json` 中的 `build.beforeBuildCommand` 仍为 `pnpm build`，并且 `frontendDist` 指向 `../dist`。
- **Rust 编译缓慢**：确认 `Swatinem/rust-cache@v2` 命中缓存（查看任务日志），必要时在日志中检查 `CARGO_TARGET_DIR` 与 `target/` 结构。
- **macOS 构建失败 / 找不到 Xcode 工具**：使用 `macos-latest` 与 `macos-13` 默认镜像即可；若替换为旧镜像需自行安装 `xcode-select`。
- **Linux WebKit 报错**：脚本中已安装 `libwebkit2gtk-4.1-dev` 等依赖，如切换到更新/更旧 Ubuntu 版本需要同步调整包名（例如 `libwebkit2gtk-4.0-dev`）。
- **GITHUB_TOKEN 权限不足**：工作流顶部已声明 `permissions: contents: write`，如仓库设置了更严格的默认权限，请在 Settings → Actions → General → Workflow permissions 中开启 `Read and write permissions`。

---

## 六、相关文档

- [Tauri 官方发布指南](https://tauri.app/distribute/)
- [`tauri-action` 仓库](https://github.com/tauri-apps/tauri-action)
- [GitHub Actions 文档](https://docs.github.com/actions)
