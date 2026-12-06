package com.campuslogin.plugin.monitorservice

import android.content.Context
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.net.wifi.WifiManager
import android.util.Log
import org.json.JSONArray
import org.json.JSONObject
import java.util.Calendar

/**
 * WiFi 连接管控的安卓执行器（主进程 CoreService）。
 *
 * 窗口内先禁用「断开名单」中各 SSID 的自动连接并断开当前命中网络，再使用系统
 * 已存凭据连接放行网络。WiFi 硬件始终开启，不删除任何网络配置。
 *
 * IWifiManager.enableNetwork(netId, true) 会连带禁用其它已存网络，因此每次调用前
 * 必须同步写入全量 netId 恢复日志，并在连接确认后立即用 disableOthers=false 收回
 * 副作用；断开名单在窗口内保持禁用，出窗统一恢复。进程崩溃或手机重启后由下一拍
 * 或冷启动对账继续恢复。
 *
 * 放行目标按名单轮转，每分钟可重试一次；不再因一次失败整夜停手，也不再回落
 * 关闭整片 WiFi。弱信号规则仍只断开当前连接，不影响 WiFi 开关。
 */
class WifiCurfewRunner(private val context: Context) {

    companion object {
        private const val TAG = "CurfewRunner"
        private const val PREFS = "wifi_curfew"
        /** 旧版本关过 WiFi 的迁移标记；现行守则不会再置位 */
        private const val KEY_DISABLED = "disabled_wifi"
        /** 弱信号规则断开过连接；与 KEY_DISABLED 分开记，两条规则各自还原各自的 */
        private const val KEY_WEAK = "weak_disabled"
        /** 守则断开连接时被标记为「不自动连接」的 netId 集合，出窗/恢复时重新启用 */
        private const val KEY_BLOCKED_NET = "blocked_net_id"
        /** 弱信号断开时被标记为「不自动连接」的 netId 集合 */
        private const val KEY_WEAK_NET = "weak_net_id"
        /** enableNetwork(disableOthers=true) 连带禁用的 netId 恢复日志；
         *  每次连接确认后立即恢复，崩溃残留由下一拍/冷启动继续恢复 */
        private const val KEY_SWITCH_DISABLED = "switch_disabled_ids"
        /** 旧版永久失败记录：不再读取，出窗时清理以完成迁移 */
        private const val KEY_SWITCH_FAILED_TARGETS = "switch_failed_targets"
        /** 最近一次连接请求与轮转下标；失败目标一分钟后重新进入候选 */
        private const val KEY_LAST_SWITCH_AT = "last_switch_at"
        private const val KEY_SWITCH_CURSOR = "switch_cursor"
        private const val KEY_WEAK_AT = "weak_disabled_at"
        /** 弱信号关掉后隔这么久复探一次：WiFi 关着读不到 RSSI，只能开回来再判 */
        private const val WEAK_PROBE_MS = 5 * 60 * 1000L
        /** 切换后等系统连上目标的最长时间与轮询间隔 */
        private const val SWITCH_CONFIRM_MS = 8000L
        private const val SWITCH_CONFIRM_STEP_MS = 800L
        private const val DEFAULT_RESTORE_START = 450
        private const val RESTORE_END = 1380
        /** WifiManager 的 INVALID_RSSI 哨兵值（未关联/未知） */
        private const val WIFI_RSSI_INVALID = -127
    }

