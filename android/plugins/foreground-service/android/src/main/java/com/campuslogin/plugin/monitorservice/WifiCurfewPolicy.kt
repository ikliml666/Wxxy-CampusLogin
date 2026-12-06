package com.campuslogin.plugin.monitorservice

/** 与平台无关的重试节奏； wall clock 回拨或重启后应立即允许重试。 */
internal object WifiCurfewPolicy {
    const val RETRY_INTERVAL_MS = 60_000L

    fun shouldAttempt(nowMs: Long, lastAttemptMs: Long): Boolean {
        if (lastAttemptMs == 0L) return true
        val elapsed = nowMs - lastAttemptMs
        return elapsed < 0 || elapsed >= RETRY_INTERVAL_MS
    }

    /** 候选非空由调用方保证；游标来自磁盘，负值也必须映射到合法下标。 */
    fun targetIndex(cursor: Int, count: Int): Int = Math.floorMod(cursor, count)

    /** 错误文本不是空网络列表：退出码与表头都有效才允许据此清理 WAL。 */
    fun successfulNetworkListing(raw: String): Boolean =
        raw.lineSequence().firstOrNull()?.trim() == "exit=0" &&
            raw.lineSequence().any { it.startsWith("Network Id") }

    /** 非整数或负 ID 不可能对应系统网络，清除它们不会跳过任何真实配置的恢复。 */
    fun invalidNetIds(recorded: Set<String>): Set<String> = recorded.filter { raw ->
        raw.toIntOrNull()?.let { id -> id < 0 } ?: true
    }.toSet()

    /** 只有成功读取系统列表后才能把缺失 netId 判为已删除；列表不可用不得清空 WAL。 */
    fun staleNetIds(recorded: Set<String>, validNetIds: Set<Int>?): Set<String> {
        if (validNetIds == null) return emptySet()
        return recorded.filter { raw ->
            raw.toIntOrNull()?.let { id -> id !in validNetIds } ?: false
        }.toSet()
    }
}
