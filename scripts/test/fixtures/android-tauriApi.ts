import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

const createEventListener = <T>(eventName: string) => (cb: (data: T) => void) => {
  return listen<T>(eventName, (e) => cb(e.payload)).then((fn) => fn)
}

const api = {
  getConfig: () => invoke<Config>('get_config'),
  saveConfig: () => invoke<SaveConfigResult>('save_config', {}),
  doLogin: () => invoke<LoginResult>('do_login', {}),
  doLogout: () => invoke<LoginResult>('do_logout', {}),
  pingTest: () => invoke<unknown>('ping_test', {}),
  getBatteryOptimizationInfo: () => invoke<unknown>('get_battery_optimization_info', {}),
  onConfigChanged: createEventListener<Config>('config-changed'),
  onCurfewEvent: createEventListener<CurfewEventData>('curfew_event'),
}
export default api
