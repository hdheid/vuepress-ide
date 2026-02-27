<template>
  <!--
    VuePress Theme Plume 配置管理组件
    需求 14.2: 渲染所有 Plume 配置项为独立的开关列表
    需求 14.3: 显示每个配置项的名称、描述和当前状态
    需求 14.4: 支持所有 36 个配置项的管理
    需求 14.5: 点击开关只修改该配置项的值
  -->
  <n-modal
    :show="visible"
    preset="card"
    title="Markdown 增强配置"
    :style="{ width: '640px', maxHeight: '85vh' }"
    :mask-closable="true"
    :closable="true"
    @update:show="handleClose"
    role="dialog"
    aria-label="VuePress 配置管理"
    :content-style="{ padding: 0 }"
    :footer-style="{ padding: '12px 20px 16px' }"
  >
    <!-- 标题右侧：变更计数徽标 -->
    <template #header-extra>
      <n-badge
        v-if="changedCount > 0"
        :value="changedCount"
        :max="99"
        type="warning"
        style="margin-right: 12px"
      />
    </template>

    <!-- 加载状态 -->
    <div v-if="isLoading" class="config-loading">
      <n-spin size="large" />
      <p class="loading-text">正在加载配置...</p>
    </div>

    <!-- 错误状态 - 需求 14.9: 配置解析失败时显示错误信息并提供手动编辑选项 -->
    <div v-else-if="errorMessage" class="config-error">
      <div class="error-icon-wrapper">
        <!-- 错误图标 -->
        <svg class="error-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <circle cx="12" cy="12" r="10" /><line x1="12" y1="8" x2="12" y2="12" /><line x1="12" y1="16" x2="12.01" y2="16" />
        </svg>
      </div>
      <p class="error-title">配置加载失败</p>
      <p class="error-message">{{ errorMessage }}</p>
      <p class="error-hint">配置文件可能格式不正确或不存在</p>
      <div class="error-actions">
        <n-button size="small" @click="loadConfig">
          <!-- 重试图标 -->
          <template #icon>
            <svg class="btn-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="23 4 23 10 17 10" /><path d="M20.49 15a9 9 0 1 1-2.12-9.36L23 10" /></svg>
          </template>
          重试
        </n-button>
        <n-button size="small" type="primary" @click="handleManualEdit">
          <!-- 编辑图标 -->
          <template #icon>
            <svg class="btn-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M11 4H4a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7" /><path d="M18.5 2.5a2.121 2.121 0 0 1 3 3L12 15l-4 1 1-4 9.5-9.5z" /></svg>
          </template>
          手动编辑配置文件
        </n-button>
      </div>
    </div>

    <!-- 空状态：没有配置项 -->
    <div v-else-if="configItems.length === 0" class="config-empty">
      <n-empty description="未找到配置项" />
    </div>

    <!-- 配置项列表（含搜索和过滤） -->
    <template v-else>
      <!-- 搜索和过滤区域（粘性定位） -->
      <div class="filter-bar">
        <!-- 搜索输入框 -->
        <n-input
          v-model:value="searchQuery"
          placeholder="搜索配置项名称或描述..."
          clearable
          size="small"
        >
          <template #prefix>
            <!-- 搜索图标 -->
            <svg class="search-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <circle cx="11" cy="11" r="8" /><line x1="21" y1="21" x2="16.65" y2="16.65" />
            </svg>
          </template>
        </n-input>
        <!-- 分类过滤标签 -->
        <div class="category-tabs">
          <button
            v-for="cat in categoryOptions"
            :key="cat.value"
            class="category-tab"
            :class="{ active: selectedCategory === cat.value }"
            @click="selectedCategory = cat.value"
          >
            {{ cat.label }}
            <!-- 分类下的配置项数量 -->
            <span v-if="cat.count > 0" class="category-count">{{ cat.count }}</span>
          </button>
        </div>
      </div>

      <!-- 无搜索结果时显示空状态 -->
      <div v-if="groupedItems.length === 0" class="config-empty">
        <n-empty description="没有匹配的配置项">
          <template #extra>
            <n-button size="small" @click="searchQuery = ''; selectedCategory = ''">
              清除筛选
            </n-button>
          </template>
        </n-empty>
      </div>

      <!-- 配置项滚动列表 -->
      <n-scrollbar v-else style="max-height: calc(85vh - 240px)" :scrollbar-width="6">
        <div class="config-list">
          <!-- 按分类分组显示 -->
          <div
            v-for="group in groupedItems"
            :key="group.category"
            class="config-section"
          >
            <!-- 分类标题栏 -->
            <div class="section-header">
              <span class="section-icon">{{ getCategoryIcon(group.category) }}</span>
              <span class="section-title">{{ group.label }}</span>
              <span class="section-count">{{ group.items.length }} 项</span>
            </div>

            <!-- 配置项列表 -->
            <div
              v-for="item in group.items"
              :key="item.key"
              class="config-item"
              :class="{ 'config-item--changed': originalItems.get(item.key) !== item.enabled }"
              @click="handleToggle(item.key, !item.enabled)"
            >
              <div class="config-item-info">
                <!-- 配置项名称 -->
                <span class="config-item-name">
                  {{ item.name }}
                  <!-- 已修改标记 -->
                  <span v-if="originalItems.get(item.key) !== item.enabled" class="changed-dot" />
                </span>
                <!-- 配置项描述 -->
                <span class="config-item-desc">{{ item.description }}</span>
              </div>
              <!-- 开关 -->
              <n-switch
                :value="item.enabled"
                size="small"
                @update:value="(val: boolean) => handleToggle(item.key, val)"
                @click.stop
              />
            </div>
          </div>
        </div>
      </n-scrollbar>
    </template>

    <!-- 底部操作按钮 -->
    <template #footer>
      <div class="dialog-footer" :class="{ 'footer--dirty': isDirty }">
        <!-- 左侧：变更提示 -->
        <div class="footer-left">
          <span v-if="isDirty" class="dirty-hint">
            {{ changedCount }} 项已修改
          </span>
        </div>
        <!-- 右侧：操作按钮 -->
        <div class="footer-right">
          <n-button size="small" @click="handleClose(false)">取消</n-button>
          <n-button
            size="small"
            :loading="isSaving"
            :disabled="!isDirty"
            @click="handleSave"
          >
            仅保存
          </n-button>
          <n-button
            type="primary"
            size="small"
            :loading="isSaving"
            :disabled="!isDirty"
            @click="handleSaveAndRestart"
          >
            <!-- 保存并重启图标 -->
            <template #icon>
              <svg class="btn-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <polyline points="23 4 23 10 17 10" /><path d="M20.49 15a9 9 0 1 1-2.12-9.36L23 10" />
              </svg>
            </template>
            保存并重启
          </n-button>
        </div>
      </div>
    </template>
  </n-modal>
