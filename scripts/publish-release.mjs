#!/usr/bin/env node
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { createReadStream, openAsBlob } from 'node:fs';
import { readFile, realpath, stat } from 'node:fs/promises';
import path from 'node:path';

const API = 'https://api.github.com';
const API_VERSION = '2022-11-28';
let secretForRedaction = '';
let draftUrl = '';

const usage = `Tạo GitHub release sau khi đã kiểm tra và push commit.

node scripts/publish-release.mjs --tag v0.2.0 --target <full-commit-sha> \
  --notes dist/release-notes.md --asset dist/android/Miku-Music.apk \
  --asset dist/Miku-Music-Web.zip --asset dist/SHA256SUMS.txt [--prerelease]

Tùy chọn: --repo owner/repo (mặc định từ origin), --title "Tên release",
          --dry-run (chỉ kiểm tra file và in kế hoạch, không mạng/đăng nhập).

Xác thực: GH_TOKEN, GITHUB_TOKEN hoặc Git credential helper đã đăng nhập GitHub.
Script tạo bản nháp, tải đủ assets rồi mới công bố. Không ghi đè release có sẵn.`;

function parseArguments(args) {
  const result = { assets: [], prerelease: false, dryRun: false };
  const names = { '--tag': 'tag', '--target': 'target', '--notes': 'notes', '--repo': 'repo', '--title': 'title' };
  for (let index = 0; index < args.length; index += 1) {
    const argument = args[index];
    if (argument === '--help' || argument === '-h') return { help: true };
    if (argument === '--prerelease') { result.prerelease = true; continue; }
    if (argument === '--dry-run') { result.dryRun = true; continue; }
    const name = names[argument];
    if (!name && argument !== '--asset') throw new Error(`Tùy chọn không hỗ trợ: ${argument}`);
    const value = args[++index];
    if (!value || value.startsWith('--')) throw new Error(`Thiếu giá trị cho ${argument}.`);
    if (argument === '--asset') result.assets.push(value);
    else {
      if (result[name] !== undefined) throw new Error(`Không lặp lại ${argument}.`);
      result[name] = value;
    }
  }
  for (const name of ['tag', 'target', 'notes']) if (!result[name]) throw new Error(`Cần --${name}.`);
  if (!result.assets.length) throw new Error('Cần ít nhất một --asset.');
  if (!/^[a-fA-F0-9]{40}$/.test(result.target)) throw new Error('--target phải là SHA commit đầy đủ 40 ký tự.');
  result.target = result.target.toLowerCase();
  try {
    execFileSync('git', ['check-ref-format', `refs/tags/${result.tag}`], { stdio: 'ignore' });
  } catch { throw new Error('Tên tag không hợp lệ.'); }
  if (result.tag.startsWith('-')) throw new Error('Tên tag không được bắt đầu bằng dấu -.');
  if (!result.repo) {
    let remote;
    try { remote = execFileSync('git', ['remote', 'get-url', 'origin'], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] }).trim(); }
    catch { throw new Error('Không đọc được origin. Hãy truyền --repo owner/repo.'); }
    const match = remote.match(/^(?:https:\/\/github\.com\/|git@github\.com:)([^/]+\/[^/]+?)(?:\.git)?$/);
    if (!match) throw new Error('Origin phải thuộc github.com, hoặc truyền --repo owner/repo.');
    result.repo = match[1];
  }
  if (!/^[A-Za-z0-9](?:[A-Za-z0-9-]{0,38})\/[A-Za-z0-9_.-]+$/.test(result.repo)) throw new Error('--repo không hợp lệ.');
  result.title ||= `Miku Music ${result.tag}`;
  return result;
}

async function digest(filename) {
  const hash = createHash('sha256');
  for await (const chunk of createReadStream(filename)) hash.update(chunk);
  return hash.digest('hex');
}

async function prepare(options) {
  const notes = (await readFile(options.notes, 'utf8')).trim();
  if (!notes) throw new Error('Release notes đang trống.');
  const names = new Set();
  const files = new Set();
  const assets = [];
  for (const filename of options.assets) {
    const resolved = await realpath(filename);
    const details = await stat(resolved);
    if (!details.isFile() || details.size === 0) throw new Error(`Asset không phải tệp có dữ liệu: ${filename}`);
    if (details.size >= 2 * 1024 ** 3) throw new Error(`Asset vượt giới hạn 2 GiB của GitHub: ${filename}`);
    const name = path.basename(resolved);
    if (names.has(name.toLowerCase()) || files.has(resolved.toLowerCase())) throw new Error(`Asset bị trùng tên hoặc đường dẫn: ${name}`);
    if (/[\r\n]/.test(name)) throw new Error('Tên asset không được chứa ký tự xuống dòng.');
    names.add(name.toLowerCase()); files.add(resolved.toLowerCase());
    assets.push({ filename: resolved, name, size: details.size, sha256: await digest(resolved) });
  }
  return { notes, assets };
}

function credentials() {
  let token = (process.env.GH_TOKEN || process.env.GITHUB_TOKEN || '').trim();
  if (!token) {
    try {
      const response = execFileSync('git', ['credential', 'fill'], {
        input: 'protocol=https\nhost=github.com\n\n',
        encoding: 'utf8', stdio: ['pipe', 'pipe', 'pipe'], timeout: 15000,
        env: { ...process.env, GIT_TERMINAL_PROMPT: '0', GCM_INTERACTIVE: 'never' },
      });
      token = response.split(/\r?\n/).find((line) => line.startsWith('password='))?.slice('password='.length).trim() || '';
    } catch { /* No credential output, stderr or helper exception is printed. */ }
  }
  if (!token || /[\r\n]/.test(token)) throw new Error('Chưa có đăng nhập GitHub. Thiết lập GH_TOKEN hoặc đăng nhập bằng Git credential helper.');
  secretForRedaction = token;
  return token;
}

