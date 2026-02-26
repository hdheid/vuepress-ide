<template>
  <n-modal
    :show="visible"
    preset="card"
    :title="modalTitle"
    :closable="canClose"
    :mask-closable="canClose"
    style="width: 700px; max-width: 90vw"
    @update:show="handleClose"
  >
    <!-- 步骤指示器 -->
    <n-steps :current="currentStep" size="small" style="margin-bottom: 24px">
      <n-step title="选择配置" />
      <n-step title="终端交互" />
    </n-steps>

    <!-- 步骤 1: 选择包管理器 + 目标目录 -->
    <div v-if="currentStep === 1" class="step-content">
      <n-form label-placement="left" label-width="100">
        <!-- 包管理器选择 -->
        <n-form-item label="包管理器">
          <n-space vertical :size="8" style="width: 100%">
            <n-radio-group
              v-model:value="packageManager"
              @update:value="handlePackageManagerChange"
            >
              <n-radio-button value="pnpm">pnpm</n-radio-button>
              <n-radio-button value="npm">npm</n-radio-button>
            </n-radio-group>
            <!-- 包管理器校验状态 -->
            <n-text
              v-if="packageManagerStatus === 'checking'"
              depth="3"
              style="font-size: 13px"
            >
              正在检测 {{ packageManager }} ...
            </n-text>
            <n-text
              v-else-if="packageManagerStatus === 'installed'"
              type="success"
              style="font-size: 13px"
            >
              ✓ {{ packageManager }} 已安装{{ packageManagerVersion ? ` (${packageManagerVersion})` : '' }}
            </n-text>
            <n-text
              v-else-if="packageManagerStatus === 'not_installed'"
              type="error"
              style="font-size: 13px"
            >
              ✗ {{ packageManager }} 未安装。{{
                packageManager === 'pnpm'
                  ? '安装命令: npm install -g pnpm'
                  : '请前往 https://nodejs.org 安装 Node.js（自带 npm）'
              }}
            </n-text>
          </n-space>
        </n-form-item>

        <!-- 目标目录选择 -->
        <n-form-item label="项目目录">
          <n-input-group>
            <n-input
              v-model:value="targetDir"
              placeholder="选择新建项目的目标目录（父目录）"
              readonly
            />
            <n-button @click="handleBrowseDirectory">浏览</n-button>
          </n-input-group>
        </n-form-item>
      </n-form>
    </div>

    <!-- 步骤 2: 内嵌终端交互 -->
    <div v-if="currentStep === 2" class="step-content">
      <!-- xterm.js 终端容器 -->
      <div ref="terminalContainerRef" class="terminal-container" />

      <!-- 进程退出后的结果提示 -->
      <div v-if="exitCode !== null" class="exit-status">
        <!-- 正在扫描/打开项目 -->
        <n-result
          v-if="exitCode === 0 && isOpeningProject"
          status="info"
          title="正在打开项目..."
          description="正在扫描并打开新创建的项目"
          size="small"
        />

        <!-- 创建成功，显示打开按钮（自动打开失败时的备选） -->
        <n-result
          v-else-if="exitCode === 0"
          status="success"
          title="项目创建成功"
          :description="detectedProjectPath
            ? `已检测到项目: ${detectedProjectPath}`
            : '请点击下方按钮打开项目'"
          size="small"
        >
          <template #footer>
            <n-button
              type="primary"
              :loading="isOpeningProject"
              @click="handleOpenCreatedProject"
            >
              打开项目
            </n-button>
          </template>
        </n-result>

        <!-- 创建失败，显示重试和关闭按钮 -->
        <n-result
          v-else
          status="error"
          title="项目创建失败"
          :description="`进程异常退出（退出码: ${exitCode}），请检查终端输出了解详情`"
          size="small"
        >
          <template #footer>
            <n-space>
              <n-button type="primary" @click="handleRetry">重试</n-button>
              <n-button @click="handleClose">关闭</n-button>
            </n-space>
          </template>
        </n-result>
      </div>
    </div>

    <!-- 底部按钮 -->
    <template #footer>
      <n-space justify="space-between" style="width: 100%">
        <!-- 左侧：上一步按钮（仅步骤 2 且未启动终端时显示） -->
        <n-button
          v-if="currentStep === 2 && !ptyRunning && exitCode === null"
          @click="prevStep"
        >
          上一步
        </n-button>
        <div v-else />

        <!-- 右侧：操作按钮 -->
        <n-space>
          <n-button v-if="canClose" @click="handleClose">
            取消
          </n-button>
          <!-- 步骤 1 的"创建"按钮 -->
          <n-button
            v-if="currentStep === 1"
            type="primary"
            :disabled="!canCreate"
            @click="handleCreate"
          >
            创建
          </n-button>
        </n-space>
      </n-space>
    </template>
  </n-modal>
