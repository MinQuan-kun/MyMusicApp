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
  const find = (selector) => dialog.querySelector(selector);
  find('[data-dismiss-player]').addEventListener('click', () => dialog.close());
  find('[data-expanded-device]').addEventListener('click', (event) => { const info = find('.expanded-device-info'); info.hidden = !info.hidden; event.currentTarget.setAttribute('aria-expanded', !info.hidden); });
  find('.expanded-timeline input').addEventListener('input', (event) => onSeek?.(Number(event.target.value)));
  find('.expanded-volume input').addEventListener('input', (event) => onVolume?.(Number(event.target.value)));
  return {
    open() { if (!dialog.open) dialog.showModal(); },
    close() { if (dialog.open) dialog.close(); },
    update({ track, audio, liked, shuffle, repeat }) {
      const duration = audio.duration || track.duration || 0;
      find('.expanded-art img').src = track.art;
      find('#expanded-title').textContent = track.title;
      find('.expanded-artist').textContent = track.artist;
      find('.expanded-header strong').textContent = track.local ? 'Nhạc trên thiết bị' : 'Miku Daily Mix';
      find('.expanded-sample').hidden = track.local;
      find('.expanded-error').textContent = audio.error;
      find('.expanded-error').hidden = !audio.error;
      const like = find('[data-action="like-current"]');
      like.classList.toggle('is-liked', liked);
      like.setAttribute('aria-pressed', liked);
      like.setAttribute('aria-label', liked ? 'Bỏ thích bài đang chọn' : 'Thích bài đang chọn');
      find('[data-action="play"]').innerHTML = icon(audio.playing ? 'pause' : 'play');
      find('[data-action="play"]').setAttribute('aria-label', audio.playing ? 'Tạm dừng' : 'Phát');
      find('.expanded-elapsed').textContent = formatTime(audio.currentTime);
      find('.expanded-duration').textContent = formatTime(duration);
      const seek = find('.expanded-timeline input');
      seek.max = duration || 1;
      seek.value = audio.currentTime;
      seek.disabled = !track.src || !audio.duration;
      seek.style.setProperty('--fill', `${duration ? audio.currentTime / duration * 100 : 0}%`);
      const volume = find('.expanded-volume input');
      volume.value = audio.muted ? 0 : audio.volume;
      volume.style.setProperty('--fill', `${audio.muted ? 0 : audio.volume * 100}%`);
      const mute = find('[data-action="mute"]');
      mute.innerHTML = icon(audio.muted || !audio.volume ? 'muted' : 'volume');
      mute.setAttribute('aria-label', audio.muted || !audio.volume ? 'Bật âm' : 'Tắt âm');
      find('[data-action="shuffle"]').classList.toggle('active-control', shuffle);
      find('[data-action="shuffle"]').setAttribute('aria-pressed', shuffle);
      const repeatButton = find('[data-action="repeat"]');
      repeatButton.classList.toggle('active-control', repeat > 0);
      repeatButton.setAttribute('aria-pressed', repeat > 0);
      repeatButton.setAttribute('aria-label', `Lặp lại: ${['tắt', 'hàng đợi', 'một bài'][repeat]}`);
      repeatButton.dataset.repeat = repeat;
    },
  };
}
