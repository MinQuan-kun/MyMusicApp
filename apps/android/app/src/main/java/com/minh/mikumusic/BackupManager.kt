package com.minh.mikumusic

import android.net.Uri
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.util.UUID
import java.util.zip.ZipEntry
import java.util.zip.ZipFile
import java.util.zip.ZipOutputStream

class BackupManager(private val app: MusicApp) {
    fun export(uri: Uri, includeMedia: Boolean) {
        val temp = File.createTempFile("backup-", ".zip", app.cacheDir)
        try {
            val tracks = app.db.library().tracks()
            val playlists = app.db.library().playlists()
            val entries = JSONArray()
            ZipOutputStream(temp.outputStream().buffered()).use { zip ->
                for (track in tracks) {
                    require(BackupFormat.validId(track.id))
                    val json = JSONObject().put("id", track.id).put("title", track.title).put("artist", track.artist)
                        .put("durationMs", track.durationMs).put("sourceType", track.sourceType)
                        .put("sourceUri", if (track.sourceType == "local") "local:${track.id}" else track.sourceUri)
                        .put("mediaPath", JSONObject.NULL)
                    if (includeMedia && track.offline()) {
                        val file = File(track.filePath!!)
                        val path = "media/${track.id}.${file.extension.lowercase()}"
                        BackupFormat.mediaFile(path)
                        zip.putNextEntry(ZipEntry(path))
                        file.inputStream().use { it.copyTo(zip, 65536) }; zip.closeEntry()
                        json.put("mediaPath", path)
                    }
                    entries.put(json)
                }
                val lists = JSONArray()
                for (playlist in playlists) lists.put(JSONObject().put("id", playlist.id).put("name", playlist.name)
                    .put("trackIds", JSONArray(app.db.library().playlistTrackIds(playlist.id))))
                val manifest = JSONObject().put("version", 1).put("tracks", entries).put("playlists", lists)
                zip.putNextEntry(ZipEntry("manifest.json")); zip.write(manifest.toString().toByteArray(Charsets.UTF_8)); zip.closeEntry()
            }
            app.contentResolver.openOutputStream(uri, "wt").use { output ->
                requireNotNull(output) { "Không mở được nơi lưu" }
                temp.inputStream().use { it.copyTo(output, 65536) }
            }
        } finally { temp.delete() }
    }

