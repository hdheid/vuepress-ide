<script setup lang="ts">
  /**
   * EditorPane 组件
   * 集成 Monaco Editor 的 Markdown 编辑器容器
   *
   * 需求 2.1: 打开 Markdown 文件并应用语法高亮
   * 需求 2.2: 实时捕获输入内容
   * 需求 2.3: 使用快捷键（Ctrl+S / Cmd+S）保存当前文件到磁盘
   */
  import { ref, watch, onMounted, onBeforeUnmount, nextTick } from 'vue'
  import { monaco } from '../monaco-env'
  import { useEditorStore } from '../stores/editor'

  // 编辑器 store
  const editorStore = useEditorStore()

  // DOM 容器引用
  const editorContainer = ref<HTMLDivElement | null>(null)

  // Monaco Editor 实例
  let editorInstance: monaco.editor.IStandaloneCodeEditor | null = null

  // 是否正在通过代码设置内容（防止循环触发 onChange）
  let isSettingContent = false

  /**
   * 检测系统是否为暗色主题
   */
  const isDarkTheme = (): boolean => {
    return window.matchMedia('(prefers-color-scheme: dark)').matches
  }

  /**
   * 初始化 Monaco Editor 实例
   */
  const initEditor = () => {
    if (!editorContainer.value) return

    // 创建编辑器实例
    editorInstance = monaco.editor.create(editorContainer.value, {
      value: editorStore.content,
      language: 'markdown',
      theme: isDarkTheme() ? 'vs-dark' : 'vs',
      fontSize: 14,
      lineNumbers: 'on',
      minimap: { enabled: true },
      wordWrap: 'on',
      automaticLayout: true,
      scrollBeyondLastLine: false,
      tabSize: 2,
      insertSpaces: true,
      renderWhitespace: 'selection',
      smoothScrolling: true,
      cursorBlinking: 'smooth',
      cursorSmoothCaretAnimation: 'on',
      padding: { top: 8 },
      // 辅助功能
      accessibilitySupport: 'auto',
      ariaLabel: 'Markdown 编辑器',
    })

    // 需求 2.2: 监听内容变化，实时捕获输入内容
    editorInstance.onDidChangeModelContent(() => {
      if (isSettingContent) return
      const value = editorInstance?.getValue() || ''
      editorStore.updateContent(value)
    })

    // 监听光标位置变化，更新 store 中的光标位置
    editorInstance.onDidChangeCursorPosition((e) => {
      editorStore.setCursorPosition(e.position.lineNumber, e.position.column)
    })

    // 需求 2.3: 注册 Ctrl+S / Cmd+S 保存快捷键
    editorInstance.addAction({
      id: 'save-file',
      label: '保存文件',
      keybindings: [monaco.KeyMod.CtrlCmd | monaco.KeyCode.KeyS],
      run: async () => {
        // 在回调中重新获取 store 实例，避免闭包中代理对象失效
        const store = useEditorStore()
        await store.saveFile()
      },
    })
  }

  /**
   * 设置编辑器内容（不触发 onChange 回调）
   * 用于文件切换时从外部更新编辑器内容
   */
  const setEditorContent = (content: string) => {
    if (!editorInstance) return
    isSettingContent = true
    editorInstance.setValue(content)
    isSettingContent = false
  }

  /**
   * 监听 store 中的文件切换
   * 当 editorStore.currentFile 变化时，更新编辑器内容
   */
  watch(
    () => editorStore.currentFile,
    () => {
      if (editorStore.hasFile) {
        setEditorContent(editorStore.content)
        // 重置光标到文件开头
        editorInstance?.setPosition({ lineNumber: 1, column: 1 })
        editorInstance?.focus()
      }
    }
  )

  /**
   * 监听系统主题变化，自动切换编辑器主题
   */
  const handleThemeChange = (e: MediaQueryListEvent) => {
    monaco.editor.setTheme(e.matches ? 'vs-dark' : 'vs')
  }

  // 组件挂载时初始化编辑器
  onMounted(async () => {
    await nextTick()
    initEditor()

    // 监听系统主题变化
    window.matchMedia('(prefers-color-scheme: dark)').addEventListener('change', handleThemeChange)
  })

  // 组件卸载前销毁编辑器
  onBeforeUnmount(() => {
    window
      .matchMedia('(prefers-color-scheme: dark)')
      .removeEventListener('change', handleThemeChange)
    editorInstance?.dispose()
    editorInstance = null
  })

  /**
   * 暴露方法供父组件调用
   */
  defineExpose({
    /** 聚焦编辑器 */
    focus: () => editorInstance?.focus(),
    /** 获取编辑器实例（高级用途） */
    getEditor: () => editorInstance,
  })
