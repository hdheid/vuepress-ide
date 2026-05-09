<template>
  <!-- 单个文件树节点 -->
  <div class="tree-node-wrapper">
    <!-- 节点行 -->
    <div
      class="tree-node"
      :class="{
        'tree-node--selected': selectedPath === node.path,
        'tree-node--directory': node.type === 'directory',
      }"
      :style="{ paddingLeft: depth * 16 + 8 + 'px' }"
      role="treeitem"
      :aria-expanded="node.type === 'directory' ? isExpanded : undefined"
      :aria-selected="selectedPath === node.path"
      :title="node.path"
      @click.stop="handleClick"
      @contextmenu.stop.prevent="handleContextMenu"
    >
      <!-- 展开/折叠箭头（仅目录，且目录有子项） -->
      <!-- 懒加载场景下优先用 hasChildren 判断；若后端未提供，则通过 children 是否非空判断 -->
      <span
        v-if="node.type === 'directory' && hasAnyChildren"
        class="tree-node-arrow"
        :class="{ 'tree-node-arrow--expanded': isExpanded }"
        @click.stop="handleToggle"
      >
        <svg
          xmlns="http://www.w3.org/2000/svg"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="2"
          stroke-linecap="round"
          stroke-linejoin="round"
          width="12"
          height="12"
        >
          <polyline points="9 18 15 12 9 6" />
        </svg>
      </span>
      <!-- 文件节点或空目录的占位符，保持对齐 -->
      <span v-else class="tree-node-arrow-placeholder" />

      <!-- 文件/文件夹图标 -->
      <span class="tree-node-icon">
        <!-- 文件夹图标 -->
        <svg
          v-if="node.type === 'directory'"
          xmlns="http://www.w3.org/2000/svg"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.5"
          stroke-linecap="round"
          stroke-linejoin="round"
          width="14"
          height="14"
        >
          <path
            v-if="isExpanded"
            d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"
            fill="rgba(24, 160, 88, 0.15)"
            stroke="#18a058"
          />
          <path
            v-else
            d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"
            fill="rgba(24, 160, 88, 0.08)"
            stroke="#18a058"
          />
        </svg>
        <!-- Markdown 文件图标 -->
        <svg
          v-else-if="isMarkdown"
          xmlns="http://www.w3.org/2000/svg"
          viewBox="0 0 24 24"
          fill="none"
          stroke="#5b9bd5"
          stroke-width="1.5"
          stroke-linecap="round"
          stroke-linejoin="round"
          width="14"
          height="14"
        >
          <path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z" />
          <polyline points="14 2 14 8 20 8" />
          <line x1="8" y1="13" x2="16" y2="13" />
          <line x1="8" y1="17" x2="12" y2="17" />
        </svg>
        <!-- 通用文件图标 -->
        <svg
          v-else
          xmlns="http://www.w3.org/2000/svg"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.5"
          stroke-linecap="round"
          stroke-linejoin="round"
          width="14"
          height="14"
          style="opacity: 0.6"
        >
          <path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z" />
          <polyline points="14 2 14 8 20 8" />
        </svg>
      </span>

      <!-- 文件名 -->
      <span class="tree-node-label" :class="gitLabelClass">
        {{ node.label }}
      </span>

      <!-- Git 状态指示器 -->
      <span
        v-if="node.gitStatus"
        class="tree-node-git-status"
        :class="`git-status--${node.gitStatus}`"
        :title="gitStatusTitle"
      >
        {{ gitStatusChar }}
      </span>
    </div>

    <!-- 子节点（仅展开的目录） -->
    <!-- 懒加载提示：目录已展开但 children 尚未加载（为 undefined）时显示加载中 -->
    <div
      v-if="node.type === 'directory' && isExpanded"
      role="group"
    >
      <!-- 子节点尚未加载（懒加载） -->
      <div
        v-if="node.children === undefined"
        class="tree-node-loading"
        :style="{ paddingLeft: (depth + 1) * 16 + 8 + 'px' }"
      >
        <span class="tree-node-loading-spinner" aria-hidden="true"></span>
        <span>加载中...</span>
      </div>
      <!-- 已加载但为空的目录 -->
      <div
        v-else-if="node.children.length === 0"
        class="tree-node-empty"
        :style="{ paddingLeft: (depth + 1) * 16 + 8 + 'px' }"
      >
        空目录
      </div>
      <!-- 已加载的子节点 -->
      <FileTreeNode
        v-else
        v-for="child in node.children"
        :key="child.key"
        :node="child"
        :depth="depth + 1"
        :selected-path="selectedPath"
        :expanded-keys="expandedKeys"
        @select="(n: TreeNode) => emit('select', n)"
        @toggle="(n: TreeNode) => emit('toggle', n)"
        @contextmenu="(n: TreeNode, e: MouseEvent) => emit('contextmenu', n, e)"
      />
    </div>
  </div>
