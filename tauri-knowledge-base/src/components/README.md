# 组件文档

## NodejsNotInstalledDialog

Node.js 未安装提示对话框组件。

### 功能

- 当系统未检测到 Node.js 时显示模态对话框
- 提供 Node.js 官网下载链接
- 支持重新检测环境
- 支持退出应用

### Props

| 属性    | 类型    | 必填 | 说明                |
| ------- | ------- | ---- | ------------------- |
| visible | boolean | 是   | 控制对话框显示/隐藏 |

### Events

| 事件    | 参数 | 说明                         |
| ------- | ---- | ---------------------------- |
| recheck | -    | 用户点击"重新检测"按钮时触发 |
| close   | -    | 退出应用失败时触发（回退）   |

### 使用示例

```vue
<template>
  <NodejsNotInstalledDialog :visible="showDialog" @recheck="handleRecheck" @close="handleClose" />
</template>

<script setup lang="ts">
  import { ref } from 'vue'
  import { NodejsNotInstalledDialog } from '@/components'

  const showDialog = ref(false)

  const handleRecheck = async () => {
    showDialog.value = false
    // 执行重新检测逻辑
  }

  const handleClose = () => {
    showDialog.value = false
  }
</script>
```

### 特性

- ✅ 对话框不可通过 ESC 或点击遮罩关闭
- ✅ 警告类型，带图标
- ✅ 友好的提示信息
- ✅ 推荐安装 LTS 版本
- ✅ 使用 Tauri process 插件退出应用

---

## StatusBar

底部状态栏组件，显示环境信息。

### 功能

- 显示 Node.js 版本信息（带图标）
- 显示包管理器类型和版本（npm/pnpm，带图标）
- 显示环境检测加载状态
- 支持深色模式

### Props

无（直接使用 EnvironmentStore）

### 使用示例

```vue
<template>
  <div class="app-container">
    <!-- 主内容 -->
    <main class="main-content">
      <!-- ... -->
    </main>

    <!-- 状态栏 -->
    <StatusBar />
  </div>
</template>

<script setup lang="ts">
  import { StatusBar } from '@/components'
</script>

<style scoped>
  .app-container {
    display: flex;
    flex-direction: column;
    height: 100vh;
  }

  .main-content {
    flex: 1;
    overflow: auto;
  }
</style>
```

### 显示内容

#### Node.js 已安装

```
就绪 | 🟢 Node.js v20.11.0 | 📦 pnpm 10.15.1
```

#### 检测中

```
就绪 | ⏳ 检测环境中...
```

#### Node.js 未安装

```
就绪
```

### 样式

- 高度：24px
- 字体大小：12px
- 背景色：自适应主题
- 图标大小：16px
- 支持 hover 效果

### 特性

- ✅ 响应式设计
- ✅ 深色模式支持
- ✅ 自定义 SVG 图标
- ✅ 实时更新（响应式）
- ✅ 左右分栏布局（预留扩展）

---

## 组件导出

所有组件都可以通过 `@/components` 导入：

```typescript
import { NodejsNotInstalledDialog, StatusBar } from '@/components'
```

或单独导入：

```typescript
import NodejsNotInstalledDialog from '@/components/NodejsNotInstalledDialog.vue'
import StatusBar from '@/components/StatusBar.vue'
```

---

## 依赖

### 外部依赖

- `naive-ui`: UI 组件库
- `@tauri-apps/plugin-process`: Tauri 进程管理插件

### 内部依赖

- `@/stores/environment`: 环境状态管理

---

## 开发指南

### 添加新组件

1. 在 `src/components/` 目录创建 `.vue` 文件
2. 在 `src/components/index.ts` 中导出组件
3. 在 `src/components/README.md` 中添加文档

### 组件规范

- 使用 Composition API (`<script setup lang="ts">`)
- 使用 TypeScript 类型定义
- 添加完整的中文注释
- 遵循项目代码规范
- 支持深色模式
- 响应式设计

### 测试

```bash
# 类型检查
pnpm run build

# 代码检查
pnpm run lint

# 运行应用
pnpm tauri dev
```
