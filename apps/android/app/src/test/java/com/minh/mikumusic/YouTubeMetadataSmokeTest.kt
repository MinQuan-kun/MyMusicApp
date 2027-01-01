package com.minh.mikumusic

import org.junit.Assert.*
import org.junit.Assume.assumeTrue
import org.junit.Test

class YouTubeMetadataSmokeTest {
    @Test fun resolvesMetadataWithoutDownloadingAudio() {
        val input = System.getenv("MIKU_YOUTUBE_SMOKE_URL")
        assumeTrue("Live metadata check is opt-in", !input.isNullOrBlank())
        val source = YouTubeSource.resolve(input!!, fresh = true)
        assertTrue(source.title.isNotBlank())
        assertTrue(source.durationMs > 0)
        assertTrue(source.url.startsWith("https://"))
    }
}
