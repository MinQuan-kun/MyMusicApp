package com.minh.mikumusic

import android.content.Intent
import android.net.Uri
import android.os.Handler
import android.os.Looper
import androidx.media3.common.*
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DefaultDataSource
import androidx.media3.datasource.DefaultHttpDataSource
import androidx.media3.datasource.ResolvingDataSource
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.session.MediaSession
import androidx.media3.session.MediaSessionService
import androidx.media3.session.DefaultMediaNotificationProvider
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

@UnstableApi
class PlaybackService : MediaSessionService() {
    private lateinit var app: MusicApp
    private lateinit var player: ExoPlayer
    private var session: MediaSession? = null
    private val handler = Handler(Looper.getMainLooper())
    private var retriedId: String? = null
    private var lastSavedJson: String? = null
    private val saveTask = object : Runnable {
        override fun run() {
            if (::player.isInitialized && player.isPlaying) {
                save()
                handler.postDelayed(this, 10_000)
            }
        }
    }
    override fun onCreate() {
        super.onCreate()
        setMediaNotificationProvider(DefaultMediaNotificationProvider.Builder(this).build().apply {
            setSmallIcon(R.drawable.ic_music_notification)
        })
        app = application as MusicApp
        val upstream = DefaultDataSource.Factory(this,
            DefaultHttpDataSource.Factory().setConnectTimeoutMs(15_000).setReadTimeoutMs(20_000)
                .setUserAgent("Mozilla/5.0 MikuMusic/0.1"))
        val sources = ResolvingDataSource.Factory(upstream) { spec ->
            if (spec.uri.scheme != "miku") spec else {
                val id = spec.uri.lastPathSegment ?: error("Thiếu bài hát")
                val track = app.db.library().track(id) ?: error("Bài hát đã bị xóa")
                val uri = if (track.offline()) Uri.fromFile(File(track.filePath!!)) else {
                    check(track.sourceType == "youtube") { "Không còn tệp nhạc; hãy nhập lại bài này" }
                    Uri.parse(YouTubeSource.resolve(track.sourceUri).url)
                }
                spec.withUri(uri)
            }
        }
        player = ExoPlayer.Builder(this)
            .setMediaSourceFactory(androidx.media3.exoplayer.source.DefaultMediaSourceFactory(sources))
            .setLoadControl(androidx.media3.exoplayer.DefaultLoadControl.Builder()
                .setBufferDurationsMs(10_000, 30_000, 1_000, 2_000)
                .setTargetBufferBytes(4 * 1024 * 1024).setPrioritizeTimeOverSizeThresholds(false).build())
            .build().apply {
                setAudioAttributes(AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).setContentType(C.AUDIO_CONTENT_TYPE_MUSIC).build(), true)
                setHandleAudioBecomingNoisy(true)
                setWakeMode(C.WAKE_MODE_LOCAL)
            }
        session = MediaSession.Builder(this, player).setCallback(object : MediaSession.Callback {
            override fun onConnect(session: MediaSession, controller: MediaSession.ControllerInfo): MediaSession.ConnectionResult {
                return if (controller.packageName == packageName || controller.isTrusted)
                    super.onConnect(session, controller) else MediaSession.ConnectionResult.reject()
            }
        }).build()
        player.addListener(object : Player.Listener {
            override fun onMediaItemTransition(mediaItem: MediaItem?, reason: Int) {
                retriedId = null
                save()
                prefetchNext()
            }
            override fun onPlaybackStateChanged(playbackState: Int) { save() }
            override fun onIsPlayingChanged(isPlaying: Boolean) {
                handler.removeCallbacks(saveTask)
                if (isPlaying) handler.postDelayed(saveTask, 10_000)
            }
            override fun onPlayWhenReadyChanged(playWhenReady: Boolean, reason: Int) { save() }
            override fun onShuffleModeEnabledChanged(shuffleModeEnabled: Boolean) { save() }
            override fun onRepeatModeChanged(repeatMode: Int) { save() }
            override fun onPlayerError(error: PlaybackException) {
                val item = player.currentMediaItem ?: return
                val wasPlaying = player.playWhenReady
                val position = player.currentPosition
                if (retriedId != item.mediaId) {
                    retriedId = item.mediaId
                    app.io.execute {
                        val track = app.db.library().track(item.mediaId)
                        if (track?.sourceType == "youtube" && !track.offline()) {
                            YouTubeSource.invalidate(track.sourceUri)
                            handler.post {
                                if (player.currentMediaItem?.mediaId == item.mediaId) {
                                    player.seekTo(position); player.prepare(); player.playWhenReady = wasPlaying
                                }
                            }
                        } else app.changed("Không phát được bài: ${error.message}")
                    }
                } else app.changed("Không lấy được nguồn phát; hãy thử lại sau")
            }
        })
        restore()
    }
    private fun prefetchNext() {
        val nextIndex = player.nextMediaItemIndex
        if (nextIndex == C.INDEX_UNSET) return
        val nextId = player.getMediaItemAt(nextIndex).mediaId
        app.io.execute {
            runCatching {
                val track = app.db.library().track(nextId) ?: return@execute
                if (track.sourceType == "youtube" && !track.offline()) {
                    YouTubeSource.resolve(track.sourceUri)
                }
            }
        }
    }
    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo): MediaSession? = session
    override fun onTaskRemoved(rootIntent: Intent?) {
        if (!player.playWhenReady || player.mediaItemCount == 0 || player.playbackState == Player.STATE_ENDED) stopSelf()
    }
    private fun save() {
        if (!::player.isInitialized || player.mediaItemCount == 0) return
        val ids = JSONArray()
        for (i in 0 until player.mediaItemCount) ids.put(player.getMediaItemAt(i).mediaId)
        val state = JSONObject().put("queue", ids).put("index", player.currentMediaItemIndex)
            .put("positionMs", player.currentPosition.coerceAtLeast(0)).put("shuffle", player.shuffleModeEnabled).put("repeat", player.repeatMode)
        val json = state.toString()
        if (json == lastSavedJson) return
        lastSavedJson = json
        app.preferences.edit().putString("state", json).apply()
    }
    private fun restore() {
        val text = app.preferences.getString("state", null) ?: return
        app.io.execute {
            runCatching {
                val state = JSONObject(text)
                val ids = state.getJSONArray("queue")
                val current = ids.optString(state.optInt("index", 0))
                val tracks = (0 until ids.length()).mapNotNull { app.db.library().track(ids.getString(it)) }
                handler.post {
                    if (player.mediaItemCount == 0 && tracks.isNotEmpty()) {
                        val index = tracks.indexOfFirst { it.id == current }.coerceAtLeast(0)
                        player.setMediaItems(tracks.map(::mediaItem), index, state.optLong("positionMs", 0).coerceAtLeast(0))
                        player.shuffleModeEnabled = state.optBoolean("shuffle", false)
                        player.repeatMode = state.optInt("repeat", 0).coerceIn(0, 2)
                        // Preparation and audio focus wait until the user presses Play.
                    }
                }
            }.onFailure { app.preferences.edit().remove("state").apply() }
        }
    }
    override fun onDestroy() {
        save(); handler.removeCallbacksAndMessages(null)
        session?.release(); player.release()
        super.onDestroy()
    }
    companion object {
        fun mediaItem(track: LibraryDatabase.Track): MediaItem = MediaItem.Builder()
            .setMediaId(track.id).setUri("miku://track/${track.id}")
            .setMediaMetadata(MediaMetadata.Builder().setTitle(track.title).setArtist(track.artist).build()).build()
    }
}
