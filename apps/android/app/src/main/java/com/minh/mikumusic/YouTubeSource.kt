package com.minh.mikumusic

import org.schabi.newpipe.extractor.NewPipe
import org.schabi.newpipe.extractor.ServiceList
import org.schabi.newpipe.extractor.MediaFormat
import org.schabi.newpipe.extractor.stream.StreamInfo
import java.util.concurrent.ConcurrentHashMap

object YouTubeSource {
    data class Resolved(val title: String, val artist: String, val durationMs: Long, val url: String)
    private const val TTL_MS = 600_000L
    private const val MAX_ENTRIES = 24
    private val initLock = Any()
    @Volatile private var initialized = false
    private val cache = ConcurrentHashMap<String, Pair<Long, Resolved>>()
    private val inFlight = ConcurrentHashMap<String, Any>()

    fun invalidate(url: String) {
        runCatching { YouTubeLinks.canonical(url) }.getOrNull()?.let { cache.remove(it) }
    }

    fun resolve(input: String, fresh: Boolean = false): Resolved {
        val original = YouTubeLinks.canonical(input)
        if (!fresh) {
            cache[original]?.takeIf { System.currentTimeMillis() - it.first < TTL_MS }?.let { return it.second }
        }
        // Per-URL lock prevents duplicate extraction for the same track without blocking other tracks.
        val keyLock = inFlight.computeIfAbsent(original) { Any() }
        try {
            synchronized(keyLock) {
                if (!fresh) {
                    cache[original]?.takeIf { System.currentTimeMillis() - it.first < TTL_MS }?.let { return it.second }
                }
                if (!initialized) {
                    synchronized(initLock) {
                        if (!initialized) {
                            NewPipe.init(NewPipeDownloader())
                            initialized = true
                        }
                    }
                }
                val info = StreamInfo.getInfo(ServiceList.YouTube, original)
                require(info.duration > 0) { "Bản này chưa hỗ trợ livestream" }
                val streams = info.audioStreams.filter { it.format == MediaFormat.M4A && it.isUrl }
                val stream = streams.filter { it.averageBitrate <= 160 }.maxByOrNull { it.averageBitrate }
                    ?: streams.minByOrNull { it.averageBitrate }
                    ?: error("Video không có luồng M4A/AAC được hỗ trợ")
                val result = Resolved(info.name, info.uploaderName, info.duration * 1000, stream.content)
                require(result.url.startsWith("https://")) { "Nguồn âm thanh phải dùng HTTPS" }
                if (cache.size >= MAX_ENTRIES) {
                    val oldest = cache.minByOrNull { it.value.first }?.key
                    if (oldest != null) cache.remove(oldest)
                }
                cache[original] = System.currentTimeMillis() to result
                return result
            }
        } finally {
            inFlight.remove(original, keyLock)
        }
    }
}
