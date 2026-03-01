<template>
  <div class="welcome-screen">
    <!-- 主内容区域 -->
    <div class="welcome-content">
      <!-- 标题区域 -->
      <div class="welcome-header">
        <div class="app-icon">
          <svg
            xmlns="http://www.w3.org/2000/svg"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.5"
            stroke-linecap="round"
            stroke-linejoin="round"
            width="48"
            height="48"
          >
            <path d="M4 19.5A2.5 2.5 0 0 1 6.5 17H20" />
            <path d="M6.5 2H20v20H6.5A2.5 2.5 0 0 1 4 19.5v-15A2.5 2.5 0 0 1 6.5 2z" />
            <line x1="8" y1="7" x2="16" y2="7" />
            <line x1="8" y1="11" x2="14" y2="11" />
          </svg>
        </div>
        <h1 class="app-title">Tauri 知识库管理器</h1>
        <p class="app-subtitle">基于 VuePress 的知识库编辑、预览和发布工具</p>
      </div>

      <!-- 操作按钮区域 -->
      <div class="action-buttons">
        <n-button
          type="primary"
          size="large"
          block
          :loading="isLoading"
          @click="handleCreateProject"
        >
          <template #icon>
            <n-icon :component="AddIcon" />
          </template>
          创建新的 VuePress 项目
        </n-button>

        <n-button size="large" block :loading="isLoading" @click="handleOpenProject">
          <template #icon>
            <n-icon :component="FolderOpenIcon" />
          </template>
          打开现有项目
        </n-button>
      </div>

      <!-- 最近打开的项目列表 -->
      <div v-if="recentProjects.length > 0" class="recent-projects">
        <n-divider>
          <span class="divider-text">最近打开的项目</span>
        </n-divider>

        <n-list hoverable clickable bordered>
          <n-list-item
            v-for="project in recentProjects"
            :key="project.path"
            @click="handleOpenRecentProject(project.path)"
          >
            <template #prefix>
              <n-icon :component="ProjectIcon" :size="20" color="#18a058" />
            </template>
            <n-thing :title="project.name">
              <template #description>
                <div class="project-description">
                  <n-text depth="3">{{ project.path }}</n-text>
                  <n-text depth="3" style="font-size: 12px; margin-left: 8px">
                    {{ formatTime(project.lastOpened) }}
                  </n-text>
                </div>
              </template>
            </n-thing>
          </n-list-item>
        </n-list>
      </div>

      <!-- 快速入门提示 -->
      <div class="quick-tips">
        <n-divider>
          <span class="divider-text">快速入门</span>
        </n-divider>

        <n-card size="small" :bordered="true">
          <n-space vertical :size="8">
            <div class="tip-item">
              <n-icon :component="TipIcon" :size="16" color="#f0a020" />
              <n-text depth="2"
                >创建新项目后，应用将自动启动 VuePress 开发服务器进行实时预览</n-text
              >
            </div>
            <div class="tip-item">
              <n-icon :component="TipIcon" :size="16" color="#f0a020" />
              <n-text depth="2">支持 Markdown 语法高亮编辑，保存后自动刷新预览</n-text>
            </div>
            <div class="tip-item">
              <n-icon :component="TipIcon" :size="16" color="#f0a020" />
              <n-text depth="2">内置 Git 版本控制，一键提交和发布到远程仓库</n-text>
            </div>
          </n-space>
        </n-card>

        <!-- 文档链接 -->
        <div class="doc-links">
          <n-button text tag="a" href="https://vuepress.vuejs.org/" target="_blank" type="primary">
            VuePress 官方文档
          </n-button>
          <n-text depth="3"> · </n-text>
          <n-button
            text
            tag="a"
            href="https://theme-plume.vuejs.press/"
            target="_blank"
            type="primary"
          >
            Theme Plume 文档
          </n-button>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
  import { h, ref, computed, onMounted } from 'vue'
  import {
    NButton,
    NIcon,
    NList,
    NListItem,
    NThing,
    NText,
    NDivider,
    NCard,
    NSpace,
    useMessage,
    useDialog,
  } from 'naive-ui'
  import { open } from '@tauri-apps/plugin-dialog'
  import { useProjectStore } from '../stores/project'
  import { useLoadingStore } from '../stores/loading'

  // 使用消息提示
  const message = useMessage()

  // 使用对话框
  const dialog = useDialog()

  // 使用项目 store
  const projectStore = useProjectStore()

  // 使用加载状态 store
  const loadingStore = useLoadingStore()

  // 加载状态
  const isLoading = ref(false)

  // 从 store 获取最近项目列表
  const recentProjects = computed(() => projectStore.recentProjects)

  // 事件定义
  const emit = defineEmits<{
    /** 请求打开项目创建向导 */
    createProject: []
  }>()

  /**
   * 处理创建新项目
   * 触发创建向导事件（向导将在后续任务中实现）
   */
  const handleCreateProject = () => {
    emit('createProject')
  }

  /**
   * 处理打开现有项目
   * 使用 Tauri 文件夹选择对话框让用户选择项目目录，
   * 然后验证是否为有效的 VuePress 项目
   * 
   * 需求 8.6: 在执行长时间操作时显示加载指示器
   */
  const handleOpenProject = async () => {
    const taskId = loadingStore.startLoading('正在打开项目...')
    try {
      isLoading.value = true

      // 打开文件夹选择对话框
      const selectedPath = await open({
        directory: true,
        multiple: false,
        title: '选择 VuePress 项目目录',
      })

      // 用户取消了选择
      if (!selectedPath) {
        return
      }

      const pathStr = selectedPath as string

      // 使用 store 的 openProject 方法验证并打开项目
      const validation = await projectStore.openProject(pathStr)

      if (validation.is_valid) {
        // 项目有效，显示成功消息
        message.success(`已打开项目: ${validation.project_name || pathStr.split(/[/\\]/).pop()}`)
      } else {
        // 项目无效，构建警告信息并询问用户
        const warnings: string[] = []
        if (!validation.has_package_json) {
          warnings.push('缺少 package.json 文件')
        }
        if (!validation.has_vuepress_config) {
          warnings.push(
            '缺少 VuePress 配置文件（需要 .vuepress/config.ts 或 docs/.vuepress/config.ts）'
          )
        }

        // 使用 Naive UI 对话框询问用户是否仍要打开
        dialog.warning({
          title: '项目验证警告',
          content: `该文件夹可能不是有效的 VuePress 项目：\n\n${warnings.join('\n')}\n\n是否仍要打开？`,
          positiveText: '仍然打开',
          negativeText: '取消',
          onPositiveClick: () => {
            // 用户选择仍然打开，强制设置项目
            const projectName =
              validation.project_name || pathStr.split(/[/\\]/).pop() || '未命名项目'
            const configDir = validation.vuepress_config_dir || '.vuepress'
            const docsDir = validation.docs_dir || '.'
            projectStore.setCurrentProject({
              name: projectName,
              path: pathStr,
              configPath: `${pathStr}/${configDir}/config.ts`,
              docsPath: docsDir === '.' ? pathStr : `${pathStr}/${docsDir}`,
              isValid: false,
              lastOpened: Date.now(),
            })
            message.info(`已打开项目: ${projectName}（未通过完整验证）`)
          },
        })
      }
    } catch (err) {
      const errorMsg = err instanceof Error ? err.message : '打开项目失败'
      message.error(errorMsg)
      console.error('打开项目失败:', err)
    } finally {
      isLoading.value = false
      loadingStore.stopLoading(taskId)
    }
  }

  /**
   * 处理打开最近的项目
   * 验证项目是否仍然有效，如果无效则提示用户
   * @param path 项目路径
   * 
   * 需求 8.6: 在执行长时间操作时显示加载指示器
   */
  const handleOpenRecentProject = async (path: string) => {
    const taskId = loadingStore.startLoading('正在打开项目...')
    try {
      isLoading.value = true

      // 使用 store 的 openProject 方法验证并打开项目
      const validation = await projectStore.openProject(path)

      if (validation.is_valid) {
        message.success(`已打开项目: ${validation.project_name || path.split(/[/\\]/).pop()}`)
      } else {
        // 项目无效，构建警告信息并询问用户
        const warnings: string[] = []
        if (!validation.has_package_json) {
          warnings.push('缺少 package.json 文件')
        }
        if (!validation.has_vuepress_config) {
          warnings.push(
            '缺少 VuePress 配置文件（需要 .vuepress/config.ts 或 docs/.vuepress/config.ts）'
          )
        }

        dialog.warning({
          title: '项目验证警告',
          content: `该项目可能不再是有效的 VuePress 项目：\n\n${warnings.join('\n')}\n\n是否仍要打开？`,
          positiveText: '仍然打开',
          negativeText: '取消',
          onPositiveClick: () => {
            const projectName = validation.project_name || path.split(/[/\\]/).pop() || '未命名项目'
            const configDir = validation.vuepress_config_dir || '.vuepress'
            const docsDir = validation.docs_dir || '.'
            projectStore.setCurrentProject({
              name: projectName,
              path: path,
              configPath: `${path}/${configDir}/config.ts`,
              docsPath: docsDir === '.' ? path : `${path}/${docsDir}`,
              isValid: false,
              lastOpened: Date.now(),
            })
            message.info(`已打开项目: ${projectName}（未通过完整验证）`)
          },
        })
      }
    } catch (err) {
      const errorMsg = err instanceof Error ? err.message : '打开项目失败'
      message.error(errorMsg)
      console.error('打开最近项目失败:', err)
    } finally {
      isLoading.value = false
      loadingStore.stopLoading(taskId)
    }
  }

  /**
   * 加载最近项目列表
   * 从 Rust 后端加载持久化的最近项目数据
   *
   * 需求: 4.14 - 在欢迎界面显示最近打开的项目列表
   */
  const loadRecentProjects = async () => {
    await projectStore.loadRecentProjects()
  }

  /**
   * 格式化时间戳为可读字符串
   * @param timestamp Unix 时间戳（毫秒）
   */
  const formatTime = (timestamp: number): string => {
    if (!timestamp) return ''

    const now = Date.now()
    const diff = now - timestamp
    const minutes = Math.floor(diff / 60000)
    const hours = Math.floor(diff / 3600000)
    const days = Math.floor(diff / 86400000)

    if (minutes < 1) return '刚刚'
    if (minutes < 60) return `${minutes} 分钟前`
    if (hours < 24) return `${hours} 小时前`
    if (days < 30) return `${days} 天前`

    // 超过 30 天显示具体日期
    const date = new Date(timestamp)
    return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(date.getDate()).padStart(2, '0')}`
  }

  // 组件挂载时加载最近项目
  onMounted(() => {
    loadRecentProjects()
  })

  // --- 图标组件 ---

  // 添加图标（加号）
  const AddIcon = () =>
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
        h('line', { x1: '12', y1: '5', x2: '12', y2: '19' }),
        h('line', { x1: '5', y1: '12', x2: '19', y2: '12' }),
      ]
    )

  // 文件夹打开图标
  const FolderOpenIcon = () =>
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
      ]
    )

  // 项目图标
  const ProjectIcon = () =>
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

  // 提示图标（灯泡）
  const TipIcon = () =>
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
          d: 'M9 18h6',
        }),
        h('path', {
          d: 'M10 22h4',
        }),
        h('path', {
          d: 'M12 2a7 7 0 0 0-4 12.7V17h8v-2.3A7 7 0 0 0 12 2z',
        }),
      ]
    )
</script>

<style scoped>
  /* 欢迎界面容器 */
  .welcome-screen {
    display: flex;
    justify-content: center;
    align-items: flex-start;
    width: 100%;
    height: 100%;
    padding: 2rem;
    overflow: auto;
  }

  /* 主内容区域 - 限制最大宽度 */
  .welcome-content {
    width: 100%;
    max-width: 480px;
    display: flex;
    flex-direction: column;
    gap: 24px;
    margin: auto 0;
  }

  /* 标题区域 */
  .welcome-header {
    text-align: center;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
  }

  /* 应用图标 */
  .app-icon {
    color: #18a058;
    margin-bottom: 8px;
  }

  /* 应用标题 */
  .app-title {
    font-size: 1.75rem;
    font-weight: 600;
    margin: 0;
    line-height: 1.3;
  }

  /* 副标题 */
  .app-subtitle {
    font-size: 0.9rem;
    color: var(--text-muted);
    margin: 0;
  }

  /* 操作按钮区域 */
  .action-buttons {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  /* 最近项目区域 */
  .recent-projects {
    display: flex;
    flex-direction: column;
  }

  /* 分隔线文字 */
  .divider-text {
    font-size: 0.85rem;
    color: var(--text-muted);
  }

  /* 快速入门区域 */
  .quick-tips {
    display: flex;
    flex-direction: column;
  }

  /* 提示项 */
  .tip-item {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    line-height: 1.5;
  }

  .tip-item .n-icon {
    flex-shrink: 0;
    margin-top: 3px;
  }

  /* 文档链接 */
  .doc-links {
    text-align: center;
    margin-top: 12px;
  }
</style>
