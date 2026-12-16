// The web stand-in for Tauri's invoke.
//
// The desktop app talks to Rust through `invoke`. The browser build keeps the
// same names, so no app code changes: the sheet commands go to the WebAssembly
// engine, files go to the browser picker and storage, and the few desktop-only
// commands say plainly that they are not here yet.

import { callCore } from './core';
import {
  baseName,
  dataUrl,
  downloadText,
  fileAt,
  pickFile,
  readBytes,
  readText,
  saveBytes,
  storeDelete,
  storeGet,
  storePut,
} from './files';

type Args = Record<string, any>;

const THEME_PREFIX = 'ledger.web.theme.';
const TEXT_PREFIX = 'ledger.web.file.';

/** Commands the engine answers itself. */
const ENGINE_COMMANDS = new Set([
  'get_workbook_info',
  'get_sheet_data',
  'new_workbook',
  'edit_cells',
  'reorder_rows',
  'set_color_rules',
  'conditional_styles',
  'set_filter',
  'clear_filter',
  'set_validations',
  'validation_marks',
  'validation_info',
  'validation_list',
  'set_comment',
  'filter_values',
  'filter_hidden',
  'sort_range',
  'set_cell_value',
  'undo',
  'redo',
  'insert_rows',
  'delete_rows',
  'insert_cols',
  'delete_cols',
  'merge_cells',
  'unmerge_cells',
  'set_freeze_panes',
  'set_page_breaks',
  'set_col_width',
  'set_row_height',
  'switch_active_sheet',
  'create_new_sheet',
  'rename_sheet',
  'delete_sheet',
  'move_sheet',
  'cell_history',
]);

function toBase64(bytes: Uint8Array): string {
  let binary = '';
  const step = 0x8000;
  for (let i = 0; i < bytes.length; i += step) {
    binary += String.fromCharCode(...bytes.subarray(i, i + step));
  }
  return btoa(binary);
}

function fromBase64(text: string): Uint8Array {
  const binary = atob(text);
  const out = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) out[i] = binary.charCodeAt(i);
  return out;
}

function bytesOf(path: string): Promise<Uint8Array> {
  const file = fileAt(path);
  if (!file) {
    return Promise.reject(new Error(`Open ${baseName(path)} again: the browser did not keep it.`));
  }
  return readBytes(file);
}

async function openBytes(bytes: Uint8Array, label: string) {
  return await callCore('open_xlsx_bytes', { base64: toBase64(bytes), label });
}

export async function invoke<T>(cmd: string, args: Args = {}): Promise<T> {
  if (ENGINE_COMMANDS.has(cmd)) {
    return (await callCore(cmd, args)) as T;
  }

  switch (cmd) {
    case 'open_xlsx_file': {
      const path = String(args.filePath ?? '');
      return (await openBytes(await bytesOf(path), path)) as T;
    }

    case 'import_csv_file': {
      const path = String(args.filePath ?? '');
      const file = fileAt(path);
      if (!file) throw new Error('Pick the CSV file again: the browser did not keep it.');
      const text = await readText(file);
      return (await callCore('import_csv_text', {
        sheetIdx: args.sheetIdx ?? 0,
        text,
      })) as T;
    }

    case 'save_xlsx_file': {
      const path = String(args.filePath ?? 'browser/Untitled.xlsx');
      const saved = await callCore<{ base64: string; kept?: string; notes?: string[] }>('save_xlsx_bytes', {
        xlsm: /\.xlsm$/i.test(path),
      });
      const bytes = fromBase64(saved.base64);
      await saveBytes(path, bytes);
      await storePut('last', { name: baseName(path), bytes, time: Date.now() });
      return { kept: saved.kept ?? '', notes: saved.notes ?? [] } as T;
    }

    // The engine scans the file the user opened, the same way the desktop does.
    case 'file_health':
      return (await callCore('file_health')) as T;

    case 'save_recovery': {
      // The autosave copy needs the cells only, not the charts.
      const saved = await callCore<{ base64: string }>('save_xlsx_bytes', { keep: false });
      await storePut('recovery', {
        name: 'autosave.xlsx',
        bytes: fromBase64(saved.base64),
        time: Date.now(),
      });
      return 'browser storage' as T;
    }

    case 'recovery_info': {
      const saved = await storeGet('recovery');
      return { exists: !!saved, modified_ms: saved ? saved.time : 0 } as T;
    }

    case 'load_recovery': {
      const saved = await storeGet('recovery');
      if (!saved) throw new Error('There is no autosave to open.');
      return (await openBytes(saved.bytes, 'Recovered.xlsx')) as T;
    }

    case 'clear_recovery':
      await storeDelete('recovery');
      return undefined as T;

    // Browser storage keeps the small text files: notes, themes, links.
    case 'write_text_file':
      try {
        localStorage.setItem(TEXT_PREFIX + String(args.path ?? ''), String(args.contents ?? ''));
      } catch {
        throw new Error('This browser will not keep the text file');
      }
      return undefined as T;

    case 'read_text_file': {
      const text = localStorage.getItem(TEXT_PREFIX + String(args.path ?? ''));
      if (text === null) throw new Error('That file is not in this browser');
      return text as T;
    }

    case 'read_file_data_url': {
      const file = fileAt(String(args.path ?? ''));
      if (!file) throw new Error('Pick the file again: the browser did not keep it.');
      if (Number(args.maxBytes ?? 0) > 0 && file.size > Number(args.maxBytes)) {
        throw new Error('That file is bigger than the limit');
      }
      return (await dataUrl(file)) as T;
    }

    case 'list_themes': {
      const out: Array<{ file: string; json: string }> = [];
      for (let i = 0; i < localStorage.length; i++) {
        const key = localStorage.key(i);
        if (!key || !key.startsWith(THEME_PREFIX)) continue;
        out.push({ file: key.slice(THEME_PREFIX.length), json: localStorage.getItem(key) ?? '' });
      }
      return out as T;
    }

    case 'save_theme': {
      const name = String(args.name ?? 'theme').replace(/\.json$/i, '');
      localStorage.setItem(THEME_PREFIX + `${name}.json`, String(args.json ?? ''));
      return `browser storage/${name}.json` as T;
    }

    case 'delete_theme':
      localStorage.removeItem(THEME_PREFIX + String(args.file ?? ''));
      return undefined as T;

    case 'themes_path':
      return 'Browser storage' as T;

    case 'version_list':
      return [] as T;

    case 'version_snapshot':
    case 'version_restore':
    case 'version_copy_out':
      throw new Error('Version history needs the desktop app. The browser keeps the autosave copy instead.');

    case 'diff_workbooks':
      throw new Error('Compare two files needs the desktop app.');

    case 'list_folder':
      throw new Error('The browser picks files its own way.');

    case 'open_path_external':
      window.open(String(args.path ?? ''), '_blank', 'noopener');
      return undefined as T;

    case 'save_debug_log': {
      downloadText(`ledger-log-${Date.now()}.txt`, String(args.content ?? ''));
      return 'download' as T;
    }

    default:
      throw new Error(`Not in the browser build yet: ${cmd}`);
  }
}

/** The browser has its own file picker, used by the shared file dialog. */
export { pickFile };

/** Tell the page it can be installed and opened offline. */
export function installServiceWorker() {
  if (!('serviceWorker' in navigator)) return;
  if (location.protocol === 'file:') return;
  window.addEventListener('load', () => {
    void navigator.serviceWorker.register(new URL('sw.js', document.baseURI)).catch(() => undefined);
  });
}

installServiceWorker();
