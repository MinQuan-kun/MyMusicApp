import { icon } from './icons.js';

const formatTime = (seconds) => `${Math.floor((seconds || 0) / 60)}:${String(Math.floor((seconds || 0) % 60)).padStart(2, '0')}`;

export function createExpandedPlayer({ onSeek, onVolume } = {}) {
  const dialog = document.createElement('dialog');
  dialog.className = 'expanded-player';
  dialog.setAttribute('aria-labelledby', 'expanded-title');
  const control = (action, label, symbol, extra = '') => `<button class="icon-button" data-action="${action}" aria-label="${label}" ${extra}>${icon(symbol)}</button>`;
  dialog.innerHTML = `<div class="expanded-content"><div class="expanded-header"><button class="icon-button" data-dismiss-player aria-label="Thu nhỏ trình phát">${icon('arrowDown')}</button><div><span class="eyebrow">ĐANG PHÁT TỪ</span><strong>Thư viện của bạn</strong></div>${control('open-queue', 'Mở hàng đợi', 'queue')}</div>
    <div class="expanded-art"><img alt="Ảnh bìa bài đang chọn"/><span>${icon('logo')}MIKU MUSIC</span></div>
    <div class="expanded-track"><div><h2 id="expanded-title"></h2><p class="expanded-artist"></p></div>${control('like-current', 'Thích bài đang chọn', 'heart')}</div><span class="expanded-sample">BẢN MẪU GIAO DIỆN · NHẬP FILE ĐỂ NGHE THẬT</span>
    <div class="expanded-timeline"><input class="range" type="range" min="0" max="1" value="0" step="0.1" aria-label="Tua bài hát" disabled/><div><span class="expanded-elapsed">0:00</span><span class="expanded-duration">0:00</span></div></div>
    <div class="expanded-controls">${control('shuffle', 'Phát ngẫu nhiên', 'shuffle', 'aria-pressed="false"')}${control('previous', 'Bài trước', 'previous')}<button class="expanded-play" data-action="play" aria-label="Phát">${icon('play')}</button>${control('next', 'Bài tiếp theo', 'next')}${control('repeat', 'Lặp lại: tắt', 'repeat', 'aria-pressed="false"')}</div>
    <p class="expanded-error" role="status" hidden></p><div class="expanded-volume">${control('mute', 'Tắt âm', 'volume')}<input class="range" type="range" min="0" max="1" step="0.01" value="0.65" aria-label="Âm lượng trình phát"/><span>Âm lượng</span></div>
    <div class="expanded-bottom"><button class="icon-button" data-expanded-device aria-label="Thông tin thiết bị phát" aria-expanded="false">${icon('device')}</button><span>Trên thiết bị này</span><button class="pill" data-action="open-queue">${icon('queue')}Hàng đợi</button></div><p class="expanded-device-info" hidden>Nhạc đang phát trong trình duyệt này. File đã nhập được lưu cục bộ để nghe offline.</p></div>`;
  document.body.append(dialog);
  // Cache DOM refs once instead of re-querying on every timeupdate tick.
  const els = {
    dismiss: dialog.querySelector('[data-dismiss-player]'),
    deviceBtn: dialog.querySelector('[data-expanded-device]'),
    deviceInfo: dialog.querySelector('.expanded-device-info'),
    art: dialog.querySelector('.expanded-art img'),
    title: dialog.querySelector('#expanded-title'),
    artist: dialog.querySelector('.expanded-artist'),
    source: dialog.querySelector('.expanded-header strong'),
    sample: dialog.querySelector('.expanded-sample'),
    error: dialog.querySelector('.expanded-error'),
    like: dialog.querySelector('[data-action="like-current"]'),
    play: dialog.querySelector('[data-action="play"]'),
    elapsed: dialog.querySelector('.expanded-elapsed'),
    duration: dialog.querySelector('.expanded-duration'),
    seek: dialog.querySelector('.expanded-timeline input'),
    volume: dialog.querySelector('.expanded-volume input'),
    mute: dialog.querySelector('[data-action="mute"]'),
    shuffle: dialog.querySelector('[data-action="shuffle"]'),
    repeat: dialog.querySelector('[data-action="repeat"]'),
  };
  let lastPayload = null;
  let lastPlaying = null;
  let lastMuted = null;

  els.dismiss.addEventListener('click', () => dialog.close());
  els.deviceBtn.addEventListener('click', (event) => {
    els.deviceInfo.hidden = !els.deviceInfo.hidden;
    event.currentTarget.setAttribute('aria-expanded', !els.deviceInfo.hidden);
  });
  els.seek.addEventListener('input', (event) => onSeek?.(Number(event.target.value)));
  els.volume.addEventListener('input', (event) => onVolume?.(Number(event.target.value)));

  function paintProgress(track, audio) {
    if (!dialog.open) return;
    const duration = audio.duration || track.duration || 0;
    els.elapsed.textContent = formatTime(audio.currentTime);
    els.duration.textContent = formatTime(duration);
    els.seek.max = duration || 1;
    els.seek.value = audio.currentTime;
    els.seek.disabled = !track.src || !audio.duration;
    els.seek.style.setProperty('--fill', `${duration ? audio.currentTime / duration * 100 : 0}%`);
  }

  function paintFull(payload) {
    const { track, audio, liked, shuffle, repeat } = payload;
    if (els.art.getAttribute('src') !== track.art) els.art.src = track.art;
    els.title.textContent = track.title;
    els.artist.textContent = track.artist;
    els.source.textContent = track.local ? 'Nhạc trên thiết bị' : 'Miku Daily Mix';
    els.sample.hidden = track.local;
    els.error.textContent = audio.error;
    els.error.hidden = !audio.error;
    els.like.classList.toggle('is-liked', liked);
    els.like.setAttribute('aria-pressed', liked);
    els.like.setAttribute('aria-label', liked ? 'Bỏ thích bài đang chọn' : 'Thích bài đang chọn');
    if (lastPlaying !== audio.playing) {
      els.play.innerHTML = icon(audio.playing ? 'pause' : 'play');
      els.play.setAttribute('aria-label', audio.playing ? 'Tạm dừng' : 'Phát');
      lastPlaying = audio.playing;
    }
    paintProgress(track, audio);
    els.volume.value = audio.muted ? 0 : audio.volume;
    els.volume.style.setProperty('--fill', `${audio.muted ? 0 : audio.volume * 100}%`);
    const isMuted = audio.muted || !audio.volume;
    if (lastMuted !== isMuted) {
      els.mute.innerHTML = icon(isMuted ? 'muted' : 'volume');
      els.mute.setAttribute('aria-label', isMuted ? 'Bật âm' : 'Tắt âm');
      lastMuted = isMuted;
    }
    els.shuffle.classList.toggle('active-control', shuffle);
    els.shuffle.setAttribute('aria-pressed', shuffle);
    els.repeat.classList.toggle('active-control', repeat > 0);
    els.repeat.setAttribute('aria-pressed', repeat > 0);
    els.repeat.setAttribute('aria-label', `Lặp lại: ${['tắt', 'hàng đợi', 'một bài'][repeat]}`);
    els.repeat.dataset.repeat = repeat;
  }

  return {
    open() {
      if (!dialog.open) {
        dialog.showModal();
        if (lastPayload) paintFull(lastPayload);
      }
    },
    close() { if (dialog.open) dialog.close(); },
    updateProgress(track, audio) {
      if (lastPayload) lastPayload.audio = audio;
      paintProgress(track, audio);
    },
    update(payload) {
      lastPayload = payload;
      if (dialog.open) paintFull(payload);
    },
  };
}
