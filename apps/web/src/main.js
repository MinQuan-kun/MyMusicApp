import './style.css';
import './mobile.css';
import { icon } from './icons.js';
import { sampleTracks, mixes, playlists } from './data.js';
import { createAudioPlayer } from './audio.js';
import { loadLibrary, importAudioFiles, removeLocalTrack } from './library.js';
import { createAccountPanel } from './account.js';
import { createExpandedPlayer } from './player-panel.js';

const $ = (selector) => document.querySelector(selector);
const esc = (value) => String(value ?? '').replace(/[&<>"']/g, (character) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[character]));
const time = (seconds) => `${Math.floor((seconds || 0) / 60)}:${String(Math.floor((seconds || 0) % 60)).padStart(2, '0')}`;
const readSetting = (key, fallback) => { try { return JSON.parse(localStorage.getItem(key)) ?? fallback; } catch { return fallback; } };
const saveSetting = (key, value) => { try { localStorage.setItem(key, JSON.stringify(value)); } catch { /* A full/private store must not block playback. */ } };
const savedLikes = readSetting('miku-likes', ['blue-hour', 'bloom']);
const state = {
  tracks: [...sampleTracks], current: sampleTracks[0], queue: [...sampleTracks],
  view: 'home', filter: 'all', query: '', libraryQuery: '', libraryFilter: 'all', sort: false,
  likes: new Set(Array.isArray(savedLikes) ? savedLikes : []), collapsed: readSetting('miku-sidebar', window.innerWidth <= 950) === true,
  rightOpen: window.innerWidth > 1150, shuffle: false, repeat: 0, queueExpanded: false,
  audio: { playing: false, currentTime: 0, duration: 0, volume: .65, muted: false, error: '' },
};
let lastError = '';
let toastTimer;
let importing = false;
let originalQueue = null;

const action = (name, label, symbol, classes = '', extra = '') => `<button class="icon-button ${classes}" data-action="${name}" aria-label="${label}" title="${label}" ${extra}>${icon(symbol)}</button>`;

$('#app').innerHTML = `
  <header class="topbar">
    <a class="brand" href="#home" aria-label="Miku Music — Trang chủ">${icon('logo')}<span>Miku<span class="brand-light">music</span><span class="brand-dot">®</span></span></a>
    <div class="topbar-center">
      ${action('home', 'Trang chủ', 'home', 'home-button active')}
      <label class="global-search">${icon('search')}<input id="global-search" type="search" placeholder="Hôm nay bạn muốn nghe gì?" aria-label="Tìm bài hát, nghệ sĩ hoặc playlist" autocomplete="off"/><kbd>Ctrl K</kbd><span class="search-divider"></span>${icon('library')}</label>
    </div>
    <div class="topbar-end"><span class="local-badge">${icon('device')}Không gian của bạn</span><button class="pill import-top" data-action="import" aria-label="Nhập nhạc">${icon('plus')}<span>Nhập nhạc</span></button><button class="avatar" data-action="profile" aria-label="Tài khoản và đăng nhập Google">${icon('user')}</button></div>
  </header>
  <div class="workspace ${state.collapsed ? 'sidebar-collapsed' : ''} ${state.rightOpen ? '' : 'right-hidden'}">
    <aside class="sidebar" aria-label="Thư viện của bạn">
      <div class="library-heading">${action('collapse', state.collapsed ? 'Mở rộng thư viện' : 'Thu gọn thư viện', 'library', '', `aria-expanded="${!state.collapsed}"`)}<h2>Thư viện của bạn</h2>${action('import', 'Nhập nhạc vào thư viện', 'plus', 'library-add')}</div>
      <div class="library-tools"><div class="library-filters"><button class="pill small selected" data-library-filter="all">Tất cả</button><button class="pill small" data-library-filter="playlists">Playlist</button><button class="pill small" data-library-filter="local">Offline</button></div><div class="library-sort">${action('library-search', 'Tìm trong thư viện', 'search')}<button data-action="sort" class="text-button sort-button">Gần đây ${icon('sort')}</button></div><input id="library-search" class="library-search" type="search" placeholder="Tìm trong thư viện" aria-label="Tìm trong thư viện" hidden/></div>
      <div id="library-list" class="library-list"></div>
      <div class="library-bottom"><div class="offline-symbol">${icon('download')}</div><div><strong>Âm nhạc luôn bên bạn</strong><p>Nhập nhạc. Nghe cả khi offline.</p></div></div>
      <button class="sidebar-expand icon-button" data-action="collapse" aria-label="Mở rộng thư viện">${icon('right')}</button>
    </aside>
    <main id="main-view" class="main-view" tabindex="-1"></main>
    <aside id="right-panel" class="right-panel" aria-label="Bài đang phát và hàng đợi"></aside>
  </div>
  <footer class="player" aria-label="Trình phát nhạc">
    <div class="now-playing"><button class="now-art" data-action="toggle-right" aria-label="Xem bài đang phát"><img id="player-art" src="/art/miku.webp" alt="Ảnh bìa bài đang chọn"/></button><div class="now-text"><button id="player-title" class="text-button" data-action="toggle-right">Blue Hour</button><span id="player-artist">Miku Music <span class="sample-label">· Bản mẫu</span></span></div><button id="player-like" class="icon-button" data-action="like-current" aria-label="Bỏ thích bài đang chọn">${icon('heart')}</button></div>
    <div class="player-center"><div class="playback-controls">${action('shuffle', 'Phát ngẫu nhiên', 'shuffle', '', 'aria-pressed="false"')}${action('previous', 'Bài trước', 'previous')}<button class="play-main" id="play-button" data-action="play" aria-label="Phát">${icon('play')}</button>${action('next', 'Bài tiếp theo', 'next')}${action('repeat', 'Lặp lại: tắt', 'repeat', '', 'aria-pressed="false"')}</div><div class="scrubber"><span id="elapsed">0:00</span><input id="seek" class="range" type="range" min="0" max="218" value="0" step="0.1" aria-label="Vị trí phát" disabled/><span id="duration">3:38</span></div></div>
    <div class="player-tools">${action('lyrics', 'Lời bài hát', 'lyrics')}${action('toggle-right', 'Ẩn hàng đợi', 'queue', 'queue-toggle', `aria-expanded="${state.rightOpen}"`)}<div class="device-wrapper">${action('device', 'Thiết bị phát', 'device', '', 'aria-expanded="false"')}<div class="device-popover" id="device-popover" hidden role="dialog" aria-label="Thiết bị phát"><div class="device-illustration">${icon('device')}</div><strong>Đang nghe trên thiết bị này</strong><p>Miku Music · Trình duyệt web</p><div>${icon('check')}Nhạc của bạn được lưu cục bộ</div><small>Thư viện thuộc trình duyệt này. Hãy giữ bản gốc của các tệp nhạc.</small></div></div>${action('mute', 'Tắt âm', 'volume')}<input id="volume" class="range volume" type="range" min="0" max="1" step="0.01" value="0.65" aria-label="Âm lượng"/>${action('fullscreen', 'Toàn màn hình', 'expand', 'fullscreen-button')}</div>
  </footer>
  <nav class="mobile-nav" aria-label="Điều hướng chính"><button data-action="home" data-mobile-tab="home" class="active" aria-current="page">${icon('home')}<span>Trang chủ</span></button><button data-action="search-page" data-mobile-tab="search">${icon('search')}<span>Tìm kiếm</span></button><button data-view="library" data-mobile-tab="library">${icon('library')}<span>Thư viện</span></button><button data-action="profile" data-mobile-tab="account">${icon('user')}<span>Tài khoản</span></button></nav>
  <div class="panel-backdrop" id="panel-backdrop" hidden></div>
  <input type="file" id="file-input" accept="audio/*,.mp3,.wav,.flac,.ogg,.m4a,.aac,.opus,.webm,.aiff,.aif" multiple hidden/>
  <div id="toast" role="status" aria-live="polite"></div>
`;

$('#player-title').dataset.action = 'open-player';
$('.now-art').dataset.action = 'open-player';
const expandedPlayer = createExpandedPlayer({
  onSeek: (seconds) => player.seek(seconds),
  onVolume: (volume) => { player.setMuted(false); player.setVolume(volume); saveSetting('miku-volume', volume); },
});
const accountPanel = createAccountPanel({ onProfile(profile) {
  const avatar = $('.avatar');
  avatar.replaceChildren();
  if (profile?.picture) { const picture = document.createElement('img'); picture.src = profile.picture; picture.alt = ''; picture.referrerPolicy = 'no-referrer'; avatar.append(picture); }
  else if (profile) avatar.textContent = profile.name.slice(0, 1).toUpperCase();
  else avatar.innerHTML = icon('user');
  avatar.setAttribute('aria-label', profile ? `Tài khoản ${profile.name}` : 'Tài khoản và đăng nhập Google');
} });

function toast(message) {
  clearTimeout(toastTimer);
  $('#toast').textContent = message;
  $('#toast').classList.add('visible');
  toastTimer = setTimeout(() => $('#toast').classList.remove('visible'), 4200);
}

function renderLibrary() {
  let items = playlists.filter((item) => {
    if (state.libraryFilter === 'local') return item.local;
    if (state.libraryFilter === 'playlists' && item.local) return false;
    return true;
  }).filter((item) => item.title.toLocaleLowerCase('vi').includes(state.libraryQuery));
  if (state.sort) items = [...items].sort((a, b) => a.title.localeCompare(b.title, 'vi'));
  const localCount = state.tracks.filter((track) => track.local).length;
  $('#library-list').innerHTML = items.map((item) => `<button class="library-item ${state.view === item.id ? 'current' : ''}" data-view="${item.id}" title="${item.title}"><span class="library-art ${item.special ? 'liked-art' : ''} ${item.local ? 'local-art' : ''}">${item.art ? `<img src="${item.art}" alt="" loading="lazy"/>` : icon(item.special ? 'heart' : 'note')}</span><span class="library-item-copy"><strong>${item.title}</strong><span>${item.pinned ? icon('pin') : ''}${item.special ? `Playlist · ${state.likes.size} bài hát` : item.local ? `${localCount} bài hát · Trên thiết bị` : item.subtitle}</span></span>${state.view === item.id ? '<span class="active-dot"></span>' : ''}</button>`).join('') || '<p class="library-empty">Không tìm thấy playlist.</p>';
  document.querySelectorAll('[data-library-filter]').forEach((button) => button.classList.toggle('selected', button.dataset.libraryFilter === state.libraryFilter));
}

function getViewTracks() {
  if (state.view === 'liked') return state.tracks.filter((track) => state.likes.has(track.id));
  if (state.view === 'local') return state.tracks.filter((track) => track.local);
  if (state.view === 'search') {
    const query = state.query.toLocaleLowerCase('vi');
    return state.tracks.filter((track) => `${track.title} ${track.artist} ${track.album}`.toLocaleLowerCase('vi').includes(query));
  }
  const mix = mixes.find((item) => item.id === state.view);
  return mix ? mix.ids.map((id) => state.tracks.find((track) => track.id === id)).filter(Boolean) : state.tracks.slice(0, 5);
}

function updateMobileNavigation() {
  const tab = state.view === 'home' ? 'home' : state.view === 'search' ? 'search' : 'library';
  document.querySelectorAll('[data-mobile-tab]').forEach((button) => {
    const active = button.dataset.mobileTab === tab;
    button.classList.toggle('active', active);
    if (active) button.setAttribute('aria-current', 'page'); else button.removeAttribute('aria-current');
  });
}

function renderMobileLibrary() {
  const count = state.tracks.filter((track) => track.local).length;
  $('#main-view').innerHTML = `<div class="library-page-heading"><div><span class="eyebrow muted">GÓC NHẠC CỦA RIÊNG BẠN</span><h1>Thư viện</h1><p>${count} bài trên thiết bị · ${state.likes.size} bài đã thích</p></div><button class="pill primary" data-action="import">${icon('plus')}Nhập nhạc</button></div><div class="library-page-grid">${playlists.map((item) => `<button class="library-item" data-view="${item.id}"><span class="library-art ${item.special ? 'liked-art' : ''} ${item.local ? 'local-art' : ''}">${item.art ? `<img src="${item.art}" alt=""/>` : icon(item.special ? 'heart' : 'note')}</span><span class="library-item-copy"><strong>${item.title}</strong><span>${item.special ? `${state.likes.size} bài hát` : item.local ? `${count} bài hát · Nghe offline` : item.subtitle}</span></span>${icon('right')}</button>`).join('')}</div><div class="offline-info">${icon('download')}<div><h2>Nhạc của bạn, luôn bên bạn.</h2><p>File được lưu trong trình duyệt này. Nghe offline, không cần đăng nhập. Hãy giữ bản gốc của các tệp nhạc.</p></div></div>`;
}

function renderSearchResults() {
  const results = $('#search-results');
  if (!results) return;
  const tracks = getViewTracks();
  results.innerHTML = `<h2 class="search-results-heading">${state.query ? `Kết quả cho “${esc(state.query)}”` : 'Khám phá bài hát'}</h2>${trackTable(tracks)}`;
  updatePlayer();
}

function trackTable(tracks) {
  if (!tracks.length) return `<div class="empty-state"><span>${icon(state.view === 'liked' ? 'heart' : state.view === 'search' ? 'search' : 'note')}</span><h3>${state.view === 'liked' ? 'Giữ lại những giai điệu bạn thích' : state.view === 'search' ? 'Chưa tìm thấy bài hát' : 'Thư viện đang chờ nhạc của bạn'}</h3><p>${state.view === 'liked' ? 'Nhấn trái tim cạnh một bài hát để lưu vào đây.' : state.view === 'search' ? 'Thử tên bài hát, nghệ sĩ hoặc nhập thêm nhạc.' : 'Chọn file từ thiết bị. Nhạc được lưu trong trình duyệt để nghe offline.'}</p><button class="pill primary" data-action="import">${icon('plus')}Nhập nhạc của bạn</button></div>`;
  return `<div class="track-table" role="table" aria-label="Danh sách bài hát"><div class="track-table-head" role="row"><span role="columnheader">#</span><span role="columnheader">Tiêu đề</span><span class="album-cell" role="columnheader">Album</span><span role="columnheader" aria-label="Yêu thích"></span><span class="duration-header" role="columnheader" aria-label="Thời lượng">${icon('clock')}</span><span role="columnheader" aria-label="Thêm vào hàng đợi hoặc xóa"></span></div>${tracks.map((track, index) => `<div class="track-row ${track.id === state.current.id ? 'current-track' : ''}" role="row" data-track-row="${esc(track.id)}"><span class="track-index" role="cell"><span class="track-number">${index + 1}</span><button data-play="${esc(track.id)}" aria-label="Phát ${esc(track.title)}">${icon('play')}</button></span><div class="track-name" role="cell"><img src="${track.art}" alt="" loading="lazy"/><div><button class="track-title text-button" data-play="${esc(track.id)}">${esc(track.title)}</button><span>${track.local ? `<span class="downloaded">${icon('download')}</span>` : ''}${esc(track.artist)}${track.local ? '' : '<span class="sample-tag">MẪU</span>'}</span></div></div><span class="album-cell" role="cell">${esc(track.album)}</span><span role="cell"><button class="icon-button track-like ${state.likes.has(track.id) ? 'is-liked' : ''}" data-like="${esc(track.id)}" aria-label="${state.likes.has(track.id) ? 'Bỏ thích' : 'Thích'} ${esc(track.title)}" aria-pressed="${state.likes.has(track.id)}">${icon('heart')}</button></span><span class="track-duration" role="cell">${track.duration ? time(track.duration) : '—'}</span><span role="cell">${track.local ? `<button class="icon-button row-action" data-delete="${esc(track.id)}" aria-label="Xóa ${esc(track.title)} khỏi thiết bị" title="Xóa khỏi thư viện">${icon('close')}</button>` : `<button class="icon-button row-action" data-queue="${esc(track.id)}" aria-label="Thêm ${esc(track.title)} vào hàng đợi" title="Thêm vào hàng đợi">${icon('plus')}</button>`}</span></div>`).join('')}</div>`;
}

function renderMain() {
  updateMobileNavigation();
  if (state.view === 'library') { renderMobileLibrary(); renderLibrary(); return; }
  if (state.view === 'search') {
    $('#main-view').innerHTML = `<section class="search-page"><h1>Tìm kiếm</h1><label class="mobile-search-field">${icon('search')}<input id="mobile-search-input" type="search" value="${esc(state.query)}" placeholder="Bài hát, nghệ sĩ hoặc album" aria-label="Tìm trong thư viện nhạc" autocomplete="off"/></label><div id="search-results"></div></section>`;
    renderSearchResults(); renderLibrary(); return;
  }
  const isHome = state.view === 'home';
  const mix = mixes.find((item) => item.id === state.view);
  const visibleMixes = state.filter === 'all' ? mixes : mixes.filter((item) => item.category === state.filter);
  const tracks = getViewTracks();
  const title = state.view === 'liked' ? 'Bài hát đã thích' : state.view === 'local' ? 'Nhạc trên thiết bị' : state.view === 'search' ? `Kết quả cho “${state.query}”` : mix?.title;
  $('#main-view').innerHTML = `
    <div class="main-topline"><div class="view-pills"><button class="pill small ${isHome && state.filter === 'all' ? 'selected' : ''}" data-filter="all">Tất cả</button><button class="pill small ${isHome && state.filter === 'music' ? 'selected' : ''}" data-filter="music">Âm nhạc</button><button class="pill small ${isHome && state.filter === 'focus' ? 'selected' : ''}" data-filter="focus">Tập trung</button><button class="pill small mobile-liked ${state.view === 'liked' ? 'selected' : ''}" data-view="liked" aria-label="Bài hát đã thích">${icon('heart')}</button><button class="pill small ${state.view === 'local' ? 'selected' : ''}" data-view="local">${icon('download')}Offline</button></div><span class="main-top-note">YOUR LITTLE MUSIC ESCAPE ${icon('logo')}</span></div>
    ${isHome ? `
      <section class="hero" aria-label="Khám phá Miku Daily Mix"><div class="hero-content"><span class="eyebrow"><span></span>CHÀO MỪNG VỀ NHÀ</span><h1>Thế giới tắt tiếng.<br/>Âm nhạc lên ngôi.</h1><p>Một chút Miku. Một chút mơ mộng.<br/>Và những giai điệu chỉ dành cho bạn.</p><div class="hero-actions"><button class="pill primary" data-mix-play="daily">${icon('play')}Khám phá mix</button><button class="hero-link" data-action="import">Nhập nhạc của bạn ${icon('arrow')}</button></div></div><span class="hero-caption">MIKU DAILY MIX <span>01 / 05</span></span></section>
      <section class="mix-section"><div class="section-heading"><div><span class="eyebrow muted">MỘT CHÚT GU CỦA BẠN</span><h2>Dành riêng cho bạn<span class="heading-dot">.</span></h2></div><button class="text-button section-link" data-action="all-mixes">${state.filter === 'all' ? 'Khám phá thêm' : 'Xem tất cả'} ${icon('right')}</button></div><div class="mix-grid">${visibleMixes.map((item) => `<article class="mix-card"><div class="mix-art"><button class="mix-open" data-view="${item.id}" aria-label="Mở playlist ${item.title}"><img src="${item.art}" alt="Ảnh bìa ${item.title}" loading="lazy"/><div class="cover-shade"></div><div class="cover-type" style="--cover-accent:${item.tint}"><span>${item.label}</span><strong>${item.title}</strong><small>MIKU MUSIC</small></div></button><button class="card-play" data-mix-play="${item.id}" aria-label="Phát ${item.title}">${icon('play')}</button></div><button class="mix-title text-button" data-view="${item.id}">${item.title}</button><p>${item.description}</p></article>`).join('')}</div></section>
    ` : `<section class="collection-header ${state.view === 'liked' ? 'collection-liked' : ''}"><div class="collection-art">${mix ? `<img src="${mix.art}" alt=""/>` : icon(state.view === 'liked' ? 'heart' : state.view === 'search' ? 'search' : 'note')}</div><div><span class="eyebrow">${state.view === 'local' ? 'THƯ VIỆN CỦA BẠN' : state.view === 'search' ? 'TÌM KIẾM' : 'PLAYLIST'}</span><h1>${esc(title)}</h1><p>${mix ? esc(mix.description) : state.view === 'local' ? 'Nhạc của bạn, luôn ở đây — kể cả khi không có mạng.' : 'Một bộ sưu tập dành riêng cho bạn.'}</p><span class="collection-meta"><b>Miku Music</b><span>•</span>${tracks.length} bài hát${tracks.some((track) => !track.local) ? '<span>•</span>Có bài mẫu giao diện' : ''}</span></div></section>`}
    <section class="tracks-section"><div class="section-heading"><div><span class="eyebrow muted">${isHome ? 'BẬT LẠI CẢM XÚC' : 'BỘ SƯU TẬP'}</span><h2>${isHome ? 'Giai điệu bạn có thể thích' : 'Danh sách bài hát'}</h2></div>${!isHome && tracks.length ? '<button class="pill primary collection-play" data-action="play-collection">' + icon('play') + 'Phát tất cả</button>' : '<button class="text-button section-link" data-view="local">Nhạc của tôi ' + icon('arrow') + '</button>'}</div>${trackTable(tracks)}</section>
    <div class="main-footer"><span>${icon('logo')}MIKU MUSIC</span><p>Góc nhỏ của bạn. Giai điệu của bạn.</p><small>Các bài mẫu minh họa giao diện · Nhập file để nghe nhạc</small></div>
  `;
  renderLibrary();
}

function renderRight() {
  const current = state.current;
  const index = state.queue.findIndex((track) => track.id === current.id);
  const upcoming = state.queue.slice(Math.max(0, index + 1));
  const shown = state.queueExpanded ? upcoming : upcoming.slice(0, 2);
  $('#right-panel').innerHTML = `<div class="right-heading"><span>ĐANG PHÁT</span>${action('toggle-right', 'Đóng bảng đang phát', 'close')}</div>
    <div class="playing-art"><img src="${current.art}" alt="Ảnh bìa ${esc(current.title)}"/><span class="art-corner">${icon('logo')}miku</span>${!current.local ? '<span class="art-sample">BẢN MẪU GIAO DIỆN</span>' : ''}</div>
    <div class="playing-title"><div><h2>${esc(current.title)}</h2><p>${esc(current.artist)}</p></div><button class="icon-button ${state.likes.has(current.id) ? 'is-liked' : ''}" data-action="like-current" aria-label="${state.likes.has(current.id) ? 'Bỏ thích' : 'Thích'} bài đang chọn" aria-pressed="${state.likes.has(current.id)}">${icon('heart')}</button></div>
    <section class="queue-section"><div class="right-section-heading"><h3>Tiếp theo</h3><button class="text-button" data-action="expand-queue">${state.queueExpanded ? 'Thu gọn' : 'Xem tất cả'}</button></div><p class="queue-source">Từ <b>${current.local ? 'Nhạc trên thiết bị' : 'Miku Daily Mix'}</b></p><div class="queue-list">${shown.length ? shown.map((track, itemIndex) => `<button class="queue-item" data-play="${esc(track.id)}"><span class="queue-number">${itemIndex + 1}</span><img src="${track.art}" alt=""/><span><strong>${esc(track.title)}</strong><small>${esc(track.artist)}</small></span>${icon('note')}</button>`).join('') : '<p class="queue-empty">Bạn đã đến cuối hàng đợi.</p>'}</div></section>
    <section class="artist-card"><div class="artist-card-image"><span>Góc nhỏ Miku Music</span></div><div class="artist-card-body"><h3>Your little music escape.</h3><p>Những bản mix cho ngày dài, góc làm việc và những chuyến đi. Một không gian chỉ dành cho âm nhạc của bạn.</p></div></section>
    <section class="lyrics-card" id="lyrics-card"><div class="right-section-heading"><h3>Lời bài hát</h3>${icon('lyrics')}</div><p>Để giai điệu kể câu chuyện.</p><small>Chưa có lời cho bài hát này.</small></section>
  `;
  if (state.rightOpen && innerWidth <= 720) $('#right-panel button')?.focus();
}

let prevActiveRowId = null;
let lastPlayIconState = null;
let lastMuteIconState = null;

function updateProgress() {
  const track = state.current;
  const audio = state.audio;
  const duration = audio.duration || track.duration || 0;
  $('#elapsed').textContent = time(audio.currentTime);
  $('#duration').textContent = time(duration);
  const seek = $('#seek');
  seek.max = duration || 1;
  seek.value = audio.currentTime;
  seek.disabled = !track.src || !audio.duration;
  seek.style.setProperty('--fill', `${duration ? audio.currentTime / duration * 100 : 0}%`);
  expandedPlayer.updateProgress(track, audio);
}

function updatePlayer() {
  const track = state.current;
  const audio = state.audio;
  expandedPlayer.update({ track, audio, liked: state.likes.has(track.id), shuffle: state.shuffle, repeat: state.repeat });
  const art = $('#player-art');
  if (art.getAttribute('src') !== track.art) art.src = track.art;
  $('#player-title').textContent = track.title;
  $('#player-artist').innerHTML = `${esc(track.artist)}${track.local ? '' : '<span class="sample-label"> · Bản mẫu</span>'}`;
  const liked = state.likes.has(track.id);
  const likeBtn = $('#player-like');
  likeBtn.classList.toggle('is-liked', liked);
  likeBtn.setAttribute('aria-pressed', liked);
  likeBtn.setAttribute('aria-label', liked ? 'Bỏ thích bài đang chọn' : 'Thích bài đang chọn');
  if (lastPlayIconState !== audio.playing) {
    $('#play-button').innerHTML = icon(audio.playing ? 'pause' : 'play');
    $('#play-button').setAttribute('aria-label', audio.playing ? 'Tạm dừng' : 'Phát');
    lastPlayIconState = audio.playing;
  }
  updateProgress();
  $('#volume').value = audio.muted ? 0 : audio.volume;
  $('#volume').style.setProperty('--fill', `${audio.muted ? 0 : audio.volume * 100}%`);
  const muted = audio.muted || !audio.volume;
  if (lastMuteIconState !== muted) {
    $('[data-action="mute"]').innerHTML = icon(muted ? 'muted' : 'volume');
    $('[data-action="mute"]').setAttribute('aria-label', muted ? 'Bật âm' : 'Tắt âm');
    lastMuteIconState = muted;
  }
  $('[data-action="shuffle"]').classList.toggle('active-control', state.shuffle);
  $('[data-action="shuffle"]').setAttribute('aria-pressed', state.shuffle);
  const repeatButton = $('[data-action="repeat"]');
  repeatButton.classList.toggle('active-control', state.repeat > 0);
  repeatButton.setAttribute('aria-pressed', state.repeat > 0);
  repeatButton.setAttribute('aria-label', `Lặp lại: ${['tắt', 'hàng đợi', 'một bài'][state.repeat]}`);
  repeatButton.title = repeatButton.getAttribute('aria-label');
  repeatButton.dataset.repeat = state.repeat;
  if (prevActiveRowId && prevActiveRowId !== track.id) {
    document.querySelectorAll(`[data-track-row="${CSS.escape(prevActiveRowId)}"]`).forEach((row) => {
      row.classList.remove('current-track', 'is-playing');
    });
  }
  document.querySelectorAll(`[data-track-row="${CSS.escape(track.id)}"]`).forEach((row) => {
    row.classList.add('current-track');
    row.classList.toggle('is-playing', audio.playing);
    if (track.local && audio.duration) row.querySelector('.track-duration').textContent = time(audio.duration);
  });
  prevActiveRowId = track.id;
}

const player = createAudioPlayer({
  onState(audio, kind) {
    state.audio = audio;
    if (audio.duration && state.current.local) state.current.duration = audio.duration;
    if (kind === 'timeupdate') {
      updateProgress();
      return;
    }
    updatePlayer();
    if (audio.error && audio.error !== lastError) toast(audio.error);
    lastError = audio.error;
    if ('mediaSession' in navigator) navigator.mediaSession.playbackState = audio.playing ? 'playing' : 'paused';
  },
  onEnded() { advance(1, true); },
});
const savedVolume = readSetting('miku-volume', .65);
if (typeof savedVolume === 'number') player.setVolume(savedVolume);

function selectTrack(track, play = true) {
  if (!track) return;
  state.current = track;
  saveSetting('miku-current-track', track.id);
  lastError = '';
  const playable = player.load(track);
  renderRight();
  updatePlayer();
  if ('mediaSession' in navigator && 'MediaMetadata' in window) navigator.mediaSession.metadata = new MediaMetadata({ title: track.title, artist: track.artist, album: track.album, artwork: [{ src: new URL(track.art, location.href).href, sizes: '600x600', type: 'image/webp' }] });
  if (play && playable) player.play();
}

function shuffleUpcoming(queue, currentId) {
  const split = queue.findIndex((track) => track.id === currentId) + 1;
  const upcoming = queue.slice(split);
  for (let index = upcoming.length - 1; index > 0; index -= 1) {
    const other = Math.floor(Math.random() * (index + 1));
    [upcoming[index], upcoming[other]] = [upcoming[other], upcoming[index]];
  }
  return [...queue.slice(0, split), ...upcoming];
}

function replaceQueue(tracks, currentId = tracks[0]?.id) {
  originalQueue = state.shuffle ? [...tracks] : null;
  state.queue = state.shuffle ? shuffleUpcoming(tracks, currentId) : [...tracks];
}

function appendToQueue(track) {
  if (!track || state.queue.some((item) => item.id === track.id)) return false;
  state.queue.push(track);
  if (originalQueue) originalQueue.push(track);
  return true;
}

function removeFromQueue(id) {
  state.queue = state.queue.filter((track) => track.id !== id);
  if (originalQueue) originalQueue = originalQueue.filter((track) => track.id !== id);
}

function toggleShuffle() {
  state.shuffle = !state.shuffle;
  if (state.shuffle) {
    originalQueue = [...state.queue];
    state.queue = shuffleUpcoming(state.queue, state.current.id);
  } else {
    if (originalQueue) state.queue = originalQueue;
    originalQueue = null;
  }
}

function advance(direction, ended = false) {
  if (!state.queue.length) return;
  if (ended && state.repeat === 2) { player.seek(0); player.play(); return; }
  if (direction < 0 && state.audio.currentTime > 3) { player.seek(0); return; }
  let index = state.queue.findIndex((track) => track.id === state.current.id);
  if (index < 0) index = direction > 0 ? -1 : state.queue.length;
  index += direction;
  if (ended && index >= state.queue.length && state.repeat === 0) return;
  index = (index + state.queue.length) % state.queue.length;
  selectTrack(state.queue[index]);
}

function navigate(view) {
  expandedPlayer.close();
  state.view = view;
  if (view !== 'search') { state.query = ''; $('#global-search').value = ''; }
  renderMain();
  $('#main-view').scrollTop = 0;
  updatePlayer();
}

function likeTrack(id) {
  state.likes.has(id) ? state.likes.delete(id) : state.likes.add(id);
  saveSetting('miku-likes', [...state.likes]);
  document.querySelectorAll('[data-like]').forEach((button) => {
    if (button.dataset.like !== id) return;
    const liked = state.likes.has(id);
    button.classList.toggle('is-liked', liked);
    button.setAttribute('aria-pressed', liked);
    const track = state.tracks.find((item) => item.id === id);
    button.setAttribute('aria-label', `${liked ? 'Bỏ thích' : 'Thích'} ${track?.title || ''}`);
  });
  if (state.view === 'liked') renderMain();
  renderLibrary();
  renderRight();
  updatePlayer();
}

let queueOpener;
function toggleRight(force) {
  const wasModal = state.rightOpen && $('#right-panel').getAttribute('aria-modal') === 'true';
  if (!state.rightOpen) queueOpener = document.activeElement;
  state.rightOpen = typeof force === 'boolean' ? force : !state.rightOpen;
  if (state.rightOpen) expandedPlayer.close();
  $('.workspace').classList.toggle('right-hidden', !state.rightOpen);
  const button = $('.queue-toggle');
  button.setAttribute('aria-expanded', state.rightOpen);
  button.setAttribute('aria-label', state.rightOpen ? 'Ẩn hàng đợi' : 'Hiện hàng đợi');
  button.classList.toggle('active-control', state.rightOpen);
  const modal = state.rightOpen && innerWidth <= 720;
  $('#panel-backdrop').hidden = !modal;
  $('#panel-backdrop').classList.toggle('is-open', modal);
  for (const selector of ['.topbar', '#main-view', '.sidebar', '.player', '.mobile-nav']) $(selector).inert = modal;
  if (modal) { $('#right-panel').setAttribute('role', 'dialog'); $('#right-panel').setAttribute('aria-modal', 'true'); $('#right-panel button')?.focus(); }
  else {
    $('#right-panel').removeAttribute('role'); $('#right-panel').removeAttribute('aria-modal');
    if (wasModal) {
      const visibleOpener = queueOpener?.isConnected && queueOpener.getClientRects().length
        && !queueOpener.closest('[inert], dialog:not([open])');
      (visibleOpener ? queueOpener : $('.now-art')).focus();
      queueOpener = undefined;
    }
  }
}

document.addEventListener('click', async (event) => {
  const button = event.target.closest('button, a.brand');
  if (!button) return;
  if (button.matches('a.brand')) { event.preventDefault(); navigate('home'); return; }
  if (button.dataset.view) { navigate(button.dataset.view); return; }
  if (button.dataset.filter) { state.filter = button.dataset.filter; navigate('home'); return; }
  if (button.dataset.libraryFilter) { state.libraryFilter = button.dataset.libraryFilter; renderLibrary(); return; }
  if (button.dataset.like) { likeTrack(button.dataset.like); return; }
  if (button.dataset.play) {
    const track = state.tracks.find((item) => item.id === button.dataset.play);
    if (!button.closest('.right-panel')) replaceQueue(getViewTracks(), track?.id);
    appendToQueue(track);
    selectTrack(track);
    return;
  }
  if (button.dataset.mixPlay) {
    const mix = mixes.find((item) => item.id === button.dataset.mixPlay);
    replaceQueue(mix.ids.map((id) => state.tracks.find((track) => track.id === id)).filter(Boolean));
    selectTrack(state.queue[0]);
    return;
  }
  if (button.dataset.queue) {
    const track = state.tracks.find((item) => item.id === button.dataset.queue);
    if (appendToQueue(track)) { renderRight(); toast(`Đã thêm “${track.title}” vào hàng đợi.`); }
    else toast('Bài hát đã có trong hàng đợi.');
    return;
  }
  if (button.dataset.delete) {
    try {
      const id = button.dataset.delete;
      if (state.current.id === id) { player.pause(); selectTrack(sampleTracks[0], false); }
      await removeLocalTrack(id);
      state.tracks = state.tracks.filter((track) => track.id !== id);
      removeFromQueue(id);
      state.likes.delete(id);
      saveSetting('miku-likes', [...state.likes]);
      renderMain(); renderRight(); updatePlayer(); toast('Đã xóa bài hát khỏi thư viện trình duyệt.');
    } catch (error) { toast(error.message); }
    return;
  }
  switch (button.dataset.action) {
    case 'home': state.filter = 'all'; navigate('home'); break;
    case 'import': $('#file-input').click(); break;
    case 'profile': accountPanel.open(); break;
    case 'open-player': expandedPlayer.open(); break;
    case 'search-page': navigate('search'); $('#mobile-search-input')?.focus(); break;
    case 'collapse': state.collapsed = !state.collapsed; $('.workspace').classList.toggle('sidebar-collapsed', state.collapsed); saveSetting('miku-sidebar', state.collapsed); $('[data-action="collapse"]').setAttribute('aria-label', state.collapsed ? 'Mở rộng thư viện' : 'Thu gọn thư viện'); $('[data-action="collapse"]').setAttribute('aria-expanded', !state.collapsed); break;
    case 'library-search': $('#library-search').hidden = !$('#library-search').hidden; if (!$('#library-search').hidden) $('#library-search').focus(); break;
    case 'sort': state.sort = !state.sort; button.innerHTML = `${state.sort ? 'Tên A–Z' : 'Gần đây'} ${icon('sort')}`; renderLibrary(); break;
    case 'play': if (!state.current.src) selectTrack(state.current); else player.toggle(); break;
    case 'play-collection': replaceQueue(getViewTracks()); selectTrack(state.queue[0]); break;
    case 'previous': advance(-1); break;
    case 'next': advance(1); break;
    case 'shuffle': toggleShuffle(); renderRight(); updatePlayer(); toast(state.shuffle ? 'Đã bật phát ngẫu nhiên.' : 'Đã tắt phát ngẫu nhiên.'); break;
    case 'repeat': state.repeat = (state.repeat + 1) % 3; updatePlayer(); toast(['Đã tắt lặp lại.', 'Lặp lại hàng đợi.', 'Lặp lại bài hiện tại.'][state.repeat]); break;
    case 'like-current': likeTrack(state.current.id); break;
    case 'toggle-right': toggleRight(); break;
    case 'open-queue': toggleRight(true); break;
    case 'expand-queue': state.queueExpanded = !state.queueExpanded; renderRight(); break;
    case 'lyrics': toggleRight(true); $('#lyrics-card').scrollIntoView({ behavior: 'smooth', block: 'center' }); break;
    case 'mute': if (state.audio.muted) player.setMuted(false); else if (!state.audio.volume) player.setVolume(.65); else player.setMuted(true); break;
    case 'device': $('#device-popover').hidden = !$('#device-popover').hidden; button.setAttribute('aria-expanded', !$('#device-popover').hidden); break;
    case 'all-mixes': state.filter = 'all'; navigate('home'); $('.mix-section').scrollIntoView({ behavior: 'smooth', block: 'start' }); break;
    case 'fullscreen': try { if (document.fullscreenElement) await document.exitFullscreen(); else await document.documentElement.requestFullscreen(); } catch { toast('Trình duyệt chưa cho phép mở toàn màn hình.'); } break;
  }
});

$('#global-search').addEventListener('input', (event) => {
  state.query = event.target.value.trim(); state.view = state.query ? 'search' : 'home'; renderMain(); updatePlayer();
});
document.addEventListener('input', (event) => { if (event.target.id === 'mobile-search-input') { state.query = event.target.value.trim(); $('#global-search').value = state.query; renderSearchResults(); } });
$('#panel-backdrop').addEventListener('click', () => toggleRight(false));
matchMedia('(max-width: 720px)').addEventListener('change', () => toggleRight(false));
$('#library-search').addEventListener('input', (event) => { state.libraryQuery = event.target.value.trim().toLocaleLowerCase('vi'); renderLibrary(); });
$('#seek').addEventListener('input', (event) => player.seek(Number(event.target.value)));
$('#volume').addEventListener('input', (event) => { const volume = Number(event.target.value); player.setMuted(false); player.setVolume(volume); saveSetting('miku-volume', volume); });
$('#file-input').addEventListener('change', async (event) => {
  if (importing) return;
  importing = true;
  document.querySelectorAll('[data-action="import"]').forEach((button) => { button.disabled = true; });
  try {
    const imported = await importAudioFiles(event.target.files);
    if (!imported.length) { toast('Chọn tệp nhạc MP3, WAV, FLAC, OGG hoặc M4A hợp lệ.'); return; }
    state.tracks.push(...imported);
    navigator.storage?.persist?.().catch(() => {});
    replaceQueue(state.tracks.filter((track) => track.local), imported[0].id);
    navigate('local');
    selectTrack(imported[0], false);
    toast(`Đã lưu ${imported.length} bài hát. Nhấn phát để bắt đầu nghe.`);
  } catch (error) { toast(error.message); }
  finally { importing = false; event.target.value = ''; document.querySelectorAll('[data-action="import"]').forEach((button) => { button.disabled = false; }); }
});
document.addEventListener('keydown', (event) => {
  if (event.key === 'Tab' && state.rightOpen && innerWidth <= 720) {
    const buttons = [...$('#right-panel').querySelectorAll('button')].filter((button) => !button.disabled && button.getClientRects().length);
    if (event.shiftKey && document.activeElement === buttons[0]) { event.preventDefault(); buttons.at(-1)?.focus(); }
    else if (!event.shiftKey && document.activeElement === buttons.at(-1)) { event.preventDefault(); buttons[0]?.focus(); }
  }
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k') { event.preventDefault(); $('#global-search').focus(); return; }
  if (event.key === 'Escape') { $('#device-popover').hidden = true; $('[data-action="device"]').setAttribute('aria-expanded', 'false'); if (innerWidth <= 1150 && state.rightOpen) toggleRight(false); }
  if (event.code === 'Space' && !event.target.matches('input, textarea, button, a, [contenteditable]')) { event.preventDefault(); if (state.current.src) player.toggle(); else selectTrack(state.current); }
});
document.addEventListener('click', (event) => { if (!event.target.closest('.device-wrapper')) { $('#device-popover').hidden = true; $('[data-action="device"]').setAttribute('aria-expanded', 'false'); } });
if ('mediaSession' in navigator) {
  const handlers = { play: () => player.play(), pause: () => player.pause(), previoustrack: () => advance(-1), nexttrack: () => advance(1), seekto: (event) => player.seek(event.seekTime), seekbackward: (event) => player.seek(state.audio.currentTime - (event.seekOffset || 10)), seekforward: (event) => player.seek(state.audio.currentTime + (event.seekOffset || 10)) };
  Object.entries(handlers).forEach(([name, handler]) => { try { navigator.mediaSession.setActionHandler(name, handler); } catch { /* Not every browser exposes every media action. */ } });
}

renderLibrary(); renderMain(); renderRight(); updatePlayer(); toggleRight(state.rightOpen);
loadLibrary().then((tracks) => {
  state.tracks.push(...tracks); renderLibrary();
  if (['local', 'liked', 'library', 'search'].includes(state.view)) renderMain();
  const current = tracks.find((track) => track.id === readSetting('miku-current-track', ''));
  if (current) { replaceQueue(tracks, current.id); selectTrack(current, false); }
}).catch((error) => toast(error.message));

// Production shell is cached after the first visit; imported audio lives in IndexedDB.
if (import.meta.env.PROD && 'serviceWorker' in navigator) {
  window.addEventListener('load', () => navigator.serviceWorker.register('/sw.js').catch(() => {}));
}
