// 配置领域 store：负责配置对象、密码保存状态、账号列表、语言设置
import { create } from 'zustand'
import type { Config, AccountItem } from '@/settings'
import { DEFAULT_CONFIG } from '@/settings/constants'
import { PASSWORD_MASK } from '@/shared/ui-constants'
import { safeStorage, extractErrorMessage } from '@/lib/utils'
import { normalizeCommandFailure, unwrapCommandResult } from '@shared/lib/commandResult'
import { tauriApiWithRetry } from '@/hooks/tauriApi'
import { useLogToastStore } from '@/hooks/useLogToastStore'
import { useThemeStore } from '@/hooks/useThemeStore'
import i18next from 'i18next'

const api = tauriApiWithRetry

let saveConfigTimer: ReturnType<typeof setTimeout> | null = null
let saveConfigPending: Partial<Config> | null = null
// 正在发送的保存 Promise（in-flight 保存）。关闭窗口时需等待其完成，避免数据丢失。
let saveConfigInFlight: Promise<void> | null = null
// 本地已修改但尚未被后端确认的字段名集合。
// config-changed 回传时跳过这些字段，避免后端旧快照覆盖本地刚改的值。
let dirtyFields = new Set<string>()
// 历史缺陷：保存持续失败时 dirtyFields 中的字段被 mergeConfigFromBackend 永久跳过，
// UI 与后端配置脱节且无提示。为 dirty 字段引入连续失败计数，超过阈值后
// 放弃脏标记，允许后端回传重新同步该字段。
const DIRTY_FAILURE_LIMIT = 3
const dirtyFailureCounts = new Map<string, number>()

/** 从后端回传的 password 字段推导「密码已保存」；非字符串返回 null（不改口径）。 */
function passwordSavedFromSnapshot(password: unknown): boolean | null {
  return typeof password === 'string' ? password === PASSWORD_MASK : null
}

interface ConfigStore {
  config: Config
  // 初始配置是否已从后端加载完成（getInitData 成功或降级都置 true）。
  // 依赖 config 的启动逻辑（如自助服务面板自动验证/回显"已保存"）应等此信号，
  // 避免在加载窗口期做出错误判断或提前消耗一次性流程。
  configLoaded: boolean
  passwordSaved: boolean
  /** get_init_data 携带的日志面板初始值（logger 运行期真实值，非 config 快照）；InitData 未到前 undefined */
  initLogLevel?: string
  initLogRetentionDays?: number
  accounts: AccountItem[]
  activeAccount: string
  language: string
  updateConfig: (partial: Partial<Config>) => void
  updateConfigLocal: (partial: Partial<Config>) => void
  mergeConfigFromBackend: (incoming: Partial<Config>) => void
  clearDirtyFields: () => void
  /** 应用后端命令返回的配置快照：整份落地、清脏、按 MASK 同步密码口径；不调度落盘 */
  applyBackendSnapshot: (snapshot: Partial<Config>) => void
  syncPasswordSaved: (saved: boolean) => void
  saveConfigDirect: (cfg: Partial<Config>, clearPassword?: boolean) => Promise<void>
  setAccounts: (a: AccountItem[]) => void
  setActiveAccount: (a: string) => void
  setLanguage: (lang: string) => void
}

