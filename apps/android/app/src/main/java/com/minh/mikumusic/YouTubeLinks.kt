package com.minh.mikumusic

import java.net.URI
import java.net.URLDecoder

object YouTubeLinks {
    fun canonical(input: String): String {
        val uri = try { URI(input.trim()) } catch (_: Exception) { error("Link YouTube không hợp lệ") }
        require(uri.scheme in setOf("https", "http") && uri.userInfo == null) { "Link YouTube không hợp lệ" }
        val id = when (uri.host?.lowercase()) {
            "youtu.be" -> uri.path.trim('/').takeIf { !it.contains('/') }
            "youtube.com", "www.youtube.com", "m.youtube.com", "music.youtube.com" -> {
                if (uri.path == "/watch") uri.rawQuery.orEmpty().split('&').map { it.split('=', limit = 2) }
                    .firstOrNull { it.size == 2 && it[0] == "v" }?.get(1)?.let { URLDecoder.decode(it, "UTF-8") }
                else Regex("^/(shorts|embed|live)/([A-Za-z0-9_-]{11})/?$").matchEntire(uri.path)?.groupValues?.get(2)
            }
            else -> null
        }
        require(id != null && Regex("[A-Za-z0-9_-]{11}").matches(id)) { "Chỉ hỗ trợ link một video YouTube" }
        return "https://www.youtube.com/watch?v=$id"
    }
}