    fun import(uri: Uri): Int {
        val archive = File.createTempFile("restore-", ".zip", app.cacheDir)
        val staging = File(app.cacheDir, "restore-${UUID.randomUUID()}").apply { mkdirs() }
        val moved = mutableListOf<File>()
        val replaced = mutableListOf<String>()
        var committed = false
        try {
            app.contentResolver.openInputStream(uri).use { input ->
                requireNotNull(input) { "Không đọc được bản sao lưu" }
                archive.outputStream().buffered().use { input.copyTo(it, 65536) }
            }
            ZipFile(archive).use { zip ->
                require(zip.size() <= 100_001) { "Bản sao lưu quá nhiều tệp" }
                val seen = hashSetOf<String>()
                zip.entries().asSequence().forEach { entry ->
                    require(seen.add(entry.name)) { "Tên tệp ZIP bị trùng" }
                    if (!entry.isDirectory && entry.name != "manifest.json") BackupFormat.mediaFile(entry.name)
                    require(!entry.name.contains("..") && !entry.name.startsWith('/')) { "Đường dẫn ZIP không an toàn" }
                }
                val manifestEntry = zip.getEntry("manifest.json") ?: error("Thiếu manifest.json")
                require(manifestEntry.size in 1..8 * 1024 * 1024) { "Manifest quá lớn hoặc bị lỗi" }
                val text = zip.getInputStream(manifestEntry).use { input ->
                    val output = java.io.ByteArrayOutputStream()
                    val buffer = ByteArray(16384)
                    while (true) {
                        val n = input.read(buffer); if (n < 0) break
                        require(output.size() + n <= 8 * 1024 * 1024) { "Manifest quá lớn" }
                        output.write(buffer, 0, n)
                    }
                    output.toString("UTF-8")
                }
                val manifest = JSONObject(text)
                require(manifest.getInt("version") == 1) { "Phiên bản sao lưu chưa hỗ trợ" }
                val jsonTracks = manifest.getJSONArray("tracks")
                val jsonLists = manifest.getJSONArray("playlists")
                require(jsonTracks.length() <= 100_000 && jsonLists.length() <= 10_000) { "Thư viện quá lớn" }
                val tracks = mutableListOf<LibraryDatabase.Track>()
                val ids = hashSetOf<String>()
                for (i in 0 until jsonTracks.length()) {
                    val json = jsonTracks.getJSONObject(i)
                    val track = LibraryDatabase.Track().apply {
                        id = json.getString("id"); title = json.getString("title"); artist = json.optString("artist", "")
                        durationMs = json.optLong("durationMs", 0).coerceAtLeast(0)
                        sourceType = json.getString("sourceType"); sourceUri = json.getString("sourceUri")
                    }
                    require(BackupFormat.validId(track.id) && ids.add(track.id)) { "ID bài hát không hợp lệ hoặc bị trùng" }
                    require(track.sourceType in setOf("local", "youtube")) { "Nguồn nhạc không hỗ trợ" }
                    if (track.sourceType == "youtube") track.sourceUri = YouTubeLinks.canonical(track.sourceUri)
                    else track.sourceUri = "local:${track.id}"
                    if (!json.isNull("mediaPath")) {
                        val name = json.getString("mediaPath")
                        val filename = BackupFormat.mediaFile(name)
                        val entry = zip.getEntry(name) ?: error("Thiếu tệp $name")
                        require(entry.size in 1..4L * 1024 * 1024 * 1024) { "Kích thước tệp nhạc không hợp lệ" }
                        val staged = File(staging, filename)
                        var total = 0L
                        val crc = java.util.zip.CRC32()
                        zip.getInputStream(entry).use { input -> staged.outputStream().buffered().use { output ->
                            val buffer = ByteArray(65536)
                            while (true) {
                                val n = input.read(buffer); if (n < 0) break
                                total += n; require(total <= entry.size) { "Kích thước tệp sai" }; output.write(buffer, 0, n); crc.update(buffer, 0, n)
                            }
                        } }
                        require(total == entry.size) { "Tệp nhạc chưa đầy đủ" }
                        require(entry.crc < 0 || crc.value == entry.crc) { "Tệp nhạc bị hỏng (CRC không đúng)" }
                        val destination = File(app.mediaDir, "${UUID.randomUUID()}.${staged.extension}")
                        check(staged.renameTo(destination)) { "Không lưu được tệp khôi phục" }
                        moved.add(destination); track.filePath = destination.absolutePath
                    }
                    tracks.add(track)
                }
                val listIds = hashSetOf<String>()
                val lists = (0 until jsonLists.length()).map { i ->
                    val j = jsonLists.getJSONObject(i)
                    val p = LibraryDatabase.Playlist().apply { id = j.getString("id"); name = j.getString("name").trim() }
                    require(BackupFormat.validId(p.id) && listIds.add(p.id) && p.name.isNotEmpty()) { "Playlist không hợp lệ" }
                    val array = j.getJSONArray("trackIds")
                    val trackIds = (0 until array.length()).map { array.getString(it) }
                    require(trackIds.all { it in ids }) { "Playlist tham chiếu bài không có trong manifest" }
                    p to trackIds
                }
                app.db.runInTransaction {
                    val mapping = mutableMapOf<String, String>()
                    for (track in tracks) {
                        val oldId = track.id
                        val existing = app.db.library().findSource(track.sourceType, track.sourceUri)
                            ?: app.db.library().track(track.id)
                        if (existing != null) {
                            require(existing.sourceType == track.sourceType && (track.sourceType == "local" || existing.sourceUri == track.sourceUri)) { "ID bài hát thuộc một nguồn khác" }
                            track.id = existing.id
                            if (track.filePath == null) track.filePath = existing.filePath
                            else existing.filePath?.let { replaced.add(it) }
                        }
                        mapping[oldId] = track.id; app.db.library().putTrack(track)
                    }
                    for ((playlist, members) in lists) app.db.library().savePlaylist(playlist, members.map { mapping.getValue(it) })
                }
                committed = true
                runCatching {
                    val referenced = app.db.library().tracks().mapNotNull { it.filePath }.toHashSet()
                    replaced.filter { it !in referenced }.forEach { app.deleteManaged(File(it)) }
                }
                app.changed()
                return tracks.size
            }
        } catch (e: Exception) { if (!committed) moved.forEach { it.delete() }; throw e }
        finally { archive.delete(); staging.listFiles()?.forEach { it.delete() }; staging.delete() }
    }
}
