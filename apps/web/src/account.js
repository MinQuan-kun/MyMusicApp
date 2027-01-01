import { createGoogleAuth } from './auth.js';
import { icon } from './icons.js';

const CLIENT_ID = /^\d+-[a-zA-Z0-9_-]+\.apps\.googleusercontent\.com$/;
const readClientId = () => { try { return localStorage.getItem('miku-google-client-id') || ''; } catch { return ''; } };

export function createAccountPanel({ onProfile = () => {} } = {}) {
  const dialog = document.createElement('dialog');
  dialog.className = 'account-dialog';
  dialog.setAttribute('aria-labelledby', 'account-title');
  dialog.innerHTML = `<div class="account-dialog-heading"><span class="eyebrow">KHÔNG GIAN CỦA BẠN</span><button class="icon-button" data-account-close aria-label="Đóng tài khoản">${icon('close')}</button></div>
    <div class="account-emblem">${icon('logo')}</div><h2 id="account-title">Chào bạn, người yêu nhạc.</h2><p class="account-intro">Một tài khoản cho góc nhạc của bạn.<br/>Bạn luôn có thể nghe offline mà không cần đăng nhập.</p>
    <div class="account-profile" hidden><img alt="Ảnh đại diện Google" referrerpolicy="no-referrer"/><strong></strong><span></span><small>Đã đăng nhập trên thiết bị này</small></div>
    <div class="google-button-container"></div><p class="account-status" role="status" aria-live="polite"></p>
    <button class="pill account-retry" hidden>Thử kết nối lại</button><button class="pill account-signout" hidden>Đăng xuất</button><p class="account-privacy">File nhạc và playlist vẫn được lưu trên thiết bị. Đăng nhập hiện chưa đồng bộ dữ liệu lên cloud.</p>
    <button class="pill account-install" hidden>${icon('download')}Cài Miku Music</button>
    <details class="account-setup"><summary>Thiết lập Google cho chủ ứng dụng</summary><p>Tạo OAuth Client ID loại Web application trong Google Cloud, thêm origin của trang này vào Authorized JavaScript origins. Không cần client secret.</p><label for="google-client-id">Google OAuth Client ID công khai</label><input id="google-client-id" type="text" placeholder="…apps.googleusercontent.com" autocomplete="off" spellcheck="false"/><button class="pill account-save">Lưu cấu hình</button><p class="account-setup-result" role="status"></p><a href="https://console.cloud.google.com/auth/clients" target="_blank" rel="noopener noreferrer">Mở Google Cloud ${icon('arrow')}</a><small class="account-origin"></small></details>`;
  document.body.append(dialog);
  const find = (selector) => dialog.querySelector(selector);
  let auth;
  let clientId = '';
  let defaultClientId = '';
  let currentState = { status: 'not-configured', profile: null, error: '' };
  let installPrompt;
  let renderingFor;
  let ready;

  function update(next) {
    currentState = next;
    const signedIn = next.status === 'signed-in' && Boolean(next.profile);
    const profile = next.profile;
    find('.account-profile').hidden = !signedIn;
    find('.account-signout').hidden = !signedIn;
    find('.account-retry').hidden = next.status !== 'error';
    find('.google-button-container').hidden = signedIn || next.status === 'not-configured';
    find('.account-emblem').hidden = signedIn;
    find('#account-title').textContent = signedIn ? 'Góc nhạc của bạn.' : 'Chào bạn, người yêu nhạc.';
    find('.account-intro').hidden = signedIn;
    if (signedIn) {
      find('.account-profile strong').textContent = profile.name;
      find('.account-profile span').textContent = profile.email;
      const picture = find('.account-profile img');
      picture.hidden = !profile.picture;
      if (profile.picture) picture.src = profile.picture;
      else picture.removeAttribute('src');
    } else {
      find('.account-profile img').removeAttribute('src');
      find('.account-profile strong').textContent = '';
      find('.account-profile span').textContent = '';
    }
    const messages = {
      'not-configured': 'Đăng nhập Google chưa được bật. Bạn vẫn có thể dùng đầy đủ thư viện offline.',
      'signed-out': 'Tiếp tục bằng tài khoản Google của bạn.',
      loading: 'Đang kết nối Google…',
      verifying: 'Đang xác nhận tài khoản…',
      'signed-in': 'Kết nối Google thành công.',
    };
    find('.account-status').textContent = next.error || messages[next.status] || 'Không thể kết nối Google. Vui lòng thử lại.';
    find('.account-status').classList.toggle('account-error', next.status === 'error' && Boolean(next.error));
    onProfile(signedIn ? profile : null);
  }

  function configure(value) {
    auth?.destroy();
    clientId = value;
    find('#google-client-id').value = value;
    find('.google-button-container').replaceChildren();
    auth = createGoogleAuth({ clientId, onChange: update, onError: (message) => { find('.account-status').textContent = typeof message === 'string' ? message : message?.message || 'Không thể đăng nhập Google.'; } });
    update(auth.getState());
  }

  async function showButton() {
    const instance = auth;
    if (!instance || !clientId || renderingFor === instance || currentState.status === 'signed-in') return;
    renderingFor = instance;
    try { await instance.renderButton(find('.google-button-container')); }
    catch (error) { if (auth === instance) find('.account-status').textContent = error.message; }
    finally { if (renderingFor === instance) renderingFor = undefined; }
  }

  ready = (async () => {
    let configured = String(import.meta.env.VITE_GOOGLE_CLIENT_ID || '').trim();
    const controller = new AbortController();
    const timeout = setTimeout(() => controller.abort(), 4000);
    try {
      const response = await fetch('/config.json', { cache: 'no-store', signal: controller.signal });
      if (response.ok) {
        const config = await response.json();
        if (!configured && typeof config.googleClientId === 'string' && CLIENT_ID.test(config.googleClientId.trim())) configured = config.googleClientId.trim();
      }
    } catch { /* Account setup is optional; offline music remains available. */ }
    finally { clearTimeout(timeout); }
    defaultClientId = configured;
    configure(readClientId() || defaultClientId);
  })();

  async function open() {
    if (!dialog.open) dialog.showModal();
    await ready;
    if (dialog.open) await showButton();
  }
  find('[data-account-close]').addEventListener('click', () => dialog.close());
  dialog.addEventListener('click', (event) => { if (event.target === dialog) { const bounds = dialog.getBoundingClientRect(); if (event.clientX < bounds.left || event.clientX > bounds.right || event.clientY < bounds.top || event.clientY > bounds.bottom) dialog.close(); } });
  find('.account-signout').addEventListener('click', async () => { await auth?.signOut(); await showButton(); });
  find('.account-retry').addEventListener('click', () => showButton());
  find('.account-save').addEventListener('click', async () => {
    const value = find('#google-client-id').value.trim();
    const result = find('.account-setup-result');
    if (value && !CLIENT_ID.test(value)) { result.textContent = 'Client ID chưa đúng định dạng Google OAuth. Không nhập client secret.'; return; }
    let persisted = true;
    try { if (value) localStorage.setItem('miku-google-client-id', value); else localStorage.removeItem('miku-google-client-id'); }
    catch { persisted = false; }
    configure(value || defaultClientId);
    result.textContent = !persisted ? 'Trình duyệt không cho lưu cấu hình. Cấu hình chỉ áp dụng trong lần mở này.' : value ? 'Đã lưu Client ID công khai trên trình duyệt này.' : 'Đã xóa cấu hình riêng và dùng cấu hình mặc định của bản web.';
    await showButton();
  });
  find('.account-origin').textContent = `Origin cần đăng ký: ${location.origin}`;
  window.addEventListener('beforeinstallprompt', (event) => { event.preventDefault(); installPrompt = event; find('.account-install').hidden = false; });
  window.addEventListener('appinstalled', () => { installPrompt = undefined; find('.account-install').hidden = true; });
  find('.account-install').addEventListener('click', async () => { if (!installPrompt) return; await installPrompt.prompt(); await installPrompt.userChoice; installPrompt = undefined; find('.account-install').hidden = true; });
  return { open, close: () => dialog.close() };
}
