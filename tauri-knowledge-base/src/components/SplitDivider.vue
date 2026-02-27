<!--
  SplitDivider 分隔条组件
  可拖动的分隔条，用于调整相邻窗格的宽度

  需求 7.1: 显示可拖动的 Split_Divider
  需求 7.2: 拖动时实时调整两个窗格的宽度
  需求 7.3: 限制每个窗格的最小宽度为 300 像素
-->
<script setup lang="ts">
import { ref } from 'vue'

/** 组件属性 */
interface Props {
  /** 分隔条方向，默认垂直 */
  direction?: 'vertical' | 'horizontal'
}

/** 组件事件 */
const emit = defineEmits<{
  /** 拖动时触发，delta 为鼠标移动的像素差值 */
  (e: 'drag', delta: number): void
  /** 拖动开始 */
  (e: 'drag-start'): void
  /** 拖动结束 */
  (e: 'drag-end'): void
}>()

const props = withDefaults(defineProps<Props>(), {
  direction: 'vertical',
})

/** 是否正在拖动 */
const isDragging = ref(false)
/** 拖动起始位置 */
let startPos = 0

/**
 * 鼠标按下事件处理
 * 开始拖动，注册全局鼠标事件
 */
const handleMouseDown = (event: MouseEvent) => {
  event.preventDefault()
  isDragging.value = true
  // 根据方向记录起始位置
  startPos = props.direction === 'vertical' ? event.clientX : event.clientY

  // 在 document 上监听鼠标移动和释放，确保拖出分隔条区域也能响应
  document.addEventListener('mousemove', handleMouseMove)
  document.addEventListener('mouseup', handleMouseUp)
  // 拖动时禁止文本选择
  document.body.style.userSelect = 'none'
  // 设置全局光标样式
  document.body.style.cursor = props.direction === 'vertical' ? 'col-resize' : 'row-resize'

  emit('drag-start')
}

/**
 * 鼠标移动事件处理
 * 计算移动差值并触发 drag 事件
 */
const handleMouseMove = (event: MouseEvent) => {
  if (!isDragging.value) return

  const currentPos = props.direction === 'vertical' ? event.clientX : event.clientY
  const delta = currentPos - startPos
  startPos = currentPos

  emit('drag', delta)
}

/**
 * 鼠标释放事件处理
 * 结束拖动，清理全局事件
 */
const handleMouseUp = () => {
  isDragging.value = false
  document.removeEventListener('mousemove', handleMouseMove)
  document.removeEventListener('mouseup', handleMouseUp)
  // 恢复文本选择和光标
  document.body.style.userSelect = ''
  document.body.style.cursor = ''

  emit('drag-end')
}
</script>

<template>
  <div
    class="split-divider"
    :class="{
      'split-divider--vertical': direction === 'vertical',
      'split-divider--horizontal': direction === 'horizontal',
      'split-divider--dragging': isDragging,
    }"
    role="separator"
    :aria-orientation="direction"
    tabindex="0"
    @mousedown="handleMouseDown"
  >
    <!-- 拖动手柄视觉指示 -->
    <div class="split-divider__handle" />
  </div>
</template>

<style scoped>
/* 分隔条基础样式 */
.split-divider {
  flex-shrink: 0;
  position: relative;
  z-index: 10;
  display: flex;
  align-items: center;
  justify-content: center;
  transition: background-color 0.15s ease;
}

/* 垂直分隔条（左右分隔） */
.split-divider--vertical {
  width: 5px;
  cursor: col-resize;
}

/* 水平分隔条（上下分隔） */
.split-divider--horizontal {
  height: 5px;
  cursor: row-resize;
}

/* 悬停和拖动时高亮 */
.split-divider:hover,
.split-divider--dragging {
  background-color: rgba(64, 158, 255, 0.3);
}

/* 拖动手柄 */
.split-divider__handle {
  border-radius: 2px;
  background-color: #c0c4cc;
  transition: background-color 0.15s ease;
}

/* 垂直手柄 */
.split-divider--vertical .split-divider__handle {
  width: 3px;
  height: 24px;
}

/* 水平手柄 */
.split-divider--horizontal .split-divider__handle {
  width: 24px;
  height: 3px;
}

/* 悬停/拖动时手柄颜色 */
.split-divider:hover .split-divider__handle,
.split-divider--dragging .split-divider__handle {
  background-color: #409eff;
}

/* 暗色模式 */
@media (prefers-color-scheme: dark) {
  .split-divider__handle {
    background-color: #555;
  }

  .split-divider:hover,
  .split-divider--dragging {
    background-color: rgba(64, 158, 255, 0.4);
  }

  .split-divider:hover .split-divider__handle,
  .split-divider--dragging .split-divider__handle {
    background-color: #409eff;
  }
}
</style>
