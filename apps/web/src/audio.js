/**
 * Small HTMLAudioElement controller. `load(track)` accepts a track with a `src`
 * (including local blob URLs) and returns whether it has a playable source.
 * `play()` / `toggle()` resolve to a success boolean; `onState` reports actual
 * media state, and `onEnded` lets the caller advance its own queue.
 * The caller owns blob URLs and should revoke them when no longer needed.
 */
export function createAudioPlayer({ onState = () => {}, onEnded = () => {} } = {}) {
  const audio = new Audio();
  audio.preload = 'metadata';
  audio.volume = 0.65;

  let source = '';
  let error = '';
  let generation = 0;
  let playRequest = 0;
  let destroyed = false;
  const listeners = [];

  const finiteTime = (value) => Number.isFinite(value) && value > 0 ? value : 0;
  const state = () => ({
    playing: Boolean(source) && !audio.paused && !audio.ended,
    currentTime: finiteTime(audio.currentTime),
    duration: finiteTime(audio.duration),
    volume: audio.volume,
    muted: audio.muted,
    error,
  });
  const emit = (kind = 'state') => {
    if (!destroyed) onState(state(), kind);
  };
  const listen = (event, handler) => {
    audio.addEventListener(event, handler);
    listeners.push([event, handler]);
  };

  for (const event of ['play', 'playing', 'pause', 'loadedmetadata', 'durationchange', 'seeked', 'volumechange', 'emptied']) {
    listen(event, () => emit(event));
  }
  listen('timeupdate', () => emit('timeupdate'));
  listen('error', () => {
    if (!source || !audio.error) return;
    error = audio.error.code === 2
      ? 'Không thể đọc tệp nhạc. Vui lòng nhập lại tệp.'
      : 'Không thể phát định dạng này. Hãy thử tệp MP3, WAV hoặc OGG.';
    emit();
  });
  listen('ended', () => {
    emit();
    if (!destroyed && source) onEnded();
  });

  function load(track) {
    if (destroyed) return false;
    generation += 1;
    playRequest += 1;
    source = '';
    error = '';
    audio.pause();
    audio.removeAttribute('src');

    const nextSource = typeof track?.src === 'string' ? track.src.trim() : '';
    if (!nextSource) {
      audio.load();
      error = 'Đây là bài mẫu giao diện. Nhập nhạc của bạn để nghe.';
      emit();
      return false;
    }

    source = nextSource;
    audio.src = source;
    audio.load();
    emit();
    return true;
  }

  async function play() {
    if (destroyed) return false;
    if (!source) {
      error = 'Nhập tệp nhạc từ thiết bị để bắt đầu nghe.';
      emit();
      return false;
    }

    const currentGeneration = generation;
    const request = ++playRequest;
    try {
      await audio.play();
      if (destroyed || currentGeneration !== generation || request !== playRequest) return false;
      error = '';
      emit();
      return !audio.paused;
    } catch (cause) {
      // A pause or source switch can reject an earlier play promise normally.
      if (destroyed || currentGeneration !== generation || request !== playRequest) return false;
      if (cause?.name !== 'AbortError') {
        error = cause?.name === 'NotAllowedError'
          ? 'Nhấn nút phát để trình duyệt cho phép phát nhạc.'
          : 'Không thể phát tệp này. Hãy thử một tệp nhạc khác.';
      }
      emit();
      return false;
    }
  }

  function pause() {
    if (destroyed) return;
    playRequest += 1;
    audio.pause();
    emit();
  }

  async function toggle() {
    if (destroyed) return false;
    if (audio.paused) return play();
    pause();
    return true;
  }

  function seek(seconds) {
    if (destroyed || !source || !Number.isFinite(seconds)) return false;
    const duration = finiteTime(audio.duration);
    if (!duration) return false;
    try {
      audio.currentTime = Math.max(0, Math.min(seconds, duration));
      emit();
      return true;
    } catch {
      return false;
    }
  }

  function setVolume(value) {
    if (destroyed || !Number.isFinite(value)) return;
    audio.volume = Math.max(0, Math.min(1, value));
    emit();
  }

  function setMuted(value) {
    if (destroyed) return;
    audio.muted = Boolean(value);
    emit();
  }

  function destroy() {
    if (destroyed) return;
    destroyed = true;
    generation += 1;
    playRequest += 1;
    for (const [event, handler] of listeners) audio.removeEventListener(event, handler);
    audio.pause();
    audio.removeAttribute('src');
    audio.load();
    source = '';
  }

  emit();
  return { load, play, pause, toggle, seek, setVolume, setMuted, destroy, get audio() { return audio; } };
}
