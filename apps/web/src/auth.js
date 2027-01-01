import { createRemoteJWKSet, jwtVerify } from 'jose';

const GOOGLE_SCRIPT = 'https://accounts.google.com/gsi/client';
const GOOGLE_ISSUERS = ['https://accounts.google.com', 'accounts.google.com'];
const GOOGLE_KEYS = createRemoteJWKSet(new URL('https://www.googleapis.com/oauth2/v3/certs'), {
  timeoutDuration: 10_000,
});
const CLIENT_ID = /^[A-Za-z0-9_-]+\.apps\.googleusercontent\.com$/;
let scriptPromise;

function messageFor(error) {
  if (error?.code === 'ERR_JWT_EXPIRED') return 'Thông tin đăng nhập đã hết hạn. Hãy đăng nhập lại.';
  if (error?.name === 'TypeError' || error?.code === 'ERR_JWKS_TIMEOUT') {
    return 'Không thể kết nối Google. Kiểm tra mạng rồi thử lại.';
  }
  return 'Không thể xác minh tài khoản Google. Hãy thử đăng nhập lại.';
}

function loadGoogleIdentity() {
  if (globalThis.google?.accounts?.id) return Promise.resolve(globalThis.google.accounts.id);
  if (scriptPromise) return scriptPromise;

  scriptPromise = new Promise((resolve, reject) => {
    const script = document.createElement('script');
    script.src = GOOGLE_SCRIPT;
    script.async = true;
    script.defer = true;
    script.dataset.mikuGoogleIdentity = 'true';
    const timer = setTimeout(() => finish(new Error('Google không phản hồi. Kiểm tra mạng rồi thử lại.')), 12_000);
    function finish(error) {
      clearTimeout(timer);
      script.onload = null;
      script.onerror = null;
      if (error) { script.remove(); reject(error); }
      else resolve(globalThis.google.accounts.id);
    }
    script.onload = () => {
      if (globalThis.google?.accounts?.id) finish();
      else finish(new Error('Không thể tải đăng nhập Google. Hãy thử lại.'));
    };
    script.onerror = () => finish(new Error('Không thể tải Google. Kiểm tra mạng hoặc trình chặn nội dung rồi thử lại.'));
    document.head.append(script);
  }).catch((error) => { scriptPromise = undefined; throw error; });
  return scriptPromise;
}

function createNonce() {
  const bytes = crypto.getRandomValues(new Uint8Array(32));
  return btoa(String.fromCharCode(...bytes)).replaceAll('+', '-').replaceAll('/', '_').replaceAll('=', '');
}

function profilePicture(value) {
  if (typeof value !== 'string' || value.length > 2048) return '';
  try {
    const url = new URL(value);
    return url.protocol === 'https:' ? url.href : '';
  } catch { return ''; }
}

/** Verify Google's signed credential. This local profile grants no server permissions. */
export async function verifyGoogleCredential(credential, { clientId, nonce, keySet = GOOGLE_KEYS } = {}) {
  if (!CLIENT_ID.test(clientId || '') || typeof nonce !== 'string' || nonce.length < 16) {
    throw new Error('Thiếu cấu hình hoặc yêu cầu đăng nhập hợp lệ.');
  }
  if (typeof credential !== 'string' || credential.length > 16_384) throw new Error('Thông tin đăng nhập không hợp lệ.');

  const { payload } = await jwtVerify(credential, keySet, {
    algorithms: ['RS256'],
    issuer: GOOGLE_ISSUERS,
    audience: clientId,
    requiredClaims: ['sub', 'exp', 'iat', 'nonce'],
    maxTokenAge: '1 hour',
    clockTolerance: 5,
  });
  if (payload.nonce !== nonce || typeof payload.sub !== 'string' || !payload.sub || payload.exp * 1000 <= Date.now()
    || (payload.azp !== undefined && payload.azp !== clientId)) {
    throw new Error('Yêu cầu đăng nhập không còn hợp lệ.');
  }

  return {
    id: payload.sub,
    name: typeof payload.name === 'string' ? payload.name.slice(0, 200) : 'Người nghe Miku Music',
    email: typeof payload.email === 'string' ? payload.email.slice(0, 320) : '',
    emailVerified: payload.email_verified === true,
    picture: profilePicture(payload.picture),
    expiresAt: payload.exp * 1000,
  };
}

/**
 * Lazy Google Identity Services sign-in for this device's local profile.
 * State: {status, profile, error}; no credentials or profile are persisted.
 * Keep the button container mounted while loading; onChange only updates status UI.
 */
