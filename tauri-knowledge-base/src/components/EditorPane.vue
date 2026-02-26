<script setup lang="ts">
  /**
   * EditorPane 组件
   * 集成 Monaco Editor 的 Markdown 编辑器容器
   *
   * 需求 2.1: 打开 Markdown 文件并应用语法高亮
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

    // 监听内容变化
    editorInstance.onDidChangeModelContent(() => {
      if (isSettingContent) return
      const value = editorInstance?.getValue() || ''
      editorStore.updateContent(value)
    })

    // 监听光标位置变化
    editorInstance.onDidChangeCursorPosition((e) => {
      editorStore.setCursorPosition(e.position.lineNumber, e.position.column)
    })
  }

  /**
   * 设置编辑器内容（不触发 onChange 回调）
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

  .editor-container {
    flex: 1;
    min-height: 0;
  }
</style>
