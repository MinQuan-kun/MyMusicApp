import test, { after } from 'node:test';
import assert from 'node:assert/strict';
import { createLocalJWKSet, exportJWK, generateKeyPair, SignJWT } from 'jose';
import { createGoogleAuth, verifyGoogleCredential } from './auth.js';

const clientId = '123456789-miku-test.apps.googleusercontent.com';
const nonce = 'nonce-for-functional-signin-tests';
const { privateKey, publicKey } = await generateKeyPair('RS256');
const publicJwk = { ...await exportJWK(publicKey), kid: 'miku-auth-test', alg: 'RS256', use: 'sig' };
const jwks = { keys: [publicJwk] };
const keySet = createLocalJWKSet(jwks);
const controllers = [];
after(() => { for (const auth of controllers) auth.destroy(); });

async function credential(overrides = {}) {
  const now = Math.floor(Date.now() / 1000);
  return new SignJWT({
    iss: 'https://accounts.google.com', aud: clientId, sub: 'google-user-123',
    iat: now, exp: now + 3600, nonce, email: 'listener@example.test',
    email_verified: true, name: 'Miku Listener', picture: 'https://example.test/avatar.png',
    ...overrides,
  }).setProtectedHeader({ alg: 'RS256', kid: publicJwk.kid }).sign(privateKey);
}

test('verified Google credential produces a local profile without tokens', async () => {
  const token = await credential();
  const profile = await verifyGoogleCredential(token, { clientId, nonce, keySet });
  assert.equal(profile.id, 'google-user-123');
  assert.equal(profile.name, 'Miku Listener');
  assert.equal(profile.emailVerified, true);
  assert.equal(profile.picture, 'https://example.test/avatar.png');
  assert.equal(Object.hasOwn(profile, 'credential'), false);
  assert.equal(Object.hasOwn(profile, 'accessToken'), false);
});

test('rejects wrong audience, issuer, nonce, expiry, authorized party and future issue time', async () => {
  const now = Math.floor(Date.now() / 1000);
  for (const claims of [
    { aud: 'other-client.apps.googleusercontent.com' },
    { iss: 'https://example.test' },
    { nonce: 'nonce-from-another-login' },
    { exp: now - 120 },
    { azp: 'other-client.apps.googleusercontent.com' },
    { iat: now + 120 },
  ]) await assert.rejects(verifyGoogleCredential(await credential(claims), { clientId, nonce, keySet }));
});

test('rejects missing required claims and unsafe avatar URLs', async () => {
  for (const field of ['sub', 'exp', 'iat', 'nonce']) {
    await assert.rejects(verifyGoogleCredential(await credential({ [field]: undefined }), { clientId, nonce, keySet }));
  }
  for (const picture of ['javascript:alert(1)', 'http://example.test/avatar.png', 'not a url']) {
    const profile = await verifyGoogleCredential(await credential({ picture }), { clientId, nonce, keySet });
    assert.equal(profile.picture, '');
  }
});

test('missing client config never loads Google or reports signed-in', async () => {
  const auth = createGoogleAuth();
  controllers.push(auth);
  assert.equal(auth.getState().status, 'not-configured');
  assert.equal(await auth.renderButton(null), false);
  assert.equal(auth.getState().profile, null);
});

test('GIS callback consumes nonce, retries after invalid token and signs out safely', async () => {
  const oldGoogle = globalThis.google;
  const oldFetch = globalThis.fetch;
  let initialize;
  let buttonRenders = 0;
  let disables = 0;
  let failDisable = false;
  let failRender = false;
  const changes = [];
  globalThis.google = { accounts: { id: {
    initialize(options) { initialize = options; },
    renderButton() { buttonRenders += 1; if (failRender) throw new Error('Provider button unavailable'); },
    disableAutoSelect() { disables += 1; if (failDisable) throw new Error('Provider unavailable'); },
    cancel() {},
  } } };
  globalThis.fetch = async (url) => {
    assert.equal(String(url), 'https://www.googleapis.com/oauth2/v3/certs');
    return new Response(JSON.stringify(jwks), { status: 200, headers: { 'content-type': 'application/json' } });
  };
  const container = { isConnected: true, replaceChildren() {}, getBoundingClientRect: () => ({ width: 280 }) };
  const auth = createGoogleAuth({ clientId, onChange: (state) => changes.push(state.status) });
  controllers.push(auth);
  try {
    assert.equal(await auth.renderButton(container), true);
    assert.equal(auth.getState().status, 'signed-out');
    const firstNonce = initialize.nonce;
    await initialize.callback({ credential: await credential({ nonce: 'wrong-nonce' }) });
    assert.equal(auth.getState().status, 'error');
    assert.notEqual(initialize.nonce, firstNonce);
    assert.equal(buttonRenders, 2);
    const successfulCallback = initialize.callback;
    const successfulToken = await credential({ nonce: initialize.nonce });
    await successfulCallback({ credential: successfulToken });
    assert.equal(auth.getState().status, 'signed-in');
    assert.equal(auth.getState().profile.email, 'listener@example.test');
    const copy = auth.getState();
    copy.profile.name = 'mutated';
    assert.equal(auth.getState().profile.name, 'Miku Listener');
    await successfulCallback({ credential: successfulToken });
    assert.equal(changes.filter((value) => value === 'signed-in').length, 1, 'used nonce cannot sign in twice');
    failDisable = true;
    assert.doesNotThrow(() => auth.signOut());
    failDisable = false;
    assert.equal(auth.getState().status, 'signed-out');
    assert.equal(auth.getState().profile, null);
    assert.equal(disables, 1);
    await successfulCallback({ credential: successfulToken });
    assert.equal(auth.getState().status, 'signed-out', 'stale callback cannot restore a signed-out session');
    const inFlightToken = await credential({ nonce: initialize.nonce });
    const inFlight = initialize.callback({ credential: inFlightToken });
    auth.signOut();
    await inFlight;
    assert.equal(auth.getState().status, 'signed-out', 'sign-out during verification cannot resurrect a session');
    assert.equal(auth.getState().profile, null);
    await initialize.callback({ credential: await credential({ nonce: initialize.nonce }) });
    assert.equal(auth.getState().status, 'signed-in');
    failRender = true;
    assert.doesNotThrow(() => auth.signOut());
    assert.equal(auth.getState().profile, null, 'provider rendering error cannot prevent local sign-out');
    assert.equal(auth.getState().status, 'error');
    failRender = false;
    auth.destroy();
    assert.equal(await auth.renderButton(container), false);
  } finally {
    auth.destroy();
    globalThis.fetch = oldFetch;
    if (oldGoogle === undefined) delete globalThis.google;
    else globalThis.google = oldGoogle;
  }
});
