// Files in the browser build.
//
// A browser cannot hand out a file path, so a picked file gets a made-up path
// like "browser/budget.xlsx". The file itself stays in memory for this session,
// and the name is enough for the rest of the app.

export interface PickedFile {
  name: string;
  file: File;
}

export interface PickRequest {
  title: string;
  mode: 'open' | 'save';
  startFolder?: string;
  fileName?: string;
  extension?: string;
}

const picked = new Map<string, File>();
const handles = new Map<string, any>();

/** A made-up path for a picked file, e.g. "browser/budget.xlsx". */
export function registerFile(file: File): string {
  const path = `browser/${file.name}`;
  picked.set(path, file);
  return path;
}

export function fileAt(path: string): File | undefined {
  return picked.get(path);
}

/** Keep the save handle from the browser picker, when it gives one. */
export function setSaveHandle(path: string, handle: unknown) {
  handles.set(path, handle);
}

export function saveHandle(path: string): any {
  return handles.get(path);
}

export function baseName(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || 'workbook.xlsx';
}

function withExtension(name: string, extension?: string): string {
  if (!extension || /\.[^./\\]+$/.test(name)) return name;
  return `${name}.${extension}`;
}

/**
 * Ask for a file. A canceled picker gives null.
 *
 * For a save, the browser's own "Save as" window is used when it exists, so a
 * later save writes the same file. Everywhere else the app downloads the file.
 */
export async function pickFile(request: PickRequest): Promise<string | null> {
  const picker = (window as any).showSaveFilePicker;
  if (request.mode === 'save' && typeof picker === 'function') {
    try {
      const handle = await picker.call(window, {
        suggestedName: withExtension(request.fileName || 'Untitled', request.extension),
      });
      const path = `browser/${handle.name}`;
      setSaveHandle(path, handle);
      return path;
    } catch {
      return null;
    }
  }

  return new Promise((resolve) => {
    const input = document.createElement('input');
    input.type = 'file';
    input.style.display = 'none';
    input.accept = request.extension ? `.${request.extension}` : '';
    let settled = false;
    const finish = (value: string | null) => {
      if (settled) return;
      settled = true;
      input.remove();
      resolve(value);
    };
    input.addEventListener('change', () => {
      const file = input.files?.[0];
      if (!file) {
        finish(null);
        return;
      }
      if (request.mode === 'save') {
        finish(`browser/${withExtension(request.fileName || file.name, request.extension)}`);
      } else {
        finish(registerFile(file));
      }
    });
    // A canceled picker sends no event. The next focus means the user came back.
    const onFocus = () => {
      window.setTimeout(() => finish(null), 600);
      window.removeEventListener('focus', onFocus);
    };
    window.addEventListener('focus', onFocus);
    document.body.appendChild(input);
    input.click();
  });
}

/** The bytes of a picked file. */
export async function readBytes(file: File): Promise<Uint8Array> {
  return new Uint8Array(await file.arrayBuffer());
}

/** Text of a picked file. */
export async function readText(file: File): Promise<string> {
  return await file.text();
}

/** A data URL, for a picture or video in a media cell. */
export function dataUrl(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result));
    reader.onerror = () => reject(reader.error ?? new Error('Could not read the file'));
    reader.readAsDataURL(file);
  });
}

/** Save bytes: into the handle from the picker, or as a download. */
export async function saveBytes(path: string, bytes: Uint8Array): Promise<void> {
  const handle = saveHandle(path);
  if (handle && typeof handle.createWritable === 'function') {
    try {
      const writable = await handle.createWritable();
      await writable.write(bytes);
      await writable.close();
      return;
    } catch {
      // Fall back to a download if the handle was withdrawn.
    }
  }
  download(baseName(path), new Blob([bytes], { type: 'application/octet-stream' }));
}

export function downloadText(name: string, text: string, type = 'text/plain') {
  download(name, new Blob([text], { type }));
}

export function download(name: string, blob: Blob) {
  const url = URL.createObjectURL(blob);
  const link = document.createElement('a');
  link.href = url;
  link.download = name;
  document.body.appendChild(link);
  link.click();
  link.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 4000);
}

// ---- Browser storage for the autosave copy ----

export interface StoredFile {
  name: string;
  bytes: Uint8Array;
  time: number;
}

const DB_NAME = 'ledger';
const STORE = 'files';

function openDb(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(DB_NAME, 1);
    request.onupgradeneeded = () => {
      if (!request.result.objectStoreNames.contains(STORE)) request.result.createObjectStore(STORE);
    };
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
}

function runDb<T>(mode: IDBTransactionMode, action: (store: IDBObjectStore) => IDBRequest): Promise<T> {
  return openDb().then(
    (db) =>
      new Promise<T>((resolve, reject) => {
        const tx = db.transaction(STORE, mode);
        const request = action(tx.objectStore(STORE));
        request.onsuccess = () => resolve(request.result as T);
        request.onerror = () => reject(request.error);
        tx.oncomplete = () => db.close();
      })
  );
}

export async function storePut(key: string, value: StoredFile): Promise<void> {
  await runDb<void>('readwrite', (store) => store.put(value, key));
}

export async function storeGet(key: string): Promise<StoredFile | undefined> {
  return await runDb<StoredFile | undefined>('readonly', (store) => store.get(key));
}

export async function storeDelete(key: string): Promise<void> {
  await runDb<void>('readwrite', (store) => store.delete(key));
}
