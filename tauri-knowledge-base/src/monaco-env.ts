/**
 * Monaco Editor 环境配置
 *
 * 配置 Monaco Editor 的 Web Worker，确保语法高亮、
 * 代码补全等功能正常工作。
 *
 * 必须在使用 Monaco Editor 之前导入此文件。
 */

import * as monaco from 'monaco-editor'

// 导入 Monaco Editor 所需的 Worker
// Vite 会自动将这些 worker 文件打包为独立的 chunk
import editorWorker from 'monaco-editor/esm/vs/editor/editor.worker?worker'

// 配置 Monaco 环境，指定 Worker 的获取方式
self.MonacoEnvironment = {
  /**
   * 根据 label 返回对应的 Worker 实例
   * Markdown 编辑只需要基础的 editor worker
   */
  getWorker(_: unknown, _label: string) {
    return new editorWorker()
  },
}

// 导出 monaco 实例供其他模块使用
export { monaco }
