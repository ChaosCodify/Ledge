// Local data tables (extra I).
//
// A table is a link from a block of cells to a CSV or JSON file on this
// computer. Refresh reads the file again and writes the rows back into the
// same place. Nothing leaves the computer, and nothing polls the disk.

import { DataSource } from './Notebook';

/** A huge file would freeze the sheet, so a table stops at these limits. */
const MAX_ROWS = 20000;
const MAX_COLS = 200;

function trimTable(rows: string[][]): string[][] {
  const out: string[][] = [];
  for (const row of rows) {
    if (out.length >= MAX_ROWS) break;
    out.push(row.slice(0, MAX_COLS));
  }
  return out;
}

/** Comma, semicolon or tab: the one that splits the first line most often. */
function pickDelimiter(firstLine: string): string {
  let best = ',';
  let bestCount = -1;
  for (const candidate of [',', ';', '\t']) {
    const count = firstLine.split(candidate).length - 1;
    if (count > bestCount) {
      bestCount = count;
      best = candidate;
    }
  }
  return best;
}

/** Read a CSV or TSV text. Quotes may hold the delimiter and line breaks. */
export function parseDelimited(text: string): string[][] {
  const clean = text.replace(/^\uFEFF/, '');
  const firstBreak = clean.indexOf('\n');
  const delimiter = pickDelimiter(firstBreak >= 0 ? clean.slice(0, firstBreak) : clean);

  const rows: string[][] = [];
  let row: string[] = [];
  let field = '';
  let quoted = false;

  for (let i = 0; i < clean.length; i++) {
    const ch = clean[i];
    if (quoted) {
      if (ch === '"') {
        if (clean[i + 1] === '"') {
          field += '"';
          i++;
        } else {
          quoted = false;
        }
      } else {
        field += ch;
      }
      continue;
    }
    if (ch === '"' && field === '') {
      quoted = true;
    } else if (ch === delimiter) {
      row.push(field);
      field = '';
    } else if (ch === '\r') {
      // Part of a Windows line ending: the \n does the work.
    } else if (ch === '\n') {
      row.push(field);
      rows.push(row);
      row = [];
      field = '';
    } else {
      field += ch;
    }
  }
  row.push(field);
  rows.push(row);

  // A file that ends with a newline leaves one empty row. Drop it.
  const last = rows[rows.length - 1];
  if (last && last.length === 1 && last[0] === '') rows.pop();

  return trimTable(rows);
}

/**
 * Read a JSON file as a table. A list of objects uses the keys of all objects
 * as the header. A list of lists is used as it stands.
 */
export function parseJsonTable(text: string): string[][] {
  let data: unknown;
  try {
    data = JSON.parse(text);
  } catch {
    return [];
  }
  if (!Array.isArray(data)) return [];

  const cellText = (value: unknown): string => {
    if (value === null || value === undefined) return '';
    if (typeof value === 'number' || typeof value === 'boolean') return String(value);
    if (typeof value === 'string') return value;
    return JSON.stringify(value);
  };

  if (data.length > 0 && Array.isArray(data[0])) {
    return trimTable(
      (data as unknown[]).map((row) => (Array.isArray(row) ? row.map(cellText) : [cellText(row)]))
    );
  }

  const keys: string[] = [];
  for (const item of data) {
    if (!item || typeof item !== 'object' || Array.isArray(item)) continue;
    for (const key of Object.keys(item as Record<string, unknown>)) {
      if (!keys.includes(key)) keys.push(key);
    }
  }
  if (keys.length === 0) {
    return trimTable(data.map((value) => [cellText(value)]));
  }
  const rows: string[][] = [keys];
  for (const item of data) {
    if (!item || typeof item !== 'object' || Array.isArray(item)) continue;
    const record = item as Record<string, unknown>;
    rows.push(keys.map((key) => cellText(record[key])));
  }
  return trimTable(rows);
}

/** Read either kind of file. A file with no usable rows gives []. */
export function tableFromFile(text: string, kind: 'csv' | 'json'): string[][] {
  const rows = kind === 'json' ? parseJsonTable(text) : parseDelimited(text);
  return rows.length > 0 ? rows : [];
}

/** Widest row of the table. */
export function tableWidth(table: string[][]): number {
  let width = 0;
  for (const row of table) width = Math.max(width, row.length);
  return width;
}

// ---- The list of linked files ----

export interface DataTablesHost {
  /** Read every linked file again. Resolves with one plain sentence. */
  refreshAll: () => Promise<string>;
  remove: (source: DataSource) => void;
  /** Data ▸ Link a data file…: close this box and pick a file. */
  add: () => void;
}