</template>

<script setup lang="ts">
  import { computed } from 'vue'
  import type { TreeNode } from '../stores/filesystem'

  // ============================================================
  // Props
  // ============================================================

  const props = defineProps<{
    /** 当前节点数据 */
    node: TreeNode
    /** 缩进深度 */
    depth: number
    /** 当前选中的节点路径 */
    selectedPath: string | null
    /** 展开的节点 key 集合 */
    expandedKeys: Set<string>
  }>()

  // ============================================================
  // 事件
  // ============================================================

  const emit = defineEmits<{
    /** 选中节点 */
    select: [node: TreeNode]
    /** 切换展开/折叠 */
    toggle: [node: TreeNode]
    /** 右键菜单 */
    contextmenu: [node: TreeNode, event: MouseEvent]
  }>()

  // ============================================================
  // 计算属性
  // ============================================================

  /** 当前目录是否展开 */
  const isExpanded = computed(() => props.expandedKeys.has(props.node.key))

  /**
   * 目录是否包含子项
   *
   * 优先级：
   * 1. 如果后端提供了 hasChildren 字段（懒加载场景），使用它
   * 2. 否则回退到检查 children 数组是否非空（完全加载场景）
   *
   * 这样保证无论是懒加载还是完全加载的节点，都能正确显示展开箭头
   */
  const hasAnyChildren = computed(() => {
    if (props.node.type !== 'directory') return false
    if (typeof props.node.hasChildren === 'boolean') return props.node.hasChildren
    return !!(props.node.children && props.node.children.length > 0)
  })

  /** 是否为 Markdown 文件 */
  const isMarkdown = computed(() => {
    const name = props.node.label.toLowerCase()
    return name.endsWith('.md') || name.endsWith('.markdown')
  })

  /** Git 状态对应的单字符标识 */
  const gitStatusChar = computed(() => {
    switch (props.node.gitStatus) {
      case 'modified':
        return 'M'
      case 'staged':
        return 'S'
      case 'untracked':
        return 'U'
      case 'conflict':
        return 'C'
      case 'ignored':
        return 'I'
      default:
        return ''
    }
  })

  /** Git 状态的中文提示文本 */
  const gitStatusTitle = computed(() => {
    switch (props.node.gitStatus) {
      case 'modified':
        return '已修改'
      case 'staged':
        return '已暂存'
      case 'untracked':
        return '未跟踪'
      case 'conflict':
        return '存在冲突'
      case 'ignored':
        return '已忽略'
      default:
        return ''
    }
  })

  /** 根据 Git 状态和文件类型计算文件名的 CSS 类 */
  const gitLabelClass = computed(() => {
    const classes: Record<string, boolean> = {
      'tree-node-label--markdown': isMarkdown.value,
    }
    // Git 状态会覆盖 Markdown 高亮色
    if (props.node.gitStatus && props.node.gitStatus !== 'ignored') {
      classes[`tree-node-label--git-${props.node.gitStatus}`] = true
    }
    return classes
  })

  // ============================================================
  // 事件处理
  // ============================================================

  /** 点击节点 */
  const handleClick = () => {
    emit('select', props.node)
  }

  /** 点击展开/折叠箭头 */
  const handleToggle = () => {
    emit('toggle', props.node)
  }

  /** 右键菜单 */
  const handleContextMenu = (event: MouseEvent) => {
    emit('contextmenu', props.node, event)
  }
