package com.minh.mikumusic

import android.app.Application
import android.content.Intent
import android.net.Uri
import android.media.MediaMetadataRetriever
import android.provider.OpenableColumns
import androidx.room.Room
import java.io.File
import java.util.UUID
import java.util.concurrent.Executors

class MusicApp : Application() {
    lateinit var db: LibraryDatabase
        private set
    val io = Executors.newFixedThreadPool(2)
    val mediaDir: File get() = File(filesDir, "media").apply { mkdirs() }
    val preferences by lazy { getSharedPreferences("player", MODE_PRIVATE) }
    override fun onCreate() {
        super.onCreate()
        db = Room.databaseBuilder(this, LibraryDatabase::class.java, "library.sqlite3").build()
    }
    fun changed(message: String? = null) {
        sendBroadcast(Intent(ACTION_CHANGED).setPackage(packageName).apply { putExtra("message", message) })
    }
    fun importAudio(uri: Uri, replaceId: String? = null): LibraryDatabase.Track {
        val name = contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use {
            if (it.moveToFirst()) it.getString(0) else null
        } ?: "Âm thanh"
        val extension = name.substringAfterLast('.', "").lowercase()
        require(extension in setOf("mp3", "m4a", "aac", "flac", "wav", "ogg")) { "Định dạng không hỗ trợ: $extension" }
        val existing = replaceId?.let { db.library().track(it) }
            ?: db.library().findSource("local", uri.toString())
        if (replaceId == null && existing?.offline() == true) return existing
        val partial = File.createTempFile("import-", ".part", mediaDir)
        var destination: File? = null
        try {
            contentResolver.openInputStream(uri).use { input ->
                requireNotNull(input) { "Không đọc được tệp" }
                partial.outputStream().buffered().use { output -> input.copyTo(output, 65536) }
            }
            require(partial.length() > 0) { "Tệp rỗng" }
            val metadata = MediaMetadataRetriever()
            val track = existing ?: LibraryDatabase.Track()
            try {
                metadata.setDataSource(partial.absolutePath)
                require(metadata.extractMetadata(MediaMetadataRetriever.METADATA_KEY_HAS_AUDIO) == "yes") { "Tệp không chứa âm thanh" }
                track.title = metadata.extractMetadata(MediaMetadataRetriever.METADATA_KEY_TITLE)?.takeIf { it.isNotBlank() }
                    ?: name.substringBeforeLast('.')
                track.artist = metadata.extractMetadata(MediaMetadataRetriever.METADATA_KEY_ARTIST) ?: ""
                track.durationMs = metadata.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)?.toLongOrNull() ?: 0
            } finally { metadata.release() }
            destination = File(mediaDir, "${UUID.randomUUID()}.$extension")
            check(partial.renameTo(destination)) { "Không lưu được tệp nhạc" }
            val oldFile = track.filePath
            if (existing == null) { track.sourceType = "local"; track.sourceUri = uri.toString() }
            track.filePath = destination.absolutePath
            db.library().putTrack(track)
            oldFile?.let { deleteManaged(File(it)) }
            changed()
            return track
        } catch (e: Exception) {
            destination?.delete()
            throw e
        } finally { partial.delete() }
    }
    fun deleteManaged(file: File) {
        if (file.canonicalFile.parentFile == mediaDir.canonicalFile) file.delete()
    }
    companion object { const val ACTION_CHANGED = "com.minh.mikumusic.LIBRARY_CHANGED" }
}