    private val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    /**
     * 单拍：入参出参都是 JSON 字符串，异常不外抛（:core 侧只记日志）。
     *
     * [force] 供界面上的调试入口使用：跳过「是否在就寝时段」判定，
     * 直接按当前配置走一次动作，不必等到深夜才能验规则有没有生效。
     */
    fun run(json: String, force: Boolean = false): String {
        // 跨进程入参：CoreService 的暂存值在 set 之前为空串，JSONObject("") 会抛，
        // 抛进 :core 的 Service 就是一次崩溃，这里按空配置处理
        val cfg = JSONObject(json.ifBlank { "{}" })
        val enabled = cfg.optBoolean("enabled", false)
        val excluded = readList(cfg.optJSONArray("excluded"))
        val allowed = readList(cfg.optJSONArray("allowed"))
        val restoreStart = normalizeRestoreStart(cfg.optInt("restoreStart", 0))
        val weakRssi = cfg.optInt("weakRssi", 0)
        val inWindow = force || inCurfewWindow(restoreStart)
        val preparing = !inWindow && inPrepareWindow(restoreStart, cfg.optInt("prepareLead", 0))
        // 准备与执行共用时段判定，但动作权限按阶段分开：准备只做非破坏预备
        val phase = WifiCurfewPolicy.phase(inWindow, preparing)
        val channel = CurfewChannel.name(cfg.optString("channel", "auto"))
        // 试运行：只判定会做什么、为什么切换会失败，不真的动 WiFi
        val dryRun = cfg.optBoolean("dryRun", false)

        if (!enabled || phase == WifiCurfewPolicy.Phase.OUTSIDE) {
            if (dryRun) {
                return result("would-restore").put("channel", channel).put("currentSsid", currentSsid()).toString()
            }
            val restored = restore(channel)
            // 恢复失败必须让 Rust 保留跨拍重试标记，不能被随后的弱信号结果覆盖。
            if (JSONObject(restored).optString("action") == "restore-failed") return restored
            // 弱信号只在窗口外生效：窗口内守则已经决定了断连，不该被信号强度二次干预
            if (weakRssi < 0) {
                checkWeakSignal(weakRssi, channel)?.let { return it }
            }
            return restored
        }

        // 准备窗口只做非破坏预备：已连放行→保持；有其它连接（含断开名单，用户仍在
        // 合法用网）→预检待命，不断开、不禁用；完全未连接→落入下方补位连接。
        if (phase == WifiCurfewPolicy.Phase.PREPARE) {
            val current = currentSsid()
            if (current.isNotEmpty() && allowed.any { it.equals(current, ignoreCase = true) }) {
                return result(if (dryRun) "would-keep" else "keep").put("channel", channel)
                    .put("currentSsid", current).toString()
            }
            if (!WifiCurfewPolicy.prepareConnectAllowed(current)) {
                return result("prepare").put("channel", channel).put("currentSsid", current).toString()
            }
        }

        // 旧版本可能把整片 WiFi 关掉；现在只断开连接，先迁移旧的硬件关闭状态。
        if (prefs.getBoolean(KEY_DISABLED, false) && !dryRun) {
            val trace = setWifiEnabled(true)
            if (trace.ok) prefs.edit().putBoolean(KEY_DISABLED, false).commit()
        }

        val tried = mutableListOf<String>()
        val savedRaw = shellExec("cmd wifi list-networks")
        val saved = savedRaw?.let { parseNetworks(it) }.orEmpty()
        val validNetIds = validNetIdsFromListing(savedRaw)
        val canEnable = CurfewShell.ready(context)
        val blockedIds = blockedNetIds(saved, excluded, allowed)
        if (!dryRun && canEnable) {
            // 上次 enableNetwork(..., true) 若在确认或恢复阶段崩溃，先按持久日志
            // 收回连带禁用；崩溃恢复不限阶段，名单内网络继续保持禁用。
            recoverSwitchDisabled(blockedIds, keepBlocked = true, validNetIds)?.let { tried.add(it.detail) }
        }
        // 禁用断开名单只在正式窗口执行；准备窗口绝不动用户正在用的网络
        if (WifiCurfewPolicy.destructiveAllowed(phase) && !dryRun && canEnable) {
            disableBlockedNetworks(saved, excluded, allowed)?.let { tried.add(it.detail) }
        }

        val current = currentSsid()
        if (current.isNotEmpty() && allowed.any { it.equals(current, ignoreCase = true) }) {
            if (!dryRun) prefs.edit().remove(KEY_LAST_SWITCH_AT).apply()
            val action = if (dryRun) "would-keep" else "keep"
            return result(action).put("channel", channel).put("currentSsid", current)
                .put("tried", JSONArray(tried)).toString()
        }

        val blocked = isBlocked(excluded, allowed, current)
        var disconnectTrace: ShellTrace? = null
        if (blocked && !dryRun) {
            val cut = CurfewShell.disconnectWifi(context)
            disconnectTrace = ShellTrace(cut != null && cut.startsWith("ok"), "disconnect => " + brief(cut))
            tried.add(disconnectTrace.detail)
        }

        if (allowed.isNotEmpty()) {
            val candidates = allowed.mapNotNull { target ->
                saved.firstOrNull { it.ssid.equals(target, ignoreCase = true) }?.let { target to it }
            }
            if (candidates.isEmpty()) {
                tried.add("放行名单里没有系统已保存的网络")
            } else if (dryRun) {
                return result("would-connect").put("channel", channel)
                    .put("target", candidates.first().first).put("currentSsid", current)
                    .put("tried", JSONArray(tried)).toString()
            } else if (!canEnable) {
                tried.add("自动切换需要 Shizuku 或 root 执行通道")
            } else {
                val now = System.currentTimeMillis()
                val lastAttempt = prefs.getLong(KEY_LAST_SWITCH_AT, 0L)
                if (!WifiCurfewPolicy.shouldAttempt(now, lastAttempt)) {
                    return result("retry-wait").put("channel", channel).put("currentSsid", current)
                        .put("tried", JSONArray(tried)).toString()
                }
                val cursor = prefs.getInt(KEY_SWITCH_CURSOR, 0)
                val index = WifiCurfewPolicy.targetIndex(cursor, candidates.size)
                val (target, entry) = candidates[index]
                prefs.edit().putLong(KEY_LAST_SWITCH_AT, now)
                    .putInt(KEY_SWITCH_CURSOR, cursor + 1).apply()

                // WAL 必须先同步落盘；否则 disableOthers 的批量副作用在进程崩溃后
                // 没有恢复依据。快照失败时不得调用系统连接接口。
                if (!snapshotAllNetIds(saved)) {
                    return result("failed").put("channel", channel)
                        .put("trace", "切换快照落盘失败，未修改系统网络").toString()
                }
                var connected = false
                for (id in entry.netIds) {
                    val out = enableSavedNetwork(id)
                    if (out == null) {
                        tried.add("「$target」netId=$id 通道没有返回结果")
                        continue
                    }
                    if (out == "ok" && awaitSsid(target)) {
                        // 只有确认目标已连接才能移出 WAL；同 SSID 的下一个 netId
                        // 若继续 enableNetwork(true)，会再次禁用本次未确认的配置。
                        if (!removeSwitchDisabled(id)) {
                            tried.add("「$target」netId=$id 切换日志收缩失败，将按原快照恢复")
                        }
                        connected = true
                        break
                    }
                    tried.add("「$target」netId=$id 未连上（$out）")
                }
                // 不论连接成功与否都立即收回 disableOthers 的副作用，不再把
                // 全部网络禁用整个夜间。名单内网络只在正式窗口保持禁用：准备窗口的
                // 补位连接同样会连带禁用名单，但准备阶段从未主动禁用它们，必须收回。
                recoverSwitchDisabled(blockedIds, keepBlocked = WifiCurfewPolicy.destructiveAllowed(phase), validNetIds)?.let { tried.add(it.detail) }
                if (connected) {
                    return result("connect").put("channel", channel).put("target", target)
                        .put("currentSsid", current).put("tried", JSONArray(tried)).toString()
                }
                tried.add("「$target」将在下一分钟重试")
            }
        }

        if (!blocked) {
            val action = if (dryRun) "would-keep" else "keep"
            return result(action).put("channel", channel).put("currentSsid", current)
                .put("tried", JSONArray(tried)).toString()
        }
        if (dryRun) {
            return result("would-disconnect").put("channel", channel).put("currentSsid", current)
                .put("tried", JSONArray(tried)).toString()
        }
        if (disconnectTrace?.ok == true) {
            return result("disconnect").put("channel", channel).put("currentSsid", current)
                .put("tried", JSONArray(tried)).toString()
        }
        return result("failed").put("channel", channel).put("currentSsid", current)
            .put("tried", JSONArray(tried))
            .put("trace", disconnectTrace?.detail ?: "当前网络未命中断开名单").toString()
    }

