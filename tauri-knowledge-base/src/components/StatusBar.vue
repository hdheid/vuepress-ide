<template>
  <!--
    状态栏组件
    需求 8.7: 使用状态栏显示当前文件路径、字符数、行数等信息
    需求 8.3: 鼠标悬停时显示工具提示
    需求 1.6: 显示 Node.js 版本信息
    需求 1.8: 显示当前使用的包管理器类型
    需求 3.7: 显示 VuePress_Dev_Server 的启动状态
  -->
  <div class="status-bar" role="status" aria-label="状态栏">
    <div class="status-bar-left">
      <!-- 文件路径和编辑器信息 -->
      <n-tooltip trigger="hover" :delay="500">
        <template #trigger>
          <span v-if="editorStore.hasFile" class="status-item">
            {{ editorStore.filePath }}
            <span v-if="editorStore.isDirty" class="dirty-dot" aria-label="未保存">●</span>
          </span>
          <span v-else class="status-item">就绪</span>
        </template>
        {{ editorStore.hasFile ? `文件: ${editorStore.filePath}` : '没有打开的文件' }}
      </n-tooltip>

      <!-- 光标位置 -->
      <n-tooltip v-if="editorStore.hasFile" trigger="hover" :delay="500">
        <template #trigger>
          <span class="status-item">
            行 {{ editorStore.cursorPosition.line }}, 列 {{ editorStore.cursorPosition.column }}
          </span>
        </template>
        光标位置
      </n-tooltip>

      <!-- 字符数和行数 -->
      <n-tooltip v-if="editorStore.hasFile" trigger="hover" :delay="500">
        <template #trigger>
          <span class="status-item">
            {{ editorStore.charCount }} 字符 · {{ editorStore.lineCount }} 行
          </span>
        </template>
        文件统计信息
      </n-tooltip>

      <!-- 保存状态 -->
      <span v-if="editorStore.isSaving" class="status-item saving">保存中...</span>
    </div>

    <div class="status-bar-right">
      <!-- 预览服务器状态 -->
      <n-tooltip trigger="hover" :delay="500">
        <template #trigger>
          <span class="status-item" :class="serverStatusClass">
            <span class="status-dot" :class="serverStatusClass" aria-hidden="true" />
            {{ serverStatusText }}
          </span>
        </template>
        {{ serverStatusTooltip }}
      </n-tooltip>

      <!-- Node.js 版本信息 -->
      <n-tooltip
        v-if="environmentStore.nodeInstalled && environmentStore.nodeVersion"
        trigger="hover"
        :delay="500"
      >
        <template #trigger>
          <div class="status-item">
            <n-icon
              :component="NodejsIcon"
              :size="16"
              style="vertical-align: middle; margin-right: 4px"
            />
            <span>Node.js {{ environmentStore.nodeVersion }}</span>
          </div>
        </template>
        Node.js 运行时版本
      </n-tooltip>

      <!-- 包管理器信息 -->
      <n-tooltip
        v-for="mgr in environmentStore.installedManagers"
        :key="mgr.name"
        trigger="hover"
        :delay="500"
      >
        <template #trigger>
          <div class="status-item">
            <n-icon
              :component="PackageIcon"
              :size="16"
              style="vertical-align: middle; margin-right: 4px"
            />
            <span>{{ mgr.name }} {{ mgr.version }}</span>
          </div>
        </template>
        包管理器: {{ mgr.name }} v{{ mgr.version }}
      </n-tooltip>

      <!-- 加载状态 -->
      <div v-if="environmentStore.isChecking" class="status-item">
        <n-spin :size="14" style="vertical-align: middle; margin-right: 4px" />
        <span>检测环境中...</span>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
  import { h, computed } from 'vue'
  import { NIcon, NSpin, NTooltip } from 'naive-ui'
  import { useEnvironmentStore } from '../stores/environment'
  import { useEditorStore } from '../stores/editor'
  import { usePreviewStore } from '../stores/preview'

  // ============================================================
  // Store 实例
  // ============================================================

  const environmentStore = useEnvironmentStore()
  const editorStore = useEditorStore()
  const previewStore = usePreviewStore()

  // ============================================================
  // 计算属性：预览服务器状态
  // ============================================================

  /** 服务器状态显示文本 */
  const serverStatusText = computed(() => {
    switch (previewStore.serverState) {
      case 'running':
        return '预览: 运行中'
      case 'starting':
        return '预览: 启动中'
      case 'error':
        return '预览: 错误'
      default:
        return '预览: 已停止'
    }
  })

  /** 服务器状态 CSS 类名 */
  const serverStatusClass = computed(() => {
    return `server-${previewStore.serverState}`
  })

  /** 服务器状态工具提示 */
  const serverStatusTooltip = computed(() => {
    switch (previewStore.serverState) {
      case 'running':
        return `VuePress 开发服务器运行中 (${previewStore.serverUrl || ''})`
      case 'starting':
        return 'VuePress 开发服务器正在启动...'
      case 'error':
        return `服务器错误: ${previewStore.error || '未知错误'}`
      default:
        return 'VuePress 开发服务器未启动'
    }
  })

  // ============================================================
  // 图标组件
  // ============================================================

  /** Node.js 图标 */
  const NodejsIcon = () =>
    h(
      'svg',
      {
        xmlns: 'http://www.w3.org/2000/svg',
        viewBox: '0 0 24 24',
        fill: 'currentColor',
      },
      [
        h('path', {
          d: 'M12 1.85c-.27 0-.55.07-.78.2l-7.44 4.3c-.48.28-.78.8-.78 1.36v8.58c0 .56.3 1.08.78 1.36l1.95 1.12c.95.46 1.27.47 1.71.47 1.4 0 2.21-.85 2.21-2.33V8.44c0-.12-.1-.22-.22-.22H8.5c-.12 0-.22.1-.22.22v8.47c0 .66-.68 1.31-1.77.76L4.45 16.5a.26.26 0 0 1-.11-.21V7.71c0-.09.04-.17.11-.21l7.44-4.29c.06-.04.16-.04.22 0l7.44 4.29c.07.04.11.12.11.21v8.58c0 .08-.04.16-.11.21l-7.44 4.29c-.06.04-.16.04-.22 0L10.6 20c-.06-.03-.14-.04-.19-.01-.5.28-.59.32-1.05.48-.11.04-.28.1.06.23l2.55 1.51c.24.14.5.2.78.2.27 0 .54-.07.77-.2l7.44-4.29c.48-.28.78-.8.78-1.36V7.71c0-.56-.3-1.08-.78-1.36l-7.44-4.3c-.23-.13-.5-.2-.77-.2z',
        }),
      ]
    )

  /** 包管理器图标（盒子图标） */
  const PackageIcon = () =>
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
          d: 'M21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16z',
        }),
        h('polyline', { points: '3.27 6.96 12 12.01 20.73 6.96' }),
        h('line', { x1: '12', y1: '22.08', x2: '12', y2: '12' }),
      ]
    )
