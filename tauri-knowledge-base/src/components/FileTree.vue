<template>
  <div class="file-tree" @contextmenu.prevent>
    <!-- 文件树头部：标题 + 刷新按钮 -->
    <div class="file-tree-header">
      <span class="file-tree-title">文件浏览器</span>
      <n-button
        quaternary
        size="tiny"
        :loading="fileSystemStore.isLoading"
        title="刷新文件树"
        @click="handleRefresh"
      >
        <template #icon>
          <n-icon :component="RefreshIcon" :size="14" />
        </template>
      </n-button>
    </div>

    <!-- 加载状态 -->
    <div v-if="fileSystemStore.isLoading && !fileSystemStore.hasTree" class="file-tree-loading">
      <n-spin size="small" />
      <n-text depth="3" style="font-size: 12px">加载文件树...</n-text>
    </div>

    <!-- 错误状态 -->
    <div v-else-if="fileSystemStore.error" class="file-tree-error">
      <n-text depth="3" style="font-size: 12px; color: #e88080">
        {{ fileSystemStore.error }}
      </n-text>
      <n-button size="tiny" quaternary @click="handleRefresh">重试</n-button>
    </div>

    <!-- 空状态 -->
    <div v-else-if="!fileSystemStore.hasTree" class="file-tree-empty">
      <n-text depth="3" style="font-size: 12px">暂无文件</n-text>
    </div>

    <!-- 文件树内容 -->
    <div
      v-else
      class="file-tree-content"
      role="tree"
      aria-label="文件浏览器"
      @contextmenu.prevent.self="handleRootContextMenu"
    >
      <FileTreeNode
        v-for="node in fileSystemStore.treeData"
        :key="node.key"
        :node="node"
        :depth="0"
        :selected-path="fileSystemStore.selectedNodePath"
        :expanded-keys="fileSystemStore.expandedKeys"
        @select="handleNodeClick"
        @toggle="handleToggle"
        @contextmenu="handleNodeContextMenu"
      />
    </div>

    <!-- 右键菜单 -->
    <Teleport to="body">
      <div
        v-if="contextMenu.visible"
        class="context-menu-overlay"
        @click="closeContextMenu"
        @contextmenu.prevent="closeContextMenu"
      />
      <div
        v-if="contextMenu.visible"
        class="context-menu"
        :style="{ left: contextMenu.x + 'px', top: contextMenu.y + 'px' }"
        role="menu"
        aria-label="文件操作菜单"
      >
        <!-- 新建文件/文件夹操作（目录节点在自身下创建，文件节点在父目录下创建，根目录右键也可创建） -->
        <div class="context-menu-item" role="menuitem" @click="handleCreateFileInDir">
          <n-icon :component="NewFileIcon" :size="14" />
          <span>新建文件</span>
        </div>
        <div class="context-menu-item" role="menuitem" @click="handleCreateFolderInDir">
          <n-icon :component="NewFolderIcon" :size="14" />
          <span>新建文件夹</span>
        </div>
        <!-- 节点操作（仅在右键点击了具体节点时显示） -->
        <template v-if="contextMenu.target">
          <div class="context-menu-divider" />
          <div class="context-menu-item" role="menuitem" @click="handleRenameNode">
            <n-icon :component="RenameIcon" :size="14" />
            <span>重命名</span>
          </div>
          <div
            class="context-menu-item context-menu-item--danger"
            role="menuitem"
            @click="handleDeleteNode"
          >
            <n-icon :component="DeleteIcon" :size="14" />
            <span>删除</span>
          </div>
          <div class="context-menu-divider" />
          <div class="context-menu-item" role="menuitem" @click="handleCopyPath">
            <n-icon :component="CopyIcon" :size="14" />
            <span>复制路径</span>
          </div>
        </template>
      </div>
    </Teleport>
  </div>
</template>