    /**
     * 出窗/关功能：恢复本程序断开的网络（不碰用户自己关的状态）。
     * 先重新启用被标记的网络配置，再在「曾回落关过 WiFi」时才把硬件开回来。
     */
    private fun restore(channel: String): String {
        val hadDisabled = prefs.getBoolean(KEY_DISABLED, false)
        val validNetIds = currentValidNetIds()
        val parts = mutableListOf<String>()
        var allOk = true
        unblockWifi(KEY_BLOCKED_NET, validNetIds)?.let {
            parts.add(it.detail)
            if (!it.ok) allOk = false
        }
        recoverSwitchDisabled(validNetIds = validNetIds)?.let {
            parts.add(it.detail)
            if (!it.ok) allOk = false
        }
        prefs.edit().remove(KEY_SWITCH_FAILED_TARGETS).remove(KEY_LAST_SWITCH_AT).apply()
        if (hadDisabled) {
            val trace = setWifiEnabled(true)
            parts.add(trace.detail)
            if (!trace.ok || !prefs.edit().remove(KEY_DISABLED).commit()) allOk = false
        }
        if (!allOk) {
            return result("restore-failed").put("channel", channel)
                .put("trace", parts.joinToString(" | ")).toString()
        }
        if (!hadDisabled && parts.isEmpty()) {
            return result("idle").put("channel", channel).toString()
        }
        return result("wifi-on").put("channel", channel)
            .put("trace", parts.joinToString(" | ")).toString()
    }

