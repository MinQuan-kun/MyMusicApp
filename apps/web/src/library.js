const DATABASE_NAME = 'miku-music-library';
const DATABASE_VERSION = 1;
const STORE_NAME = 'tracks';
const AUDIO_EXTENSION = /\.(mp3|wav|flac|ogg|m4a|aac|opus|webm|aiff|aif)$/i;

let databasePromise;
let databaseConnection;
const objectUrls = new Map();

function storageError(error, fallback) {
  const quotaExceeded = error?.name === 'QuotaExceededError';
  return new Error(
    quotaExceeded
      ? 'Bộ nhớ trình duyệt đã đầy. Hãy xóa bớt bài hát rồi nhập lại.'
      : fallback,
    { cause: error },
  );
}

function openDatabase() {
  if (databasePromise) return databasePromise;

  databasePromise = new Promise((resolve, reject) => {
    if (!globalThis.indexedDB) {
      reject(new Error('Trình duyệt này không hỗ trợ lưu thư viện offline.'));
      return;
    }

    const request = indexedDB.open(DATABASE_NAME, DATABASE_VERSION);
    let blocked = false;

    request.onupgradeneeded = () => {
      const database = request.result;
      if (!database.objectStoreNames.contains(STORE_NAME)) {
        database.createObjectStore(STORE_NAME, { keyPath: 'id' });
      }
    };
    request.onerror = () => reject(storageError(
      request.error,
      'Không thể mở thư viện. Hãy kiểm tra quyền lưu trữ của trình duyệt.',
    ));
    request.onblocked = () => {
      blocked = true;
      reject(new Error('Hãy đóng các tab Miku Music khác rồi tải lại thư viện.'));
    };
    request.onsuccess = () => {
      const database = request.result;
      if (blocked) {
        database.close();
        return;
      }
      databaseConnection = database;
      database.onversionchange = () => {
        database.close();
        databaseConnection = undefined;
        databasePromise = undefined;
      };
      resolve(database);
    };
  }).catch((error) => {
    databasePromise = undefined;
    throw error;
  });

  return databasePromise;
}

function finishTransaction(transaction) {
  return new Promise((resolve, reject) => {
    transaction.oncomplete = resolve;
    transaction.onabort = () => reject(transaction.error);
    transaction.onerror = () => reject(transaction.error);
  });
}

function publicTrack(record) {
  let src = objectUrls.get(record.id);
  if (!src) {
    src = URL.createObjectURL(record.blob);
    objectUrls.set(record.id, src);
  }
  const { blob, ...track } = record;
  return { ...track, src };
}

function fileRecord(file, index) {
  const filename = file.name || 'Bài hát';
  const stem = filename.replace(/\.[^.]+$/, '').replace(/_/g, ' ').trim();
  const separator = stem.indexOf(' - ');
  const artist = separator > 0 ? stem.slice(0, separator).trim() : 'Nhạc của bạn';
  const title = separator > 0 ? stem.slice(separator + 3).trim() : stem;

  return {
    id: globalThis.crypto?.randomUUID?.() || `local-${Date.now()}-${index}-${Math.random().toString(36).slice(2)}`,
    title: title || 'Bài hát',
    artist,
    album: 'Trên thiết bị',
    duration: 0,
    art: '/art/miku.webp',
    local: true,
    addedAt: Date.now() + index,
    blob: file,
  };
}

/** Restore audio files saved on this browser, without copying their contents. */
export async function loadLibrary() {
  try {
    const database = await openDatabase();
    const transaction = database.transaction(STORE_NAME, 'readonly');
    const completed = finishTransaction(transaction);
    const request = transaction.objectStore(STORE_NAME).getAll();
    await completed;
    return request.result
      .sort((first, second) => second.addedAt - first.addedAt)
      .map(publicTrack);
  } catch (error) {
    throw storageError(error, error?.message || 'Không thể đọc thư viện đã lưu.');
  }
}

/** Unsupported files are skipped. A storage failure leaves the import unchanged. */
export async function importAudioFiles(files) {
  const supported = Array.from(files || []).filter((file) => (
    file instanceof Blob
      && file.size > 0
      && (file.type.startsWith('audio/') || AUDIO_EXTENSION.test(file.name || ''))
  ));
  if (!supported.length) return [];

  const records = supported.map(fileRecord);
  try {
    const database = await openDatabase();
    const transaction = database.transaction(STORE_NAME, 'readwrite');
    const completed = finishTransaction(transaction);
    const store = transaction.objectStore(STORE_NAME);
    for (const record of records) store.add(record);
    await completed;
    return records.map(publicTrack);
  } catch (error) {
    throw storageError(error, 'Không thể lưu bài hát. Hãy kiểm tra quyền lưu trữ rồi thử lại.');
  }
}

export async function removeLocalTrack(id) {
  try {
    const database = await openDatabase();
    const transaction = database.transaction(STORE_NAME, 'readwrite');
    const completed = finishTransaction(transaction);
    transaction.objectStore(STORE_NAME).delete(id);
    await completed;
    const url = objectUrls.get(id);
    if (url) URL.revokeObjectURL(url);
    objectUrls.delete(id);
  } catch (error) {
    throw storageError(error, 'Không thể xóa bài hát khỏi thư viện. Hãy thử lại.');
  }
}

export function closeLibrary() {
  for (const url of objectUrls.values()) URL.revokeObjectURL(url);
  objectUrls.clear();
  databaseConnection?.close();
  databaseConnection = undefined;
  databasePromise = undefined;
}