<script setup lang="ts">
  import { h, reactive, onMounted, onUnmounted } from 'vue'
  import { NButton, NIcon, NSpin, NText, useMessage, useDialog } from 'naive-ui'
  import { useFileSystemStore, type TreeNode } from '../stores/filesystem'
  import { useProjectStore } from '../stores/project'
  import FileTreeNode from './FileTreeNode.vue'

  // ============================================================
  // Store 和工具
  // ============================================================

  const fileSystemStore = useFileSystemStore()
  const projectStore = useProjectStore()
  const message = useMessage()
  const dialog = useDialog()

  // ============================================================
  // 事件定义
  // ============================================================

  const emit = defineEmits<{
    /** 用户点击文件节点，请求打开文件 */
    selectFile: [path: string]
  }>()

  // ============================================================
  // 右键菜单状态
  // ============================================================

  /** 右键菜单状态 */
  const contextMenu = reactive({
    visible: false,
    x: 0,
    y: 0,
    target: null as TreeNode | null,
  })

  // ============================================================
  // 文件树操作
  // ============================================================

  /**
   * 初始化文件树
   * 加载当前项目的文件树并启动文件监控
   */
  const initTree = async () => {
    if (projectStore.currentProject?.docsPath) {
      const docsPath = projectStore.currentProject.docsPath
      await fileSystemStore.loadTree(docsPath)
      await fileSystemStore.startWatching(docsPath)
    }
  }

  /** 刷新文件树 */
  const handleRefresh = async () => {
    await fileSystemStore.refreshTree()
  }

  /**
   * 处理节点点击
   * 文件节点 → 触发 selectFile 事件
   * 目录节点 → 切换展开/折叠
   */
  const handleNodeClick = (node: TreeNode) => {
    fileSystemStore.setSelectedNode(node.path)

    if (node.type === 'file') {
      emit('selectFile', node.path)
    } else {
      // 目录节点：切换展开/折叠
      fileSystemStore.toggleExpanded(node.key)
    }
  }

  /** 处理目录展开/折叠切换 */
  const handleToggle = (node: TreeNode) => {
    fileSystemStore.toggleExpanded(node.key)
  }

  // ============================================================
  // 右键菜单操作
  // ============================================================

  /** 显示右键菜单 */
  const handleNodeContextMenu = (node: TreeNode, event: MouseEvent) => {
    event.preventDefault()
    event.stopPropagation()
    contextMenu.visible = true
    contextMenu.x = event.clientX
    contextMenu.y = event.clientY
    contextMenu.target = node
    // 同时选中该节点
    fileSystemStore.setSelectedNode(node.path)
  }

  /**
   * 在文件树空白区域右键 → 在根目录下创建
   * target 为 null 表示根目录操作
   */
  const handleRootContextMenu = (event: MouseEvent) => {
    event.preventDefault()
    event.stopPropagation()
    contextMenu.visible = true
    contextMenu.x = event.clientX
    contextMenu.y = event.clientY
    contextMenu.target = null
  }

  /** 关闭右键菜单 */
  const closeContextMenu = () => {
    contextMenu.visible = false
    contextMenu.target = null
  }

  /**
   * 获取新建文件/文件夹的目标目录
   * - 目录节点 → 在该目录下创建
   * - 文件节点 → 在其父目录下创建
   * - 无目标（根目录右键）→ 在根目录下创建
   */
  const getTargetDir = (): string | null => {
    const target = contextMenu.target
    if (!target) {
      // 根目录右键
      return fileSystemStore.rootPath
    }
    if (target.type === 'directory') {
      return target.path
    }
    // 文件节点：取父目录
    const separator = target.path.includes('\\') ? '\\' : '/'
    const parts = target.path.split(separator)
    parts.pop()
    return parts.join(separator) || null
  }

  /** 在目标目录下新建文件 */
  const handleCreateFileInDir = () => {
    const targetDir = getTargetDir()
    closeContextMenu()
    if (!targetDir) return

    dialog.create({
      title: '新建文件',
      content: () =>
        h('div', { style: 'padding: 8px 0' }, [
          h('input', {
            id: 'new-file-input',
            type: 'text',
            placeholder: '请输入文件名（如 note.md）',
            style:
              'width: 100%; padding: 6px 10px; border: 1px solid #ddd; border-radius: 4px; font-size: 14px; outline: none;',
            onFocus: (e: FocusEvent) => {
              ;(e.target as HTMLInputElement).style.borderColor = '#18a058'
            },
            onBlur: (e: FocusEvent) => {
              ;(e.target as HTMLInputElement).style.borderColor = '#ddd'
            },
            // 对话框打开后自动聚焦输入框
            onVnodeMounted: () => {
              setTimeout(() => {
                const input = document.getElementById('new-file-input') as HTMLInputElement
                input?.focus()
              }, 50)
            },
          }),
        ]),
      positiveText: '创建',
      negativeText: '取消',
      onPositiveClick: async () => {
        const input = document.getElementById('new-file-input') as HTMLInputElement
        const fileName = input?.value?.trim()
        if (!fileName) {
          message.warning('请输入文件名')
          return false
        }
        try {
          const separator = targetDir.includes('\\') ? '\\' : '/'
          const newPath = `${targetDir}${separator}${fileName}`
          await fileSystemStore.createFile(newPath)
          // 展开父目录
          fileSystemStore.expandNode(targetDir)
          message.success(`已创建文件: ${fileName}`)
        } catch (err) {
          message.error(err instanceof Error ? err.message : '创建文件失败')
        }
      },
    })
  }

  /** 在目标目录下新建文件夹 */
  const handleCreateFolderInDir = () => {
    const targetDir = getTargetDir()
    closeContextMenu()
    if (!targetDir) return

    dialog.create({
      title: '新建文件夹',
      content: () =>
        h('div', { style: 'padding: 8px 0' }, [
          h('input', {
            id: 'new-folder-input',
            type: 'text',
            placeholder: '请输入文件夹名称',
            style:
              'width: 100%; padding: 6px 10px; border: 1px solid #ddd; border-radius: 4px; font-size: 14px; outline: none;',
            onFocus: (e: FocusEvent) => {
              ;(e.target as HTMLInputElement).style.borderColor = '#18a058'
            },
            onBlur: (e: FocusEvent) => {
              ;(e.target as HTMLInputElement).style.borderColor = '#ddd'
            },
            // 对话框打开后自动聚焦输入框
            onVnodeMounted: () => {
              setTimeout(() => {
                const input = document.getElementById('new-folder-input') as HTMLInputElement
                input?.focus()
              }, 50)
            },
          }),
        ]),
      positiveText: '创建',
      negativeText: '取消',
      onPositiveClick: async () => {
        const input = document.getElementById('new-folder-input') as HTMLInputElement
        const folderName = input?.value?.trim()
        if (!folderName) {
          message.warning('请输入文件夹名称')
          return false
        }
        try {
          const separator = targetDir.includes('\\') ? '\\' : '/'
          const newPath = `${targetDir}${separator}${folderName}`
          await fileSystemStore.createDirectory(newPath)
          fileSystemStore.expandNode(targetDir)
          message.success(`已创建文件夹: ${folderName}`)
        } catch (err) {
          message.error(err instanceof Error ? err.message : '创建文件夹失败')
        }
      },
    })
  }

  /** 重命名节点 */
  const handleRenameNode = () => {
    const target = contextMenu.target
    closeContextMenu()
    if (!target) return

    dialog.create({
      title: '重命名',
      content: () =>
        h('div', { style: 'padding: 8px 0' }, [
          h('input', {
            id: 'rename-input',
            type: 'text',
            value: target.label,
            style:
              'width: 100%; padding: 6px 10px; border: 1px solid #ddd; border-radius: 4px; font-size: 14px; outline: none;',
            onFocus: (e: FocusEvent) => {
              ;(e.target as HTMLInputElement).style.borderColor = '#18a058'
            },
            onBlur: (e: FocusEvent) => {
              ;(e.target as HTMLInputElement).style.borderColor = '#ddd'
            },
          }),
        ]),
      positiveText: '确定',
      negativeText: '取消',
      onPositiveClick: async () => {
        const input = document.getElementById('rename-input') as HTMLInputElement
        const newName = input?.value?.trim()
        if (!newName) {
          message.warning('名称不能为空')
          return false
        }
        if (newName === target.label) return
        try {
          // 构建新路径：替换最后一段路径
          const separator = target.path.includes('\\') ? '\\' : '/'
          const parts = target.path.split(separator)
          parts[parts.length - 1] = newName
          const newPath = parts.join(separator)
          await fileSystemStore.renamePath(target.path, newPath)
          message.success(`已重命名为: ${newName}`)
        } catch (err) {
          message.error(err instanceof Error ? err.message : '重命名失败')
        }
      },
    })
  }

  /** 删除节点 */
  const handleDeleteNode = () => {
    const target = contextMenu.target
    closeContextMenu()
    if (!target) return

    const typeLabel = target.type === 'directory' ? '文件夹' : '文件'
    dialog.warning({
      title: `删除${typeLabel}`,
      content: `确定要删除${typeLabel} "${target.label}" 吗？此操作不可撤销。`,
      positiveText: '删除',
      negativeText: '取消',
      onPositiveClick: async () => {
        try {
          await fileSystemStore.deletePath(target.path)
          message.success(`已删除: ${target.label}`)
        } catch (err) {
          message.error(err instanceof Error ? err.message : '删除失败')
        }
      },
    })
  }

  /** 复制路径到剪贴板 */
  const handleCopyPath = async () => {
    const target = contextMenu.target
    closeContextMenu()
    if (!target) return

    try {
      await navigator.clipboard.writeText(target.path)
      message.success('路径已复制')
    } catch {
      message.error('复制路径失败')
    }
  }

  // ============================================================
  // 生命周期
  // ============================================================

  onMounted(() => {
    initTree()
  })

  onUnmounted(async () => {
    await fileSystemStore.stopWatching()
  })

  // ============================================================
  // 图标组件
  // ============================================================

  /** 刷新图标 */
  const RefreshIcon = () =>
    h(
      'svg',
      {
        xmlns: 'http://www.w3.org/2000/svg',
        viewBox: '0 0 24 24',
        fill: 'none',
        stroke: 'currentColor',
        'stroke-width': '2',
        'stroke-linecap': 'round',
        'stroke-linejoin': 'round',
      },
      [
        h('polyline', { points: '23 4 23 10 17 10' }),
        h('polyline', { points: '1 20 1 14 7 14' }),
        h('path', { d: 'M3.51 9a9 9 0 0 1 14.85-3.36L23 10M1 14l4.64 4.36A9 9 0 0 0 20.49 15' }),
      ]
    )

  /** 新建文件图标 */
  const NewFileIcon = () =>
    h(
      'svg',
      {
        xmlns: 'http://www.w3.org/2000/svg',
        viewBox: '0 0 24 24',
        fill: 'none',
        stroke: 'currentColor',
        'stroke-width': '2',
        'stroke-linecap': 'round',
        'stroke-linejoin': 'round',
      },
      [
        h('path', { d: 'M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z' }),
        h('polyline', { points: '14 2 14 8 20 8' }),
        h('line', { x1: '12', y1: '18', x2: '12', y2: '12' }),
        h('line', { x1: '9', y1: '15', x2: '15', y2: '15' }),
      ]
    )

  /** 新建文件夹图标 */
  const NewFolderIcon = () =>
    h(
      'svg',
      {
        xmlns: 'http://www.w3.org/2000/svg',
        viewBox: '0 0 24 24',
        fill: 'none',
        stroke: 'currentColor',
        'stroke-width': '2',
        'stroke-linecap': 'round',
        'stroke-linejoin': 'round',
      },
      [
        h('path', {
          d: 'M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z',
        }),
        h('line', { x1: '12', y1: '11', x2: '12', y2: '17' }),
        h('line', { x1: '9', y1: '14', x2: '15', y2: '14' }),
      ]
    )

  /** 重命名图标 */
  const RenameIcon = () =>
    h(
      'svg',
      {
        xmlns: 'http://www.w3.org/2000/svg',
        viewBox: '0 0 24 24',
        fill: 'none',
        stroke: 'currentColor',
        'stroke-width': '2',
        'stroke-linecap': 'round',
        'stroke-linejoin': 'round',
      },
      [h('path', { d: 'M17 3a2.828 2.828 0 1 1 4 4L7.5 20.5 2 22l1.5-5.5L17 3z' })]
    )

  /** 删除图标 */
  const DeleteIcon = () =>
    h(
      'svg',
      {
        xmlns: 'http://www.w3.org/2000/svg',
        viewBox: '0 0 24 24',
        fill: 'none',
        stroke: 'currentColor',
        'stroke-width': '2',
        'stroke-linecap': 'round',
        'stroke-linejoin': 'round',
      },
      [
        h('polyline', { points: '3 6 5 6 21 6' }),
        h('path', {
          d: 'M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2',
        }),
      ]
    )

  /** 复制图标 */
  const CopyIcon = () =>
    h(
      'svg',
      {
        xmlns: 'http://www.w3.org/2000/svg',
        viewBox: '0 0 24 24',
        fill: 'none',
        stroke: 'currentColor',
        'stroke-width': '2',
        'stroke-linecap': 'round',
        'stroke-linejoin': 'round',
      },
      [
        h('rect', { x: '9', y: '9', width: '13', height: '13', rx: '2', ry: '2' }),
        h('path', { d: 'M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1' }),
      ]
    )