</script>

<template>
  <div class="editor-pane">
    <!-- 编辑器标签栏：显示文件名和未保存状态 -->
    <div class="editor-tab-bar" v-if="editorStore.hasFile">
      <span class="editor-tab" :class="{ 'is-dirty': editorStore.isDirty }">
        {{ editorStore.fileName }}
        <!-- 需求 2.4: 未保存状态指示器 -->
        <span v-if="editorStore.isDirty" class="dirty-indicator" title="未保存的更改">●</span>
      </span>

      <!-- 右侧操作区 -->
      <span class="tab-bar-spacer" />
      <button
        class="save-btn"
        :disabled="!editorStore.isDirty || editorStore.isSaving"
        :title="editorStore.isDirty ? '保存文件 (Ctrl+S)' : '没有需要保存的更改'"
        @click="editorStore.saveFile()"
      >
        <!-- 保存图标 (floppy disk SVG) -->
        <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M19 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11l5 5v11a2 2 0 0 1-2 2z"/>
          <polyline points="17 21 17 13 7 13 7 21"/>
          <polyline points="7 3 7 8 15 8"/>
        </svg>
      </button>
    </div>

    <!-- 编辑器容器 -->
    <div ref="editorContainer" class="editor-container" role="region" aria-label="代码编辑器" />
  </div>
</template>

<style scoped>
  .editor-pane {
    display: flex;
    flex-direction: column;
    flex: 1;
    overflow: hidden;
  }

  /* 编辑器标签栏 */
  .editor-tab-bar {
    display: flex;
    align-items: center;
    height: 32px;
    padding: 0 8px;
    background-color: #f3f3f3;
    border-bottom: 1px solid #e0e0e0;
    font-size: 13px;
    user-select: none;
  }

  .editor-tab {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 4px 8px;
    border-radius: 4px;
    color: #333;
  }

  /* 未保存状态的标签样式 */
  .editor-tab.is-dirty {
    font-style: italic;
  }

  /* 未保存指示器圆点 */
  .dirty-indicator {
    color: #e8a300;
    font-size: 10px;
    line-height: 1;
  }

  /* 标签栏弹性间隔 */
  .tab-bar-spacer {
    flex: 1;
  }

  /* 保存按钮 */
  .save-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 26px;
    height: 22px;
    border: none;
    border-radius: 4px;
    background: transparent;
    color: #616161;
    cursor: pointer;
    transition: background-color 0.15s, color 0.15s;
  }

  .save-btn:hover:not(:disabled) {
    background-color: rgba(0, 0, 0, 0.08);
    color: #333;
  }

  .save-btn:disabled {
    opacity: 0.35;
    cursor: default;
  }

  .editor-container {
    flex: 1;
    min-height: 0;
  }

  /* 深色模式适配 */
  @media (prefers-color-scheme: dark) {
    .editor-tab-bar {
      background-color: #252526;
      border-bottom-color: #3c3c3c;
    }

    .editor-tab {
      color: #ccc;
    }

    .dirty-indicator {
      color: #e8a300;
    }

    .save-btn {
      color: #aaa;
    }

    .save-btn:hover:not(:disabled) {
      background-color: rgba(255, 255, 255, 0.1);
      color: #e0e0e0;
    }
  }
</style>
