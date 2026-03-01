<script setup lang="ts">
  /**
   * LoadingIndicator 组件
   * 全局加载指示器，在长时间操作时显示
   *
   * 需求 8.6: 在执行长时间操作时显示加载指示器
   */
  import { computed } from 'vue'
  import { NSpin } from 'naive-ui'

  // ============================================================
  // Props
  // ============================================================

  const props = withDefaults(
    defineProps<{
      /** 是否显示加载指示器 */
      visible?: boolean
      /** 加载提示文本 */
      message?: string
      /** 加载指示器大小 */
      size?: 'small' | 'medium' | 'large'
      /** 是否显示遮罩层 */
      overlay?: boolean
      /** 是否全屏显示 */
      fullscreen?: boolean
    }>(),
    {
      visible: false,
      message: '加载中...',
      size: 'medium',
      overlay: true,
      fullscreen: false,
    }
  )

  // ============================================================
  // 计算属性
  // ============================================================

  /** 容器类名 */
  const containerClass = computed(() => ({
    'loading-indicator': true,
    'loading-indicator--fullscreen': props.fullscreen,
    'loading-indicator--visible': props.visible,
  }))
</script>

<template>
  <transition name="fade">
    <div v-if="visible" :class="containerClass">
      <!-- 遮罩层 -->
      <div v-if="overlay" class="loading-overlay" />

      <!-- 加载内容 -->
      <div class="loading-content">
        <n-spin :size="size" />
        <p v-if="message" class="loading-message">{{ message }}</p>
      </div>
    </div>
  </transition>
</template>

<style scoped>
  .loading-indicator {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    bottom: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 1000;
    pointer-events: none;
  }

  .loading-indicator--fullscreen {
    position: fixed;
    z-index: 9999;
  }

  .loading-indicator--visible {
    pointer-events: auto;
  }

  /* 遮罩层 */
  .loading-overlay {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    bottom: 0;
    background-color: var(--iframe-overlay-bg);
    backdrop-filter: blur(2px);
  }

  /* 加载内容 */
  .loading-content {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 12px;
    padding: 24px 32px;
    background-color: var(--panel-bg-elevated);
    border-radius: 8px;
    box-shadow: 0 4px 16px rgba(0, 0, 0, 0.15);
    z-index: 1;
  }

  .loading-message {
    margin: 0;
    font-size: 14px;
    color: var(--text-secondary);
    white-space: nowrap;
  }

  /* 淡入淡出动画 */
  .fade-enter-active,
  .fade-leave-active {
    transition: opacity 0.2s ease;
  }

  .fade-enter-from,
  .fade-leave-to {
    opacity: 0;
  }

  .fade-enter-to,
  .fade-leave-from {
    opacity: 1;
  }
</style>