</script>

<style scoped>
  /* 节点行 */
  .tree-node {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 3px 8px;
    cursor: pointer;
    transition: background-color 0.1s;
    white-space: nowrap;
    min-height: 26px;
  }

  .tree-node:hover {
    background-color: var(--hover-bg);
  }

  .tree-node--selected {
    background-color: var(--selected-bg);
  }

  .tree-node--selected:hover {
    background-color: var(--selected-hover-bg);
  }

  /* 展开/折叠箭头 */
  .tree-node-arrow {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 16px;
    height: 16px;
    flex-shrink: 0;
    transition: transform 0.15s ease;
    opacity: 0.5;
    border-radius: 3px;
  }

  .tree-node-arrow:hover {
    opacity: 0.8;
    background-color: var(--hover-bg);
  }

  .tree-node-arrow--expanded {
    transform: rotate(90deg);
  }

  /* 文件节点的箭头占位符 */
  .tree-node-arrow-placeholder {
    width: 16px;
    height: 16px;
    flex-shrink: 0;
  }

  /* 文件/文件夹图标 */
  .tree-node-icon {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 16px;
    height: 16px;
    flex-shrink: 0;
  }

  /* 文件名 */
  .tree-node-label {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 13px;
    line-height: 1.4;
  }

  /* Markdown 文件名高亮 */
  .tree-node-label--markdown {
    color: var(--md-color, #5b9bd5);
  }

  /* ============================================================
   * Git 状态样式
   * ============================================================ */

  /* Git 状态指示器（右侧单字符标记） */
  .tree-node-git-status {
    margin-left: auto;
    padding-right: 8px;
    font-size: 11px;
    font-weight: 600;
    flex-shrink: 0;
    line-height: 1;
  }

  /* 已修改 - 橙黄色 */
  .git-status--modified {
    color: #e2a032;
  }

  /* 已暂存 - 绿色 */
  .git-status--staged {
    color: #18a058;
  }

  /* 未跟踪 - 绿色（新文件） */
  .git-status--untracked {
    color: #73c991;
  }

  /* 冲突 - 红色 */
  .git-status--conflict {
    color: #e55050;
  }

  /* 已忽略 - 灰色 */
  .git-status--ignored {
    color: #888;
  }

  /* Git 状态对文件名颜色的影响 */
  .tree-node-label--git-modified {
    color: #e2a032;
  }

  .tree-node-label--git-staged {
    color: #18a058;
  }

  .tree-node-label--git-untracked {
    color: #73c991;
  }

  .tree-node-label--git-conflict {
    color: #e55050;
  }

  /* ============================================================
   * 懒加载状态样式
   * ============================================================ */

  /* 子节点加载中提示 */
  .tree-node-loading {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 8px;
    font-size: 12px;
    color: var(--text-muted, #888);
    font-style: italic;
    min-height: 22px;
  }

  /* 旋转加载指示器 */
  .tree-node-loading-spinner {
    display: inline-block;
    width: 10px;
    height: 10px;
    border: 1.5px solid var(--text-muted, #888);
    border-top-color: transparent;
    border-radius: 50%;
    animation: tree-spinner 0.8s linear infinite;
  }

  @keyframes tree-spinner {
    to {
      transform: rotate(360deg);
    }
  }

  /* 空目录提示 */
  .tree-node-empty {
    padding: 4px 8px;
    font-size: 12px;
    color: var(--text-muted, #888);
    font-style: italic;
    opacity: 0.7;
    min-height: 22px;
  }
</style>