function apiClient(token) {
  return async function request(url, { method = 'GET', body, contentType = 'application/json', allowNotFound = false } = {}) {
    const address = new URL(url);
    if (address.protocol !== 'https:' || address.username || address.password || !['api.github.com', 'uploads.github.com'].includes(address.hostname) || address.port) throw new Error('GitHub trả về endpoint không được hỗ trợ.');
    let response;
    try {
      response = await fetch(address, {
        method, redirect: 'error', signal: AbortSignal.timeout(method === 'POST' && address.hostname === 'uploads.github.com' ? 300000 : 60000),
        headers: {
          Accept: 'application/vnd.github+json', Authorization: `Bearer ${token}`,
          'X-GitHub-Api-Version': API_VERSION, 'User-Agent': 'Miku-Music-Release',
          ...(body !== undefined ? { 'Content-Type': contentType } : {}),
        },
        body: body === undefined ? undefined : body instanceof Blob ? body : JSON.stringify(body),
      });
    } catch { throw new Error('Không kết nối được GitHub. Kiểm tra mạng và trạng thái bản nháp trước khi thử lại.'); }
    if (response.status === 404 && allowNotFound) return null;
    let result;
    try { result = await response.json(); } catch { result = {}; }
    if (!response.ok) throw new Error(`GitHub HTTP ${response.status}: ${String(result.message || response.statusText).slice(0, 240)}`);
    return result;
  };
}

async function publish(options, prepared) {
  const api = apiClient(credentials());
  const repoBase = `${API}/repos/${options.repo}`;
  const existing = await api(`${repoBase}/releases/tags/${encodeURIComponent(options.tag)}`, { allowNotFound: true });
  if (existing) throw new Error(`Release ${options.tag} đã tồn tại. Không ghi đè; hãy kiểm tra trên GitHub hoặc chọn tag mới.`);
  const commit = await api(`${repoBase}/commits/${options.target}`);
  if (commit.sha !== options.target) throw new Error('Commit đích chưa có trong repository GitHub. Hãy push commit trước.');
  const ref = await api(`${repoBase}/git/ref/tags/${encodeURIComponent(options.tag)}`, { allowNotFound: true });
  if (ref) {
    let object = ref.object;
    for (let depth = 0; object?.type === 'tag' && depth < 5; depth += 1) {
      const tag = await api(`${repoBase}/git/tags/${object.sha}`);
      object = tag.object;
    }
    if (object?.type !== 'commit' || object.sha !== options.target) throw new Error('Tag đã trỏ sang commit khác. Script không thay thế tag.');
  }
  const draft = await api(`${repoBase}/releases`, {
    method: 'POST', body: { tag_name: options.tag, target_commitish: options.target, name: options.title, body: prepared.notes, draft: true, prerelease: options.prerelease },
  });
  if (!Number.isSafeInteger(draft.id) || draft.id < 1) throw new Error('GitHub không trả về ID release hợp lệ; hãy kiểm tra mục Releases.');
  // Construct the upload endpoint ourselves instead of forwarding credentials to a response URL.
  draftUrl = `https://github.com/${options.repo}/releases`;
  console.log(`Đã tạo bản nháp ${options.tag}.`);
  for (const asset of prepared.assets) {
    const blob = await openAsBlob(asset.filename, { type: 'application/octet-stream' });
    if (blob.size !== asset.size) throw new Error(`Asset đã thay đổi sau khi kiểm tra: ${asset.name}`);
    const uploaded = await api(`https://uploads.github.com/repos/${options.repo}/releases/${draft.id}/assets?name=${encodeURIComponent(asset.name)}`, { method: 'POST', body: blob, contentType: 'application/octet-stream' });
    if (uploaded.state !== 'uploaded' || uploaded.size !== asset.size) throw new Error(`Tải asset chưa hoàn tất: ${asset.name}`);
    if (uploaded.digest && uploaded.digest !== `sha256:${asset.sha256}`) throw new Error(`Checksum asset trên GitHub không khớp: ${asset.name}`);
    console.log(`Đã tải ${asset.name} (${asset.size} byte).`);
  }
  const published = await api(`${repoBase}/releases/${draft.id}`, { method: 'PATCH', body: { draft: false } });
  if (published.draft !== false || !published.published_at) throw new Error('Chưa xác nhận được trạng thái công bố; hãy kiểm tra mục Releases.');
  console.log(`Đã công bố: https://github.com/${options.repo}/releases/tag/${encodeURIComponent(options.tag)}`);
  draftUrl = '';
}

try {
  const options = parseArguments(process.argv.slice(2));
  if (options.help) console.log(usage);
  else {
    const prepared = await prepare(options);
    if (options.dryRun) console.log(JSON.stringify({ repository: options.repo, tag: options.tag, target: options.target, title: options.title, prerelease: options.prerelease, notes: path.resolve(options.notes), assets: prepared.assets }, null, 2));
    else await publish(options, prepared);
  }
} catch (error) {
  const message = String(error?.message || 'Không thể tạo release.');
  console.error(secretForRedaction ? message.replaceAll(secretForRedaction, '[redacted]') : message);
  if (draftUrl) console.error(`Bản nháp được giữ nguyên để kiểm tra: ${draftUrl}`);
  process.exitCode = 1;
} finally { secretForRedaction = ''; }