export function createGoogleAuth({ clientId = '', onChange = () => {}, onError = () => {} } = {}) {
  const configuredId = String(clientId).trim();
  const configured = CLIENT_ID.test(configuredId);
  let state = {
    status: configured ? 'signed-out' : 'not-configured',
    profile: null,
    error: configured ? '' : 'Đăng nhập Google chưa được cấu hình cho bản này.',
  };
  let destroyed = false;
  let generation = 0;
  let nonce;
  let verifying = false;
  let expirationTimer;
  let buttonContainer;

  function getState() { return { ...state, profile: state.profile ? { ...state.profile } : null }; }
  function update(patch) {
    if (destroyed) return;
    state = { ...state, ...patch };
    onChange(getState());
  }
  function report(error, fallback) {
    const message = fallback || messageFor(error);
    update({ status: 'error', profile: null, error: message });
    onError(message);
  }
  function mountButton(identity, container, request) {
    nonce = createNonce();
    identity.initialize({
      client_id: configuredId,
      nonce,
      callback: (response) => receiveCredential(response, request),
      auto_select: false,
      ux_mode: 'popup',
      context: 'signin',
      itp_support: true,
    });
    container.replaceChildren();
    identity.renderButton(container, {
      type: 'standard',
      theme: 'outline',
      size: 'large',
      shape: 'pill',
      text: 'continue_with',
      logo_alignment: 'left',
      locale: 'vi',
      width: Math.min(400, Math.max(200, Math.floor(container.getBoundingClientRect().width || 280))),
    });
  }

  async function receiveCredential(response, request) {
    if (destroyed || request !== generation || verifying || !nonce) return;
    // Consume before the asynchronous verification so a callback cannot be replayed.
    const expectedNonce = nonce;
    nonce = undefined;
    verifying = true;
    update({ status: 'verifying', error: '', profile: null });
    try {
      const profile = await verifyGoogleCredential(response?.credential, { clientId: configuredId, nonce: expectedNonce });
      if (destroyed || request !== generation) return;
      clearTimeout(expirationTimer);
      expirationTimer = setTimeout(() => {
        signOut();
        if (!destroyed) update({ error: 'Phiên đăng nhập đã hết hạn. Hãy đăng nhập lại.' });
      }, Math.max(0, profile.expiresAt - Date.now()));
      update({ status: 'signed-in', profile, error: '' });
    } catch (error) {
      if (destroyed || request !== generation) return;
      // A fresh nonce and button allow retry without trusting the failed credential.
      if (buttonContainer?.isConnected && globalThis.google?.accounts?.id) {
        try { mountButton(globalThis.google.accounts.id, buttonContainer, request); }
        catch { /* The dialog's retry action can reload the Google button. */ }
      }
      report(error);
    } finally {
      if (request === generation) verifying = false;
    }
  }

  async function renderButton(container) {
    if (destroyed) return false;
    if (!configured) { update({ status: 'not-configured' }); return false; }
    if (globalThis.isSecureContext === false) {
      report(null, 'Đăng nhập Google cần kết nối HTTPS hoặc địa chỉ localhost.');
      return false;
    }
    if (!container || typeof container.replaceChildren !== 'function') throw new TypeError('Cần vùng hiển thị nút đăng nhập Google.');
    if (state.profile) return true;
    buttonContainer = container;
    const request = ++generation;
    verifying = false;
    nonce = undefined;
    update({ status: 'loading', error: '' });
    try {
      const identity = await loadGoogleIdentity();
      if (destroyed || request !== generation || !container.isConnected) return false;
      mountButton(identity, container, request);
      update({ status: 'signed-out', error: '' });
      return true;
    } catch (error) {
      if (!destroyed && request === generation) report(error, error.message);
      return false;
    }
  }

  function signOut() {
    if (destroyed) return;
    generation += 1;
    verifying = false;
    nonce = undefined;
    clearTimeout(expirationTimer);
    const identity = globalThis.google?.accounts?.id;
    // Local sign-out must succeed even if the external Google UI has failed.
    update({ status: configured ? 'signed-out' : 'not-configured', profile: null, error: configured ? '' : state.error });
    try { identity?.disableAutoSelect(); } catch { /* Local profile is already cleared. */ }
    if (configured && buttonContainer?.isConnected && identity) {
      try { mountButton(identity, buttonContainer, generation); }
      catch { report(null, 'Đã đăng xuất. Không thể tải lại nút Google; hãy thử lại.'); }
    }
  }

  function destroy() {
    if (destroyed) return;
    destroyed = true;
    generation += 1;
    nonce = undefined;
    clearTimeout(expirationTimer);
    buttonContainer = undefined;
    state = { status: configured ? 'signed-out' : 'not-configured', profile: null, error: '' };
    try { globalThis.google?.accounts?.id?.cancel(); } catch { /* Provider UI cannot keep a local session alive. */ }
  }

  return { renderButton, signOut, getState, destroy };
}