</script>

<style scoped>
  /* 文件树容器 */
  .file-tree {
    display: flex;
    flex-direction: column;
    height: 100%;
    width: 100%;
    overflow: hidden;
    user-select: none;
    font-size: 13px;
  }

  /* 头部：标题 + 刷新按钮 */
  .file-tree-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 8px 12px;
    border-bottom: 1px solid var(--border-color, #e8e8e8);
    flex-shrink: 0;
  }

  .file-tree-title {
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.5px;
    color: var(--text-color-3, #999);
  }

  /* 加载/错误/空状态 */
  .file-tree-loading,
  .file-tree-error,
  .file-tree-empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 24px 12px;
    flex: 1;
  }

  /* 文件树内容区域 - 可滚动 */
  .file-tree-content {
    flex: 1;
    overflow-y: auto;
    overflow-x: hidden;
    padding: 4px 0;
  }

  /* 自定义滚动条 */
  .file-tree-content::-webkit-scrollbar {
    width: 6px;
  }

  .file-tree-content::-webkit-scrollbar-track {
    background: transparent;
  }

  .file-tree-content::-webkit-scrollbar-thumb {
    background-color: rgba(0, 0, 0, 0.15);
    border-radius: 3px;
  }

  .file-tree-content::-webkit-scrollbar-thumb:hover {
    background-color: rgba(0, 0, 0, 0.25);
  }

  /* ============================================================
   * 右键菜单样式
   * ============================================================ */

  /* 右键菜单遮罩层 - 点击关闭菜单 */
  .context-menu-overlay {
    position: fixed;
    top: 0;
    left: 0;
    right: 0;
    bottom: 0;
    z-index: 999;
  }

  /* 右键菜单容器 */
  .context-menu {
    position: fixed;
    z-index: 1000;
    min-width: 160px;
    background: var(--card-color, #fff);
    border: 1px solid var(--border-color, #e0e0e0);
    border-radius: 6px;
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.12);
    padding: 4px 0;
    font-size: 13px;
  }

  /* 菜单项 */
  .context-menu-item {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 12px;
    cursor: pointer;
    transition: background-color 0.15s;
    color: var(--text-color, #333);
  }

  .context-menu-item:hover {
    background-color: var(--hover-color, #f5f5f5);
  }

  /* 危险操作（删除）样式 */
  .context-menu-item--danger {
    color: #e88080;
  }

  .context-menu-item--danger:hover {
    background-color: #fff0f0;
  }

  /* 菜单分隔线 */
  .context-menu-divider {
    height: 1px;
    background-color: var(--border-color, #e8e8e8);
    margin: 4px 0;
  }

  /* 深色模式适配 */
  @media (prefers-color-scheme: dark) {
    .file-tree-header {
      border-bottom-color: #404040;
    }

    .context-menu {
      background: #2a2a2a;
      border-color: #404040;
      box-shadow: 0 4px 12px rgba(0, 0, 0, 0.3);
    }

    .context-menu-item {
      color: #e0e0e0;
    }

    .context-menu-item:hover {
      background-color: #363636;
    }

    .context-menu-item--danger:hover {
      background-color: #3a2020;
    }

    .context-menu-divider {
      background-color: #404040;
    }

    .file-tree-content::-webkit-scrollbar-thumb {
      background-color: rgba(255, 255, 255, 0.15);
    }

    .file-tree-content::-webkit-scrollbar-thumb:hover {
      background-color: rgba(255, 255, 255, 0.25);
    }
  }
</style>