export const useConfigStore = create<ConfigStore>((set, get) => ({
  config: DEFAULT_CONFIG,
  configLoaded: false,
  passwordSaved: false,
  accounts: [],
  activeAccount: '',
  language: safeStorage.get('app-language') || 'zh',

  updateConfig: (partial) => {
    const { config, saveConfigDirect } = get()
    const next = { ...config, ...partial }
    set({ config: next })
    // 标记本地已修改字段：config-changed 回传时跳过，防止后端旧快照覆盖
    // 重新编辑视为新一轮保存，重置该字段的连续失败计数
    Object.keys(partial).forEach(k => {
      dirtyFields.add(k)
      dirtyFailureCounts.delete(k)
    })
    const sanitized = { ...partial }
    if (saveConfigPending) {
      const next = { ...saveConfigPending, ...sanitized }
      if (saveConfigPending.password && saveConfigPending.password !== PASSWORD_MASK && sanitized.password === PASSWORD_MASK) {
        next.password = saveConfigPending.password
      }
      saveConfigPending = next
    } else {
      saveConfigPending = { ...sanitized }
    }
    if (saveConfigTimer) clearTimeout(saveConfigTimer)
    saveConfigTimer = setTimeout(() => {
      if (saveConfigPending) {
        const pending = saveConfigPending
        saveConfigPending = null
        saveConfigDirect(pending).catch((e) => {
          if (import.meta.env.DEV) console.error('配置保存失败:', e)
          useLogToastStore.getState().addToast(i18next.t('auth.configSaveFailed'), 'error')
        })
      }
    }, 500)
    if (partial.customThemeColor) useThemeStore.getState().setCustomThemeColor(partial.customThemeColor)
  },

  updateConfigLocal: (partial) => {
    const { config } = get()
    const next = { ...config, ...partial }
    set({ config: next })
    Object.keys(partial).forEach(k => {
      dirtyFields.add(k)
      dirtyFailureCounts.delete(k)
    })
    if (partial.customThemeColor) useThemeStore.getState().setCustomThemeColor(partial.customThemeColor)
  },

  // 合并后端 config-changed 回传：跳过本地已修改未确认的字段，
  // 避免后端旧快照（含过期 enableLatencyTest/密码 MASK）覆盖本地新值
  mergeConfigFromBackend: (incoming) => {
    const { config } = get()
    const merged = { ...config }
    let passwordFromBackend: unknown
    for (const [k, v] of Object.entries(incoming)) {
      if (dirtyFields.has(k)) continue
      merged[k as keyof Config] = v as never
      // 密码「已保存」口径同步：MASK = 后端确有密码；空 = 后端确实没有。
      // 复位密码的 dirty 标记会把密码钉死在本地，使清除密码后事件回传的
      // 空密码被跳过、passwordSaved 永久残留 true（与卡片/自助服务判断脱离）。
      if (k === 'password') passwordFromBackend = v
    }
    set({ config: merged })
    const saved = passwordSavedFromSnapshot(passwordFromBackend)
    if (saved !== null) set({ passwordSaved: saved })
  },

  // 应用后端命令返回的配置快照（switch/delete/rename/saveAccount）：
  // 整份落地并清掉本地脏标记，否则未广播的本地字段会挡住后端真实值；
  // 不得调度 save_config —— 这些命令内部已完成落盘，再存一次是写放大。
  applyBackendSnapshot: (snapshot) => {
    set({ config: { ...get().config, ...snapshot } })
    dirtyFields.clear()
    dirtyFailureCounts.clear()
    const saved = passwordSavedFromSnapshot(snapshot.password)
    if (saved !== null) set({ passwordSaved: saved })
    if (snapshot.customThemeColor) useThemeStore.getState().setCustomThemeColor(snapshot.customThemeColor)
  },

  clearDirtyFields: () => {
    dirtyFields.clear()
    dirtyFailureCounts.clear()
  },

  syncPasswordSaved: (saved) => set({ passwordSaved: saved }),

  saveConfigDirect: async (cfg, clearPassword) => {
    const fullConfig = { ...get().config, ...cfg }
    const promise = (async () => {
      try {
        const result = await api.saveConfig(fullConfig, clearPassword)
        unwrapCommandResult(result)
        // 保存成功：后端已确认这些字段，清除本地脏标记与失败计数
        Object.keys(cfg).forEach(k => {
          dirtyFields.delete(k)
          dirtyFailureCounts.delete(k)
        })
        // 历史缺陷：会话内保存密码后 config-changed 回写 MASK，但 passwordSaved 从不置 true，
        // 密码框显示空白且无"已保存"占位符。保存成功即标记密码已保存。
        if (cfg.password !== undefined && cfg.password !== '') {
          get().syncPasswordSaved(true)
        }
      } catch (e: unknown) {
        const cmdError = normalizeCommandFailure(e)
        const errMsg = cmdError.message
        useLogToastStore.getState().addLog(i18next.t('auth.configSaveFailedLog', { msg: errMsg }), 'error')
        // 密码保存失败必须联动 passwordSaved=false（credReady 依赖它判定凭证就绪）
        if (cfg.password !== undefined && cfg.password !== '') {
          get().syncPasswordSaved(false)
        }
        // 连续失败达阈值的字段放弃脏标记，后端回传可重新同步，避免永久脱节
        Object.keys(cfg).forEach(k => {
          if (!dirtyFields.has(k)) return
          const count = (dirtyFailureCounts.get(k) ?? 0) + 1
          if (count >= DIRTY_FAILURE_LIMIT) {
            dirtyFields.delete(k)
            dirtyFailureCounts.delete(k)
            useLogToastStore.getState().addLog(i18next.t('auth.configDirtyResetLog', { field: k }), 'warning')
          } else {
            dirtyFailureCounts.set(k, count)
          }
        })
        // 失败必须上抛：调用方据此走失败分支（toast），不允许吞错造成假成功
        throw cmdError
      }
    })()
    saveConfigInFlight = promise
    try {
      await promise
    } finally {
      // 仅清掉自己的引用：并发保存时后写者已覆盖 saveConfigInFlight，
      // 无条件清空会让 hasPendingConfig 漏报，关窗跳过等待丢数据
      if (saveConfigInFlight === promise) saveConfigInFlight = null
    }
  },

  setAccounts: (a) => set({ accounts: a }),
  setActiveAccount: (a) => set({ activeAccount: a }),

  setLanguage: (lang) => {
    set({ language: lang })
    safeStorage.set('app-language', lang)
    i18next.changeLanguage(lang)
  },
}))

