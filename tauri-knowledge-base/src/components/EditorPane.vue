<script setup lang="ts">
  /**
   * EditorPane 组件
   * 集成 Monaco Editor 的 Markdown 编辑器容器
   *
   * 需求 2.1: 打开 Markdown 文件并应用语法高亮
   * 需求 2.2: 实时捕获输入内容
   * 需求 2.3: 使用快捷键（Ctrl+S / Cmd+S）保存当前文件到磁盘
   * 需求 2.4: 未保存状态指示
   * 需求 2.5: 支持撤销、重做等常见编辑操作
   */
  import { ref, watch, onMounted, onBeforeUnmount, nextTick } from 'vue'
  import { monaco } from '../monaco-env'
  import { useEditorStore } from '../stores/editor'
  import { useThemeStore } from '../stores/theme'
  import { useConfigStore } from '../stores/config'
  import { debounce } from '../utils/debounce'
  // 需求 12.4: 大文件性能优化配置
  import {
    classifyFileScale,
    getPerformanceOptions,
    getRecoveryDebounceMs,
    type FileScale,
  } from '../utils/editor-performance'

  // 编辑器 store
  const editorStore = useEditorStore()
  // 主题 store - 需求 8.5: 主题切换时同步编辑器主题
  const themeStore = useThemeStore()
  // 配置 store - 需求 10.3: 编辑器字体大小和字体系列配置
  const configStore = useConfigStore()

  // DOM 容器引用
  const editorContainer = ref<HTMLDivElement | null>(null)

  // Monaco Editor 实例
  let editorInstance: monaco.editor.IStandaloneCodeEditor | null = null

  // 是否正在通过代码设置内容（防止循环触发 onChange）
  let isSettingContent = false

  // ============================================================
  // 崩溃恢复防抖保存
  // 需求 11.3: 自动保存编辑器内容到本地存储
  // 需求 12.4: 大文件下延长防抖间隔，减少频繁的全量磁盘写入
  // 在每次内容变化时防抖保存恢复快照，避免崩溃丢失数据
  // ============================================================

  /** 当前文件的规模等级（small/large/huge），根据内容长度动态判定 */
  let currentFileScale: FileScale = 'small'

  /**
   * 当前生效的防抖恢复快照保存函数
   * 大文件下会被重建为更长延迟的版本
   */
  let debouncedRecoverySave: (() => void) = debounce(() => {
    editorStore.saveRecoverySnapshot()
  }, getRecoveryDebounceMs('small'))

  /**
   * 触发防抖恢复快照保存
   * 通过 wrapper 调用最新版本的 debounce 函数，确保文件切换后
   * 使用的是新规模对应的防抖延迟
   */
  const triggerDebouncedRecoverySave = () => {
    debouncedRecoverySave()
  }

  /**
   * 根据文件规模重建防抖函数，使大文件使用更长的延迟
   * 需求 12.4: 大文件降低恢复快照写入频率，避免频繁写磁盘造成卡顿
   */
  const rebuildRecoveryDebounce = (scale: FileScale) => {
    debouncedRecoverySave = debounce(() => {
      editorStore.saveRecoverySnapshot()
    }, getRecoveryDebounceMs(scale))
  }

  // ============================================================
  // 自动保存定时器
  // 需求 10.4: 允许用户配置自动保存间隔
  // 需求 12.6: 使用防抖技术优化预览更新
  // ============================================================

  /** 自动保存定时器 ID */
  let autoSaveTimer: ReturnType<typeof setTimeout> | null = null

  /**
   * 清除自动保存定时器
   */
  const clearAutoSaveTimer = () => {
    if (autoSaveTimer !== null) {
      clearTimeout(autoSaveTimer)
      autoSaveTimer = null
    }
  }

  // 注意: 防抖保存功能已由 resetAutoSaveTimer 实现（需求 10.4, 12.6）
  // resetAutoSaveTimer 根据用户配置的自动保存间隔进行防抖保存

  /**
   * 重置自动保存定时器
   * 每次内容变化时调用，实现"停止输入后 N 秒自动保存"的防抖效果
   */
  const resetAutoSaveTimer = () => {
    clearAutoSaveTimer()

    const interval = configStore.config.autoSaveInterval
    // interval 为 0 表示禁用自动保存
    if (!interval || interval <= 0) return
    // 没有打开文件或没有未保存修改时不启动定时器
    if (!editorStore.hasFile || !editorStore.isDirty) return

    autoSaveTimer = setTimeout(async () => {
      // 再次检查是否仍有未保存修改（防止定时器触发时已手动保存）
      if (editorStore.isDirty && editorStore.hasFile) {
        await editorStore.saveFile()
      }
    }, interval * 1000)
  }

  /**
   * 根据主题 store 的 resolvedTheme 获取 Monaco 编辑器主题名称
   * 需求 8.5: 切换主题时立即应用到所有界面元素（包括编辑器）
   */
  const getMonacoTheme = (): string => {
    return themeStore.isDark ? 'vs-dark' : 'vs'
  }

  /**
   * 从 Monaco Editor 模型中同步撤销/重做状态到 store
   * 需求 2.5: 支持撤销、重做操作
   */
  const syncUndoRedoState = () => {
    if (!editorInstance) return
    const model = editorInstance.getModel()
    if (!model) return

    // Monaco 的 EditStack 通过 canUndo/canRedo 暴露状态
    // 使用内部 API 获取 undo stack 状态
    const canUndo = (model as unknown as { canUndo(): boolean }).canUndo()
    const canRedo = (model as unknown as { canRedo(): boolean }).canRedo()
    editorStore.updateUndoRedoState(canUndo, canRedo)
  }

  /**
   * 执行撤销操作
   * 需求 2.5: 支持撤销操作
   */
  const triggerUndo = () => {
    if (!editorInstance) return
    editorInstance.trigger('editor-pane', 'undo', null)
    editorInstance.focus()
  }

  /**
   * 执行重做操作
   * 需求 2.5: 支持重做操作
   */
  const triggerRedo = () => {
    if (!editorInstance) return
    editorInstance.trigger('editor-pane', 'redo', null)
    editorInstance.focus()
  }

  /**
   * 在选中文本两侧包裹 Markdown 语法标记
   * 如果没有选中文本，则插入标记并将光标放在中间
   *
   * @param editor - Monaco Editor 实例
   * @param prefix - 前缀标记（如 `**`、`*`、`` ` ``）
   * @param suffix - 后缀标记（默认与 prefix 相同）
   */
  const wrapSelection = (editor: monaco.editor.ICodeEditor, prefix: string, suffix?: string) => {
    const model = editor.getModel()
    const selection = editor.getSelection()
    if (!model || !selection) return

    const sfx = suffix ?? prefix
    const selectedText = model.getValueInRange(selection)

    // 检查选中文本是否已被相同标记包裹，如果是则移除（toggle 行为）
    if (
      selectedText.startsWith(prefix) &&
      selectedText.endsWith(sfx) &&
      selectedText.length >= prefix.length + sfx.length
    ) {
      // 移除包裹标记
      const unwrapped = selectedText.slice(prefix.length, selectedText.length - sfx.length)
      editor.executeEdits('markdown-shortcut', [{ range: selection, text: unwrapped }])
      return
    }

    // 检查选区外侧是否已有标记（光标在标记内部选中了文本）
    const startCol = selection.startColumn - prefix.length
    const endCol = selection.endColumn + sfx.length
    if (startCol >= 1 && endCol <= model.getLineMaxColumn(selection.endLineNumber)) {
      const outerRange = new monaco.Range(
        selection.startLineNumber,
        startCol,
        selection.endLineNumber,
        endCol
      )
      const outerText = model.getValueInRange(outerRange)
      if (outerText === prefix + selectedText + sfx) {
        // 移除外侧标记
        editor.executeEdits('markdown-shortcut', [{ range: outerRange, text: selectedText }])
        return
      }
    }

    if (selectedText) {
      // 有选中文本：在两侧添加标记
      editor.executeEdits('markdown-shortcut', [
        { range: selection, text: `${prefix}${selectedText}${sfx}` },
      ])
    } else {
      // 无选中文本：插入标记并将光标放在中间
      const pos = selection.getStartPosition()
      editor.executeEdits('markdown-shortcut', [
        {
          range: new monaco.Range(pos.lineNumber, pos.column, pos.lineNumber, pos.column),
          text: `${prefix}${sfx}`,
        },
      ])
      // 将光标移到标记中间
      editor.setPosition({
        lineNumber: pos.lineNumber,
        column: pos.column + prefix.length,
      })
    }
    editor.focus()
  }

  /**
   * 在当前行首切换 Markdown 行级语法（如标题 `# `、列表 `- ` 等）
   * 如果行首已有该前缀则移除，否则添加
   *
   * @param editor - Monaco Editor 实例
   * @param linePrefix - 行首前缀（如 `# `、`- `、`> `）
   */
  const toggleLinePrefix = (editor: monaco.editor.ICodeEditor, linePrefix: string) => {
    const model = editor.getModel()
    const selection = editor.getSelection()
    if (!model || !selection) return

    const lineNumber = selection.startLineNumber
    const lineContent = model.getLineContent(lineNumber)

    if (lineContent.startsWith(linePrefix)) {
      // 已有前缀，移除
      const range = new monaco.Range(lineNumber, 1, lineNumber, linePrefix.length + 1)
      editor.executeEdits('markdown-shortcut', [{ range, text: '' }])
    } else {
      // 添加前缀
      const range = new monaco.Range(lineNumber, 1, lineNumber, 1)
      editor.executeEdits('markdown-shortcut', [{ range, text: linePrefix }])
    }
    editor.focus()
  }

  /**
   * 插入 Markdown 链接模板
   * 如果有选中文本，将其作为链接文字；否则插入空模板
   *
   * @param editor - Monaco Editor 实例
   */
  const insertLink = (editor: monaco.editor.ICodeEditor) => {
    const model = editor.getModel()
    const selection = editor.getSelection()
    if (!model || !selection) return

    const selectedText = model.getValueInRange(selection)

    if (selectedText) {
      // 有选中文本：用作链接文字，光标定位到 URL 位置
      editor.executeEdits('markdown-shortcut', [
        { range: selection, text: `[${selectedText}](url)` },
      ])
      // 选中 "url" 方便用户直接输入
      const endLine = selection.startLineNumber
      const urlStart = selection.startColumn + selectedText.length + 2 // `[text](`
      editor.setSelection(new monaco.Range(endLine, urlStart, endLine, urlStart + 3))
    } else {
      // 无选中文本：插入空链接模板
      const pos = selection.getStartPosition()
      editor.executeEdits('markdown-shortcut', [
        {
          range: new monaco.Range(pos.lineNumber, pos.column, pos.lineNumber, pos.column),
          text: '[](url)',
        },
      ])
      // 光标定位到方括号内
      editor.setPosition({ lineNumber: pos.lineNumber, column: pos.column + 1 })
    }
    editor.focus()
  }

  /**
   * 注册所有键盘快捷键
   * 需求 2.3: Ctrl+S / Cmd+S 保存
   * 需求 2.5: 常见编辑操作快捷键
   *
   * @param editor - Monaco Editor 实例
   */
  const registerKeyboardShortcuts = (editor: monaco.editor.IStandaloneCodeEditor) => {
    // ---- 文件操作 ----

    // Ctrl+S / Cmd+S: 保存文件
    editor.addAction({
      id: 'save-file',
      label: '保存文件',
      keybindings: [monaco.KeyMod.CtrlCmd | monaco.KeyCode.KeyS],
      run: async () => {
        const store = useEditorStore()
        await store.saveFile()
      },
    })

    // ---- Markdown 格式化快捷键 ----

    // Ctrl+B: 加粗 **text**
    editor.addAction({
      id: 'markdown-bold',
      label: 'Markdown: 加粗',
      keybindings: [monaco.KeyMod.CtrlCmd | monaco.KeyCode.KeyB],
      run: (ed) => wrapSelection(ed, '**'),
    })

    // Ctrl+I: 斜体 *text*
    editor.addAction({
      id: 'markdown-italic',
      label: 'Markdown: 斜体',
      keybindings: [monaco.KeyMod.CtrlCmd | monaco.KeyCode.KeyI],
      run: (ed) => wrapSelection(ed, '*'),
    })

    // Ctrl+Shift+S: 删除线 ~~text~~
    editor.addAction({
      id: 'markdown-strikethrough',
      label: 'Markdown: 删除线',
      keybindings: [monaco.KeyMod.CtrlCmd | monaco.KeyMod.Shift | monaco.KeyCode.KeyS],
      run: (ed) => wrapSelection(ed, '~~'),
    })

    // Ctrl+`: 行内代码 `code`
    editor.addAction({
      id: 'markdown-inline-code',
      label: 'Markdown: 行内代码',
      keybindings: [monaco.KeyMod.CtrlCmd | monaco.KeyCode.Backquote],
      run: (ed) => wrapSelection(ed, '`'),
    })

    // Ctrl+K: 插入链接 [text](url)
    editor.addAction({
      id: 'markdown-link',
      label: 'Markdown: 插入链接',
      keybindings: [monaco.KeyMod.CtrlCmd | monaco.KeyCode.KeyK],
      run: (ed) => insertLink(ed),
    })

    // Ctrl+Shift+C: 代码块 ```\n...\n```
    editor.addAction({
      id: 'markdown-code-block',
      label: 'Markdown: 代码块',
      keybindings: [monaco.KeyMod.CtrlCmd | monaco.KeyMod.Shift | monaco.KeyCode.KeyC],
      run: (ed) => wrapSelection(ed, '```\n', '\n```'),
    })

    // ---- Markdown 行级快捷键 ----

    // Ctrl+Shift+1: 一级标题
    editor.addAction({
      id: 'markdown-heading-1',
      label: 'Markdown: 一级标题',
      keybindings: [monaco.KeyMod.CtrlCmd | monaco.KeyMod.Shift | monaco.KeyCode.Digit1],
      run: (ed) => toggleLinePrefix(ed, '# '),
    })

    // Ctrl+Shift+2: 二级标题
    editor.addAction({
      id: 'markdown-heading-2',
      label: 'Markdown: 二级标题',
      keybindings: [monaco.KeyMod.CtrlCmd | monaco.KeyMod.Shift | monaco.KeyCode.Digit2],
      run: (ed) => toggleLinePrefix(ed, '## '),
    })

    // Ctrl+Shift+3: 三级标题
    editor.addAction({
      id: 'markdown-heading-3',
      label: 'Markdown: 三级标题',
      keybindings: [monaco.KeyMod.CtrlCmd | monaco.KeyMod.Shift | monaco.KeyCode.Digit3],
      run: (ed) => toggleLinePrefix(ed, '### '),
    })

    // Ctrl+Shift+Q: 引用块
    editor.addAction({
      id: 'markdown-blockquote',
      label: 'Markdown: 引用',
      keybindings: [monaco.KeyMod.CtrlCmd | monaco.KeyMod.Shift | monaco.KeyCode.KeyQ],
      run: (ed) => toggleLinePrefix(ed, '> '),
    })

    // Ctrl+Shift+U: 无序列表
    editor.addAction({
      id: 'markdown-unordered-list',
      label: 'Markdown: 无序列表',
      keybindings: [monaco.KeyMod.CtrlCmd | monaco.KeyMod.Shift | monaco.KeyCode.KeyU],
      run: (ed) => toggleLinePrefix(ed, '- '),
    })

    // Ctrl+Shift+O: 有序列表
    editor.addAction({
      id: 'markdown-ordered-list',
      label: 'Markdown: 有序列表',
      keybindings: [monaco.KeyMod.CtrlCmd | monaco.KeyMod.Shift | monaco.KeyCode.KeyO],
      run: (ed) => toggleLinePrefix(ed, '1. '),
    })

    // Ctrl+Shift+T: 任务列表
    editor.addAction({
      id: 'markdown-task-list',
      label: 'Markdown: 任务列表',
      keybindings: [monaco.KeyMod.CtrlCmd | monaco.KeyMod.Shift | monaco.KeyCode.KeyT],
      run: (ed) => toggleLinePrefix(ed, '- [ ] '),
    })
  }

  /**
   * 根据当前文件内容的规模更新 Monaco Editor 的性能相关配置
   *
   * 需求 12.4: 支持打开和编辑最大 10MB 的 Markdown 文件
   *
   * 在文件初次加载和切换时调用，根据字符数动态启用/关闭：
   * - 小地图、粘性滚动、括号对着色、缩进引导
   * - 代码折叠、自动换行、空白符渲染、选中高亮
   * - 光标平滑动画、平滑滚动、验证装饰
   *
   * 同时根据文件规模重建恢复快照的防抖函数，大文件下
   * 使用更长的延迟以减少磁盘写入频率。
   */
  const applyPerformanceOptionsForContent = () => {
    if (!editorInstance) return
    const nextScale = classifyFileScale(editorStore.content.length)
    if (nextScale === currentFileScale) return
    currentFileScale = nextScale
    editorInstance.updateOptions(getPerformanceOptions(nextScale))
    rebuildRecoveryDebounce(nextScale)
  }

  /**
   * 初始化 Monaco Editor 实例
   */
  const initEditor = () => {
    if (!editorContainer.value) return

    // 需求 12.4: 根据初始内容长度判定文件规模，选取对应的性能配置
    currentFileScale = classifyFileScale(editorStore.content.length)
    rebuildRecoveryDebounce(currentFileScale)
    const perfOptions = getPerformanceOptions(currentFileScale)

    // 创建编辑器实例
    // 需求 10.3: 使用配置 store 中的字体大小和字体系列
    // 需求 12.4: 合并大文件性能优化配置（位于末尾以覆盖默认值）
    editorInstance = monaco.editor.create(editorContainer.value, {
      value: editorStore.content,
      language: 'markdown',
      theme: getMonacoTheme(),
      fontSize: configStore.config.editorFontSize || 14,
      fontFamily: configStore.config.editorFontFamily || "Consolas, 'Courier New', monospace",
      lineNumbers: 'on',
      wordWrap: 'on',
      automaticLayout: true,
      scrollBeyondLastLine: false,
      tabSize: 2,
      insertSpaces: true,
      cursorBlinking: 'smooth',
      padding: { top: 8 },
      // 辅助功能
      accessibilitySupport: 'auto',
      ariaLabel: 'Markdown 编辑器',
      // 大文件性能优化（覆盖上面的默认值，例如 minimap、smoothScrolling 等）
      ...perfOptions,
    })

    // 需求 2.2: 监听内容变化，实时捕获输入内容
    editorInstance.onDidChangeModelContent(() => {
      if (isSettingContent) return
      const value = editorInstance?.getValue() || ''
      editorStore.updateContent(value)
      // 内容变化后同步撤销/重做状态
      syncUndoRedoState()
      // 需求 10.4: 内容变化后重置自动保存定时器（防抖）
      resetAutoSaveTimer()
      // 需求 11.3: 内容变化后防抖保存恢复快照，防止崩溃丢失数据
      // 需求 12.4: 大文件使用更长的防抖间隔
      triggerDebouncedRecoverySave()
    })

    // 监听光标位置变化，更新 store 中的光标位置
    editorInstance.onDidChangeCursorPosition((e) => {
      editorStore.setCursorPosition(e.position.lineNumber, e.position.column)
    })

    // ============================================================
    // 快捷键注册
    // 需求 2.3: Ctrl+S / Cmd+S 保存
    // 需求 2.5: 常见编辑操作快捷键
    // ============================================================

    registerKeyboardShortcuts(editorInstance)

    // 初始同步撤销/重做状态
    syncUndoRedoState()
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
    // 文件切换后同步撤销/重做状态
    syncUndoRedoState()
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
        // 需求 12.4: 文件切换后根据新内容长度重新评估并应用性能配置
        applyPerformanceOptionsForContent()
        // 重置光标到文件开头
        editorInstance?.setPosition({ lineNumber: 1, column: 1 })
        editorInstance?.focus()
      }
    }
  )

  /**
   * 监听主题 store 变化，自动切换编辑器主题
   * 需求 8.5: 切换主题时立即应用到所有界面元素
   *
   * 使用 themeStore.resolvedTheme 而非系统 media query，
   * 这样无论用户选择 light/dark/auto 模式，编辑器都能正确同步
   */
  watch(
    () => themeStore.resolvedTheme,
    (newTheme) => {
      const monacoTheme = newTheme === 'dark' ? 'vs-dark' : 'vs'
      monaco.editor.setTheme(monacoTheme)
    }
  )

  /**
   * 监听配置 store 中的字体设置变化，实时更新编辑器
   * 需求 10.3: 允许用户配置编辑器字体大小和字体系列
   *
   * 当用户在设置对话框中修改字体大小或字体系列并保存后，
   * 编辑器会立即应用新的字体配置
   */
  watch(
    () => configStore.config.editorFontSize,
    (newSize) => {
      if (editorInstance && newSize) {
        editorInstance.updateOptions({ fontSize: newSize })
      }
    }
  )

  watch(
    () => configStore.config.editorFontFamily,
    (newFamily) => {
      if (editorInstance && newFamily) {
        editorInstance.updateOptions({ fontFamily: newFamily })
      }
    }
  )

  /**
   * 监听自动保存间隔配置变化
   * 需求 10.4: 允许用户配置自动保存间隔
   *
   * 当用户修改自动保存间隔后，立即按新间隔重置定时器；
   * 设为 0 时清除定时器（禁用自动保存）
   */
  watch(
    () => configStore.config.autoSaveInterval,
    (newInterval) => {
      if (!newInterval || newInterval <= 0) {
        // 禁用自动保存，清除定时器
        clearAutoSaveTimer()
      } else if (editorStore.isDirty) {
        // 有未保存修改时，按新间隔重新启动定时器
        resetAutoSaveTimer()
      }
    }
  )

  // 组件挂载时初始化编辑器
  onMounted(async () => {
    await nextTick()
    initEditor()
  })

  // 组件卸载前销毁编辑器并清理自动保存定时器
  onBeforeUnmount(() => {
    clearAutoSaveTimer()
    editorInstance?.dispose()
    editorInstance = null
  })

  /**
   * 重试保存文件
   * 需求 11.2: 写入失败时提供重试选项
   */
  const handleRetrySave = async () => {
    await editorStore.saveFile()
  }

  /**
   * 处理重新加载文件
   * 需求 9.3: 用户选择重新加载文件
   */
  const handleReloadFile = async () => {
    const success = await editorStore.reloadFile()
    if (success && editorInstance) {
      // 重新加载成功后，更新编辑器内容
      setEditorContent(editorStore.content)
      // 重置光标到文件开头
      editorInstance.setPosition({ lineNumber: 1, column: 1 })
      editorInstance.focus()
    }
  }

  /**
   * 暴露方法供父组件调用
   */
  defineExpose({
    /** 聚焦编辑器 */
    focus: () => editorInstance?.focus(),
    /** 获取编辑器实例（高级用途） */
    getEditor: () => editorInstance,
    /** 触发撤销 */
    triggerUndo,
    /** 触发重做 */
    triggerRedo,
  })
