<template>
  <!-- 提交消息输入对话框 -->
  <!-- 需求 6.3: 创建提交时提示用户输入提交消息 -->
  <n-modal
    :show="visible"
    preset="dialog"
    title="Git 提交"
    positive-text="提交"
    negative-text="取消"
    :positive-button-props="{ disabled: !commitMessage.trim() }"
    :loading="loading"
    @positive-click="handleConfirm"
    @negative-click="handleCancel"
    @close="handleCancel"
    @after-enter="focusInput"
    style="width: 480px"
  >
    <div class="commit-dialog-content">
      <!-- 变更摘要 -->
      <div class="changes-summary">
        <span class="summary-label">待提交变更：</span>
        <n-tag v-if="modifiedCount > 0" type="warning" size="small" round>
          {{ modifiedCount }} 个修改
        </n-tag>
        <n-tag v-if="untrackedCount > 0" type="info" size="small" round>
          {{ untrackedCount }} 个新增
        </n-tag>
        <n-tag v-if="stagedCount > 0" type="success" size="small" round>
          {{ stagedCount }} 个已暂存
        </n-tag>
      </div>

      <!-- 提交消息输入框 -->
      <n-input
        ref="inputRef"
        v-model:value="commitMessage"
        type="textarea"
        placeholder="请输入提交消息..."
        :autosize="{ minRows: 3, maxRows: 8 }"
        :maxlength="500"
        show-count
        @keydown.ctrl.enter="handleConfirm"
        @keydown.meta.enter="handleConfirm"
      />
      <div class="shortcut-hint">
        按 Ctrl+Enter 快速提交
      </div>
    </div>
  </n-modal>
</template>

<script setup lang="ts">
  import { ref, watch, nextTick } from 'vue'
  import { NModal, NInput, NTag } from 'naive-ui'

  // ============================================================
  // Props 和 Emits
  // ============================================================

  const props = defineProps<{
    /** 对话框是否可见 */
    visible: boolean
    /** 已修改文件数量 */
    modifiedCount: number
    /** 未跟踪文件数量 */
    untrackedCount: number
    /** 已暂存文件数量 */
    stagedCount: number
    /** 是否正在提交 */
    loading: boolean
  }>()

  const emit = defineEmits<{
    /** 确认提交 */
    (e: 'confirm', message: string): void
    /** 取消提交 */
    (e: 'cancel'): void
  }>()

  // ============================================================
  // 状态
  // ============================================================

  /** 提交消息 */
  const commitMessage = ref('')
  /** 输入框引用 */
  const inputRef = ref<InstanceType<typeof NInput> | null>(null)

  // ============================================================
  // 方法
  // ============================================================

  /** 对话框打开时聚焦输入框 */
  const focusInput = () => {
    nextTick(() => {
      inputRef.value?.focus()
    })
  }

  /** 确认提交 */
  const handleConfirm = () => {
    const msg = commitMessage.value.trim()
    if (!msg || props.loading) return
    emit('confirm', msg)
  }

  /** 取消提交 */
  const handleCancel = () => {
    emit('cancel')
  }

  // 对话框关闭时清空输入
  watch(
    () => props.visible,
    (val) => {
      if (!val) {
        commitMessage.value = ''
      }
    }
  )
</script>

<style scoped>
  .commit-dialog-content {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  /* 变更摘要区域 */
  .changes-summary {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .summary-label {
    font-size: 13px;
    color: var(--n-text-color);
  }

  /* 快捷键提示 */
  .shortcut-hint {
    font-size: 12px;
    color: #999;
    text-align: right;
  }
</style>