</script>

<style scoped>
  .status-bar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    height: 24px;
    padding: 0 12px;
    background-color: var(--n-color);
    border-top: 1px solid var(--n-border-color);
    font-size: 12px;
    color: var(--n-text-color);
    user-select: none;
  }

  .status-bar-left,
  .status-bar-right {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .status-item {
    display: flex;
    align-items: center;
    padding: 0 8px;
    height: 100%;
    cursor: default;
    transition: background-color 0.2s;
  }

  .status-item:hover {
    background-color: var(--n-color-hover);
  }

  /* 未保存指示圆点 */
  .dirty-dot {
    color: #e8a300;
    font-size: 10px;
    margin-left: 4px;
  }

  /* 保存中状态 */
  .saving {
    color: #e8a300;
  }

  /* 服务器状态指示圆点 */
  .status-dot {
    display: inline-block;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    margin-right: 6px;
    background-color: #999;
  }

  /* 服务器运行中 - 绿色 */
  .server-running .status-dot,
  .status-dot.server-running {
    background-color: #18a058;
  }

  /* 服务器启动中 - 黄色 */
  .server-starting .status-dot,
  .status-dot.server-starting {
    background-color: #e8a300;
    animation: pulse 1.5s ease-in-out infinite;
  }

  /* 服务器错误 - 红色 */
  .server-error .status-dot,
  .status-dot.server-error {
    background-color: #d03050;
  }

  /* 服务器已停止 - 灰色 */
  .server-stopped .status-dot,
  .status-dot.server-stopped {
    background-color: #999;
  }

  /* 脉冲动画（启动中） */
  @keyframes pulse {
    0%,
    100% {
      opacity: 1;
    }
    50% {
      opacity: 0.4;
    }
  }

  /* 深色模式适配 */
  @media (prefers-color-scheme: dark) {
    .status-bar {
      background-color: #1a1a1a;
      border-top-color: #333;
      color: #e0e0e0;
    }
  }
</style>