</template>

<script setup lang="ts">
  import { ref, computed, watch } from 'vue'
  import {
    NModal,
    NSwitch,
    NButton,
    NScrollbar,
    NSpin,
    NEmpty,
    NInput,
    NBadge,
    useMessage,
  } from 'naive-ui'
  import { VuePressConfigService, type PlumeConfigItem } from '../services/vuepress-config'
  import { useProjectStore } from '../stores/project'
  import { usePreviewStore } from '../stores/preview'
  import { useConfigStore } from '../stores/config'
  import { useEditorStore } from '../stores/editor'
  import { useFileSystemStore } from '../stores/filesystem'

  // ============================================================
  // Props & Emits
  // ============================================================

  const props = defineProps<{
    /** 对话框是否可见 */
    visible: boolean
  }>()

  const emit = defineEmits<{
    /** 更新可见状态 */
    (e: 'update:visible', value: boolean): void
    /** 配置保存成功 */
    (e: 'saved'): void
  }>()

  // ============================================================
  // Store 实例
  // ============================================================

  const projectStore = useProjectStore()
  const previewStore = usePreviewStore()
  const configStore = useConfigStore()
  const editorStore = useEditorStore()
  const fileSystemStore = useFileSystemStore()
  const message = useMessage()

  // ============================================================
  // 分类配置（图标 + 中文名称）
  // ============================================================

  /** 分类选项（含图标和中文名称） */
  const categoryDefs: Record<string, { label: string; icon: string }> = {
    container: { label: '容器', icon: '📦' },
    code: { label: '代码', icon: '⌨' },
    embed: { label: '嵌入', icon: '🔗' },
    chart: { label: '图表', icon: '📊' },
    other: { label: '其他', icon: '⚙' },
  }

  /** 分类排序顺序 */
  const categoryOrder = ['container', 'code', 'embed', 'chart', 'other']

  /**
   * 获取分类图标
   * @param category - 分类 key
   */
  const getCategoryIcon = (category: string): string => {
    return categoryDefs[category]?.icon || '⚙'
  }

  // ============================================================
  // 本地状态
  // ============================================================

  /** 所有配置项（本地副本，用于编辑） */
  const configItems = ref<PlumeConfigItem[]>([])

  /** 原始配置项（用于对比变更） */
  const originalItems = ref<Map<string, boolean>>(new Map())

  /** 是否正在加载 */
  const isLoading = ref(false)

  /** 是否正在保存 */
  const isSaving = ref(false)

  /** 错误信息 */
  const errorMessage = ref<string | null>(null)

  /** 是否有未保存的修改 */
  const isDirty = ref(false)

  /** 搜索关键词 */
  const searchQuery = ref('')

  /** 选中的分类过滤 */
  const selectedCategory = ref('')

  /** 实际使用的配置文件路径 */
  const resolvedConfigPath = ref('')

  // ============================================================
  // 计算属性
  // ============================================================

  /** 已修改的配置项数量 */
  const changedCount = computed(() => {
    return configItems.value.filter(
      (item) => originalItems.value.get(item.key) !== item.enabled,
    ).length
  })

  /**
   * 分类选项列表（含每个分类的配置项数量）
   * 用于渲染分类过滤标签
   */
  const categoryOptions = computed(() => {
    // 统计每个分类的配置项数量
    const counts = new Map<string, number>()
    for (const item of configItems.value) {
      const cat = item.category || 'other'
      counts.set(cat, (counts.get(cat) || 0) + 1)
    }

    return [
      { value: '', label: '全部', count: configItems.value.length },
      ...categoryOrder.map((cat) => ({
        value: cat,
        label: categoryDefs[cat]?.label || cat,
        count: counts.get(cat) || 0,
      })),
    ]
  })

  /**
   * 按分类分组的配置项（支持搜索和分类过滤）
   * 需求 14.10: 支持配置项的搜索和过滤功能
   * 需求 14.11: 将配置项按类别分组显示
   */
  const groupedItems = computed(() => {
    const query = searchQuery.value.trim().toLowerCase()
    const category = selectedCategory.value

    // 过滤配置项
    const filtered = configItems.value.filter((item) => {
      // 分类过滤
      if (category && item.category !== category) return false
      // 搜索过滤：匹配名称、描述或 key
      if (query) {
        return (
          item.name.toLowerCase().includes(query) ||
          item.description.toLowerCase().includes(query) ||
          item.key.toLowerCase().includes(query)
        )
      }
      return true
    })

    // 按分类分组
    const groups = new Map<string, PlumeConfigItem[]>()
    for (const item of filtered) {
      const cat = item.category || 'other'
      if (!groups.has(cat)) groups.set(cat, [])
      groups.get(cat)!.push(item)
    }

    return categoryOrder
      .filter((cat) => groups.has(cat))
      .map((cat) => ({
        category: cat,
        label: categoryDefs[cat]?.label || cat,
        items: groups.get(cat)!,
      }))
  })

  // ============================================================
  // 监听对话框打开，加载配置
  // ============================================================

  watch(
    () => props.visible,
    async (newVal) => {
      if (newVal) {
        await loadConfig()
      }
    },
  )

  // ============================================================
  // 方法
  // ============================================================

  /**
   * 加载 VuePress 配置
   * 尝试两种路径：docs/.vuepress/config.ts 和 .vuepress/config.ts
   */
  const loadConfig = async () => {
    isLoading.value = true
    errorMessage.value = null
    isDirty.value = false
    searchQuery.value = ''
    selectedCategory.value = ''
    configItems.value = []
    originalItems.value = new Map()

    try {
      const basePath = projectStore.projectPath
      if (!basePath) throw new Error('未打开项目')

      const primaryPath = `${basePath}/docs/.vuepress/config.ts`
      const fallbackPath = `${basePath}/.vuepress/config.ts`

      let config = null
      let usedPath = ''

      try {
        config = await VuePressConfigService.parseConfig(primaryPath)
        usedPath = primaryPath
      } catch {
        try {
          config = await VuePressConfigService.parseConfig(fallbackPath)
          usedPath = fallbackPath
        } catch {
          // 两个路径都失败，使用默认配置项
          const defaultItems = await VuePressConfigService.getConfigItems()
          configItems.value = defaultItems
          resolvedConfigPath.value = primaryPath
          for (const item of defaultItems) {
            originalItems.value.set(item.key, item.enabled)
          }
          return
        }
      }

      resolvedConfigPath.value = usedPath
      configItems.value = config.items
      for (const item of config.items) {
        originalItems.value.set(item.key, item.enabled)
      }
    } catch (err) {
      errorMessage.value = err instanceof Error ? err.message : '加载配置失败'
    } finally {
      isLoading.value = false
    }
  }

  /**
   * 切换配置项开关
   * 需求 14.5: 只修改该配置项的值
   */
  const handleToggle = (key: string, value: boolean) => {
    const item = configItems.value.find((i) => i.key === key)
    if (item) {
      item.enabled = value
      checkDirty()
    }
  }

  /** 检查是否有未保存的修改 */
  const checkDirty = () => {
    isDirty.value = configItems.value.some(
      (item) => originalItems.value.get(item.key) !== item.enabled,
    )
  }

  /**
   * 执行保存配置的核心逻辑（共享方法）
   * @returns 保存是否成功
   */
  const doSave = async (): Promise<boolean> => {
    if (!isDirty.value) return false
    isSaving.value = true
    try {
      const updates: Record<string, boolean> = {}
      for (const item of configItems.value) {
        if (originalItems.value.get(item.key) !== item.enabled) {
          updates[item.key] = item.enabled
        }
      }
      await VuePressConfigService.updateMarkdownConfig(resolvedConfigPath.value, updates)
      for (const item of configItems.value) {
        originalItems.value.set(item.key, item.enabled)
      }
      isDirty.value = false
      emit('saved')
      return true
    } catch (err) {
      const errMsg = err instanceof Error ? err.message : '保存配置失败'
      message.error(`保存失败: ${errMsg}`)
      return false
    } finally {
      isSaving.value = false
    }
  }

  /**
   * 仅保存配置
   * 需求 14.7: 保存成功后提示用户需要重启服务器
   */
  const handleSave = async () => {
    const success = await doSave()
    if (success) {
      message.success('配置已保存，需重启服务器以生效')
      emit('update:visible', false)
    }
  }

  /**
   * 保存配置并自动重启 VuePress 开发服务器
   * 需求 14.8: 提供"应用更改"按钮，点击后自动重启服务器
   */
  const handleSaveAndRestart = async () => {
    const success = await doSave()
    if (success) {
      message.success('配置已保存，正在重启服务器...')
      emit('update:visible', false)
      try {
        await previewStore.restartServer(
          configStore.config.devServerCommand,
          configStore.config.packageManager,
        )
      } catch (err) {
        message.error(err instanceof Error ? err.message : '重启服务器失败')
      }
    }
  }

  /**
   * 手动编辑配置文件
   * 需求 14.9: 配置解析失败时提供手动编辑选项
   */
  const handleManualEdit = async () => {
    emit('update:visible', false)
    const basePath = projectStore.projectPath
    if (!basePath) return

    const paths = [
      `${basePath}/docs/.vuepress/config.ts`,
      `${basePath}/.vuepress/config.ts`,
    ]

    for (const configPath of paths) {
      try {
        const content = await fileSystemStore.readFile(configPath)
        editorStore.loadFile(
          {
            path: configPath,
            name: 'config.ts',
            type: 'file',
            size: content.length,
            modified: Date.now(),
          },
          content,
        )
        return
      } catch {
        // 当前路径失败，尝试下一个
      }
    }
    message.error('无法找到配置文件')
  }

  /** 关闭对话框 */
  const handleClose = (show: boolean) => {
    if (!show) emit('update:visible', false)
  }