</template>

<script setup lang="ts">
  import { ref, computed, watch, onBeforeUnmount, nextTick } from 'vue'
  import {
    NModal,
    NSteps,
    NStep,
    NForm,
    NFormItem,
    NInput,
    NInputGroup,
    NButton,
    NRadioGroup,
    NRadioButton,
    NSpace,
    NText,
    NResult,
    useMessage,
  } from 'naive-ui'
  import { open } from '@tauri-apps/plugin-dialog'
  import { Terminal } from '@xterm/xterm'
  import { FitAddon } from '@xterm/addon-fit'
  import { useEnvironmentStore } from '../stores/environment'
  import { useProjectStore } from '../stores/project'
  import { PtyService } from '../services/pty'
  import { ProjectService } from '../services/project'
  import type { UnlistenFn } from '@tauri-apps/api/event'

  // Props
  const props = defineProps<{
    visible: boolean
  }>()

  // Emits
  const emit = defineEmits<{
    'update:visible': [value: boolean]
    /** 项目创建成功后触发，传递项目路径 */
    projectCreated: [path: string]
  }>()

  // Stores
  const environmentStore = useEnvironmentStore()
  const projectStore = useProjectStore()
  const message = useMessage()

  // ========== 步骤 1 状态 ==========

  /** 当前步骤：1=选择配置, 2=终端交互 */
  const currentStep = ref(1)
  /** 选择的包管理器 */
  const packageManager = ref<'npm' | 'pnpm'>(environmentStore.packageManager || 'pnpm')
  /** 项目目标目录（父目录） */
  const targetDir = ref('')
  /** 包管理器校验状态 */
  const packageManagerStatus = ref<'checking' | 'installed' | 'not_installed' | null>(null)
  /** 包管理器版本号 */
  const packageManagerVersion = ref<string | null>(null)

  // ========== 步骤 2 状态 ==========

  /** xterm.js 终端容器 DOM 引用 */
  const terminalContainerRef = ref<HTMLElement | null>(null)
  /** xterm.js Terminal 实例 */
  let terminal: Terminal | null = null
  /** xterm.js FitAddon 实例 */
  let fitAddon: FitAddon | null = null
  /** PTY 进程是否正在运行 */
  const ptyRunning = ref(false)
  /** PTY 进程 ID */
  const ptyId = ref<number | null>(null)
  /** 进程退出码（null 表示尚未退出） */
  const exitCode = ref<number | null>(null)
  /** PTY 数据事件取消监听函数 */
  let unlistenData: UnlistenFn | null = null
  /** PTY 退出事件取消监听函数 */
  let unlistenExit: UnlistenFn | null = null
  /** ResizeObserver 实例，用于监听终端容器大小变化 */
  let resizeObserver: ResizeObserver | null = null
  /** PTY 启动前目标目录下已有的子目录列表（用于对比检测新项目） */
  let dirsBefore: string[] = []
  /** 是否正在扫描/打开新创建的项目 */
  const isOpeningProject = ref(false)
  /** 自动检测到的新项目路径 */
  const detectedProjectPath = ref<string | null>(null)

  // ========== 计算属性 ==========

  /** 模态框标题 */
  const modalTitle = computed(() => {
    if (exitCode.value === 0) return '创建完成'
    if (exitCode.value !== null) return '创建失败'
    if (ptyRunning.value) return '正在创建项目...'
    return '创建新的 VuePress 项目'
  })

  /** 是否可以关闭模态框（终端运行中或正在打开项目时不允许关闭） */
  const canClose = computed(() => !ptyRunning.value && !isOpeningProject.value)

  /** 是否可以点击"创建"按钮 */
  const canCreate = computed(() => {
    return (
      targetDir.value !== '' &&
      packageManagerStatus.value === 'installed'
    )
  })

  // ========== 步骤 1 方法 ==========

  /**
   * 切换包管理器时校验是否已安装
   * 调用后端检测，未安装则显示警告
   */
  const handlePackageManagerChange = async (value: 'npm' | 'pnpm') => {
    packageManagerStatus.value = 'checking'
    packageManagerVersion.value = null
    try {
      const info = await environmentStore.checkPackageManager(value)
      if (info && info.installed) {
        packageManagerStatus.value = 'installed'
        packageManagerVersion.value = info.version || null
      } else {
        packageManagerStatus.value = 'not_installed'
      }
    } catch {
      packageManagerStatus.value = 'not_installed'
    }
  }

  /**
   * 浏览并选择目标目录
   */
  const handleBrowseDirectory = async () => {
    try {
      const selectedPath = await open({
        directory: true,
        multiple: false,
        title: '选择项目保存位置（父目录）',
      })
      if (selectedPath) {
        targetDir.value = selectedPath as string
      }
    } catch (err) {
      console.error('选择目录失败:', err)
    }
  }

  // ========== 步骤 2 方法 ==========

  /**
   * 初始化 xterm.js 终端实例
   * 创建 Terminal 和 FitAddon，挂载到 DOM 容器
   */
  const initXterm = () => {
    if (!terminalContainerRef.value) return

    // 创建终端实例
    terminal = new Terminal({
      cursorBlink: true,
      fontSize: 14,
      fontFamily: 'Menlo, Monaco, "Courier New", monospace',
      theme: {
        background: '#1e1e1e',
        foreground: '#d4d4d4',
        cursor: '#d4d4d4',
      },
      // 允许用户输入（交互式 CLI 需要）
      disableStdin: false,
    })

    // 创建并加载 FitAddon（自适应终端大小）
    fitAddon = new FitAddon()
    terminal.loadAddon(fitAddon)

    // 挂载到 DOM
    terminal.open(terminalContainerRef.value)
    fitAddon.fit()

    // 监听用户键盘输入，转发到后端 PTY
    terminal.onData((data: string) => {
      if (ptyId.value !== null) {
        PtyService.writePtyInput(ptyId.value, data).catch((err) => {
          console.error('发送键盘输入失败:', err)
        })
      }
    })

    // 监听终端容器大小变化，同步到后端 PTY
    resizeObserver = new ResizeObserver(() => {
      if (fitAddon) {
        fitAddon.fit()
      }
      // 同步终端大小到后端
      if (terminal && ptyId.value !== null) {
        PtyService.resizePty(ptyId.value, terminal.cols, terminal.rows).catch((err) => {
          console.error('同步终端大小失败:', err)
        })
      }
    })
    resizeObserver.observe(terminalContainerRef.value)
  }

  /**
   * 销毁 xterm.js 实例和清理所有事件监听
   */
  const disposeXterm = () => {
    // 停止 ResizeObserver
    if (resizeObserver) {
      resizeObserver.disconnect()
      resizeObserver = null
    }
    // 销毁终端实例
    if (terminal) {
      terminal.dispose()
      terminal = null
    }
    fitAddon = null
  }

  /**
   * 清理 PTY 事件监听
   */
  const cleanupPtyListeners = () => {
    if (unlistenData) {
      unlistenData()
      unlistenData = null
    }
    if (unlistenExit) {
      unlistenExit()
      unlistenExit = null
    }
  }

  /**
   * 点击"创建"按钮：进入步骤 2 并启动 PTY 进程
   * 在启动前记录目标目录下已有的子目录，用于后续对比检测新项目
   */
  const handleCreate = async () => {
    // 切换到步骤 2
    currentStep.value = 2

    // 等待 DOM 更新后初始化终端
    await nextTick()
    initXterm()

    // 记录 PTY 启动前目标目录下已有的子目录
    try {
      dirsBefore = await ProjectService.listSubdirectories(targetDir.value)
    } catch {
      // 如果列出失败（如目录为空），使用空列表
      dirsBefore = []
    }

    // 启动 PTY 进程
    try {
      ptyRunning.value = true
      exitCode.value = null
      detectedProjectPath.value = null

      // 调用后端启动 PTY 交互式进程
      const id = await PtyService.spawnPtyProcess(targetDir.value, packageManager.value)
      ptyId.value = id

      // 监听 PTY 输出数据，写入 xterm.js
      unlistenData = await PtyService.onData(id, (data: string) => {
        if (terminal) {
          terminal.write(data)
        }
      })

      // 监听 PTY 进程退出
      unlistenExit = await PtyService.onExit(id, async (code: number) => {
        ptyRunning.value = false
        exitCode.value = code

        if (code === 0) {
          message.success('项目创建成功！')
          // 自动扫描并打开新创建的项目
          await autoDetectAndOpenProject()
        } else {
          message.error(`项目创建失败，退出码: ${code}`)
        }
      })

      // 同步初始终端大小到后端
      if (terminal) {
        await PtyService.resizePty(id, terminal.cols, terminal.rows)
      }
    } catch (err) {
      ptyRunning.value = false
      const errorMsg = err instanceof Error ? err.message : '启动终端失败'
      message.error(errorMsg)
      // 在终端中显示错误信息
      if (terminal) {
        terminal.writeln(`\r\n\x1b[31m错误: ${errorMsg}\x1b[0m`)
      }
    }
  }

  /**
   * 自动检测并打开新创建的项目
   * 对比 PTY 启动前后的子目录列表，找出新增的目录即为新项目
   *
   * 需求: 3.10 - 监控 PTY 进程退出码，exit code 0 表示成功
   * 需求: 3.11 - 成功后扫描目标目录下新增的子目录，识别新创建的项目
   */
  const autoDetectAndOpenProject = async () => {
    isOpeningProject.value = true
    try {
      // 扫描 PTY 退出后目标目录下的子目录
      const dirsAfter = await ProjectService.listSubdirectories(targetDir.value)

      // 对比找出新增的子目录
      const beforeSet = new Set(dirsBefore)
      const newDirs = dirsAfter.filter((d) => !beforeSet.has(d))

      if (newDirs.length === 1) {
        // 恰好新增了一个目录，即为新创建的项目
        const projectPath = `${targetDir.value}/${newDirs[0]}`
        detectedProjectPath.value = projectPath
        await openDetectedProject(projectPath)
      } else if (newDirs.length > 1) {
        // 新增了多个目录（不太常见），取最后一个（通常是项目目录）
        const projectPath = `${targetDir.value}/${newDirs[newDirs.length - 1]}`
        detectedProjectPath.value = projectPath
        await openDetectedProject(projectPath)
      } else {
        // 没有检测到新目录，可能项目创建在已有目录中
        // 保留手动打开按钮让用户操作
        detectedProjectPath.value = null
        message.info('未检测到新项目目录，请手动选择项目文件夹')
      }
    } catch (err) {
      console.error('自动检测项目失败:', err)
      detectedProjectPath.value = null
    } finally {
      isOpeningProject.value = false
    }
  }

  /**
   * 打开检测到的项目路径
   * 调用 projectStore.openProject() 验证并设置为当前项目
   *
   * 需求: 3.11 - 自动检测新创建的项目目录并打开该项目
   */
  const openDetectedProject = async (projectPath: string) => {
    try {
      const validation = await projectStore.openProject(projectPath)
      if (validation.is_valid) {
        message.success('已自动打开新创建的项目')
        emit('projectCreated', projectPath)
        handleClose()
      } else {
        // 项目验证未通过，但仍然可以手动打开
        message.warning('新项目可能尚未完全初始化，请手动打开')
      }
    } catch (err) {
      console.error('打开项目失败:', err)
      message.warning('自动打开项目失败，请手动选择项目文件夹')
    }
  }

  /**
   * 手动打开创建的项目（当自动检测失败时的备选方案）
   * 如果已检测到项目路径则直接打开，否则尝试打开目标目录
   */
  const handleOpenCreatedProject = async () => {
    isOpeningProject.value = true
    try {
      const projectPath = detectedProjectPath.value || targetDir.value
      await projectStore.openProject(projectPath)
      message.success('已打开项目')
      emit('projectCreated', projectPath)
      handleClose()
    } catch {
      // 如果目标目录本身不是项目，提示用户
      message.warning('请在目标目录中选择具体的项目文件夹')
    } finally {
      isOpeningProject.value = false
    }
  }

  /**
   * 重试创建：重置终端状态，回到步骤 1
   */
  const handleRetry = () => {
    // 清理当前 PTY 和终端
    cleanupPtyListeners()
    disposeXterm()
    ptyId.value = null
    ptyRunning.value = false
    exitCode.value = null
    detectedProjectPath.value = null
    isOpeningProject.value = false
    dirsBefore = []
    // 回到步骤 1
    currentStep.value = 1
  }

  /**
   * 上一步：从步骤 2 回到步骤 1
   */
  const prevStep = () => {
    cleanupPtyListeners()
    disposeXterm()
    ptyId.value = null
    exitCode.value = null
    currentStep.value = 1
  }

  /**
   * 关闭向导
   */
  const handleClose = () => {
    if (ptyRunning.value) return // 终端运行中不允许关闭

    // 如果有 PTY 进程在运行，先终止
    if (ptyId.value !== null) {
      PtyService.killPtyProcess(ptyId.value).catch(() => {
        // 忽略终止错误
      })
    }

    // 清理资源
    cleanupPtyListeners()
    disposeXterm()

    emit('update:visible', false)
  }

  // ========== 生命周期 ==========

  // 监听 visible 变化，打开时重置状态，关闭时清理资源
  watch(
    () => props.visible,
    async (newVal) => {
      if (newVal) {
        // 打开时重置所有状态
        currentStep.value = 1
        packageManager.value = environmentStore.packageManager || 'pnpm'
        targetDir.value = ''
        packageManagerStatus.value = null
        packageManagerVersion.value = null
        ptyRunning.value = false
        ptyId.value = null
        exitCode.value = null
        detectedProjectPath.value = null
        isOpeningProject.value = false
        dirsBefore = []

        // 自动检测当前选择的包管理器
        await handlePackageManagerChange(packageManager.value)
      } else {
        // 关闭时清理资源
        cleanupPtyListeners()
        disposeXterm()
      }
    }
  )

  // 组件卸载前清理
  onBeforeUnmount(() => {
    // 终止 PTY 进程
    if (ptyId.value !== null) {
      PtyService.killPtyProcess(ptyId.value).catch(() => {})
    }
    cleanupPtyListeners()
    disposeXterm()
  })
</script>

<style scoped>
  /* 步骤内容区域 */
  .step-content {
    min-height: 200px;
  }

  /* xterm.js 终端容器 */
  .terminal-container {
    width: 100%;
    height: 350px;
    border-radius: 6px;
    overflow: hidden;
    background: #1e1e1e;
  }

  /* 进程退出后的结果提示 */
  .exit-status {
    margin-top: 16px;
  }
</style>

<!-- xterm.js 全局样式（不能 scoped，否则终端渲染异常） -->
<style>
  @import '@xterm/xterm/css/xterm.css';
</style>