export function hasPendingConfig() {
  // 历史缺陷：仅检查 saveConfigPending，debounce 已触发、保存 in-flight 时返回 false，
  // 关闭窗口直接跳过 flush 分支，in-flight 保存随进程被丢弃。
  // 修复：pending 或 in-flight 任一存在都视为有待保存数据。
  return saveConfigPending !== null || saveConfigInFlight !== null
}

export function flushPendingConfig(): Promise<unknown> | null {
  if (saveConfigTimer) {
    clearTimeout(saveConfigTimer)
    saveConfigTimer = null
  }
  let flushed: Promise<unknown> | null = null
  if (saveConfigPending) {
    const pending = saveConfigPending
    saveConfigPending = null
    const sanitized = { ...pending }
    if (sanitized.password === PASSWORD_MASK) {
      delete (sanitized as Partial<Config>).password
    }
    // 保留 store 中的 PASSWORD_MASK 原样发送给后端，让后端识别并保留原密码
    const fullConfig = { ...useConfigStore.getState().config, ...sanitized }
    // 历史缺陷：本次新发出的保存不经 in-flight 跟踪，返回的却是旧引用，
    // 仅有 debounce 待存时调用方拿到 null 直接关窗，本次保存随窗口销毁丢失。
    // 修复：flush 发出的保存纳入返回值，由调用方一并等待。
    // catch 后 resolve 保持返回 promise 语义（关窗不因保存失败而中断），但失败需留诊断
    flushed = (api?.saveConfig(fullConfig)?.catch?.((e) => {
      if (import.meta.env.DEV) console.error('[flushPendingConfig] saveConfig failed:', e)
      useLogToastStore.getState().addLog(i18next.t('log.flushSaveFailedLog', { msg: extractErrorMessage(e) }), 'error')
    })) ?? null
  }
  const current = saveConfigInFlight
  if (flushed && current) {
    return Promise.allSettled([flushed, current]).then(() => undefined)
  }
  return flushed ?? current
}