</script>

<template>
  <div class="editor-pane">
    <!-- 编辑器标签栏：显示文件名、未保存状态和操作按钮 -->
    <div class="editor-tab-bar" v-if="editorStore.hasFile">
      <span class="editor-tab" :class="{ 'is-dirty': editorStore.isDirty }">
        {{ editorStore.fileName }}
        <!-- 需求 2.4: 未保存状态指示器 -->
        <span v-if="editorStore.isDirty" class="dirty-indicator" title="未保存的更改">●</span>
      </span>

      <!-- 右侧操作区 -->
      <span class="tab-bar-spacer" />

      <!-- 需求 2.5: 撤销按钮 -->
      <button
        class="tab-action-btn"
        :disabled="!editorStore.undoRedoState.canUndo"
        title="撤销 (Ctrl+Z)"
        @click="triggerUndo"
      >
        <svg
          xmlns="http://www.w3.org/2000/svg"
          width="14"
          height="14"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="2"
          stroke-linecap="round"
          stroke-linejoin="round"
        >
          <polyline points="1 4 1 10 7 10" />
          <path d="M3.51 15a9 9 0 1 0 2.13-9.36L1 10" />
        </svg>
      </button>

      <!-- 需求 2.5: 重做按钮 -->
      <button
        class="tab-action-btn"
        :disabled="!editorStore.undoRedoState.canRedo"
        title="重做 (Ctrl+Y)"
        @click="triggerRedo"
      >
        <svg
          xmlns="http://www.w3.org/2000/svg"
          width="14"
          height="14"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="2"
          stroke-linecap="round"
          stroke-linejoin="round"
        >
          <polyline points="23 4 23 10 17 10" />
          <path d="M20.49 15a9 9 0 1 1-2.13-9.36L23 10" />
        </svg>
      </button>

      <!-- 保存按钮 -->
      <button
        class="tab-action-btn"
        :disabled="!editorStore.isDirty || editorStore.isSaving"
        :title="editorStore.isDirty ? '保存文件 (Ctrl+S)' : '没有需要保存的更改'"
        @click="editorStore.saveFile()"
      >
        <svg
          xmlns="http://www.w3.org/2000/svg"
          width="14"
          height="14"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="2"
          stroke-linecap="round"
          stroke-linejoin="round"
        >
          <path d="M19 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11l5 5v11a2 2 0 0 1-2 2z" />
          <polyline points="17 21 17 13 7 13 7 21" />
          <polyline points="7 3 7 8 15 8" />
        </svg>
      </button>
    </div>

    <!--
      需求 11.2: 保存失败错误横幅
      写入失败时显示错误信息，编辑器内容保持不变
      提供重试和关闭按钮
    -->
    <div v-if="editorStore.saveError" class="error-banner error-banner--save" role="alert">
      <svg
        xmlns="http://www.w3.org/2000/svg"
        width="14"
        height="14"
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        stroke-width="2"
        stroke-linecap="round"
        stroke-linejoin="round"
        class="error-icon"
      >
        <circle cx="12" cy="12" r="10" />
        <line x1="12" y1="8" x2="12" y2="12" />
        <line x1="12" y1="16" x2="12.01" y2="16" />
      </svg>
      <span class="error-text">保存失败: {{ editorStore.saveError }}</span>
      <button class="error-action-btn" title="重试保存" @click="handleRetrySave">重试</button>
      <button class="error-close-btn" title="关闭提示" @click="editorStore.clearSaveError()">✕</button>
    </div>

    <!--
      需求 11.1: 文件读取失败错误横幅
      读取失败时显示错误信息
    -->
    <div v-if="editorStore.loadError && !editorStore.hasFile" class="error-banner error-banner--load" role="alert">
      <svg
        xmlns="http://www.w3.org/2000/svg"
        width="14"
        height="14"
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        stroke-width="2"
        stroke-linecap="round"
        stroke-linejoin="round"
        class="error-icon"
      >
        <circle cx="12" cy="12" r="10" />
        <line x1="12" y1="8" x2="12" y2="12" />
        <line x1="12" y1="16" x2="12.01" y2="16" />
      </svg>
      <span class="error-text">打开文件失败: {{ editorStore.loadError }}</span>
    </div>

    <!--
      需求 9.2, 9.3: 外部修改检测提示
      当前打开的文件被外部修改时提示用户重新加载
    -->
    <div
      v-if="editorStore.externalModificationDetected"
      class="error-banner error-banner--external"
      role="alert"
    >
      <svg
        xmlns="http://www.w3.org/2000/svg"
        width="14"
        height="14"
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        stroke-width="2"
        stroke-linecap="round"
        stroke-linejoin="round"
        class="error-icon"
      >
        <path d="M10.29 3.86L1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0z" />
        <line x1="12" y1="9" x2="12" y2="13" />
        <line x1="12" y1="17" x2="12.01" y2="17" />
      </svg>
      <span class="error-text">
        <!-- 需求 9.4: 区分冲突和普通外部修改 -->
        <template v-if="editorStore.isDirty">
          文件冲突: 此文件已被外部程序修改，但您在编辑器中也有未保存的更改。
        </template>
        <template v-else>
          此文件已被外部程序修改。
        </template>
      </span>
      <button class="error-action-btn" title="重新加载文件" @click="handleReloadFile">
        重新加载
      </button>
      <button
        class="error-close-btn"
        title="保留当前内容"
        @click="editorStore.dismissExternalModification()"
      >
        ✕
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
    background-color: var(--panel-bg);
    border-bottom: 1px solid var(--border-color);
    font-size: 13px;
    user-select: none;
  }

  .editor-tab {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 4px 8px;
    border-radius: 4px;
    color: var(--text-primary);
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

  /* 标签栏操作按钮（撤销、重做、保存） */
  .tab-action-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 26px;
    height: 22px;
    border: none;
    border-radius: 4px;
    background: transparent;
    color: var(--btn-text);
    cursor: pointer;
    transition:
      background-color 0.15s,
      color 0.15s;
    margin-left: 2px;
  }

  .tab-action-btn:hover:not(:disabled) {
    background-color: var(--btn-hover-bg);
    color: var(--btn-hover-text);
  }

  .tab-action-btn:disabled {
    opacity: 0.35;
    cursor: default;
  }

  .editor-container {
    flex: 1;
    min-height: 0;
  }

  /* ============================================================
   * 错误横幅样式
   * 需求 11.1: 文件读取失败时显示错误消息
   * 需求 11.2: 文件写入失败时显示错误消息并保护编辑器内容
   * ============================================================ */

  /* 错误横幅基础样式 */
  .error-banner {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 12px;
    font-size: 12px;
    line-height: 1.4;
    flex-shrink: 0;
  }

  /* 保存失败横幅 - 红色警告 */
  .error-banner--save {
    background-color: var(--error-banner-bg, #fff0f0);
    border-bottom: 1px solid var(--error-banner-border, #ffd0d0);
    color: var(--error-banner-text, #c04040);
  }

  /* 加载失败横幅 - 橙色警告 */
  .error-banner--load {
    background-color: var(--warn-banner-bg, #fff8f0);
    border-bottom: 1px solid var(--warn-banner-border, #ffe0c0);
    color: var(--warn-banner-text, #a06020);
  }

  /* 外部修改横幅 - 蓝色信息 */
  .error-banner--external {
    background-color: var(--info-banner-bg, #f0f8ff);
    border-bottom: 1px solid var(--info-banner-border, #c0d8ff);
    color: var(--info-banner-text, #2060a0);
  }

  /* 错误图标 */
  .error-icon {
    flex-shrink: 0;
  }

  /* 错误文本 */
  .error-text {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* 错误操作按钮（重试） */
  .error-action-btn {
    flex-shrink: 0;
    padding: 2px 10px;
    border: 1px solid rgba(240, 160, 160, 0.3);
    border-radius: 3px;
    background: transparent;
    color: inherit;
    font-size: 11px;
    cursor: pointer;
    transition: background-color 0.15s;
  }

  .error-action-btn:hover {
    background-color: rgba(255, 255, 255, 0.1);
  }

  /* 错误关闭按钮 */
  .error-close-btn {
    flex-shrink: 0;
    width: 20px;
    height: 20px;
    display: flex;
    align-items: center;
    justify-content: center;
    border: none;
    border-radius: 3px;
    background: transparent;
    color: inherit;
    font-size: 12px;
    cursor: pointer;
    opacity: 0.7;
    transition: opacity 0.15s, background-color 0.15s;
  }

  .error-close-btn:hover {
    opacity: 1;
    background-color: rgba(255, 255, 255, 0.1);
  }
</style>
