<template>
  <div class="status-bar">
    <div class="status-bar-left">
      <!-- 左侧：文件路径和编辑器信息 -->
      <span v-if="editorStore.hasFile" class="status-item" :title="editorStore.filePath">
        {{ editorStore.filePath }}
        <span v-if="editorStore.isDirty" class="dirty-dot">●</span>
      </span>
      <span v-else class="status-item">就绪</span>

      <!-- 光标位置 -->
      <span v-if="editorStore.hasFile" class="status-item">
        行 {{ editorStore.cursorPosition.line }}, 列 {{ editorStore.cursorPosition.column }}
      </span>

      <!-- 字符数和行数 -->
      <span v-if="editorStore.hasFile" class="status-item">
        {{ editorStore.charCount }} 字符 · {{ editorStore.lineCount }} 行
      </span>

      <!-- 保存状态 -->
      <span v-if="editorStore.isSaving" class="status-item saving">
        保存中...
      </span>
    </div>

    <div class="status-bar-right">
      <!-- Node.js 版本信息 -->
      <div
        v-if="environmentStore.nodeInstalled && environmentStore.nodeVersion"
        class="status-item"
      >
        <n-icon
          :component="NodejsIcon"
          :size="16"
          style="vertical-align: middle; margin-right: 4px"
        />
        <span>Node.js {{ environmentStore.nodeVersion }}</span>
      </div>

      <!-- 包管理器信息：显示所有已安装的包管理器 -->
      <div v-for="mgr in environmentStore.installedManagers" :key="mgr.name" class="status-item">
        <n-icon
          :component="PackageIcon"
          :size="16"
          style="vertical-align: middle; margin-right: 4px"
        />
        <span>{{ mgr.name }} {{ mgr.version }}</span>
      </div>

      <!-- 加载状态 -->
      <div v-if="environmentStore.isChecking" class="status-item">
        <n-spin :size="14" style="vertical-align: middle; margin-right: 4px" />
        <span>检测环境中...</span>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
  import { h } from 'vue'
  import { NIcon, NSpin } from 'naive-ui'
  import { useEnvironmentStore } from '../stores/environment'
  import { useEditorStore } from '../stores/editor'

  // 使用环境 store
  const environmentStore = useEnvironmentStore()

  // 使用编辑器 store
  const editorStore = useEditorStore()

  // Node.js 图标（简单的 SVG 图标）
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
          d: 'M12 1.85c-.27 0-.55.07-.78.2l-7.44 4.3c-.48.28-.78.8-.78 1.36v8.58c0 .56.3 1.08.78 1.36l1.95 1.12c.95.46 1.27.47 1.71.47 1.4 0 2.21-.85 2.21-2.33V8.44c0-.12-.1-.22-.22-.22H8.5c-.12 0-.22.1-.22.22v8.47c0 .66-.68 1.31-1.77.76L4.45 16.5a.26.26 0 0 1-.11-.21V7.71c0-.09.04-.17.11-.21l7.44-4.29c.06-.04.16-.04.22 0l7.44 4.29c.07.04.11.12.11.21v8.58c0 .08-.04.16-.11.21l-7.44 4.29c-.06.04-.16.04-.22 0L10.6 20c-.06-.03-.14-.04-.19-.01-.5.28-.59.32-1.05.48-.11.04-.28.1.06.23l2.55 1.51c.24.14.5.2.78.2.27 0 .54-.07.77-.2l7.44-4.29c.48-.28.78-.8.78-1.36V7.71c0-.56-.3-1.08-.78-1.36l-7.44-4.3c-.23-.13-.5-.2-.77-.2zm1.95 6.87c-2.42 0-2.94 1.11-2.94 2.04 0 .12.1.22.22.22h.93c.11 0 .2-.08.21-.19.15-.99.59-1.49 1.58-1.49.97 0 1.39.44 1.39 1.18 0 .48-.19.83-1.96 1.07-1.47.2-2.37.64-2.37 2.23 0 1.47 1.24 2.34 3.32 2.34 2.34 0 3.49-1.02 3.64-3.21 0-.06-.02-.12-.06-.17-.04-.05-.09-.07-.15-.07h-.94c-.1 0-.19.07-.21.17-.23 1.04-.8 1.38-1.78 1.38-1.31 0-1.46-.58-1.46-1.01 0-.57.18-.74 1.91-1.06 1.71-.32 2.42-.77 2.42-2.23 0-1.55-1.29-2.47-3.54-2.47z',
        }),
      ]
    )

  // 包管理器图标（简单的盒子图标）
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

  /* 深色模式适配 */
  @media (prefers-color-scheme: dark) {
    .status-bar {
      background-color: #1a1a1a;
      border-top-color: #333;
      color: #e0e0e0;
    }
  }
</style>
