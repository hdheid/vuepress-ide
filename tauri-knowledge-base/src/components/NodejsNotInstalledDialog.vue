<template>
  <n-modal
    v-model:show="showDialog"
    :mask-closable="false"
    :close-on-esc="false"
    preset="dialog"
    title="Node.js 未安装"
    type="warning"
    :show-icon="true"
  >
    <n-space vertical :size="16">
      <p>当前系统未检测到 Node.js 环境，无法使用本应用。</p>
      <p>请先安装 Node.js 后再打开应用。</p>

      <n-divider />

      <n-space vertical :size="8">
        <p style="font-weight: 500">下载 Node.js：</p>
        <n-button
          type="primary"
          tag="a"
          href="https://nodejs.org/"
          target="_blank"
          style="width: 100%"
        >
          访问 Node.js 官网下载
        </n-button>
      </n-space>

      <n-alert type="info" :bordered="false">
        推荐下载 LTS（长期支持）版本，适合大多数用户使用。
      </n-alert>
    </n-space>

    <template #action>
      <n-space>
        <n-button @click="handleRecheck">重新检测</n-button>
        <n-button type="error" @click="handleClose">退出应用</n-button>
      </n-space>
    </template>
  </n-modal>
</template>

<script setup lang="ts">
  import { ref, watch } from 'vue'
  import { NModal, NSpace, NButton, NDivider, NAlert } from 'naive-ui'
  import { exit } from '@tauri-apps/plugin-process'

  // Props
  interface Props {
    visible: boolean
  }

  const props = defineProps<Props>()

  // Emits
  const emit = defineEmits<{
    recheck: []
    close: []
  }>()

  // 本地状态
  const showDialog = ref(props.visible)

  // 监听 props 变化
  watch(
    () => props.visible,
    (newValue) => {
      showDialog.value = newValue
    }
  )

  // 重新检测
  const handleRecheck = () => {
    emit('recheck')
  }

  // 关闭应用
  const handleClose = async () => {
    try {
      await exit(1)
    } catch (error) {
      console.error('退出应用失败:', error)
      emit('close')
    }
  }
</script>

<style scoped>
  p {
    margin: 0;
    line-height: 1.6;
  }
</style>
