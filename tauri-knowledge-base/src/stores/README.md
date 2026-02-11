# Pinia 状态管理

本目录包含应用的所有 Pinia store，用于集中管理应用状态。

## 目录结构

- `index.ts` - Store 导出文件，集中管理所有 store 的导出
- `project.ts` - 项目状态管理（当前项目、最近项目列表）
- `editor.ts` - 编辑器状态管理（当前文件、内容、光标位置等）
- `environment.ts` - 环境状态管理（Node.js 版本、包管理器信息等）

## 使用示例

### 在组件中使用 Store

```typescript
import { useProjectStore, useEditorStore, useEnvironmentStore } from '@/stores'

export default {
  setup() {
    // 获取 store 实例
    const projectStore = useProjectStore()
    const editorStore = useEditorStore()
    const environmentStore = useEnvironmentStore()

    // 访问状态
    console.log(projectStore.currentProject)
    console.log(editorStore.content)
    console.log(environmentStore.nodeVersion)

    // 调用 store 方法
    projectStore.setCurrentProject(project)
    editorStore.updateContent(newContent)
    environmentStore.setNodeVersion('v20.11.0', true)

    return {
      projectStore,
      editorStore,
      environmentStore,
    }
  },
}
```

### 在 Vue 3 Composition API 中使用

```typescript
import { computed } from 'vue'
import { useProjectStore } from '@/stores'

export default {
  setup() {
    const projectStore = useProjectStore()

    // 使用计算属性
    const hasProject = computed(() => projectStore.hasProject)
    const projectName = computed(() => projectStore.projectName)

    return {
      hasProject,
      projectName,
    }
  },
}
```

## Store 说明

### useProjectStore

管理项目相关的状态：

- **状态**:
  - `currentProject` - 当前打开的项目
  - `recentProjects` - 最近打开的项目列表（最多 10 个）
  - `isLoading` - 加载状态
  - `error` - 错误信息

- **计算属性**:
  - `hasProject` - 是否有当前项目
  - `projectName` - 当前项目名称
  - `projectPath` - 当前项目路径

- **方法**:
  - `setCurrentProject(project)` - 设置当前项目
  - `addRecentProject(project)` - 添加项目到最近列表
  - `clearCurrentProject()` - 清除当前项目
  - `setLoading(loading)` - 设置加载状态
  - `setError(error)` - 设置错误信息

### useEditorStore

管理编辑器相关的状态：

- **状态**:
  - `currentFile` - 当前打开的文件
  - `content` - 文件内容
  - `isDirty` - 是否有未保存的更改
  - `cursorPosition` - 光标位置
  - `wordCount` - 字数统计
  - `charCount` - 字符数统计

- **计算属性**:
  - `hasFile` - 是否有打开的文件
  - `fileName` - 当前文件名
  - `filePath` - 当前文件路径
  - `lineCount` - 行数

- **方法**:
  - `loadFile(file, content)` - 加载文件
  - `updateContent(content)` - 更新文件内容
  - `setCursorPosition(line, column)` - 设置光标位置
  - `markAsSaved()` - 标记文件为已保存
  - `closeFile()` - 关闭当前文件
  - `updateStats()` - 更新统计信息

### useEnvironmentStore

管理系统环境检测结果：

- **状态**:
  - `nodeVersion` - Node.js 版本号
  - `nodeInstalled` - Node.js 是否已安装
  - `packageManager` - 当前包管理器（npm 或 pnpm）
  - `packageManagerVersion` - 包管理器版本
  - `isChecking` - 是否正在检查
  - `error` - 错误信息

- **计算属性**:
  - `isReady` - 环境是否就绪（Node.js 已安装且有包管理器）
  - `environmentInfo` - 环境信息对象

- **方法**:
  - `checkEnvironment()` - 执行完整的环境检测（推荐使用）
  - `checkNodejs()` - 只检查 Node.js
  - `getNodejsVersion()` - 获取 Node.js 版本
  - `checkPackageManager(manager)` - 检查指定的包管理器
  - `setNodeVersion(version, installed)` - 设置 Node.js 版本
  - `setPackageManager(manager, version)` - 设置包管理器
  - `setChecking(checking)` - 设置检查状态
  - `setError(error)` - 设置错误信息
  - `reset()` - 重置环境信息

- **使用示例**:

```typescript
import { useEnvironmentStore } from '@/stores'

const envStore = useEnvironmentStore()

// 执行完整的环境检测
await envStore.checkEnvironment()

// 检查环境状态
if (!envStore.nodeInstalled) {
  alert('请先安装 Node.js')
} else {
  console.log('Node.js 版本:', envStore.nodeVersion)
  console.log('包管理器:', envStore.packageManager)
}

// 在模板中使用
<template>
  <div v-if="envStore.isChecking">正在检测环境...</div>
  <div v-else-if="envStore.error">错误: {{ envStore.error }}</div>
  <div v-else>
    <p>Node.js: {{ envStore.nodeVersion || '未安装' }}</p>
    <p>包管理器: {{ envStore.packageManager }} {{ envStore.packageManagerVersion }}</p>
    <p>状态: {{ envStore.isReady ? '就绪' : '未就绪' }}</p>
  </div>
</template>
```

## 最佳实践

1. **使用计算属性访问状态** - 这样可以获得响应式更新
2. **在 setup 函数中获取 store** - 避免在全局作用域中创建 store 实例
3. **使用类型安全** - 充分利用 TypeScript 的类型检查
4. **保持 store 的单一职责** - 每个 store 只管理相关的状态
5. **使用 store 方法修改状态** - 不要直接修改状态对象

## 扩展 Store

要添加新的 store，请按照以下步骤：

1. 在 `stores` 目录中创建新文件（例如 `git.ts`）
2. 使用 `defineStore` 定义 store
3. 在 `index.ts` 中导出新的 store
4. 在组件中导入并使用

示例：

```typescript
// stores/git.ts
import { defineStore } from 'pinia'
import { ref } from 'vue'

export const useGitStore = defineStore('git', () => {
  const branch = ref('')
  const status = ref('')

  const setBranch = (newBranch: string) => {
    branch.value = newBranch
  }

  return { branch, status, setBranch }
})
```

```typescript
// stores/index.ts
export { useGitStore } from './git.ts'
```