    /**
     * 弱信号规则：连着的 WiFi 低于阈值就断开这条连接让流量接管——**不动 WiFi 开关**，
     * 断不开（无 Shizuku 通道等）时保持现状如实回报，绝不回落关开关。
     *
     * 断开后系统仍可能按 autojoin 连回（[blockWifi] 已同时禁用该 SSID 的自动连接，
     * 信号恢复时由解禁分支放回）。等待窗口内返回 null（无动作），避免日志每拍刷一条。
     */
    private fun checkWeakSignal(threshold: Int, channel: String): String? {
        if (prefs.getBoolean(KEY_WEAK, false)) {
            val elapsed = System.currentTimeMillis() - prefs.getLong(KEY_WEAK_AT, 0L)
            if (elapsed < WEAK_PROBE_MS) return null
            val reEnabled = unblockWifi(KEY_WEAK_NET, currentValidNetIds())
            // 现行路径断开不关 WiFi，正常复探时 WiFi 本就开着；只有旧版本残留
            // （KEY_WEAK 置位且 WiFi 真被旧实现关掉）才需要把硬件开回来
            val wifiOn = (context.getSystemService(Context.WIFI_SERVICE) as? WifiManager)?.isWifiEnabled
            val trace = if (wifiOn == false) setWifiEnabled(true) else null
            prefs.edit().putBoolean(KEY_WEAK, false).apply()
            val detail = (reEnabled?.detail?.plus(" | ") ?: "") + (trace?.detail ?: "")
            return result("weak-probe").put("channel", channel).put("trace", detail).toString()
        }
        val rssi = currentRssi() ?: return null
        if (rssi >= threshold) {
            // 信号已达标：把上一轮禁用的网络放回去。用户可能靠切到别的强信号网络
            // 才恢复的，此时若只在这里 return，被禁用的那条配置就永远回不来
            val reEnabled = unblockWifi(KEY_WEAK_NET, currentValidNetIds())
            return if (reEnabled != null) {
                result("weak-probe").put("channel", channel).put("trace", reEnabled.detail).toString()
            } else {
                null
            }
        }
        // 「从 WiFi 切到流量」的**前提是流量可用**：移动数据关闭或飞行模式下关 WiFi
        // 会让设备彻底断网——比待在弱 WiFi 上更糟。不可用时保持 WiFi 不动。
        if (!hasCellularFallback()) {
            return result("weak-no-cellular")
                .put("channel", channel)
                .put("rssi", rssi)
                .put("trace", "no_cellular_internet")
                .toString()
        }
        // 断不开就保持现状，绝不动 WiFi 开关
        val trace = blockWifi(KEY_WEAK_NET)
        if (!trace.ok) {
            return result("weak-no-disconnect").put("channel", channel).put("rssi", rssi).put("trace", trace.detail).toString()
        }
        prefs.edit().putBoolean(KEY_WEAK, true).putLong(KEY_WEAK_AT, System.currentTimeMillis()).apply()
        return result("weak-off").put("channel", channel).put("rssi", rssi).put("trace", trace.detail).toString()
    }

