import { defineConfig } from 'vite';
import { createHash } from 'node:crypto';
import { readdir, readFile, writeFile } from 'node:fs/promises';
import path from 'node:path';

// Generate the cache manifest from the actual build, including hashed Vite assets.
function offlineShell() {
  let output;
  return {
    name: 'miku-offline-shell',
    apply: 'build',
    configResolved(config) { output = path.resolve(config.root, config.build.outDir); },
    async closeBundle() {
      const files = [];
      const hash = createHash('sha256');
      async function walk(directory) {
        for (const entry of await readdir(directory, { withFileTypes: true })) {
          const filename = path.join(directory, entry.name);
          if (entry.isDirectory()) await walk(filename);
          else if (/\.(html|js|css|svg|webp|woff2|png|webmanifest)$/.test(entry.name) && entry.name !== 'sw.js') {
            files.push('/' + path.relative(output, filename).replaceAll('\\', '/'));
            hash.update(await readFile(filename));
          }
        }
      }
      await walk(output);
      const cache = `miku-web-${hash.digest('hex').slice(0, 12)}`;
      const worker = `
const CACHE = ${JSON.stringify(cache)};
const SHELL = ${JSON.stringify(['/', ...files])};
self.addEventListener('install', (event) => {
  event.waitUntil(caches.open(CACHE).then((cache) => cache.addAll(SHELL)));
});
self.addEventListener('activate', (event) => {
  event.waitUntil(caches.keys().then((keys) => Promise.all(keys.filter((key) => key.startsWith('miku-web-') && key !== CACHE).map((key) => caches.delete(key)))).then(() => self.clients.claim()));
});
self.addEventListener('fetch', (event) => {
  const request = event.request;
  if (request.method !== 'GET' || new URL(request.url).origin !== self.location.origin) return;
  if (new URL(request.url).pathname === '/config.json') return;
  if (request.mode === 'navigate') {
    event.respondWith(fetch(request).catch(() => caches.match('/index.html')));
    return;
  }
  event.respondWith(caches.match(request).then((cached) => cached || fetch(request)));
});
`;
      await writeFile(path.join(output, 'sw.js'), worker.trimStart());
    },
  };
}

export default defineConfig({ plugins: [offlineShell()], build: { target: 'es2022' } });
