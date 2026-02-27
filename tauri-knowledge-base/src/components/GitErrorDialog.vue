<template>
  <!--
    Git 错误详情对话框
    需求 6.5: Git 操作失败时显示错误消息并提供详细错误信息
    需求 11.7: Git 操作产生冲突时提供清晰的冲突解决指导
  -->
  <n-modal
    :show="visible"
    preset="dialog"
    :title="dialogTitle"
    positive-text="知道了"
    :type="dialogType"
    @positive-click="handleClose"
    @close="handleClose"
    style="width: 520px"
  >
    <div class="git-error-content">
      <!-- 错误消息 -->
      <p class="error-message">{{ errorInfo?.message }}</p>

      <!-- 详细技术信息（可折叠） -->
      <n-collapse v-if="errorInfo?.detail" :default-expanded-names="[]">
        <n-collapse-item title="技术详情" name="detail">
          <code class="error-detail">{{ errorInfo.detail }}</code>
        </n-collapse-item>
      </n-collapse>

      <!-- 解决建议列表 -->
      <div v-if="errorInfo?.suggestions?.length" class="suggestions-section">
        <p class="suggestions-title">
          {{ isConflict ? '冲突解决步骤：' : '建议：' }}
        </p>
        <ol class="suggestions-list">
          <li
            v-for="(suggestion, index) in errorInfo.suggestions"
            :key="index"
            class="suggestion-item"
          >
            {{ suggestion }}
          </li>
        </ol>
      </div>
    </div>
  </n-modal>
</template>

<script setup lang="ts">
  import { computed } from 'vue'
  import { NModal, NCollapse, NCollapseItem } from 'naive-ui'
  import type { GitErrorInfo } from '../services/git'

  // ============================================================
  // Props 和 Emits
  // ============================================================

  const props = defineProps<{
    /** 对话框是否可见 */
    visible: boolean
    /** 结构化错误信息 */
    errorInfo: GitErrorInfo | null
  }>()

  const emit = defineEmits<{
    /** 关闭对话框 */
    (e: 'close'): void
  }>()

  // ============================================================
  // 计算属性
  // ============================================================

  /** 是否为合并冲突错误 */
  const isConflict = computed(() => props.errorInfo?.kind === 'MergeConflict')

  /** 对话框标题，根据错误类型显示不同标题 */
  const dialogTitle = computed(() => {
    switch (props.errorInfo?.kind) {
      case 'MergeConflict':
        return '合并冲突'
      case 'AuthFailed':
        return '认证失败'
      case 'NoRemote':
        return '未配置远程仓库'
      case 'PushRejected':
        return '推送被拒绝'
      case 'NetworkError':
        return '网络错误'
      case 'EmptyMessage':
        return '提交消息无效'
      case 'IndexError':
        return '暂存区错误'
      case 'NotARepo':
        return '非 Git 仓库'
      default:
        return 'Git 操作失败'
    }
  })

  /** 对话框类型（影响图标颜色） */
  const dialogType = computed(() => {
    switch (props.errorInfo?.kind) {
      case 'MergeConflict':
      case 'PushRejected':
        return 'warning' as const
      case 'EmptyMessage':
        return 'info' as const
      default:
        return 'error' as const
    }
  })

  // ============================================================
  // 方法
  // ============================================================

  /** 关闭对话框 */
  const handleClose = () => {
    emit('close')
  }
</script>

<style scoped>
  .git-error-content {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  /* 错误消息 */
  .error-message {
    font-size: 14px;
    line-height: 1.6;
    color: var(--n-text-color);
    word-break: break-word;
  }

  /* 技术详情代码块 */
  .error-detail {
    display: block;
    padding: 8px 12px;
    background: rgba(0, 0, 0, 0.04);
    border-radius: 4px;
    font-size: 12px;
    line-height: 1.5;
    color: #666;
    word-break: break-all;
    white-space: pre-wrap;
  }

  /* 建议区域 */
  .suggestions-section {
    margin-top: 4px;
  }

  .suggestions-title {
    font-size: 13px;
    font-weight: 600;
    color: var(--n-text-color);
    margin-bottom: 6px;
  }

  .suggestions-list {
    margin: 0;
    padding-left: 20px;
  }

  .suggestion-item {
    font-size: 13px;
    line-height: 1.8;
    color: var(--n-text-color);
  }

  /* 深色模式适配 */
  @media (prefers-color-scheme: dark) {
    .error-detail {
      background: rgba(255, 255, 255, 0.06);
      color: #aaa;
    }
  }
</style>
