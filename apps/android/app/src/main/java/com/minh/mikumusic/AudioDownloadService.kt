package com.minh.mikumusic

import android.app.*
import android.content.Intent
import android.content.pm.ServiceInfo
import android.media.MediaMetadataRetriever
import android.os.Build
import android.os.IBinder
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import okhttp3.Call
import okhttp3.OkHttpClient
import okhttp3.Request
import java.io.File
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger

@androidx.media3.common.util.UnstableApi
class AudioDownloadService : Service() {
    private val worker = Executors.newSingleThreadExecutor()
    private val tasks = ConcurrentHashMap<String, AtomicBoolean>()
    private val count = AtomicInteger()
    @Volatile private var activeCall: Call? = null
    @Volatile private var activeId: String? = null
    private lateinit var app: MusicApp
    private val client by lazy { OkHttpClient.Builder().connectTimeout(15, TimeUnit.SECONDS).readTimeout(20, TimeUnit.SECONDS).build() }
    override fun onCreate() {
        super.onCreate(); app = application as MusicApp
        if (Build.VERSION.SDK_INT >= 26) getSystemService(NotificationManager::class.java)
            .createNotificationChannel(NotificationChannel(CHANNEL, "Tải nhạc offline", NotificationManager.IMPORTANCE_LOW))
    }
    override fun onBind(intent: Intent?): IBinder? = null
    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == CANCEL) {
            val id = intent.getStringExtra("id")
            if (id == null) tasks.values.forEach { it.set(true) } else tasks[id]?.set(true)
            if (id == null || id == activeId) activeCall?.cancel()
            if (count.get() == 0) stopSelf(startId)
            return START_NOT_STICKY
        }
        val id = intent?.getStringExtra("id") ?: run { stopSelf(startId); return START_NOT_STICKY }
        val canceled = AtomicBoolean(false)
        if (tasks.putIfAbsent(id, canceled) != null) return START_NOT_STICKY
        count.incrementAndGet()
        ServiceCompat.startForeground(this, NOTIFICATION, notification("Đang chuẩn bị tải…", id),
            if (Build.VERSION.SDK_INT >= 29) ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC else 0)
        worker.execute {
            activeId = id
            try {
                check(!canceled.get()) { "Đã hủy tải" }
                val track = app.db.library().track(id) ?: error("Bài hát đã bị xóa")
                if (!track.offline()) download(track, canceled)
                app.changed("Đã lưu offline: ${track.title}")
            } catch (e: Exception) {
                app.changed(if (canceled.get()) "Đã hủy tải" else "Lỗi tải: ${e.message}")
            } finally {
                tasks.remove(id); activeCall = null; activeId = null
                val left = count.decrementAndGet()
                app.preferences.edit().remove("downloadId").remove("downloadStatus").apply()
                app.changed()
                if (left == 0) android.os.Handler(mainLooper).post {
                    if (count.get() == 0) { stopForeground(STOP_FOREGROUND_REMOVE); stopSelf(startId) }
                }
            }
        }
        return START_NOT_STICKY
    }
    private fun download(track: LibraryDatabase.Track, canceled: AtomicBoolean) {
        require(track.sourceType == "youtube") { "Chỉ tải bài từ YouTube" }
        var last: Exception? = null
        repeat(2) { attempt ->
            val partial = File.createTempFile("download-", ".part", app.mediaDir)
            var destination: File? = null
            try {
                check(!canceled.get()) { "Đã hủy tải" }
                val source = YouTubeSource.resolve(track.sourceUri, fresh = attempt > 0)
                val call = client.newCall(Request.Builder().url(source.url).header("User-Agent", "Mozilla/5.0").build())
                activeCall = call
                call.execute().use { response ->
                    check(response.isSuccessful) { "HTTP ${response.code}" }
                    val body = response.body ?: error("Nguồn không có dữ liệu")
                    val expected = body.contentLength()
                    require(expected <= MAX_FILE) { "Tệp vượt giới hạn 4 GiB" }
                    var bytes = 0L; var lastUpdate = 0L
                    body.byteStream().use { input -> partial.outputStream().buffered().use { output ->
                        val buffer = ByteArray(65536)
                        while (true) {
                            check(!canceled.get()) { "Đã hủy tải" }
                            val n = input.read(buffer); if (n < 0) break
                            bytes += n; require(bytes <= MAX_FILE) { "Tệp vượt giới hạn 4 GiB" }
                            output.write(buffer, 0, n)
                            if (System.currentTimeMillis() - lastUpdate >= 500) {
                                val status = if (expected > 0) "${bytes * 100 / expected}% · ${track.title}"
                                    else "${bytes / 1048576} MiB · ${track.title}"
                                progress(track.id, status); lastUpdate = System.currentTimeMillis()
                            }
                        }
                    } }
                    check(bytes > 0 && (expected < 0 || expected == bytes)) { "Tệp tải chưa đầy đủ" }
                }
                check(!canceled.get()) { "Đã hủy tải" }
                val metadata = MediaMetadataRetriever()
                try {
                    metadata.setDataSource(partial.absolutePath)
                    check(metadata.extractMetadata(MediaMetadataRetriever.METADATA_KEY_HAS_AUDIO) == "yes") { "Tệp tải về không chứa âm thanh" }
                } finally { metadata.release() }
                destination = File(app.mediaDir, "${UUID.randomUUID()}.m4a")
                check(partial.renameTo(destination)) { "Không lưu được tệp nhạc" }
                check(app.db.library().track(track.id) != null) { "Bài hát đã bị xóa trong lúc tải" }
                check(app.db.library().setFile(track.id, destination.absolutePath) == 1) { "Bài hát đã bị xóa" }
                return
            } catch (e: Exception) {
                destination?.delete()
                if (canceled.get()) throw e
                last = e
            } finally { partial.delete() }
        }
        throw last ?: IllegalStateException("Không tải được bài hát")
    }
    private fun progress(id: String, status: String) {
        app.preferences.edit().putString("downloadId", id).putString("downloadStatus", status).apply()
        getSystemService(NotificationManager::class.java).notify(NOTIFICATION, notification(status, id))
        app.changed()
    }
    private fun notification(status: String, id: String): Notification {
        val open = PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
        val cancel = PendingIntent.getService(this, 1, Intent(this, AudioDownloadService::class.java).setAction(CANCEL).putExtra("id", id), PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
        return NotificationCompat.Builder(this, CHANNEL).setSmallIcon(R.drawable.ic_music_notification)
            .setContentTitle("Miku Music · Tải offline").setContentText(status).setContentIntent(open)
            .setOngoing(true).setOnlyAlertOnce(true).addAction(0, "Hủy tải", cancel).build()
    }
    override fun onTimeout(startId: Int, fgsType: Int) {
        tasks.values.forEach { it.set(true) }; activeCall?.cancel()
        app.changed("Đã dừng tải vì hết thời gian chạy nền; có thể thử lại từ thư viện")
        stopForeground(STOP_FOREGROUND_REMOVE); stopSelf()
    }
    override fun onDestroy() {
        tasks.values.forEach { it.set(true) }; activeCall?.cancel(); worker.shutdownNow()
        super.onDestroy()
    }
    companion object {
        const val CANCEL = "com.minh.mikumusic.CANCEL_DOWNLOAD"
        private const val CHANNEL = "miku_downloads"
        private const val NOTIFICATION = 102
        private const val MAX_FILE = 4L * 1024 * 1024 * 1024
    }
}
