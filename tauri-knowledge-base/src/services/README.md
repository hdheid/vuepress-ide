# Services 服务层

服务层封装了所有与 Tauri 后端的 IPC 通信，提供类型安全的 API 接口。

## EnvironmentService

环境检测服务，用于检查系统中的 Node.js 和包管理器环境。

### 功能

- 检查 Node.js 是否已安装
- 获取 Node.js 版本号
- 检查包管理器（npm/pnpm）是否已安装
- 一次性检查所有环境信息

### 使用方法

#### 1. 检查 Node.js

```typescript
import { EnvironmentService } from '@/services/environment'

// 检查是否安装
const installed = await EnvironmentService.checkNodejs()
console.log('Node.js 已安装:', installed)

// 获取版本
if (installed) {
  const version = await EnvironmentService.getNodejsVersion()
  console.log('版本:', version) // 例如: "v20.11.0"
}
```

#### 2. 检查包管理器

```typescript
// 检查 npm
const npmInfo = await EnvironmentService.checkPackageManager('npm')
console.log('npm 信息:', npmInfo)
// { name: 'npm', version: '10.2.4', installed: true }

// 检查 pnpm
const pnpmInfo = await EnvironmentService.checkPackageManager('pnpm')
console.log('pnpm 信息:', pnpmInfo)
// { name: 'pnpm', version: '8.15.0', installed: true }
```

#### 3. 一次性检查所有环境

```typescript
const envInfo = await EnvironmentService.checkAllEnvironments()
console.log('环境信息:', envInfo)
/*
{
  nodeInstalled: true,
  nodeVersion: "v20.11.0",
  npm: { name: 'npm', version: '10.2.4', installed: true },
  pnpm: { name: 'pnpm', version: '8.15.0', installed: true }
}
*/
```

### 错误处理

所有方法都可能抛出错误，建议使用 try-catch 处理：

```typescript
try {
  const version = await EnvironmentService.getNodejsVersion()
  console.log('Node.js 版本:', version)
} catch (error) {
  console.error('获取版本失败:', error)
  // 显示用户友好的错误提示
}
```

### 与 Store 配合使用

推荐在应用中使用 `EnvironmentStore` 而不是直接调用 `EnvironmentService`，因为 Store 提供了：

- 状态管理和缓存
- 响应式数据
- 统一的错误处理
- 加载状态管理

```typescript
import { useEnvironmentStore } from '@/stores/environment'

const envStore = useEnvironmentStore()

// 执行环境检测
await envStore.checkEnvironment()

// 访问响应式状态
console.log('Node.js 版本:', envStore.nodeVersion)
console.log('包管理器:', envStore.packageManager)
console.log('环境就绪:', envStore.isReady)
```

### API 参考

#### `checkNodejs(): Promise<boolean>`

检查 Node.js 是否已安装。

- **返回**: `Promise<boolean>` - true 表示已安装
- **抛出**: 检查失败时抛出错误

#### `getNodejsVersion(): Promise<string>`

获取 Node.js 版本号。

- **返回**: `Promise<string>` - 版本号字符串，如 "v20.11.0"
- **抛出**: 获取失败或 Node.js 未安装时抛出错误

#### `checkPackageManager(manager: string): Promise<PackageManagerInfo>`

检查指定的包管理器是否已安装。

- **参数**:
  - `manager: string` - 包管理器名称（'npm' 或 'pnpm'）
- **返回**: `Promise<PackageManagerInfo>` - 包管理器信息对象
- **抛出**: 检查失败时抛出错误

#### `checkAllEnvironments(): Promise<EnvironmentInfo>`

一次性检查所有环境信息。

- **返回**: `Promise<EnvironmentInfo>` - 完整的环境信息对象
- **抛出**: 检查失败时抛出错误

### 类型定义

```typescript
interface PackageManagerInfo {
  name: string // 包管理器名称
  version: string // 版本号
  installed: boolean // 是否已安装
}

interface EnvironmentInfo {
  nodeInstalled: boolean // Node.js 是否已安装
  nodeVersion: string | null // Node.js 版本号
  npm: PackageManagerInfo | null // npm 信息
  pnpm: PackageManagerInfo | null // pnpm 信息
}
```

## 最佳实践

1. **使用 Store 而非直接调用 Service**
   - Store 提供了更好的状态管理和错误处理
   - 避免重复调用后端 API

2. **在应用启动时检查环境**
   - 在 `App.vue` 的 `onMounted` 中调用 `envStore.checkEnvironment()`
   - 根据检测结果决定是否显示欢迎界面或错误提示

3. **处理 Node.js 未安装的情况**
   - 显示友好的错误对话框
   - 提供 Node.js 下载链接
   - 阻止用户继续使用应用

