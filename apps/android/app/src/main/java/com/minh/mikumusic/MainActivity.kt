package com.minh.mikumusic

import android.Manifest
import android.app.AlertDialog
import android.app.Dialog
import android.content.*
import android.content.res.ColorStateList
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.RippleDrawable
import android.os.*
import android.text.Editable
import android.text.TextWatcher
import android.view.*
import android.widget.*
import androidx.activity.ComponentActivity
import androidx.activity.addCallback
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.content.ContextCompat
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.credentials.exceptions.GetCredentialCancellationException
import androidx.credentials.exceptions.GetCredentialProviderConfigurationException
import androidx.credentials.exceptions.GetCredentialUnsupportedException
import androidx.credentials.exceptions.NoCredentialException
import androidx.lifecycle.lifecycleScope
import androidx.media3.common.*
import androidx.media3.common.util.UnstableApi
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import androidx.recyclerview.widget.DiffUtil
import androidx.recyclerview.widget.LinearLayoutManager
import androidx.recyclerview.widget.ListAdapter
import androidx.recyclerview.widget.RecyclerView
import com.google.common.util.concurrent.ListenableFuture
import java.io.File
import java.util.Locale
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch

@UnstableApi
class MainActivity : ComponentActivity() {
    private val app get() = application as MusicApp
    private val handler = Handler(Looper.getMainLooper())
    private var controller: MediaController? = null
    private var controllerFuture: ListenableFuture<MediaController>? = null
    private var tracks = emptyList<LibraryDatabase.Track>()
    private var trackMap = emptyMap<String, LibraryDatabase.Track>()
    private var offlineCount = 0
    private var playlists = emptyList<LibraryDatabase.Playlist>()
    private var members = emptyMap<String, List<String>>()
    private var visible = emptyList<LibraryDatabase.Track>()
    private var viewKey = "all"
    private var page = "library"
    private var busy = false
    private var dragging = false
    private var generation = 0
    private var replaceId: String? = null
    private var backupWithMedia = false
    private var receivedLink: String? = null
    private lateinit var status: TextView
    private lateinit var count: TextView
    private lateinit var title: TextView
    private lateinit var artist: TextView
    private lateinit var search: EditText
    private lateinit var play: ImageButton
    private lateinit var miniProgress: ProgressBar
    private lateinit var libraryPage: LinearLayout
    private lateinit var playlistPage: ScrollView
    private lateinit var settingsPage: ScrollView
    private lateinit var playlistCards: LinearLayout
    private lateinit var emptyState: ScrollView
    private lateinit var emptyTitle: TextView
    private lateinit var emptyHint: TextView
    private lateinit var sectionTitle: TextView
    private lateinit var playlistOptions: ImageButton
    private lateinit var allChip: TextView
    private lateinit var offlineChip: TextView
    private lateinit var accountButton: ImageButton
    private lateinit var accountTitle: TextView
    private lateinit var accountDetail: TextView
    private lateinit var accountHint: TextView
    private lateinit var accountAction: Button
    private var accountDialog: AlertDialog? = null
    private var accountBusy = false
    private val navigation = mutableMapOf<String, LinearLayout>()
    private var playerDialog: Dialog? = null
    private var expandedPlayer: PlayerViews? = null
    private var heroBanner: View? = null
    private var miniPlayer: View? = null
    private var bottomNavigation: View? = null
    private var keyboardVisible = false
    private var lastTitle: CharSequence = ""
    private var lastArtist: CharSequence = ""
    private var lastProgress = -1
    private var lastTimeText = ""
    private var lastShuffle: Boolean? = null
    private var lastRepeat: Int? = null
    private var tickerRunning = false
    private class PlayerViews(val title: TextView, val artist: TextView, val time: TextView,
        val seek: SeekBar, val play: ImageButton, val shuffle: ImageButton, val repeat: ImageButton)
    private lateinit var adapter: TracksAdapter
    private val playerListener = object : Player.Listener {
        override fun onEvents(player: Player, events: Player.Events) {
            renderPlayer()
            syncTicker(player.isPlaying)
            if (viewKey == "queue" && (events.contains(Player.EVENT_TIMELINE_CHANGED) || events.contains(Player.EVENT_MEDIA_ITEM_TRANSITION))) filter()
        }
    }
    private val changed = object : BroadcastReceiver() {
        override fun onReceive(context: Context?, intent: Intent?) {
            intent?.getStringExtra("message")?.let { status.text = it }
            val progress = app.preferences.getString("downloadStatus", null)
            if (progress != null && intent?.getStringExtra("message") == null) status.text = "Đang tải: $progress"
            else refresh()
        }
    }
    private val ticker = object : Runnable {
        override fun run() {
            if (controller?.isPlaying == true) {
                renderPlayer()
                handler.postDelayed(this, 500)
            } else {
                tickerRunning = false
            }
        }
    }
    private fun syncTicker(isPlaying: Boolean) {
        if (isPlaying && !tickerRunning) {
            tickerRunning = true
            handler.postDelayed(ticker, 500)
        } else if (!isPlaying && tickerRunning) {
            handler.removeCallbacks(ticker)
            tickerRunning = false
        }
    }
    private val notifications = registerForActivityResult(ActivityResultContracts.RequestPermission()) { }
    private val chooseAudio = registerForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
        if (uris.isNotEmpty()) work("Đang nhập ${uris.size} tệp…") {
            var ok = 0; val errors = mutableListOf<String>()
            for (uri in uris) runCatching { app.importAudio(uri) }.onSuccess { ok++ }.onFailure { errors.add(it.message ?: "Lỗi tệp") }
            "Đã nhập $ok bài" + if (errors.isEmpty()) "" else "; ${errors.joinToString("; ")}"
        }
    }
    private val chooseReplacement = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        val id = replaceId; replaceId = null
        if (uri != null && id != null) work("Đang nhập lại tệp…") { app.importAudio(uri, id); "Đã khôi phục tệp cho bài hát" }
    }
    private val exportBackup = registerForActivityResult(ActivityResultContracts.CreateDocument("application/zip")) { uri ->
        if (uri != null) work("Đang xuất sao lưu…") { BackupManager(app).export(uri, backupWithMedia); "Đã xuất bản sao lưu" }
    }
    private val importBackup = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) confirm("Gộp bản sao lưu vào thư viện? Playlist có cùng ID sẽ được cập nhật theo bản sao lưu.") {
            work("Đang khôi phục thư viện…") { "Đã khôi phục ${BackupManager(app).import(uri)} bài hát" }
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        viewKey = savedInstanceState?.getString("view") ?: "all"
        page = savedInstanceState?.getString("page") ?: "library"
        buildUi()
        savedInstanceState?.getString("query")?.let { search.setText(it) }
        if (Build.VERSION.SDK_INT >= 33) notifications.launch(Manifest.permission.POST_NOTIFICATIONS)
        handleShare(intent)
        onBackPressedDispatcher.addCallback(this) {
            when {
                page != "library" -> navigate("library")
                search.text.isNotEmpty() -> search.setText("")
                viewKey != "all" -> { viewKey = "all"; filter() }
                else -> { isEnabled = false; onBackPressedDispatcher.onBackPressed(); isEnabled = true }
            }
        }
    }
    override fun onSaveInstanceState(outState: Bundle) {
        outState.putString("view", viewKey); outState.putString("query", search.text.toString())
        outState.putString("page", page)
        super.onSaveInstanceState(outState)
    }
    override fun onNewIntent(intent: Intent) { super.onNewIntent(intent); setIntent(intent); handleShare(intent) }
    private fun handleShare(intent: Intent?) {
        if (intent?.action == Intent.ACTION_SEND) {
            val text = intent.getStringExtra(Intent.EXTRA_TEXT).orEmpty()
            val link = Regex("https?://[^\\s]+").find(text)?.value ?: text
            if (link.isNotBlank() && link != receivedLink) { receivedLink = link; handler.post { addYouTube(link) } }
            intent.action = null
        }
    }
    override fun onStart() {
        super.onStart()
        ContextCompat.registerReceiver(this, changed, IntentFilter(MusicApp.ACTION_CHANGED), ContextCompat.RECEIVER_NOT_EXPORTED)
        val future = MediaController.Builder(this, SessionToken(this, ComponentName(this, PlaybackService::class.java))).buildAsync()
        controllerFuture = future
        future.addListener({
            if (controllerFuture === future && !future.isCancelled) runCatching { future.get() }.onSuccess {
                controller = it; it.addListener(playerListener); renderPlayer(); syncTicker(it.isPlaying); if (viewKey == "queue") filter()
            }.onFailure { status.text = "Không kết nối được trình phát: ${it.message}" }
        }, ContextCompat.getMainExecutor(this))
        refresh()
    }
    override fun onStop() {
        playerDialog?.dismiss()
        tickerRunning = false
        handler.removeCallbacksAndMessages(null)
        unregisterReceiver(changed)
        controller?.removeListener(playerListener); controller = null
        controllerFuture?.let { MediaController.releaseFuture(it) }; controllerFuture = null
        super.onStop()
    }
    override fun onDestroy() {
        accountDialog?.dismiss()
        super.onDestroy()
    }
    private val ink = Color.rgb(237, 246, 255)
    private val muted = Color.rgb(142, 169, 201)
    private val mint = Color.rgb(86, 204, 242)
    private val pink = Color.rgb(124, 232, 224)
    private val base = Color.rgb(7, 17, 31)
    private val surface = Color.rgb(14, 28, 48)
    private val raised = Color.rgb(22, 42, 69)
    private val borderLine = Color.rgb(33, 59, 94)
    private val rippleColor by lazy { ColorStateList.valueOf(Color.argb(40, 86, 204, 242)) }
    private val inkTint by lazy { ColorStateList.valueOf(ink) }
    private val mintTint by lazy { ColorStateList.valueOf(mint) }
    private val mutedTint by lazy { ColorStateList.valueOf(muted) }
    private val pinkTint by lazy { ColorStateList.valueOf(pink) }
    private fun dp(value: Int) = (resources.displayMetrics.density * value).toInt()
    private fun text(value: String, size: Float = 14f, color: Int = ink) = TextView(this).apply {
        text = value; textSize = size; setTextColor(color); includeFontPadding = false
    }
    private fun rounded(color: Int, radius: Int = 16, border: Int? = null) = GradientDrawable().apply {
        setColor(color); cornerRadius = dp(radius).toFloat(); border?.let { setStroke(dp(1), it) }
    }
    private fun ripple(color: Int = Color.TRANSPARENT, radius: Int = 14) = RippleDrawable(
        ColorStateList.valueOf(Color.argb(32, 255, 255, 255)), rounded(color, radius), rounded(Color.WHITE, radius))
    private fun button(value: String, action: () -> Unit) = Button(this).apply {
        text = value; isAllCaps = false; textSize = 13f; minWidth = 0; minimumHeight = dp(48)
        setTextColor(ink); background = ripple(raised, 24)
        setPadding(dp(16), 0, dp(16), 0); setOnClickListener { action() }
    }
    private fun iconButton(icon: Int, label: String, accent: Boolean = false, action: () -> Unit) = ImageButton(this).apply {
        setImageResource(icon); contentDescription = label; tooltipTextCompat(label)
        scaleType = ImageView.ScaleType.CENTER_INSIDE
        imageTintList = ColorStateList.valueOf(if (accent) base else ink)
        background = ripple(if (accent) mint else Color.TRANSPARENT, 24)
        setPadding(dp(13), dp(13), dp(13), dp(13)); minimumWidth = dp(48); minimumHeight = dp(48)
        setOnClickListener { action() }
    }
    private fun View.tooltipTextCompat(value: String) { if (Build.VERSION.SDK_INT >= 26) tooltipText = value }
    private fun image(icon: Int) = ImageView(this).apply { setImageResource(icon); scaleType = ImageView.ScaleType.FIT_CENTER; importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO }
    private fun LinearLayout.gap(size: Int) = addView(View(this@MainActivity), LinearLayout.LayoutParams(dp(size), dp(size)))
    private fun row() = LinearLayout(this).apply { gravity = Gravity.CENTER_VERTICAL }
    private fun column() = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
    private fun inset(width: Int = -1, height: Int = -2, horizontal: Int = 16, vertical: Int = 0) = LinearLayout.LayoutParams(
        if (width > 0) dp(width) else width, if (height > 0) dp(height) else height).apply {
        setMargins(dp(horizontal), dp(vertical), dp(horizontal), dp(vertical))
    }
    private fun singleLine(view: TextView) { view.maxLines = 1; view.ellipsize = android.text.TextUtils.TruncateAt.END }
    private fun compactScreen() = resources.configuration.screenHeightDp < 700 || resources.configuration.fontScale > 1.2f
    private fun updateHeroVisibility() {
        heroBanner?.visibility = if (keyboardVisible || compactScreen() || viewKey != "all" || search.text.isNotBlank()) View.GONE else View.VISIBLE
    }
    private fun buildUi() {
        val root = column().apply { setBackgroundColor(base) }
        ViewCompat.setOnApplyWindowInsetsListener(root) { v, insets ->
            val bars = insets.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.ime())
            val keyboard = insets.isVisible(WindowInsetsCompat.Type.ime())
            keyboardVisible = keyboard
            updateHeroVisibility()
            miniPlayer?.visibility = if (keyboard) View.GONE else View.VISIBLE
            bottomNavigation?.visibility = if (keyboard) View.GONE else View.VISIBLE
            v.setPadding(bars.left, bars.top, bars.right, bars.bottom); insets
        }
        val header = row().apply { setPadding(dp(16), dp(8), dp(12), dp(8)) }
        header.addView(image(R.drawable.brand_logo), LinearLayout.LayoutParams(dp(40), dp(40)))
        header.gap(10)
        val branding = column()
        branding.addView(text("Miku Music", 20f).apply { setTypeface(typeface, Typeface.BOLD) })
        header.addView(branding, LinearLayout.LayoutParams(0, -2, 1f))
        accountButton = iconButton(R.drawable.ic_account, "Tài khoản") { showAccount() }
        header.addView(accountButton, LinearLayout.LayoutParams(dp(48), dp(48)))
        header.addView(iconButton(R.drawable.ic_add, "Thêm nhạc") { addMusic() }, LinearLayout.LayoutParams(dp(48), dp(48)))
        root.addView(header)
        val content = FrameLayout(this)
        libraryPage = column()
        val heroBg = GradientDrawable(
            GradientDrawable.Orientation.TL_BR,
            intArrayOf(Color.rgb(7, 17, 31), Color.rgb(15, 37, 66), Color.rgb(22, 54, 92))
        ).apply {
            cornerRadius = dp(16).toFloat()
            setStroke(dp(1), Color.rgb(36, 68, 107))
        }
        val hero = FrameLayout(this).apply { background = heroBg; clipToOutline = true }
        hero.visibility = if (compactScreen()) View.GONE else View.VISIBLE
        heroBanner = hero
        val heroArt = image(R.drawable.miku_art).apply { scaleType = ImageView.ScaleType.CENTER_CROP }
        hero.addView(heroArt, FrameLayout.LayoutParams(dp(190), -1, Gravity.END or Gravity.BOTTOM))
        val heroCopy = column().apply { setPadding(dp(18), 0, dp(145), 0) }
        heroCopy.addView(text("MIKU MUSIC", 10f, mint).apply { setTypeface(typeface, Typeface.BOLD); letterSpacing = .14f; setPadding(0, 0, 0, dp(6)) })
        heroCopy.addView(text("Nhịp điệu\ncủa riêng bạn.", 23f).apply { setTypeface(typeface, Typeface.BOLD) })
        val accentBar = row().apply { setPadding(0, dp(10), 0, 0) }
        accentBar.addView(View(this).apply { background = rounded(mint, 2) }, LinearLayout.LayoutParams(dp(34), dp(3)))
        accentBar.gap(6)
        accentBar.addView(View(this).apply { background = rounded(pink, 2) }, LinearLayout.LayoutParams(dp(12), dp(3)))
        heroCopy.addView(accentBar)
        hero.addView(heroCopy, FrameLayout.LayoutParams(-1, -2, Gravity.CENTER_VERTICAL))
        libraryPage.addView(hero, inset(height = 142, vertical = 6))
        val searchRow = row().apply { background = rounded(raised, 28); setPadding(dp(16), 0, dp(8), 0) }
        searchRow.addView(image(R.drawable.ic_search).apply { imageTintList = ColorStateList.valueOf(muted) }, LinearLayout.LayoutParams(dp(20), dp(20)))
        search = EditText(this).apply {
            hint = "Tìm bài hát, nghệ sĩ…"; isSingleLine = true; textSize = 14f
            setTextColor(ink); setHintTextColor(muted); background = null; setPadding(dp(10), 0, dp(8), 0)
            contentDescription = "Tìm trong thư viện"; imeOptions = android.view.inputmethod.EditorInfo.IME_ACTION_SEARCH
        }
        search.addTextChangedListener(object : TextWatcher {
            override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) {}
            override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) { filter() }
            override fun afterTextChanged(s: Editable?) {}
        })
        searchRow.addView(search, LinearLayout.LayoutParams(0, dp(48), 1f)); libraryPage.addView(searchRow, inset(vertical = 6))
        val filters = row()
        allChip = chip("Tất cả") { viewKey = "all"; filter() }
        offlineChip = chip("Offline") { viewKey = "offline"; filter() }
        filters.addView(allChip); filters.gap(8); filters.addView(offlineChip)
        filters.addView(View(this), LinearLayout.LayoutParams(0, 1, 1f))
        filters.addView(iconButton(R.drawable.ic_queue, "Hàng đợi") { viewKey = "queue"; filter() }, LinearLayout.LayoutParams(dp(48), dp(48)))
        libraryPage.addView(filters, inset())
        val section = row()
        val sectionLabels = column()
        sectionTitle = text("Nhạc của bạn", 19f).apply { setTypeface(typeface, Typeface.BOLD) }
        count = text("", 11f, muted).apply { setPadding(0, dp(5), 0, dp(5)) }
        sectionLabels.addView(sectionTitle); sectionLabels.addView(count)
        section.addView(sectionLabels, LinearLayout.LayoutParams(0, -2, 1f))
        playlistOptions = iconButton(R.drawable.ic_more, "Quản lý playlist") { settings(section) }
        section.addView(playlistOptions, LinearLayout.LayoutParams(dp(48), dp(48)))
        libraryPage.addView(section, inset(vertical = 2))
        val listArea = FrameLayout(this)
        adapter = TracksAdapter({ playTracks(it) }, { track, anchor -> trackMenu(track, anchor) })
        val list = RecyclerView(this).apply {
            layoutManager = LinearLayoutManager(this@MainActivity); adapter = this@MainActivity.adapter
            itemAnimator = null; setHasFixedSize(true); clipToPadding = false; setPadding(dp(8), dp(4), dp(8), dp(8))
        }
        listArea.addView(list, FrameLayout.LayoutParams(-1, -1))
        val emptyBody = column().apply { gravity = Gravity.CENTER; setPadding(dp(24), dp(12), dp(24), dp(12)); isClickable = false }
        emptyBody.addView(image(R.drawable.ic_headphones).apply { imageTintList = ColorStateList.valueOf(muted) }, LinearLayout.LayoutParams(dp(36), dp(36)))
        emptyTitle = text("Thế giới của bạn còn yên ắng", 16f).apply { gravity = Gravity.CENTER; setTypeface(typeface, Typeface.BOLD); setPadding(0, dp(12), 0, dp(7)) }
        emptyHint = text("Thêm tệp nhạc hoặc link YouTube\nđể bắt đầu nghe nhạc.", 12f, muted).apply { gravity = Gravity.CENTER }
        emptyBody.addView(emptyTitle); emptyBody.addView(emptyHint)
        emptyBody.addView(button("Thêm nhạc của bạn") { addMusic() }.apply { setTextColor(base); background = ripple(mint, 24) }, inset(width = -2, horizontal = 0, vertical = 16))
        emptyState = ScrollView(this).apply { isFillViewport = true; addView(emptyBody) }
        listArea.addView(emptyState, FrameLayout.LayoutParams(-1, -1))
        libraryPage.addView(listArea, LinearLayout.LayoutParams(-1, 0, 1f))
        content.addView(libraryPage, FrameLayout.LayoutParams(-1, -1))
        playlistCards = column().apply { setPadding(dp(16), dp(8), dp(16), dp(16)) }
        playlistPage = ScrollView(this).apply { isFillViewport = true; addView(playlistCards) }
        content.addView(playlistPage, FrameLayout.LayoutParams(-1, -1))
        settingsPage = buildSettings()
        content.addView(settingsPage, FrameLayout.LayoutParams(-1, -1))
        root.addView(content, LinearLayout.LayoutParams(-1, 0, 1f))
        status = text("", 11f, muted).apply {
            setPadding(dp(18), dp(4), dp(18), dp(6)); maxLines = 2; ellipsize = android.text.TextUtils.TruncateAt.END
            accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
        }
        root.addView(status)
        val mini = column().apply { background = rounded(raised, 10); setPadding(dp(8), dp(5), dp(8), dp(5)) }
        miniPlayer = mini
        val miniRow = row().apply { setOnClickListener { showPlayer() }; contentDescription = "Mở trình phát"; isFocusable = true; background = ripple() }
        miniRow.addView(image(R.drawable.miku_cover).apply { scaleType = ImageView.ScaleType.CENTER_CROP; background = rounded(surface, 8); clipToOutline = true }, LinearLayout.LayoutParams(dp(42), dp(42)))
        miniRow.gap(10)
        val now = column()
        title = text("Chưa chọn bài hát", 13f).apply { singleLine(this); setTypeface(typeface, Typeface.BOLD) }
        artist = text("Chạm để mở trình phát", 11f, muted).apply { singleLine(this); setPadding(0, dp(4), 0, 0) }
        now.addView(title); now.addView(artist); miniRow.addView(now, LinearLayout.LayoutParams(0, -2, 1f))
        play = iconButton(R.drawable.ic_play, "Phát", true) { togglePlayback() }
        miniRow.addView(play, LinearLayout.LayoutParams(dp(48), dp(48)))
        miniRow.addView(iconButton(R.drawable.ic_next, "Bài tiếp theo") { controller?.seekToNextMediaItem() }, LinearLayout.LayoutParams(dp(48), dp(48)))
        mini.addView(miniRow)
        miniProgress = ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal).apply {
            max = 1000; progressTintList = ColorStateList.valueOf(mint); progressBackgroundTintList = ColorStateList.valueOf(raised)
            importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
        }
        mini.addView(miniProgress, LinearLayout.LayoutParams(-1, dp(2)).apply { topMargin = dp(4) })
        root.addView(mini, inset(horizontal = 12, vertical = 2))
        val nav = row().apply { setPadding(dp(12), dp(4), dp(12), dp(3)) }
        bottomNavigation = nav
        for ((key, label, icon) in listOf(Triple("library", "Thư viện", R.drawable.ic_library), Triple("playlists", "Playlist", R.drawable.ic_playlist), Triple("settings", "Cài đặt", R.drawable.ic_settings))) {
            val item = column().apply { gravity = Gravity.CENTER; minimumHeight = dp(64); setPadding(0, dp(5), 0, dp(5)); isFocusable = true; contentDescription = label; setOnClickListener { navigate(key) } }
            item.addView(image(icon).apply { setPadding(dp(20), dp(4), dp(20), dp(4)) }, LinearLayout.LayoutParams(dp(64), dp(28)))
            item.addView(text(label, 11f).apply { gravity = Gravity.CENTER; setPadding(0, dp(5), 0, 0) })
            navigation[key] = item; nav.addView(item, LinearLayout.LayoutParams(0, -2, 1f))
        }
        root.addView(nav); setContentView(root); navigate(page); updatePlaylistCards(); filter(); updateAccountUi()
    }
    private fun chip(label: String, action: () -> Unit) = text(label, 12f).apply {
        gravity = Gravity.CENTER; minHeight = dp(48); setPadding(dp(18), 0, dp(18), 0)
        isFocusable = true; contentDescription = label; setOnClickListener { action() }
    }
    private fun navigate(destination: String) {
        page = destination.takeIf { it in navigation } ?: "library"
        libraryPage.visibility = if (page == "library") View.VISIBLE else View.GONE
        playlistPage.visibility = if (page == "playlists") View.VISIBLE else View.GONE
        settingsPage.visibility = if (page == "settings") View.VISIBLE else View.GONE
        navigation.forEach { (key, item) ->
            val selected = key == page; item.background = ripple()
            item.isSelected = selected
            (item.getChildAt(0) as ImageView).apply {
                imageTintList = ColorStateList.valueOf(if (selected) mint else muted)
                background = rounded(if (selected) raised else Color.TRANSPARENT, 16)
            }
            (item.getChildAt(1) as TextView).setTextColor(if (selected) mint else muted)
        }
    }
    private fun addMusic() {
        if (busy) { status.text = "Đang xử lý thao tác trước…"; return }
        AlertDialog.Builder(this).setTitle("Thêm nhạc")
            .setItems(arrayOf("Nhập tệp nhạc", "Thêm link YouTube", "Tạo playlist")) { _, which ->
                when (which) { 0 -> chooseAudio.launch(arrayOf("audio/*")); 1 -> addYouTube(); 2 -> editPlaylist() }
            }.setNegativeButton("Đóng", null).show()
    }
    private fun buildSettings(): ScrollView {
        val body = column().apply { setPadding(dp(16), dp(12), dp(16), dp(16)) }
        body.addView(text("Cài đặt", 28f).apply { setTypeface(typeface, Typeface.BOLD) })
        body.addView(text("Nhạc của bạn. Luôn trong tay bạn.", 12f, muted).apply { setPadding(0, dp(8), 0, dp(24)) })
        body.addView(accountSettings(), LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(24) })
        body.addView(text("SAO LƯU & CHUYỂN MÁY", 10f, muted).apply { letterSpacing = .1f; setPadding(0, 0, 0, dp(10)) })
        for ((label, detail, id) in listOf(Triple("Xuất danh sách", "Sao lưu bài hát, liên kết và playlist", 3), Triple("Xuất kèm nhạc", "Chuyển cả các tệp đang có trên máy", 4), Triple("Nhập bản sao lưu", "Gộp một thư viện Miku Music khác", 5))) {
            body.addView(settingCard(if (id == 5) R.drawable.ic_download else R.drawable.ic_upload, label, detail) { settingAction(id) }, LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(8) })
        }
        body.addView(text("THƯ VIỆN & TẢI XUỐNG", 10f, muted).apply { letterSpacing = .1f; setPadding(0, dp(18), 0, dp(10)) })
        body.addView(settingCard(R.drawable.ic_folder, "Dung lượng thư viện", "Xem dung lượng nhạc trên thiết bị") { settingAction(6) })
        body.gap(8)
        body.addView(settingCard(R.drawable.ic_close, "Hủy tải đang chạy", "Giữ lại các bài đã tải xong") { settingAction(7) })
        val about = row().apply { setPadding(dp(8), dp(30), dp(8), dp(10)); gravity = Gravity.CENTER }
        about.addView(image(R.drawable.brand_logo), LinearLayout.LayoutParams(dp(34), dp(34))); about.gap(10)
        about.addView(text("Miku Music ${BuildConfig.VERSION_NAME}\nRiêng tư · Nhẹ · Luôn có nhạc", 11f, muted)); body.addView(about)
        return ScrollView(this).apply { addView(body); isFillViewport = true }
    }
    private fun settingCard(icon: Int, label: String, detail: String, action: () -> Unit): View {
        val card = row().apply { background = ripple(surface); setPadding(dp(14), dp(14), dp(12), dp(14)); minimumHeight = dp(76); isFocusable = true; setOnClickListener { action() }; contentDescription = "$label. $detail" }
        card.addView(image(icon).apply { imageTintList = ColorStateList.valueOf(mint) }, LinearLayout.LayoutParams(dp(24), dp(24))); card.gap(14)
        val copy = column(); copy.addView(text(label, 14f)); copy.addView(text(detail, 11f, muted).apply { setPadding(0, dp(5), 0, 0) })
        card.addView(copy, LinearLayout.LayoutParams(0, -2, 1f)); card.gap(8)
        card.addView(image(R.drawable.ic_chevron_right).apply { imageTintList = ColorStateList.valueOf(muted) }, LinearLayout.LayoutParams(dp(18), dp(18)))
        return card
    }
    private fun googleButton(action: () -> Unit) = button("Đăng nhập bằng Google", action).apply {
        textSize = 14f; setTextColor(Color.rgb(31, 31, 31)); background = ripple(Color.WHITE, 24)
        setCompoundDrawablesRelativeWithIntrinsicBounds(R.drawable.ic_google, 0, 0, 0)
        compoundDrawablePadding = dp(12)
    }
    private fun accountSettings(): View {
        val card = column().apply { background = rounded(surface, 14); setPadding(dp(16), dp(17), dp(16), dp(17)) }
        val heading = row()
        heading.addView(image(R.drawable.ic_account), LinearLayout.LayoutParams(dp(34), dp(34)))
        heading.gap(12)
        val copy = column()
        accountTitle = text("Tài khoản của bạn", 16f).apply { setTypeface(typeface, Typeface.BOLD) }
        accountDetail = text("Đang nghe ở chế độ khách", 12f, muted).apply { setPadding(0, dp(6), 0, 0); maxLines = 2 }
        copy.addView(accountTitle); copy.addView(accountDetail)
        heading.addView(copy, LinearLayout.LayoutParams(0, -2, 1f)); card.addView(heading)
        accountHint = text("", 12f, muted).apply { setPadding(0, dp(15), 0, dp(15)); setLineSpacing(dp(3).toFloat(), 1f) }
        card.addView(accountHint)
        accountAction = googleButton { if (GoogleAccountSession.profile == null) signInGoogle() else signOutGoogle() }
        card.addView(accountAction, LinearLayout.LayoutParams(-1, -2))
        card.addView(button("Thiết lập Google (chủ ứng dụng)") { showGoogleSetup() }, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        return card
    }
    private fun updateAccountUi() {
        val profile = GoogleAccountSession.profile
        val configured = GoogleAccountSession.clientId(this).isNotEmpty()
        accountButton.apply {
            isEnabled = !accountBusy
            contentDescription = if (profile == null) "Tài khoản, chưa đăng nhập" else "Tài khoản: ${profile.name}"
            imageTintList = ColorStateList.valueOf(if (profile == null) ink else mint)
        }
        accountTitle.text = profile?.name ?: "Tài khoản của bạn"
        accountDetail.text = profile?.email?.ifBlank { "Hồ sơ Google · Phiên hiện tại" } ?: "Đang nghe ở chế độ khách"
        accountHint.text = if (profile != null) "Hồ sơ đang dùng trong phiên này. Nhạc và playlist vẫn ở trên thiết bị, chưa đồng bộ đám mây."
            else if (configured) "Đăng nhập Google để dùng hồ sơ cá nhân. Bạn vẫn có thể nghe offline mà không cần đăng nhập."
            else "Đăng nhập Google chưa được thiết lập cho bản cài này. Bạn vẫn có thể nhập nhạc và nghe offline."
        accountAction.apply {
            text = if (accountBusy) "Đang kết nối…" else if (profile == null) "Đăng nhập bằng Google" else "Đăng xuất"
            isEnabled = !accountBusy && (profile != null || configured)
            alpha = if (isEnabled) 1f else .5f
            setTextColor(if (profile == null) Color.rgb(31, 31, 31) else ink)
            background = ripple(if (profile == null) Color.WHITE else raised, 24)
            setCompoundDrawablesRelativeWithIntrinsicBounds(if (profile == null) R.drawable.ic_google else 0, 0, 0, 0)
        }
    }
    private fun showAccount() {
        if (accountBusy) return
        accountDialog?.dismiss()
        val profile = GoogleAccountSession.profile
        val configured = GoogleAccountSession.clientId(this).isNotEmpty()
        val body = column().apply { setPadding(dp(24), dp(8), dp(24), dp(8)) }
        if (profile != null) {
            body.addView(text(profile.name, 20f).apply { setTypeface(typeface, Typeface.BOLD) })
            body.addView(text(profile.email.ifBlank { "Hồ sơ Google · Phiên hiện tại" }, 13f, muted).apply { setPadding(0, dp(7), 0, dp(15)) })
            body.addView(text("Hồ sơ chỉ dùng trong phiên này. Thư viện và playlist vẫn nằm trên thiết bị này, chưa đồng bộ đám mây.", 13f, muted))
            body.addView(button("Đăng xuất") { accountDialog?.dismiss(); signOutGoogle() }, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(20) })
        } else {
            body.addView(text(if (configured) "Một góc âm nhạc mang tên bạn." else "Đăng nhập Google chưa được thiết lập cho bản cài này.", 16f).apply { setTypeface(typeface, Typeface.BOLD) })
            body.addView(text("Bạn vẫn có thể nhập nhạc, tạo playlist và nghe offline mà không cần tài khoản.", 13f, muted).apply { setPadding(0, dp(12), 0, dp(20)) })
            if (configured) body.addView(googleButton { accountDialog?.dismiss(); signInGoogle() }, LinearLayout.LayoutParams(-1, -2))
        }
        body.addView(button("Thiết lập Google (chủ ứng dụng)") { accountDialog?.dismiss(); showGoogleSetup() }, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) })
        val scroll = ScrollView(this).apply { addView(body) }
        accountDialog = AlertDialog.Builder(this).setTitle("Tài khoản Miku Music").setView(scroll).setNegativeButton("Đóng", null).show()
    }
    private fun signInGoogle() {
        if (accountBusy) return
        if (GoogleAccountSession.clientId(this).isEmpty()) { showAccount(); return }
        accountBusy = true; updateAccountUi()
        lifecycleScope.launch {
            try {
                val profile = GoogleAccountSession.signIn(this@MainActivity)
                status.text = "Xin chào, ${profile.name}. Thư viện vẫn lưu trên thiết bị này."
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: GetCredentialCancellationException) {
                status.text = "Đã hủy đăng nhập."
            } catch (_: GoogleServicesUnavailableException) {
                status.text = "Dịch vụ Google Play chưa sẵn sàng. Hãy cài hoặc cập nhật để đăng nhập; chế độ offline vẫn hoạt động."
            } catch (_: NoCredentialException) {
                status.text = "Chưa tìm thấy tài khoản Google. Hãy thêm tài khoản Google trên thiết bị rồi thử lại."
            } catch (_: GetCredentialProviderConfigurationException) {
                status.text = "Thiết bị cần Dịch vụ Google Play để đăng nhập. Chế độ offline vẫn hoạt động."
            } catch (_: GetCredentialUnsupportedException) {
                status.text = "Thiết bị chưa hỗ trợ đăng nhập Google. Chế độ offline vẫn hoạt động."
            } catch (_: Exception) {
                status.text = "Không thể đăng nhập Google. Kiểm tra mạng, Client ID và SHA-1 trong hướng dẫn thiết lập."
            } finally {
                accountBusy = false
                if (!isDestroyed) updateAccountUi()
            }
        }
    }
    private fun signOutGoogle() {
        if (accountBusy) return
        accountBusy = true; updateAccountUi()
        lifecycleScope.launch {
            try {
                GoogleAccountSession.signOut(this@MainActivity)
                status.text = "Đã đăng xuất. Nhạc và playlist được giữ nguyên."
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: Exception) {
                status.text = "Đã xóa hồ sơ khỏi phiên này. Thiết bị chưa thể đặt lại bộ chọn tài khoản Google."
            } finally {
                accountBusy = false
                if (!isDestroyed) updateAccountUi()
            }
        }
    }
    private fun showGoogleSetup() {
        if (accountBusy) return
        val body = column().apply { setPadding(dp(24), dp(8), dp(24), dp(8)) }
        body.addView(text("Dành cho chủ ứng dụng. Tạo Google OAuth client theo hướng dẫn, sau đó dán Web Client ID công khai vào đây. Không nhập client secret.", 13f, muted))
        val input = EditText(this).apply {
            hint = "123456…apps.googleusercontent.com"; textSize = 12f; isSingleLine = true
            inputType = android.text.InputType.TYPE_CLASS_TEXT or android.text.InputType.TYPE_TEXT_VARIATION_URI
            contentDescription = "Google Web Client ID công khai"; setSelectAllOnFocus(true)
            setText(GoogleAccountSession.clientId(this@MainActivity))
        }
        body.addView(input, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) })
        body.addView(text("Để trống để dùng cấu hình có sẵn trong bản cài. Đổi cấu hình sẽ xóa hồ sơ của phiên hiện tại.", 11f, muted).apply { setPadding(0, dp(8), 0, 0) })
        val scroll = ScrollView(this).apply { addView(body) }
        val dialog = AlertDialog.Builder(this).setTitle("Thiết lập Google").setView(scroll)
            .setNegativeButton("Hủy", null).setNeutralButton("Hướng dẫn") { _, _ -> openGoogleHelp() }
            .setPositiveButton("Lưu", null).create()
        accountDialog = dialog
        dialog.setOnShowListener {
            dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener {
                val value = input.text.toString()
                if (value.isNotBlank() && GoogleClientId.normalize(value) == null) input.error = "Dùng Web Client ID kết thúc bằng .apps.googleusercontent.com"
                else {
                    GoogleAccountSession.configure(this, value)
                    updateAccountUi(); dialog.dismiss()
                    status.text = if (GoogleAccountSession.clientId(this).isEmpty()) "Đã gỡ thiết lập Google. Chế độ offline vẫn hoạt động." else "Đã lưu thiết lập Google. Nhấn đăng nhập để kiểm tra."
                }
            }
        }
        dialog.show()
    }
    private fun openGoogleHelp() {
        val url = "https://github.com/MinQuan-kun/MyMusicApp/blob/main/docs/ANDROID_GOOGLE.md"
        runCatching { startActivity(Intent(Intent.ACTION_VIEW, android.net.Uri.parse(url))) }.onFailure {
            accountDialog = AlertDialog.Builder(this).setTitle("Hướng dẫn thiết lập Google").setMessage(url).setPositiveButton("Đóng", null).show()
        }
    }
    private fun updatePlaylistCards() {
        if (!::playlistCards.isInitialized) return
        playlistCards.removeAllViews()
        val heading = row()
        heading.addView(text("Playlist của bạn", 26f).apply { setTypeface(typeface, Typeface.BOLD) }, LinearLayout.LayoutParams(0, -2, 1f))
        heading.addView(iconButton(R.drawable.ic_add, "Tạo playlist", true) { if (!busy) editPlaylist() }, LinearLayout.LayoutParams(dp(48), dp(48)))
        playlistCards.addView(heading); playlistCards.addView(text("Một không gian cho mỗi tâm trạng.", 12f, muted).apply { setPadding(0, dp(8), 0, dp(20)) })
        if (playlists.isEmpty()) {
            val empty = column().apply { gravity = Gravity.CENTER; setPadding(dp(16), dp(28), dp(16), dp(24)) }
            empty.addView(image(R.drawable.miku_cover).apply { scaleType = ImageView.ScaleType.CENTER_CROP; background = rounded(surface, 16); clipToOutline = true }, LinearLayout.LayoutParams(dp(152), dp(152)))
            empty.addView(text("Bắt đầu một playlist mới", 18f).apply { setPadding(0, dp(16), 0, dp(8)); gravity = Gravity.CENTER; setTypeface(typeface, Typeface.BOLD) })
            empty.addView(text("Gom những bài hát bạn yêu vào một chỗ.", 12f, muted).apply { gravity = Gravity.CENTER })
            empty.addView(button("Tạo playlist") { if (!busy) editPlaylist() }, inset(width = -2, vertical = 18)); playlistCards.addView(empty)
        }
        playlists.forEach { playlist ->
            val card = settingCard(R.drawable.ic_playlist, playlist.name, "${members[playlist.id].orEmpty().size} bài hát") {
                viewKey = "p:${playlist.id}"; search.setText(""); navigate("library"); filter()
            }
            playlistCards.addView(card, LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(10) })
        }
    }
    private fun togglePlayback() {
        val player = controller ?: run { status.text = "Đang kết nối trình phát…"; return }
        if (player.isPlaying) player.pause() else {
            if (player.mediaItemCount == 0 && visible.isNotEmpty()) playTracks(visible.first())
            else if (player.mediaItemCount > 0) {
                if (player.playbackState == Player.STATE_ENDED) player.seekToDefaultPosition()
                player.prepare(); player.play()
            } else { playerDialog?.dismiss(); addMusic() }
        }
    }
    private fun previous() { controller?.let { if (it.currentPosition > 3000) it.seekTo(0) else it.seekToPreviousMediaItem() } }
    private fun cycleRepeat() { controller?.let { it.repeatMode = when (it.repeatMode) { Player.REPEAT_MODE_OFF -> Player.REPEAT_MODE_ALL; Player.REPEAT_MODE_ALL -> Player.REPEAT_MODE_ONE; else -> Player.REPEAT_MODE_OFF } } }
    private fun showPlayer() {
        if (playerDialog?.isShowing == true) return
        val dialog = Dialog(this, android.R.style.Theme_Material_NoActionBar)
        val scroll = ScrollView(this).apply { setBackgroundColor(base); isFillViewport = true }
        val body = column().apply { setPadding(dp(24), dp(14), dp(24), dp(24)) }
        val bar = row()
        bar.addView(text("ĐANG PHÁT", 11f, mint).apply { letterSpacing = .15f }, LinearLayout.LayoutParams(0, -2, 1f))
        bar.addView(iconButton(R.drawable.ic_close, "Đóng trình phát") { dialog.dismiss() }, LinearLayout.LayoutParams(dp(48), dp(48))); body.addView(bar)
        val artwork = FrameLayout(this).apply { background = rounded(surface, 16, borderLine); clipToOutline = true }
        artwork.addView(image(R.drawable.miku_cover).apply { scaleType = ImageView.ScaleType.CENTER_CROP }, FrameLayout.LayoutParams(-1, -1))
        val artSize = minOf(resources.configuration.screenWidthDp - 48, (resources.configuration.screenHeightDp * .4f).toInt()).coerceAtLeast(160)
        body.addView(artwork, LinearLayout.LayoutParams(dp(artSize), dp(artSize)).apply { gravity = Gravity.CENTER_HORIZONTAL; topMargin = dp(14); bottomMargin = dp(24) })
        val largeTitle = text("Chưa chọn bài hát", 24f).apply { setTypeface(typeface, Typeface.BOLD); maxLines = 2; ellipsize = android.text.TextUtils.TruncateAt.END }
        val largeArtist = text("Miku Music", 14f, muted).apply { setPadding(0, dp(8), 0, dp(14)); maxLines = 2 }
        body.addView(largeTitle); body.addView(largeArtist)
        val progress = SeekBar(this).apply { max = 1000; progressTintList = ColorStateList.valueOf(mint); thumbTintList = ColorStateList.valueOf(mint); contentDescription = "Vị trí phát"; minimumHeight = dp(48) }
        progress.setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
            override fun onProgressChanged(seekBar: SeekBar?, progress: Int, fromUser: Boolean) {}
            override fun onStartTrackingTouch(seekBar: SeekBar?) { dragging = true }
            override fun onStopTrackingTouch(seekBar: SeekBar?) { controller?.let { p -> val length = duration(p); if (length > 0) p.seekTo(length * progress.progress / 1000) }; dragging = false }
        })
        body.addView(progress, LinearLayout.LayoutParams(-1, dp(48)))
        val largeTime = text("0:00 / 0:00", 12f, muted).apply { gravity = Gravity.END }; body.addView(largeTime)
        val controls = row().apply { gravity = Gravity.CENTER; setPadding(0, dp(18), 0, dp(24)) }
        val shuffle = iconButton(R.drawable.ic_shuffle, "Trộn: tắt") { controller?.let { it.shuffleModeEnabled = !it.shuffleModeEnabled } }
        val repeat = iconButton(R.drawable.ic_repeat, "Lặp: tắt") { cycleRepeat() }
        val largePlay = iconButton(R.drawable.ic_play, "Phát", true) { togglePlayback() }.apply { scaleType = ImageView.ScaleType.FIT_CENTER; setPadding(dp(22), dp(22), dp(22), dp(22)); background = ripple(mint, 36) }
        controls.addView(shuffle, LinearLayout.LayoutParams(0, dp(48), 1f))
        controls.addView(iconButton(R.drawable.ic_previous, "Bài trước") { previous() }, LinearLayout.LayoutParams(0, dp(48), 1f))
        controls.addView(largePlay, LinearLayout.LayoutParams(dp(72), dp(72)))
        controls.addView(iconButton(R.drawable.ic_next, "Bài tiếp theo") { controller?.seekToNextMediaItem() }, LinearLayout.LayoutParams(0, dp(48), 1f))
        controls.addView(repeat, LinearLayout.LayoutParams(0, dp(48), 1f)); body.addView(controls)
        body.addView(button("Hàng đợi") { dialog.dismiss(); search.setText(""); viewKey = "queue"; navigate("library"); filter() })
        scroll.addView(body); dialog.setContentView(scroll)
        expandedPlayer = PlayerViews(largeTitle, largeArtist, largeTime, progress, largePlay, shuffle, repeat)
        playerDialog = dialog
        lastShuffle = null; lastRepeat = null; lastTimeText = ""; lastProgress = -1
        dialog.setOnDismissListener { expandedPlayer = null; playerDialog = null; dragging = false }
        dialog.show(); dialog.window?.setLayout(-1, -1)
        ViewCompat.setOnApplyWindowInsetsListener(scroll) { v, insets ->
            val bars = insets.getInsets(WindowInsetsCompat.Type.systemBars()); v.setPadding(bars.left, bars.top, bars.right, bars.bottom); insets
        }
        ViewCompat.requestApplyInsets(scroll); renderPlayer()
    }
    private fun refresh() {
        val request = ++generation
        app.io.execute {
            runCatching {
                val dao = app.db.library()
                val songs = dao.tracks()
                var cachedOffline = 0
                songs.forEach { if (it.computeOffline()) cachedOffline++ }
                val lists = dao.playlists()
                val byId = songs.associateBy { it.id }
                val ids = lists.associate { it.id to dao.playlistTrackIds(it.id) }
                listOf(songs, lists, ids, byId, cachedOffline)
            }.onSuccess { payload -> runOnUiThread {
                if (isDestroyed || request != generation) return@runOnUiThread
                @Suppress("UNCHECKED_CAST")
                tracks = payload[0] as List<LibraryDatabase.Track>
                @Suppress("UNCHECKED_CAST")
                playlists = payload[1] as List<LibraryDatabase.Playlist>
                @Suppress("UNCHECKED_CAST")
                members = payload[2] as Map<String, List<String>>
                @Suppress("UNCHECKED_CAST")
                trackMap = payload[3] as Map<String, LibraryDatabase.Track>
                offlineCount = payload[4] as Int
                if (viewKey.startsWith("p:") && playlists.none { "p:${it.id}" == viewKey }) viewKey = "all"
                updatePlaylistCards(); filter()
            } }.onFailure { e -> runOnUiThread { if (!isDestroyed) status.text = "Không đọc được thư viện: ${e.message}" } }
        }
    }
    private fun filter() {
        if (!::adapter.isInitialized) return
        val source = when {
            viewKey == "offline" -> tracks.filter { it.offlineCached }
            viewKey == "queue" -> controller?.let { p -> (0 until p.mediaItemCount).mapNotNull { trackMap[p.getMediaItemAt(it).mediaId] } } ?: emptyList()
            viewKey.startsWith("p:") -> members[viewKey.removePrefix("p:")].orEmpty().mapNotNull { trackMap[it] }
            else -> tracks
        }
        val query = search.text.toString().trim().lowercase(Locale.ROOT)
        updateHeroVisibility()
        visible = source.filter { query.isEmpty() || it.title.lowercase(Locale.ROOT).contains(query) || it.artist.lowercase(Locale.ROOT).contains(query) }
        adapter.submitList(visible.toList())
        sectionTitle.text = when {
            viewKey == "offline" -> "Sẵn sàng offline"
            viewKey == "queue" -> "Hàng đợi"
            viewKey.startsWith("p:") -> playlists.firstOrNull { "p:${it.id}" == viewKey }?.name ?: "Playlist"
            else -> "Nhạc của bạn"
        }
        count.text = "${visible.size} bài hiển thị · $offlineCount bài offline"
        playlistOptions.visibility = if (viewKey.startsWith("p:")) View.VISIBLE else View.GONE
        listOf(allChip to (viewKey == "all"), offlineChip to (viewKey == "offline")).forEach { (chip, selected) ->
            chip.background = ripple(if (selected) mint else surface, 24)
            chip.setTextColor(if (selected) base else muted); chip.isSelected = selected
        }
        emptyState.visibility = if (visible.isEmpty()) View.VISIBLE else View.GONE
        emptyTitle.text = if (query.isNotEmpty()) "Chưa tìm thấy giai điệu này" else when (viewKey) {
            "offline" -> "Chưa có nhạc offline"
            "queue" -> "Hàng đợi đang trống"
            "all" -> "Thế giới của bạn còn yên ắng"
            else -> "Playlist chờ những giai điệu đầu tiên"
        }
        emptyHint.text = if (query.isNotEmpty()) "Thử tên bài hát hoặc nghệ sĩ khác." else when (viewKey) {
            "offline" -> "Nhập tệp hoặc tải bài từ menu bài hát."
            "queue" -> "Chọn một bài hát để bắt đầu nghe."
            "all" -> "Thêm tệp nhạc hoặc link YouTube\nđể bắt đầu nghe nhạc."
            else -> "Thêm bài qua menu ba chấm trong thư viện."
        }
    }
    private fun playTracks(track: LibraryDatabase.Track) {
        val player = controller ?: run { status.text = "Đang kết nối trình phát…"; return }
        val index = visible.indexOfFirst { it.id == track.id }; if (index < 0) return
        player.setMediaItems(visible.map(PlaybackService::mediaItem), index, 0); player.prepare(); player.play()
    }
    private fun duration(player: Player): Long = player.duration.takeIf { it > 0 }
        ?: tracks.firstOrNull { it.id == player.currentMediaItem?.mediaId }?.durationMs ?: 0
    private fun renderPlayer() {
        val player = controller ?: return
        val nextTitle = player.currentMediaItem?.mediaMetadata?.title ?: "Chưa chọn bài hát"
        val nextArtist = if (player.playbackState == Player.STATE_BUFFERING) "Đang lấy nguồn…" else player.currentMediaItem?.mediaMetadata?.artist ?: "Miku Music"
        if (nextTitle != lastTitle) { title.text = nextTitle; lastTitle = nextTitle }
        if (nextArtist != lastArtist) { artist.text = nextArtist; lastArtist = nextArtist }
        val length = duration(player); val position = player.currentPosition.coerceAtLeast(0)
        val progress = if (length > 0) (position * 1000 / length).toInt().coerceIn(0, 1000) else 0
        if (progress != lastProgress) { miniProgress.progress = progress; lastProgress = progress }
        val playIcon = if (player.isPlaying) R.drawable.ic_pause else R.drawable.ic_play
        val playLabel = if (player.isPlaying) "Tạm dừng" else "Phát"
        updateIcon(play, playIcon, playLabel)
        expandedPlayer?.let { expanded ->
            if (expanded.title.text != nextTitle) expanded.title.text = nextTitle
            if (expanded.artist.text != nextArtist) expanded.artist.text = nextArtist
            val timeText = "${formatTime(position)} / ${formatTime(length)}"
            if (timeText != lastTimeText) { expanded.time.text = timeText; lastTimeText = timeText }
            if (!dragging && expanded.seek.progress != progress) expanded.seek.progress = progress
            expanded.seek.isEnabled = length > 0
            if (lastShuffle != player.shuffleModeEnabled) {
                lastShuffle = player.shuffleModeEnabled
                expanded.shuffle.imageTintList = if (player.shuffleModeEnabled) mintTint else mutedTint
                expanded.shuffle.contentDescription = if (player.shuffleModeEnabled) "Trộn: bật" else "Trộn: tắt"
            }
            if (lastRepeat != player.repeatMode) {
                lastRepeat = player.repeatMode
                expanded.repeat.imageTintList = if (player.repeatMode != Player.REPEAT_MODE_OFF) mintTint else mutedTint
                updateIcon(expanded.repeat, if (player.repeatMode == Player.REPEAT_MODE_ONE) R.drawable.ic_repeat_one else R.drawable.ic_repeat,
                    when (player.repeatMode) { Player.REPEAT_MODE_ONE -> "Lặp một bài"; Player.REPEAT_MODE_ALL -> "Lặp tất cả"; else -> "Lặp: tắt" })
            }
            updateIcon(expanded.play, playIcon, playLabel)
        }
        adapter.current(player.currentMediaItem?.mediaId)
    }
    private fun updateIcon(button: ImageButton, icon: Int, label: String) {
        if (button.tag != icon) { button.setImageResource(icon); button.tag = icon }
        button.contentDescription = label; button.tooltipTextCompat(label)
    }
    private fun addYouTube(initial: String = "") {
        val input = EditText(this).apply { hint = "https://youtu.be/…"; setText(initial); isSingleLine = true; inputType = android.text.InputType.TYPE_CLASS_TEXT or android.text.InputType.TYPE_TEXT_VARIATION_URI }
        AlertDialog.Builder(this).setTitle("Thêm từ YouTube").setView(input).setNegativeButton("Hủy", null).setPositiveButton("Thêm") { _, _ ->
            val submitted = input.text.toString()
            work("Đang lấy thông tin YouTube…") {
                val url = YouTubeLinks.canonical(submitted); val source = YouTubeSource.resolve(url)
                val track = app.db.library().findSource("youtube", url) ?: LibraryDatabase.Track()
                track.title = source.title; track.artist = source.artist; track.durationMs = source.durationMs
                track.sourceType = "youtube"; track.sourceUri = url; app.db.library().putTrack(track)
                "Đã thêm: ${track.title}"
            }
        }.show()
    }
    private fun work(message: String, block: () -> String) {
        if (busy) { status.text = "Đang xử lý thao tác trước…"; return }
        busy = true; status.text = message
        app.io.execute {
            val result = runCatching(block)
            app.changed(result.fold({ it }, { "Lỗi: ${it.message}" }))
            runOnUiThread { if (!isDestroyed) { busy = false; status.text = result.getOrElse { "Lỗi: ${it.message}" }; refresh() } }
        }
    }
    private fun confirm(message: String, action: () -> Unit) {
        AlertDialog.Builder(this).setTitle("Miku Music").setMessage(message).setNegativeButton("Hủy", null).setPositiveButton("Đồng ý") { _, _ -> action() }.show()
    }
    private fun editPlaylist(playlist: LibraryDatabase.Playlist? = null, add: LibraryDatabase.Track? = null) {
        val input = EditText(this).apply { hint = "Tên playlist"; setText(playlist?.name.orEmpty()); isSingleLine = true }
        AlertDialog.Builder(this).setTitle(if (playlist == null) "Tạo playlist" else "Đổi tên playlist").setView(input).setNegativeButton("Hủy", null).setPositiveButton("Lưu") { _, _ ->
            val submitted = input.text.toString().trim()
            work("Đang lưu playlist…") {
                val p = playlist ?: LibraryDatabase.Playlist(); p.name = submitted; require(p.name.isNotBlank()) { "Tên không được để trống" }
                val ids = app.db.library().playlistTrackIds(p.id).toMutableList(); add?.let { if (it.id !in ids) ids.add(it.id) }
                app.db.library().savePlaylist(p, ids); "Đã lưu playlist"
            }
        }.show()
    }
    private fun settings(it: View) {
        val selected = playlists.firstOrNull { p -> "p:${p.id}" == viewKey }
        PopupMenu(this, it).apply {
            menu.add(0, 0, 0, "Tạo playlist")
            if (selected != null) { menu.add(0, 1, 1, "Đổi tên playlist"); menu.add(0, 2, 2, "Xóa playlist") }
            menu.add(0, 3, 3, "Xuất danh sách"); menu.add(0, 4, 4, "Xuất kèm nhạc"); menu.add(0, 5, 5, "Nhập bản sao lưu")
            menu.add(0, 6, 6, "Dung lượng thư viện"); menu.add(0, 7, 7, "Hủy tải đang chạy")
            setOnMenuItemClickListener { item -> settingAction(item.itemId, selected); true }; show()
        }
    }
    private fun settingAction(id: Int, selected: LibraryDatabase.Playlist? = playlists.firstOrNull { "p:${it.id}" == viewKey }) {
        if (busy && id != 7) { status.text = "Đang xử lý thao tác trước…"; return }
        when (id) {
            0 -> editPlaylist()
            1 -> editPlaylist(selected)
            2 -> selected?.let { playlist -> confirm("Xóa playlist ${playlist.name}? Nhạc vẫn được giữ.") { work("Đang xóa playlist…") { app.db.library().deletePlaylist(playlist.id); "Đã xóa playlist" } } }
            3, 4 -> { backupWithMedia = id == 4; exportBackup.launch("miku-backup.zip") }
            5 -> importBackup.launch(arrayOf("application/zip", "application/octet-stream"))
            6 -> work("Đang tính dung lượng…") { "Nhạc trên máy: %.1f MiB".format(app.mediaDir.listFiles()?.sumOf { it.length() }?.toDouble()?.div(1048576) ?: 0.0) }
            7 -> startService(Intent(this, AudioDownloadService::class.java).setAction(AudioDownloadService.CANCEL))
        }
    }
    private fun trackMenu(track: LibraryDatabase.Track, anchor: View) {
        PopupMenu(this, anchor).apply {
            menu.add(0, 0, 0, "Thêm vào hàng đợi"); menu.add(0, 1, 1, "Thêm vào playlist")
            if (track.sourceType == "youtube" && !track.offlineCached) menu.add(0, 2, 2, "Tải offline")
            if (track.offlineCached) menu.add(0, 3, 3, "Xóa bản offline")
            if (viewKey.startsWith("p:")) { menu.add(0, 4, 4, "Bỏ khỏi playlist"); menu.add(0, 5, 5, "Đưa lên"); menu.add(0, 6, 6, "Đưa xuống") }
            if (track.sourceType == "local") menu.add(0, 7, 7, "Chọn lại tệp")
            menu.add(0, 8, 8, "Xóa bài khỏi thư viện")
            setOnMenuItemClickListener { item ->
                when (item.itemId) {
                    0 -> controller?.addMediaItem(PlaybackService.mediaItem(track))
                    1 -> if (playlists.isEmpty()) editPlaylist(add = track) else AlertDialog.Builder(this@MainActivity).setTitle("Chọn playlist").setItems(playlists.map { p -> p.name }.toTypedArray()) { _, i ->
                        val p = playlists[i]; work("Đang thêm vào playlist…") { val ids = app.db.library().playlistTrackIds(p.id).toMutableList(); if (track.id !in ids) ids.add(track.id); app.db.library().savePlaylist(p, ids); "Đã thêm vào ${p.name}" }
                    }.show()
                    2 -> ContextCompat.startForegroundService(this@MainActivity, Intent(this@MainActivity, AudioDownloadService::class.java).putExtra("id", track.id))
                    3 -> confirm("Xóa bản lưu trên máy? Bài vẫn còn trong thư viện.") { if (controller?.currentMediaItem?.mediaId == track.id) controller?.stop(); work("Đang xóa bản offline…") { track.filePath?.let { f -> app.deleteManaged(File(f)) }; app.db.library().setFile(track.id, null); "Đã xóa bản offline" } }
                    4, 5, 6 -> {
                        val p = playlists.firstOrNull { p -> "p:${p.id}" == viewKey }
                        if (p != null) work("Đang cập nhật playlist…") {
                            val ids = app.db.library().playlistTrackIds(p.id).toMutableList(); val index = ids.indexOf(track.id)
                            when (item.itemId) { 4 -> ids.remove(track.id); 5 -> if (index > 0) java.util.Collections.swap(ids, index, index - 1); 6 -> if (index >= 0 && index < ids.lastIndex) java.util.Collections.swap(ids, index, index + 1) }
                            app.db.library().savePlaylist(p, ids); "Đã cập nhật playlist"
                        }
                    }
                    7 -> if (!busy) { replaceId = track.id; chooseReplacement.launch(arrayOf("audio/*")) }
                    8 -> confirm("Xóa bài khỏi thư viện, playlist và tệp do ứng dụng quản lý?") {
                        controller?.let { p -> for (i in p.mediaItemCount - 1 downTo 0) if (p.getMediaItemAt(i).mediaId == track.id) p.removeMediaItem(i) }
                        work("Đang xóa bài…") { app.db.library().deleteTrack(track.id); track.filePath?.let { f -> app.deleteManaged(File(f)) }; "Đã xóa bài hát" }
                    }
                }; true
            }; show()
        }
    }

    private inner class TracksAdapter(val onPlay: (LibraryDatabase.Track) -> Unit, val onMore: (LibraryDatabase.Track, View) -> Unit) : ListAdapter<LibraryDatabase.Track, TracksAdapter.Holder>(object : DiffUtil.ItemCallback<LibraryDatabase.Track>() {
        override fun areItemsTheSame(a: LibraryDatabase.Track, b: LibraryDatabase.Track) = a.id == b.id
        override fun areContentsTheSame(a: LibraryDatabase.Track, b: LibraryDatabase.Track) = a.title == b.title && a.artist == b.artist && a.filePath == b.filePath && a.durationMs == b.durationMs && a.offlineCached == b.offlineCached
    }) {
        private var currentId: String? = null
        fun current(id: String?) {
            if (id == currentId) return
            val old = currentList.indexOfFirst { it.id == currentId }; val next = currentList.indexOfFirst { it.id == id }
            currentId = id; if (old >= 0) notifyItemChanged(old); if (next >= 0) notifyItemChanged(next)
        }
        inner class Holder(val row: LinearLayout, val bgFill: GradientDrawable, val name: TextView, val detail: TextView, val badge: ImageView, val more: ImageButton) : RecyclerView.ViewHolder(row)
        override fun onCreateViewHolder(parent: ViewGroup, viewType: Int): Holder {
            val bgFill = rounded(Color.TRANSPARENT, 14)
            val rowBg = RippleDrawable(rippleColor, bgFill, rounded(Color.WHITE, 14))
            val row = row().apply {
                background = rowBg
                setPadding(dp(10), dp(8), dp(2), dp(8))
                layoutParams = RecyclerView.LayoutParams(-1, dp(76)).apply { bottomMargin = dp(4) }
                isFocusable = true
            }
            row.addView(image(R.drawable.brand_logo).apply { background = rounded(raised, 12); setPadding(dp(8), dp(8), dp(8), dp(8)) }, LinearLayout.LayoutParams(dp(44), dp(44)))
            row.gap(12)
            val labels = column()
            val name = text("", 14f).apply { singleLine(this); setTypeface(typeface, Typeface.BOLD) }
            val detail = text("", 11f, muted).apply { singleLine(this); setPadding(0, dp(6), 0, 0) }
            labels.addView(name); labels.addView(detail); row.addView(labels, LinearLayout.LayoutParams(0, -2, 1f))
            val badge = image(R.drawable.ic_offline)
            row.addView(badge, LinearLayout.LayoutParams(dp(18), dp(18)).apply { leftMargin = dp(8); rightMargin = dp(2) })
            val more = iconButton(R.drawable.ic_more, "Tùy chọn bài hát") {}
            row.addView(more, LinearLayout.LayoutParams(dp(48), dp(48)))
            return Holder(row, bgFill, name, detail, badge, more)
        }
        override fun onBindViewHolder(holder: Holder, position: Int) {
            val track = getItem(position); val active = track.id == currentId
            holder.name.text = track.title; holder.name.setTextColor(if (active) mint else ink)
            holder.detail.text = "${track.artist.ifBlank { "Không rõ nghệ sĩ" }} · ${formatTime(track.durationMs)}"
            val offline = track.offlineCached
            val availability = if (offline) "Có trên máy" else if (track.sourceType == "youtube") "YouTube" else "Thiếu tệp"
            holder.badge.setImageResource(if (offline) R.drawable.ic_offline else if (track.sourceType == "youtube") R.drawable.ic_youtube else R.drawable.ic_warning)
            holder.badge.imageTintList = if (offline) mintTint else if (track.sourceType == "youtube") pinkTint else mutedTint
            holder.bgFill.setColor(if (active) surface else Color.TRANSPARENT)
            holder.row.contentDescription = "${track.title}, ${track.artist.ifBlank { "Không rõ nghệ sĩ" }}, $availability" + if (active) ", đang phát" else ""
            holder.row.setOnClickListener { onPlay(track) }; holder.row.setOnLongClickListener { onMore(track, holder.more); true }
            holder.more.contentDescription = "Tùy chọn cho ${track.title}"
            holder.more.setOnClickListener { onMore(track, it) }
        }
    }
    companion object {
        fun formatTime(ms: Long): String {
            val seconds = ms.coerceAtLeast(0) / 1000
            return if (seconds >= 3600) "%d:%02d:%02d".format(seconds / 3600, seconds / 60 % 60, seconds % 60) else "%d:%02d".format(seconds / 60, seconds % 60)
        }
    }
}
