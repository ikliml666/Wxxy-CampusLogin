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
  setLogLevel: () => invoke<string>('set_log_level', {}),
  onConfigChanged: createEventListener<Config>('config-changed'),
  onNetworkChanged: (handler: () => void) => listen('network-changed', () => handler()),
}
export default api