4. **优雅降级**
   - 如果某个包管理器未安装，尝试使用另一个
   - 记录警告但不阻止应用运行

5. **错误处理**
   - 始终使用 try-catch 处理异步调用
   - 向用户显示清晰的错误信息
   - 记录详细的错误日志用于调试

## 示例

完整的使用示例请参考 `src/examples/environment-usage.ts`。


## PtyService

PTY（伪终端）服务，用于项目创建向导中的交互式终端功能。通过 Rust 后端的 PTY 模块启动交互式进程，前端使用 xterm.js 渲染终端界面。

### 功能

- 启动 PTY 交互式进程（如 `pnpm create vuepress-theme-plume@latest`）
- 向 PTY 进程写入用户键盘输入
- 终止 PTY 进程
- 调整 PTY 终端大小（同步 xterm.js 和后端）
- 监听 PTY 输出数据事件（`pty-data`）
- 监听 PTY 进程退出事件（`pty-exit`）

### 使用方法

#### 1. 启动 PTY 进程并监听输出

```typescript
import { PtyService } from '@/services/pty'

// 启动交互式终端进程
const ptyId = await PtyService.spawnPtyProcess('/path/to/target', 'pnpm')

// 监听终端输出，写入 xterm.js
const unlistenData = await PtyService.onData(ptyId, (data) => {
  terminal.write(data) // 写入 xterm.js 终端
})

// 监听进程退出
const unlistenExit = await PtyService.onExit(ptyId, (exitCode) => {
  console.log('进程退出，退出码:', exitCode)
  // exitCode === 0 表示成功
})
```

#### 2. 转发用户输入

```typescript
// 将 xterm.js 的用户输入转发到 PTY 进程
terminal.onData((data) => {
  PtyService.writePtyInput(ptyId, data)
})
```

#### 3. 同步终端大小

```typescript
// 当 xterm.js 终端大小变化时同步后端
fitAddon.fit()
const { cols, rows } = terminal
await PtyService.resizePty(ptyId, cols, rows)
```

#### 4. 终止进程和清理

```typescript
// 终止 PTY 进程
await PtyService.killPtyProcess(ptyId)

// 取消事件监听
unlistenData()
unlistenExit()
```

### API 参考

#### `spawnPtyProcess(cwd: string, packageManager: string): Promise<number>`

启动 PTY 交互式进程。

- **参数**:
  - `cwd: string` - 工作目录路径（项目创建的目标父目录）
  - `packageManager: string` - 包管理器名称（"npm" 或 "pnpm"）
- **返回**: `Promise<number>` - PTY 进程 ID
- **抛出**: 工作目录不存在或启动失败时抛出错误

#### `writePtyInput(ptyId: number, data: string): Promise<void>`

向 PTY 进程写入用户输入。

- **参数**:
  - `ptyId: number` - PTY 进程 ID
  - `data: string` - 用户输入数据
- **抛出**: 进程不存在或写入失败时抛出错误

#### `killPtyProcess(ptyId: number): Promise<void>`

终止 PTY 进程。

- **参数**:
  - `ptyId: number` - 要终止的 PTY 进程 ID
- **抛出**: 进程不存在或终止失败时抛出错误

#### `resizePty(ptyId: number, cols: number, rows: number): Promise<void>`

调整 PTY 终端大小。

- **参数**:
  - `ptyId: number` - PTY 进程 ID
  - `cols: number` - 终端列数（宽度）
  - `rows: number` - 终端行数（高度）
- **抛出**: 进程不存在或调整失败时抛出错误

#### `onData(ptyId: number, callback: PtyDataCallback): Promise<UnlistenFn>`

监听 PTY 输出数据事件。

- **参数**:
  - `ptyId: number` - 要监听的 PTY 进程 ID
  - `callback: (data: string) => void` - 数据回调函数
- **返回**: `Promise<UnlistenFn>` - 取消监听函数

#### `onExit(ptyId: number, callback: PtyExitCallback): Promise<UnlistenFn>`

监听 PTY 进程退出事件。

- **参数**:
  - `ptyId: number` - 要监听的 PTY 进程 ID
  - `callback: (exitCode: number) => void` - 退出回调函数
- **返回**: `Promise<UnlistenFn>` - 取消监听函数

### 类型定义

```typescript
/** PTY 输出数据事件载荷 */
interface PtyDataPayload {
  id: number    // PTY 进程 ID
  data: string  // 终端输出数据
}

/** PTY 进程退出事件载荷 */
interface PtyExitPayload {
  id: number      // PTY 进程 ID
  exit_code: number // 进程退出码（0=成功，非0=失败）
}

/** 数据回调函数类型 */
type PtyDataCallback = (data: string) => void

/** 退出回调函数类型 */
type PtyExitCallback = (exitCode: number) => void
```
