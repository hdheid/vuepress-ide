import { defineStore } from 'pinia'
import { ref, computed } from 'vue'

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
   * 设置当前项目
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
   */
  const addRecentProject = (project: RecentProject) => {
    // 移除已存在的相同路径项目
    recentProjects.value = recentProjects.value.filter((p) => p.path !== project.path)
    // 添加到列表开头
    recentProjects.value.unshift(project)
    // 只保留最多 10 个最近项目
    if (recentProjects.value.length > 10) {
      recentProjects.value.pop()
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
  }
})