function baseName(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

/** 1, 2 -> "A1". */
function cellName(row: number, col: number): string {
  let letters = '';
  let n = col;
  while (n > 0) {
    const rest = (n - 1) % 26;
    letters = String.fromCharCode(65 + rest) + letters;
    n = Math.floor((n - 1) / 26);
  }
  return `${letters}${row}`;
}

function sizeText(source: DataSource): string {
  if (source.rows === 0) return 'not refreshed yet';
  return `${source.rows} × ${source.cols}`;
}

function timeText(ms: number): string {
  return ms > 0 ? new Date(ms).toLocaleString() : 'never';
}

export function openDataTablesDialog(sources: DataSource[], host: DataTablesHost): void {
  if (document.querySelector('.dlg-data')) return;

  const overlay = document.createElement('div');
  overlay.className = 'dlg-overlay';
  const box = document.createElement('div');
  box.className = 'dlg-box dlg-data';
  box.innerHTML = `
    <div class="dlg-title">Data tables</div>
    <p class="dlg-message">Each table is a block of cells that comes from a file on this computer. Refresh reads the files again and writes the rows back into the same place. Nothing is sent anywhere.</p>
    <div class="data-list"></div>
    <div class="dlg-footer">
      <span class="dlg-hint"></span>
      <span class="dlg-buttons">
        <button class="dlg-btn" data-act="add">Link a file…</button>
        <button class="dlg-btn" data-act="remove">Remove</button>
        <button class="dlg-btn dlg-btn-primary" data-act="refresh">Refresh all</button>
        <button class="dlg-btn" data-act="close">Close</button>
      </span>
    </div>`;
  overlay.appendChild(box);
  document.body.appendChild(overlay);

  const list = box.querySelector('.data-list') as HTMLElement;
  const hint = box.querySelector('.dlg-hint') as HTMLElement;
  const refreshButton = box.querySelector('[data-act="refresh"]') as HTMLButtonElement;
  let selected = -1;

  const render = (): void => {
    list.innerHTML = '';
    if (sources.length === 0) {
      const empty = document.createElement('div');
      empty.className = 'data-empty';
      empty.textContent =
        'No files are linked yet. Put the cursor on a cell, then press "Link a file…".';
      list.appendChild(empty);
      return;
    }
    sources.forEach((source, index) => {
      const row = document.createElement('button');
      row.type = 'button';
      row.className = index === selected ? 'data-row is-selected' : 'data-row';
      row.title = source.path;

      const name = document.createElement('span');
      name.className = 'data-name';
      name.textContent = baseName(source.path);

      const where = document.createElement('span');
      where.className = 'data-where';
      where.textContent = `${source.sheet}!${cellName(source.row, source.col)}`;

      const size = document.createElement('span');
      size.className = 'data-size';
      size.textContent = sizeText(source);

      const when = document.createElement('span');
      when.className = 'data-when';
      when.textContent = timeText(source.time);

      row.append(name, where, size, when);
      row.addEventListener('click', () => {
        selected = index;
        render();
      });
      list.appendChild(row);
    });
  };

  const close = (): void => {
    document.removeEventListener('keydown', onKey, true);
    overlay.remove();
  };

  const onKey = (event: KeyboardEvent): void => {
    if (event.key === 'Escape') {
      event.preventDefault();
      close();
    }
  };

  box.querySelector('[data-act="close"]')?.addEventListener('click', close);
  overlay.addEventListener('mousedown', (event) => {
    if (event.target === overlay) close();
  });
  document.addEventListener('keydown', onKey, true);

  box.querySelector('[data-act="add"]')?.addEventListener('click', () => {
    close();
    host.add();
  });

  box.querySelector('[data-act="remove"]')?.addEventListener('click', () => {
    if (selected < 0 || selected >= sources.length) return;
    host.remove(sources[selected]);
    if (selected >= sources.length) selected = sources.length - 1;
    hint.textContent = 'Link removed. The cells keep their values.';
    render();
  });

  refreshButton.addEventListener('click', () => {
    refreshButton.disabled = true;
    hint.textContent = 'Reading the files…';
    void host
      .refreshAll()
      .then((line) => {
        hint.textContent = line;
        render();
      })
      .catch((err) => {
        hint.textContent = `Refresh failed: ${err}`;
      })
      .finally(() => {
        refreshButton.disabled = false;
      });
  });

  render();
  if (sources.length > 0) refreshButton.focus();
  else (box.querySelector('[data-act="add"]') as HTMLButtonElement | null)?.focus();
}
