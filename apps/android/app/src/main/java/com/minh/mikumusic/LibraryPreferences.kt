package com.minh.mikumusic

import org.json.JSONArray

/** Public ID lists only; malformed persisted data must not prevent opening the library. */
internal object LibraryPreferences {
    fun readIds(json: String): List<String> = runCatching {
        val values = JSONArray(json)
        (0 until values.length()).mapNotNull { (values.opt(it) as? String)?.takeIf(String::isNotBlank) }.distinct()
    }.getOrDefault(emptyList())
}
