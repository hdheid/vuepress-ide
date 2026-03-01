// Pinia stores 导出文件
// 集中管理所有应用状态 store

export { useProjectStore, type Project, type RecentProject } from './project.ts'
export {
  useEditorStore,
  type FileInfo,
  type GitFileStatus,
  type Position,
  type UndoRedoState,
} from './editor.ts'
export { useEnvironmentStore, type PackageManagerInfo } from './environment.ts'
export { useFileSystemStore, type TreeNode, type FileChangeEvent } from './filesystem.ts'
export { useGitStore, type GitStatus, type CommitResult } from './git.ts'
export { usePreviewStore, type ServerLogEntry } from './preview.ts'
export {
  useLayoutStore,
  type LayoutConfig,
  MIN_PANE_WIDTH,
  MIN_FILE_TREE_WIDTH,
  MAX_FILE_TREE_WIDTH,
  DEFAULT_FILE_TREE_WIDTH,
} from './layout.ts'
export { useThemeStore, type ThemeMode } from './theme.ts'
export { useConfigStore, type AppConfig, type ConfigValidation } from './config.ts'
export { useLoadingStore, type LoadingTask } from './loading.ts'
