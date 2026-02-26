/// <reference types="vite/client" />

declare module '*.vue' {
  import type { DefineComponent } from 'vue'
  const component: DefineComponent<{}, {}, any>
  export default component
}

/**
 * Vite Worker 导入类型声明
 * 支持 ?worker 后缀导入 Web Worker
 */
declare module '*?worker' {
  const workerConstructor: new () => Worker
  export default workerConstructor
}
