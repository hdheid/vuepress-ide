import { defineStore } from 'pinia'
import { ref, computed } from 'vue'
import { ProjectService } from '../services/project'
import type { ProjectValidation, RecentProjectData } from '../services/project'

// 项目信息接口
export interface Project {
  name: string
  path: string
  configPath: string
  docsPath: string
  isValid: boolean
  lastOpened: number
}

// 最近打开的项目接口
export interface RecentProject {
  name: string
  path: string
  lastOpened: number
}

// 项目 Store - 管理当前项目和最近项目列表
export const useProjectStore = defineStore('project', () => {
  // 状态
  const currentProject = ref<Project | null>(null)
  const recentProjects = ref<RecentProject[]>([])
  const isLoading = ref(false)
  const error = ref<string | null>(null)

  // 计算属性
  const hasProject = computed(() => currentProject.value !== null)
  const projectName = computed(() => currentProject.value?.name || '')
  const projectPath = computed(() => currentProject.value?.path || '')

  // 方法

  /**
   * 从后端加载最近打开的项目列表
   * 调用 Rust 后端读取持久化的最近项目数据并更新 store
   *
   * 需求: 4.14 - 在欢迎界面显示最近打开的项目列表
   */
  const loadRecentProjects = async () => {
    try {
      const projects = await ProjectService.getRecentProjects()
      recentProjects.value = projects.map((p: RecentProjectData) => ({
        name: p.name,
        path: p.path,
        lastOpened: p.lastOpened,
      }))
    } catch (err) {
      console.error('加载最近项目列表失败:', err)
      // 加载失败时不影响应用使用，保持空列表
    }
  }

  /**
   * 设置当前项目
   * 同时将项目添加到最近打开列表并持久化到后端
   */
  const setCurrentProject = (project: Project | null) => {
    currentProject.value = project
    if (project) {
      addRecentProject({
        name: project.name,
        path: project.path,
        lastOpened: Date.now(),
      })
    }
  }

  /**
   * 添加项目到最近列表
   * 同时更新内存中的列表和后端持久化存储
   *
   * 需求: 4.13 - 项目打开成功后保存项目路径到最近打开列表
   */
  const addRecentProject = async (project: RecentProject) => {
    // 更新内存中的列表
    recentProjects.value = recentProjects.value.filter((p) => p.path !== project.path)
    recentProjects.value.unshift(project)
    if (recentProjects.value.length > 10) {
      recentProjects.value.pop()
    }

    // 持久化到后端
    try {
      await ProjectService.addRecentProject({
        name: project.name,
        path: project.path,
        lastOpened: project.lastOpened,
      })
    } catch (err) {
      console.error('持久化最近项目失败:', err)
      // 持久化失败不影响当前操作
    }
  }

  /**
   * 清除当前项目
   */
  const clearCurrentProject = () => {
    currentProject.value = null
  }

  /**
   * 设置加载状态
   */
  const setLoading = (loading: boolean) => {
    isLoading.value = loading
  }

  /**
   * 设置错误信息
   */
  const setError = (errorMsg: string | null) => {
    error.value = errorMsg
  }

  /**
   * 打开并验证项目
   * 调用后端验证项目是否为有效的 VuePress 项目，
   * 如果有效则设置为当前项目。
   *
   * @param path - 项目目录的绝对路径
   * @returns 验证结果，供 UI 层判断是否需要显示警告
   */
  const openProject = async (path: string): Promise<ProjectValidation> => {
    setLoading(true)
    setError(null)

    try {
      // 调用后端验证项目
      const validation = await ProjectService.validateProject(path)

      if (validation.is_valid) {
        // 项目有效，设置为当前项目
        const projectName = validation.project_name || path.split(/[/\\]/).pop() || '未命名项目'
        // 根据后端检测结果确定配置文件和文档目录
        const configDir = validation.vuepress_config_dir || '.vuepress'
        const docsDir = validation.docs_dir || '.'
        setCurrentProject({
          name: projectName,
          path: path,
          configPath: `${path}/${configDir}/config.ts`,
          docsPath: docsDir === '.' ? path : `${path}/${docsDir}`,
          isValid: true,
          lastOpened: Date.now(),
        })
      }

      return validation
    } catch (err) {
      const errorMsg = err instanceof Error ? err.message : '验证项目失败'
      setError(errorMsg)
      throw err
    } finally {
      setLoading(false)
    }
  }

  return {
    // 状态
    currentProject,
    recentProjects,
    isLoading,
    error,
    // 计算属性
    hasProject,
    projectName,
    projectPath,
    // 方法
    setCurrentProject,
    addRecentProject,
    clearCurrentProject,
    setLoading,
    setError,
    openProject,
    loadRecentProjects,
  }
})