    /**
     * 是否存在可用的蜂窝数据网络（判定「切到流量」是否成立）。
     *
     * 只看 `TRANSPORT_CELLULAR` + `NET_CAPABILITY_INTERNET`：移动数据关闭时系统
     * 仍可能列出蜂窝网络对象，但没有 INTERNET 能力，据此区分「有网」与「只是有 SIM」。
     * 读网络状态只需 ACCESS_NETWORK_STATE（普通权限）。
     */
    private fun hasCellularFallback(): Boolean {
        val cm = context.getSystemService(ConnectivityManager::class.java) ?: return false
        return try {
            cm.allNetworks.any { network ->
                val caps = cm.getNetworkCapabilities(network) ?: return@any false
                caps.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) &&
                    caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
            }
        } catch (e: Exception) {
            // 读网络状态失败意味着「无法确认有流量」：退回不切流量是安全方向，
            // 但必须留下原因，否则用户只看到"信号弱却没反应"无从判断
            Log.w(TAG, "读取蜂窝可用性失败，按无流量处理: ${e.message}")
            false
        }
    }

    /**
     * 当前连接 RSSI；未连接（WiFi 关着/没网络）返回 null。
     *
     * 双通道：先走 `WifiManager.connectionInfo`（ACCESS_WIFI_STATE 是 install-time 普通权限，
     * 与 handleRssi 读 caps.transportInfo 同源，**不需要 Shizuku/root**），拿不到
     * （-127 = INVALID_RSSI，未关联）再退回 shell 的 `cmd wifi status` 读系统真值。
     * 此前只走 shell，导致无执行通道时弱信号规则静默失效。
     */
    private fun currentRssi(): Int? {
        val viaApi = try {
            (context.getSystemService(Context.WIFI_SERVICE) as? WifiManager)
                ?.connectionInfo?.rssi
        } catch (e: Exception) {
            null
        }
        if (viaApi != null && viaApi != WIFI_RSSI_INVALID) return viaApi
        return shellExec("cmd wifi status")
            ?.let { Regex("RSSI: (-?\\d+)").find(it)?.groupValues?.get(1)?.toIntOrNull() }
    }

    /**
     * 开关 WiFi：先 `cmd wifi set-wifi-enabled`（Android 11+ 的 shell 子命令），
     * 失败再退到 `svc wifi`（Android 10 起就有，走 `setWifiEnabled("com.android.shell", …)`）。
     * 两条都失败时把各自的原始输出原样带回去——用户侧看到的就是「卡在哪一步、报了什么」。
     */
    private data class ShellTrace(val ok: Boolean, val detail: String)

    private fun setWifiEnabled(enable: Boolean): ShellTrace {
        val state = if (enable) "enabled" else "disabled"
        val parts = StringBuilder()
        val viaCmd = shellExec("cmd wifi set-wifi-enabled $state")
        parts.append("cmd wifi set-wifi-enabled $state => ").append(brief(viaCmd))
        if (viaCmd != null && viaCmd.contains("exit=0")) return ShellTrace(true, parts.toString())
        parts.append(" | ")
        val viaSvc = shellExec(if (enable) "svc wifi enable" else "svc wifi disable")
        parts.append("svc wifi ").append(if (enable) "enable" else "disable").append(" => ").append(brief(viaSvc))
        return ShellTrace(viaSvc != null && viaSvc.contains("exit=0"), parts.toString())
    }

    /**
     * 当前连接在系统里的 networkId；读不到返回 -1。
     * 只用 shell 通道读：`WifiManager.connectionInfo.networkId` 在 Android 12+ 对
     * 无定位权限的应用同样脱敏成 -1，拿它做判断等于永远拿不到。
     */
    private fun currentNetId(): Int {
        val out = shellExec("cmd wifi status") ?: return -1
        // 字段名随版本变过：Android 14+ 是 "Net ID"，更早是 "Network Id"
        val m = Regex("Net(?:work)? ID: (-?\\d+)", RegexOption.IGNORE_CASE).find(out)
        return m?.groupValues?.get(1)?.toIntOrNull() ?: -1
    }

    /**
     * 当前连接 SSID 在系统里的全部 networkId（含按安全模式拆出的多行配置）。
     * 先 [currentNetId] 拿当前连接行，再从 list-networks 找同 SSID 的其余行；
     * list-networks 读不到时只返回当前行——disable 它已能挡住最常见的单行配置场景。
     */
    private fun currentSsidNetIds(): List<Int> {
        val netId = currentNetId()
        if (netId <= 0) return emptyList()
        val ssid = currentSsid()
        if (ssid.isEmpty()) return listOf(netId)
        val saved = shellExec("cmd wifi list-networks")?.let { parseNetworks(it) }.orEmpty()
        val all = saved.firstOrNull { it.ssid.equals(ssid, ignoreCase = true) }?.netIds
        return if (all != null && netId in all) all else (all ?: emptyList()) + netId
    }

    /**
     * 停止使用当前 WiFi（让流量接管），但**不关 WiFi 硬件、不删系统里保存的配置**。
     *
     * 顺序必须是先 disableNetwork 再 disconnect：反过来的话系统会在断开后立刻按
     * autojoin 连回同一 SSID，等于没断开。恢复时 enableNetwork 就能重新连上，
     * 用户不需要重输密码。
     *
     */
    private fun blockWifi(netIdKey: String): ShellTrace {
        // Android 15+ 同一 SSID 按安全模式拆多条配置（wpa2/wpa3 各一行），只禁当前
        // 连接的 netId 会被其余行 autojoin 秒连回——把该 SSID 的全部 netId 都禁掉
        val netIds = currentSsidNetIds()
        val parts = StringBuilder()
        if (netIds.isNotEmpty()) {
            val okIds = mutableListOf<Int>()
            for (id in netIds) {
                val disabled = CurfewShell.disableSavedNetwork(context, id)
                parts.append("disableNetwork(").append(id).append(") => ").append(brief(disabled))
                if (disabled != null && disabled.startsWith("ok")) okIds.add(id)
            }
            if (okIds.isNotEmpty()) {
                prefs.edit().putStringSet(netIdKey, okIds.map(Int::toString).toSet()).apply()
            }
        } else {
            parts.append("disableNetwork => 取不到 netId")
        }
        val cut = CurfewShell.disconnectWifi(context)
        parts.append(" | disconnect => ").append(brief(cut))
        if (cut != null && cut.startsWith("ok")) return ShellTrace(true, parts.toString())
        // 无 Shizuku/root 时如实失败；cmd wifi 没有 disconnect 等价子命令，
        // 关闭整片 WiFi 会违背「只断开当前连接」的语义。
        return ShellTrace(false, parts.toString())
    }

    /**
     * 恢复被 [blockWifi] 标记的网络：重新启用配置（现在是同 SSID 的全部 netId，
     * Android 15+ 按安全模式拆的多行一起放回），必要时把 WiFi 硬件开回来。
     * 解禁必须用 disableOthers=false——enableNetwork(id, true) 在恢复这一个的同时会把
     * 其它全部已存网络又禁掉（恢复一个禁一片），出窗后热点照样连不上
     */
    private fun unblockWifi(netIdKey: String, validNetIds: Set<Int>? = null): ShellTrace? {
        var rawIds = prefs.getStringSet(netIdKey, emptySet()).orEmpty()
        // 兼容旧版单值（putInt 写入）：StringSet 为空但旧 int key 有值时迁移成集合
        if (rawIds.isEmpty()) {
            val legacy = prefs.getInt(netIdKey, -1)
            if (legacy > 0) rawIds = setOf(legacy.toString())
        }
        if (rawIds.isEmpty()) return null
        val staleIds = WifiCurfewPolicy.staleNetIds(rawIds, validNetIds)
        val invalidIds = WifiCurfewPolicy.invalidNetIds(rawIds)
        val remaining = rawIds.toMutableSet()
        val parts = mutableListOf<String>()
        var allOk = true
        for (raw in rawIds) {
            if (raw in invalidIds) {
                remaining.remove(raw)
                if (!persistNetIdJournal(netIdKey, remaining)) allOk = false
                parts.add("dropInvalid($raw)")
                continue
            }
            if (raw in staleIds) {
                remaining.remove(raw)
                if (!persistNetIdJournal(netIdKey, remaining)) allOk = false
                parts.add("dropMissingConfig($raw)=>ok")
                continue
            }
            val id = raw.toInt()
            val enabled = CurfewShell.enableSavedNetwork(context, id, false)
            parts.add("enableSavedNetwork(" + id + ", false) => " + brief(enabled))
            if (enabled == null || !enabled.startsWith("ok")) {
                allOk = false
                continue
            }
            remaining.remove(raw)
            if (!persistNetIdJournal(netIdKey, remaining)) allOk = false
        }
        return ShellTrace(allOk, parts.joinToString(" | "))
    }

    /** 当前配置与既有恢复记录共同决定哪些 netId 在窗口内必须保持禁用。 */
    private fun blockedNetIds(saved: List<SavedNetwork>, excluded: List<String>, allowed: List<String>): Set<Int> {
        val configured = saved.filter { isBlocked(excluded, allowed, it.ssid) }
            .flatMap { it.netIds }.toSet()
        val recorded = prefs.getStringSet(KEY_BLOCKED_NET, emptySet()).orEmpty()
            .mapNotNull { it.toIntOrNull() }
        return configured + recorded
    }

    /** 先同步记录，再禁用名单内全部 SSID 的自动连接；出窗由 unblockWifi 统一恢复。 */
    private fun disableBlockedNetworks(
        saved: List<SavedNetwork>,
        excluded: List<String>,
        allowed: List<String>,
    ): ShellTrace? {
        val ids = saved.filter { isBlocked(excluded, allowed, it.ssid) }
            .flatMap { it.netIds }.toSet()
        if (ids.isEmpty()) return null
        val recorded = prefs.getStringSet(KEY_BLOCKED_NET, emptySet()).orEmpty()
        val journal = recorded + ids.map(Int::toString).toSet()
        if (!prefs.edit().putStringSet(KEY_BLOCKED_NET, journal).commit()) {
            return ShellTrace(false, "禁用网络恢复快照落盘失败，未修改系统网络")
        }
        val parts = mutableListOf<String>()
        var allOk = true
        for (id in ids) {
            val out = CurfewShell.disableSavedNetwork(context, id)
            parts.add("disableNetwork($id)=>" + brief(out))
            if (out == null || !out.startsWith("ok")) allOk = false
        }
        return ShellTrace(allOk, parts.joinToString(" | "))
    }

    /** disableOthers 前保存全量 netId 的并集；同步保存失败则禁止系统切换。 */
    private fun snapshotAllNetIds(saved: List<SavedNetwork>): Boolean {
        val existing = prefs.getStringSet(KEY_SWITCH_DISABLED, emptySet()).orEmpty()
        val ids = existing + saved.flatMap { it.netIds }.map(Int::toString).toSet()
        return prefs.edit().putStringSet(KEY_SWITCH_DISABLED, ids).commit()
    }

    private fun removeSwitchDisabled(netId: Int): Boolean {
        val ids = prefs.getStringSet(KEY_SWITCH_DISABLED, emptySet()).orEmpty()
        if (netId.toString() !in ids) return true
        return persistNetIdJournal(KEY_SWITCH_DISABLED, ids - netId.toString())
    }

    private fun persistNetIdJournal(key: String, ids: Set<String>): Boolean {
        val editor = prefs.edit()
        if (ids.isEmpty()) editor.remove(key) else editor.putStringSet(key, ids)
        return editor.commit()
    }

    private fun currentValidNetIds(): Set<Int>? = validNetIdsFromListing(shellExec("cmd wifi list-networks"))

    private fun validNetIdsFromListing(raw: String?): Set<Int>? {
        if (raw == null || !WifiCurfewPolicy.successfulNetworkListing(raw)) return null
        return parseNetworks(raw).flatMap { entry -> entry.netIds }.toSet()
    }

    /**
     * 收回 enableNetwork(disableOthers=true) 的连带禁用。窗口内跳过断开名单，
     * 出窗时不再跳过；每条成功立即收缩磁盘记录，崩溃后重复解禁也幂等。
     */
    private fun recoverSwitchDisabled(
        blockedIds: Set<Int> = emptySet(),
        keepBlocked: Boolean = false,
        validNetIds: Set<Int>? = null,
    ): ShellTrace? {
        val ids = prefs.getStringSet(KEY_SWITCH_DISABLED, emptySet()).orEmpty()
        if (ids.isEmpty()) return null
        val staleIds = WifiCurfewPolicy.staleNetIds(ids, validNetIds)
        val invalidIds = WifiCurfewPolicy.invalidNetIds(ids)
        val remaining = ids.toMutableSet()
        val parts = mutableListOf<String>()
        var allOk = true
        for (raw in ids) {
            if (raw in invalidIds) {
                remaining.remove(raw)
                if (!persistNetIdJournal(KEY_SWITCH_DISABLED, remaining)) allOk = false
                parts.add("dropInvalid($raw)")
                continue
            }
            if (raw in staleIds) {
                remaining.remove(raw)
                if (!persistNetIdJournal(KEY_SWITCH_DISABLED, remaining)) allOk = false
                parts.add("dropMissingConfig($raw)=>ok")
                continue
            }
            val id = raw.toInt()
            if (keepBlocked && id in blockedIds) continue
            val out = CurfewShell.enableSavedNetwork(context, id, false)
            parts.add("reenable($id)=>" + brief(out))
            if (out == null || !out.startsWith("ok")) {
                allOk = false
                continue
            }
            remaining.remove(raw)
            if (!persistNetIdJournal(KEY_SWITCH_DISABLED, remaining)) allOk = false
        }
        if (parts.isEmpty()) return null
        return ShellTrace(allOk, "switchRecover: " + parts.joinToString(" | ").take(240))
    }

    /** 命令结果压成一行：去掉退出码行首换行，超长截断 */
    private fun brief(raw: String?): String = raw?.replace("\n", " ")?.trim()?.take(120) ?: "no_shell"

    // ===== 判定 =====

    private fun readList(arr: JSONArray?): List<String> =
        if (arr == null) emptyList() else (0 until arr.length()).map { arr.optString(it) }.filter { it.isNotBlank() }

    /** 与 `config::night_switch::restore_start_minutes` 同口径：0/越界回落 07:30 */
    private fun normalizeRestoreStart(configured: Int): Int =
        if (configured <= 0 || configured >= RESTORE_END) DEFAULT_RESTORE_START else configured

    /** 当日切换时刻（分钟数）：周日至周四 23:00，周五六 23:30（0=周日） */
    private fun switchTimeFor(weekday: Int): Int = if (weekday in 0..4) 1380 else 1410

    /** 与 `config::wifi_curfew::in_curfew_window` 同口径：当日切换时刻起至次日恢复时刻 */
    private fun inCurfewWindow(restoreStart: Int): Boolean {
        val cal = Calendar.getInstance()
        val nowMinutes = cal.get(Calendar.HOUR_OF_DAY) * 60 + cal.get(Calendar.MINUTE)
        if (nowMinutes < restoreStart) return true
        val weekday = cal.get(Calendar.DAY_OF_WEEK) - 1 // 0=周日
        return nowMinutes >= switchTimeFor(weekday)
    }

    /** 与 `config::wifi_curfew::in_prepare_window` 同口径：切换时刻前 lead 分钟内
     *  （不含切换时刻本身，那一刻起由 [inCurfewWindow] 接管）。lead 上限 180 分钟 */
    private fun inPrepareWindow(restoreStart: Int, configuredLead: Int): Boolean {
        val lead = configuredLead.coerceIn(0, 180)
        if (lead == 0 || inCurfewWindow(restoreStart)) return false
        val cal = Calendar.getInstance()
        val nowMinutes = cal.get(Calendar.HOUR_OF_DAY) * 60 + cal.get(Calendar.MINUTE)
        val weekday = cal.get(Calendar.DAY_OF_WEEK) - 1
        val switchAt = switchTimeFor(weekday)
        return nowMinutes < switchAt && nowMinutes >= switchAt - lead
    }

    private fun isBlocked(excluded: List<String>, allowed: List<String>, ssid: String): Boolean {
        if (ssid.isEmpty()) return false
        if (allowed.any { it.equals(ssid, ignoreCase = true) }) return false
        return excluded.any { it == "*" || it.equals(ssid, ignoreCase = true) }
    }

    private fun result(action: String): JSONObject = JSONObject().put("action", action)

    // ===== list-networks 解析 =====
    // 输出为固定列宽：%-12d %-32s %-4s，首行是表头
    /**
     * [netIds] 是同一 SSID 的全部配置行：Android 15 会把一个网络按安全模式拆成多条
     * （wpa2-psk / wpa3-sae^、open / owe^），各自有独立 networkId。切换时要逐个试，
     * 只取首行会在首个配置不可用时直接失败。
     */
    private data class SavedNetwork(val ssid: String, val security: String, val netIds: MutableList<Int>)

    private fun parseNetworks(raw: String): List<SavedNetwork> {
        val out = mutableListOf<SavedNetwork>()
        for (line in raw.lines()) {
            if (line.startsWith("Network Id") || line.isBlank()) continue
            // 首列必须是 networkId 数字，用来排除表头/空行等非数据行
            val id = line.take(12).trim().toIntOrNull() ?: continue
            val ssid = line.drop(12).take(33).trim()
            val security = line.drop(45).trim()
            if (ssid.isEmpty()) continue
            val existing = out.firstOrNull { it.ssid.equals(ssid, ignoreCase = true) }
            if (existing == null) {
                out.add(SavedNetwork(ssid, security, mutableListOf(id)))
            } else if (!existing.netIds.contains(id)) {
                existing.netIds.add(id)
            }
        }
        return out
    }

    /**
     * 走 shell 读 SSID。WifiManager.connectionInfo 在 Android 12+ 对新应用一律脱敏成
     * "<unknown ssid>"，拿它判定等于永远读不到当前网络——守则会一直以为没连 WiFi 而不动作。
     */
    private fun currentSsid(): String {
        val out = shellExec("cmd wifi status") ?: return ""
        return Regex("connected to \"([^\"]+)\"").find(out)?.groupValues?.get(1)?.trim().orEmpty()
    }

    /**
     * 切换后确认真的连上了目标：enableNetwork 返回 true 只代表系统受理了请求，
     * 目标不在范围内时它会回落到原网络，直接报「已切换」会误导用户。
     */
    private fun awaitSsid(target: String, timeoutMs: Long = SWITCH_CONFIRM_MS): Boolean {
        val deadline = System.currentTimeMillis() + timeoutMs
        while (System.currentTimeMillis() < deadline) {
            if (currentSsid().equals(target, ignoreCase = true)) return true
            Thread.sleep(SWITCH_CONFIRM_STEP_MS)
        }
        return currentSsid().equals(target, ignoreCase = true)
    }

    /** `list-networks` 打印 open / owe^ / wpa2-psk / wpa3-sae^，只有前两者能不给密码连 */
    private fun openSecurity(raw: String): String? = when {
        raw.startsWith("open", ignoreCase = true) -> "open"
        raw.startsWith("owe", ignoreCase = true) -> "owe"
        else -> null
    }

    /**
     * 通道自检：真跑一条无害命令，确认这条通道不止「有权限」而且能落地。
     * 失败时回报具体环节——否则「无执行权限」把绑定超时、binder 为空、
     * 命令报错全糊成一团，只能靠猜。
     */
    fun probeChannel(): String {
        if (!CurfewShell.ready(context)) return if (CurfewChannel.shizukuReady()) "bind-timeout" else "shizuku-not-ready"
        return CurfewShell.exec(context, "id")?.trim()?.takeIf { it.isNotEmpty() } ?: "no-output"
    }

    /**
     * 系统已保存的 WiFi 列表（设置页名单的数据源）：`{networks: [{ssid, security}]}`。
     * Android 15 上同一网络会按安全模式拆成多行（wpa2-psk + wpa3-sae^、open + owe^），
     * 按 SSID 去重（不区分大小写，保留首行，与切换目标的 firstOrNull 匹配同口径）。
     * 通道不可用返回 error=no_shell——前端据此提示先就绪执行通道，
     * 而不是显示空名单让人以为系统没保存过网络。
     */
    fun listSavedNetworks(): String {
        val raw = shellExec("cmd wifi list-networks")
            ?: return JSONObject().put("networks", JSONArray()).put("error", "no_shell").toString()
        val networks = JSONArray()
        for (entry in parseNetworks(raw)) {
            networks.put(
                JSONObject()
                    .put("ssid", entry.ssid)
                    .put("security", entry.security)
                    .put("netIds", JSONArray(entry.netIds))
            )
        }
        return JSONObject().put("networks", networks).toString()
    }

    /** 调试用：直接开关 WiFi，跳过守则的窗口与名单判定 */
    fun testWifiEnabled(enable: Boolean): String {
        val trace = setWifiEnabled(enable)
        return JSONObject().put("ok", trace.ok).put("detail", trace.detail).toString()
    }

    // ===== shell 通道 =====
    //
    /** 优先 Shizuku（user service），其次 root（su）。都没有返回 null。 */
    private fun shellExec(command: String): String? = CurfewShell.exec(context, command)

    /**
     * 按 networkId 发起对「已保存」网络的连接，返回 "ok" / "fail" / "error:..."。
     *
     * 固定 disableOthers=true（切换专用）：系统受理连接的同时会禁用其它全部已存网络，
     * 调用方（run 的切换分支）负责快照与放回。解禁恢复走 [recoverSwitchDisabled] /
     * [unblockWifi]（false 版本）。没有 Shizuku 通道返回 null，由调用方如实回报。
     */
    private fun enableSavedNetwork(netId: Int): String? = CurfewShell.enableSavedNetwork(context, netId, true)
}