</script>

<style scoped>
  /* ============================================================
   * 加载状态
   * ============================================================ */
  .config-loading {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 48px 0;
    gap: 12px;
  }

  .loading-text {
    font-size: 13px;
    color: var(--text-muted);
  }

  /* ============================================================
   * 错误状态
   * ============================================================ */
  .config-error {
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 32px 20px;
    text-align: center;
    gap: 8px;
  }

  .error-icon-wrapper {
    width: 48px;
    height: 48px;
    border-radius: 50%;
    background: rgba(208, 48, 80, 0.08);
    display: flex;
    align-items: center;
    justify-content: center;
    margin-bottom: 4px;
  }

  .error-icon {
    width: 24px;
    height: 24px;
    color: #d03050;
  }

  .error-title {
    font-size: 14px;
    font-weight: 600;
    color: var(--text-primary);
    margin: 0;
  }

  .error-message {
    font-size: 12px;
    color: var(--text-secondary);
    margin: 0;
    max-width: 400px;
    word-break: break-word;
  }

  .error-hint {
    font-size: 11px;
    color: var(--text-muted);
    margin: 0;
  }

  .error-actions {
    display: flex;
    gap: 8px;
    margin-top: 12px;
  }

  /* ============================================================
   * 空状态
   * ============================================================ */
  .config-empty {
    padding: 40px 20px;
  }

  /* ============================================================
   * 搜索和过滤栏（粘性定位）
   * ============================================================ */
  .filter-bar {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px 20px;
    background: var(--panel-bg);
    border-bottom: 1px solid var(--border-color-light);
    position: sticky;
    top: 0;
    z-index: 1;
  }

  .search-icon {
    width: 14px;
    height: 14px;
    color: var(--text-muted);
  }

  /* 分类过滤标签 */
  .category-tabs {
    display: flex;
    gap: 4px;
    flex-wrap: wrap;
  }

  .category-tab {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 3px 10px;
    border-radius: 12px;
    border: 1px solid var(--border-color-light);
    background: transparent;
    color: var(--text-secondary);
    font-size: 12px;
    cursor: pointer;
    transition: all 0.15s ease;
    white-space: nowrap;
    font-family: inherit;
  }

  .category-tab:hover {
    background: var(--hover-bg);
    color: var(--text-primary);
    border-color: var(--border-color);
  }

  .category-tab.active {
    background: rgba(24, 160, 88, 0.1);
    color: #18a058;
    border-color: rgba(24, 160, 88, 0.3);
    font-weight: 500;
  }

  .category-count {
    font-size: 10px;
    color: var(--text-muted);
    background: var(--hover-bg);
    padding: 0 5px;
    border-radius: 8px;
    min-width: 18px;
    text-align: center;
    line-height: 16px;
  }

  .category-tab.active .category-count {
    background: rgba(24, 160, 88, 0.15);
    color: #18a058;
  }

  /* ============================================================
   * 配置项列表
   * ============================================================ */
  .config-list {
    padding: 12px 20px 16px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  /* 配置分区 */
  .config-section {
    border: 1px solid var(--border-color-light);
    border-radius: 8px;
    overflow: hidden;
  }

  /* 分区标题栏 */
  .section-header {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 8px 14px;
    background: var(--hover-bg);
    border-bottom: 1px solid var(--border-color-light);
  }

  .section-icon {
    font-size: 13px;
    line-height: 1;
  }

  .section-title {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-secondary);
    letter-spacing: 0.3px;
  }

  .section-count {
    font-size: 11px;
    color: var(--text-muted);
    margin-left: auto;
  }

  /* 配置项行 */
  .config-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 10px 14px;
    min-height: 48px;
    cursor: pointer;
    transition: background-color 0.15s ease;
  }

  .config-item:hover {
    background: var(--hover-bg);
  }

  /* 行之间的分隔线 */
  .config-item + .config-item {
    border-top: 1px solid var(--border-color-light);
  }

  /* 已修改的配置项高亮 */
  .config-item--changed {
    background: rgba(24, 160, 88, 0.04);
  }

  .config-item--changed:hover {
    background: rgba(24, 160, 88, 0.08);
  }

  /* 配置项信息区域 */
  .config-item-info {
    display: flex;
    flex-direction: column;
    gap: 2px;
    flex: 1;
    min-width: 0;
  }

  /* 配置项名称 */
  .config-item-name {
    font-size: 13px;
    color: var(--text-primary);
    font-weight: 500;
    display: flex;
    align-items: center;
    gap: 6px;
  }

  /* 已修改标记圆点 */
  .changed-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: #18a058;
    flex-shrink: 0;
  }

  /* 配置项描述 */
  .config-item-desc {
    font-size: 11px;
    color: var(--text-muted);
    line-height: 1.4;
  }

  /* ============================================================
   * 底部操作栏
   * ============================================================ */
  .dialog-footer {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding-top: 12px;
    border-top: 1px solid var(--border-color-light);
  }

  /* 有修改时的 footer 样式 */
  .footer--dirty {
    border-top-color: rgba(24, 160, 88, 0.3);
  }

  .footer-left {
    display: flex;
    align-items: center;
  }

  /* 变更提示文字 */
  .dirty-hint {
    font-size: 12px;
    color: #18a058;
    font-weight: 500;
  }

  .footer-right {
    display: flex;
    gap: 8px;
  }

  /* 按钮内图标 */
  .btn-icon {
    width: 14px;
    height: 14px;
  }

  /* ============================================================
   * 滚动条细化
   * ============================================================ */
  :deep(.n-scrollbar-rail) {
    width: 6px !important;
  }

  :deep(.n-scrollbar-rail__scrollbar) {
    width: 6px !important;
    border-radius: 3px;
  }
</style>
