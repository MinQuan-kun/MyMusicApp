package com.minh.mikumusic

import org.junit.Assert.*
import org.junit.Test

class PortableFormatTest {
    @Test fun sharedFixtureHasPortableSourcesAndOrderedMembership() {
        val text = javaClass.classLoader!!.getResourceAsStream("backup-v1.json")!!.bufferedReader().use { it.readText() }
        val manifest = org.json.JSONObject(text)
        assertEquals(1, manifest.getInt("version"))
        val tracks = manifest.getJSONArray("tracks")
        val ids = (0 until tracks.length()).map { tracks.getJSONObject(it).getString("id") }
        assertTrue(ids.all(BackupFormat::validId))
        assertEquals(2, ids.size)
        val playlist = manifest.getJSONArray("playlists").getJSONObject(0).getJSONArray("trackIds")
        assertEquals(ids[1], playlist.getString(0))
        assertEquals(ids[0], playlist.getString(1))
        assertTrue(tracks.getJSONObject(1).getString("sourceUri").startsWith("local:"))
    }
    @Test fun youtubeLinksNormalizeAcrossForms() {
        for (url in listOf("https://youtu.be/abcdefghijk?si=abc", "https://music.youtube.com/watch?v=abcdefghijk&list=ignored", "https://www.youtube.com/shorts/abcdefghijk"))
            assertEquals("https://www.youtube.com/watch?v=abcdefghijk", YouTubeLinks.canonical(url))
    }
    @Test fun rejectsOtherHostsAndPlaylistLinks() {
        for (url in listOf("https://youtube.com.evil.test/watch?v=abcdefghijk", "https://youtube.com/playlist?list=abc", "file:///music.wav", "https://user:pass@youtube.com/watch?v=abcdefghijk", "https://youtu.be/../../outside"))
            assertTrue(url, runCatching { YouTubeLinks.canonical(url) }.isFailure)
    }
    @Test fun archivePathsCannotEscapeMediaDirectory() {
        for (name in listOf("../outside.mp3", "media/../../outside.mp3", "C:/outside.mp3", "media\\outside.mp3", "media/x:y.mp3", "media/song.exe", "media/a/b.mp3"))
            assertTrue(name, runCatching { BackupFormat.mediaFile(name) }.isFailure)
        assertEquals("abc-123.m4a", BackupFormat.mediaFile("media/abc-123.m4a"))
    }
    @Test fun idsCannotBecomePaths() {
        assertTrue(BackupFormat.validId("00000000-0000-4000-8000-000000000001"))
        for (id in listOf("", "..", "../x", "x/y", "x:y", "a".repeat(129))) assertFalse(id, BackupFormat.validId(id))
    }
}
