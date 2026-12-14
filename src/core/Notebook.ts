// Notes and self-checks that travel with a workbook (extras J and G).
//
// Both live in a small JSON file next to the workbook:
//
//   report.xlsx  ->  report.ledger.json
//
// Excel ignores that file, so the workbook stays a normal .xlsx. Nothing here
// reads the network. Before the workbook has a name, the same text is kept in
// localStorage, so the web build works unchanged.

import { invoke } from '@tauri-apps/api/core';

export interface SheetCheck {
  /** Sheet name as written when the check was made. */
  sheet: string;
  /** Cell name, e.g. "B7". */
  address: string;
  /** Cell text that counts as correct. */
  expected: string;
}

/** A block of cells that comes from a CSV or JSON file (extra I). */
export interface DataSource {
  /** Full path of the data file. */
  path: string;
  /** Sheet that holds the rows. */
  sheet: string;
  /** Top-left cell, 1-based. */
  row: number;
  col: number;
  /** Size of the block written by the last refresh. */
  rows: number;
  cols: number;
  kind: 'csv' | 'json';
  /** Time of the last refresh, in milliseconds. */
  time: number;
}

/** A picture or video that sits on a cell (extra A). */
export interface MediaItem {
  sheet: string;
  /** Cell name, e.g. "B7". */
  address: string;
  /** Full path of the file on this computer. */
  path: string;
  kind: 'image' | 'video';
}

/** A small web app that sits on a cell (extra B). */
export interface WidgetItem {
  sheet: string;
  address: string;
  /** Full path of the .html file. */
  path: string;
  title: string;
}

/** A JavaScript snippet that belongs to a cell (extra F). */
export interface ScriptItem {
  sheet: string;
  address: string;
  code: string;
  /** Time of the last run, in milliseconds. */
  time: number;
}

export interface Notebook {
  notes: string;
  checks: SheetCheck[];
  sources: DataSource[];
  media: MediaItem[];
  widgets: WidgetItem[];
  scripts: ScriptItem[];
}

/** A very long list would make the dialog slow, so it stops here. */
const MAX_CHECKS = 2000;

export function emptyNotebook(): Notebook {
  return { notes: '', checks: [], sources: [], media: [], widgets: [], scripts: [] };
}

/** "C:/files/report.xlsx" -> "C:/files/report.ledger.json". */
export function sidecarPath(workbookPath: string): string {
  return `${workbookPath.replace(/\.xlsx$/i, '')}.ledger.json`;
}

function storageKey(workbookPath: string | undefined): string {
  return workbookPath ? `ledger.notebook.${workbookPath.toLowerCase()}` : 'ledger.notebook.draft';
}

/** Read a sidecar file. Junk and missing fields give an empty notebook. */
export function parseNotebook(text: string): Notebook {
  let data: unknown;
  try {
    data = JSON.parse(text);
  } catch {
    return emptyNotebook();
  }
  if (!data || typeof data !== 'object') return emptyNotebook();
  const raw = data as { notes?: unknown; checks?: unknown };
  const notes = typeof raw.notes === 'string' ? raw.notes : '';
  const sources = parseSources((raw as { sources?: unknown }).sources);
  const media = parseMedia((raw as { media?: unknown }).media);
  const widgets = parseWidgets((raw as { widgets?: unknown }).widgets);
  const scripts = parseScripts((raw as { scripts?: unknown }).scripts);
  const checks: SheetCheck[] = [];
  if (Array.isArray(raw.checks)) {
    for (const item of raw.checks) {
      if (!item || typeof item !== 'object') continue;
      const c = item as { sheet?: unknown; address?: unknown; expected?: unknown };
      if (typeof c.sheet !== 'string' || typeof c.address !== 'string') continue;
      if (!c.sheet || !c.address) continue;
      checks.push({
        sheet: c.sheet,
        address: c.address.toUpperCase(),
        expected: typeof c.expected === 'string' ? c.expected : '',
      });
      if (checks.length >= MAX_CHECKS) break;
    }
  }
  return { notes, checks, sources, media, widgets, scripts };
}

/** Cell name check, used by the three lists below. */
function okCell(value: unknown): value is string {
  return typeof value === 'string' && /^\$?[A-Za-z]{1,3}\$?\d{1,7}$/.test(value);
}

function parseMedia(raw: unknown): MediaItem[] {
  if (!Array.isArray(raw)) return [];
  const out: MediaItem[] = [];
  for (const item of raw) {
    if (!item || typeof item !== 'object') continue;
    const m = item as Record<string, unknown>;
    if (typeof m.sheet !== 'string' || !okCell(m.address) || typeof m.path !== 'string') continue;
    if (!m.sheet || !m.path) continue;
    out.push({
      sheet: m.sheet,
      address: m.address.toUpperCase(),
      path: m.path,
      kind: m.kind === 'video' ? 'video' : 'image',
    });
    if (out.length >= 1000) break;
  }
  return out;
}

function parseWidgets(raw: unknown): WidgetItem[] {
  if (!Array.isArray(raw)) return [];
  const out: WidgetItem[] = [];
  for (const item of raw) {
    if (!item || typeof item !== 'object') continue;
    const w = item as Record<string, unknown>;
    if (typeof w.sheet !== 'string' || !okCell(w.address) || typeof w.path !== 'string') continue;
    if (!w.sheet || !w.path) continue;
    out.push({
      sheet: w.sheet,
      address: w.address.toUpperCase(),
      path: w.path,
      title: typeof w.title === 'string' ? w.title : 'Widget',
    });
    if (out.length >= 500) break;
  }
  return out;
}

function parseScripts(raw: unknown): ScriptItem[] {
  if (!Array.isArray(raw)) return [];
  const out: ScriptItem[] = [];
  for (const item of raw) {
    if (!item || typeof item !== 'object') continue;
    const s = item as Record<string, unknown>;
    if (typeof s.sheet !== 'string' || !okCell(s.address) || typeof s.code !== 'string') continue;
    if (!s.sheet) continue;
    out.push({
      sheet: s.sheet,
      address: s.address.toUpperCase(),
      code: s.code,
      time: Number.isFinite(Number(s.time)) ? Number(s.time) : 0,
    });
    if (out.length >= 2000) break;
  }
  return out;
}

/** Linked data files. A bad entry is dropped, not repaired. */
function parseSources(raw: unknown): DataSource[] {
  if (!Array.isArray(raw)) return [];
  const out: DataSource[] = [];
  for (const item of raw) {
    if (!item || typeof item !== 'object') continue;
    const s = item as Record<string, unknown>;
    if (typeof s.path !== 'string' || typeof s.sheet !== 'string' || !s.path || !s.sheet) continue;
    const row = Number(s.row);
    const col = Number(s.col);
    if (!Number.isFinite(row) || !Number.isFinite(col) || row < 1 || col < 1) continue;
    out.push({
      path: s.path,
      sheet: s.sheet,
      row: Math.floor(row),
      col: Math.floor(col),
      rows: Number.isFinite(Number(s.rows)) ? Math.max(0, Math.floor(Number(s.rows))) : 0,
      cols: Number.isFinite(Number(s.cols)) ? Math.max(0, Math.floor(Number(s.cols))) : 0,
      kind: s.kind === 'json' ? 'json' : 'csv',
      time: Number.isFinite(Number(s.time)) ? Number(s.time) : 0,
    });
    if (out.length >= 200) break;
  }
  return out;
}

/**
 * Load the notebook for a workbook. A missing sidecar is normal: an older file
 * has none, and a new sheet has no name yet.
 */
export async function loadNotebook(workbookPath: string | undefined): Promise<Notebook> {
  if (workbookPath) {
    try {
      const text: string = await invoke('read_text_file', { path: sidecarPath(workbookPath) });
      return parseNotebook(text);
    } catch {
      // No sidecar yet.
    }
  }
  try {
    const draft = localStorage.getItem(storageKey(workbookPath));
    if (draft) return parseNotebook(draft);
  } catch {
    // No storage (private mode).
  }
  return emptyNotebook();
}

/**
 * Write the notebook. The sidecar next to the workbook is the real copy; the
 * localStorage copy is a backup for the web build and for a failed write.
 */
export async function saveNotebook(
  workbookPath: string | undefined,
  book: Notebook
): Promise<'file' | 'local'> {
  const text = JSON.stringify(
    {
      version: 1,
      notes: book.notes,
      checks: book.checks,
      sources: book.sources,
      media: book.media,
      widgets: book.widgets,
      scripts: book.scripts,
    },
    null,
    2
  );
  try {
    localStorage.setItem(storageKey(workbookPath), text);
  } catch {
    // Storage full or blocked: the sidecar still gets the text.
  }
  if (!workbookPath) return 'local';
  try {
    await invoke('write_text_file', { path: sidecarPath(workbookPath), contents: text });
    return 'file';
  } catch {
    return 'local';
  }
}

/** Add a check, or replace the one already on that cell. Returns its position. */
export function upsertCheck(book: Notebook, check: SheetCheck): number {
  const at = book.checks.findIndex(
    (c) => c.sheet.toLowerCase() === check.sheet.toLowerCase() && c.address === check.address
  );
  if (at >= 0) {
    book.checks[at] = check;
    return at;
  }
  book.checks.push(check);
  if (book.checks.length > MAX_CHECKS) book.checks.length = MAX_CHECKS;
  return book.checks.length - 1;
}

// ---- Self-check dialog (extra G) ----

export interface ChecksHost {
  /** Sheet name and cell name of the active cell. */
  activeCell: () => { sheet: string; address: string };
  /** The cell as text right now, e.g. "42" or "Total". */
  textOf: (sheet: string, address: string) => Promise<string>;
  /** Called after a check is added or removed, so the host can save it. */
  changed: () => void;
}

/** Excel does not care about case in text, so a check does not either. */
function sameText(a: string, b: string): boolean {
  const clean = (v: string) => v.replace(/\s+/g, ' ').trim().toLowerCase();
  return clean(a) === clean(b);
}

function clip(text: string, max = 26): string {
  const flat = text.replace(/\s+/g, ' ').trim();
  return flat.length > max ? `${flat.slice(0, max - 1)}…` : flat;
}

export function openChecksDialog(book: Notebook, host: ChecksHost): void {
  if (document.querySelector('.dlg-checks')) return;

  const overlay = document.createElement('div');
  overlay.className = 'dlg-overlay';
  const box = document.createElement('div');
  box.className = 'dlg-box dlg-checks';
  box.innerHTML = `
    <div class="dlg-title">Self-check</div>
    <p class="dlg-message">Mark a cell, then run the list later. Ledge compares the cell text. Nothing is written into the sheet.</p>
    <div class="check-list"></div>
    <div class="dlg-footer">
      <span class="dlg-hint"></span>
      <span class="dlg-buttons">
        <button class="dlg-btn" data-act="remove">Remove</button>
        <button class="dlg-btn" data-act="add">Mark active cell</button>
        <button class="dlg-btn dlg-btn-primary" data-act="close">Close</button>
      </span>
    </div>`;
  overlay.appendChild(box);
  document.body.appendChild(overlay);

  const list = box.querySelector('.check-list') as HTMLElement;
  const hint = box.querySelector('.dlg-hint') as HTMLElement;
  let selected = -1;
  let token = 0;

  const render = async (): Promise<void> => {
    const mine = ++token;
    list.innerHTML = '';

    if (book.checks.length === 0) {
      const empty = document.createElement('div');
      empty.className = 'check-empty';
      empty.textContent = 'No checks yet. Put the cursor on a cell, then press "Mark active cell".';
      list.appendChild(empty);
      hint.textContent = '';
      return;
    }

    const values = await Promise.all(
      book.checks.map((check) => host.textOf(check.sheet, check.address).catch(() => '\0'))
    );
    if (mine !== token || !overlay.isConnected) return;

    let pass = 0;
    let fail = 0;

    book.checks.forEach((check, index) => {
      const row = document.createElement('button');
      row.type = 'button';
      row.className = index === selected ? 'check-row is-selected' : 'check-row';

      const where = document.createElement('span');
      where.className = 'check-where';
      where.textContent = `${check.sheet}!${check.address}`;

      const expected = document.createElement('span');
      expected.className = 'check-expected';
      expected.textContent = check.expected === '' ? '(empty)' : clip(check.expected);

      const now = document.createElement('span');
      now.className = 'check-now';

      const result = document.createElement('span');
      result.className = 'check-result';

      const current = values[index];
      if (current === '\0') {
        now.textContent = '?';
        result.textContent = 'not read';
      } else {
        now.textContent = current === '' ? '(empty)' : clip(current);
        const ok = sameText(current, check.expected);
        if (ok) pass++;
        else fail++;
        result.textContent = ok ? 'pass' : 'fail';
        result.classList.add(ok ? 'is-pass' : 'is-fail');
      }

      row.append(where, expected, now, result);
      row.addEventListener('click', () => {
        selected = index;
        void render();
      });
      list.appendChild(row);
    });

    hint.textContent = fail === 0
      ? `All ${pass} pass`
      : `${pass} of ${pass + fail} pass, ${fail} fail`;
  };

  const close = (): void => {
    token++;
    document.removeEventListener('keydown', onKey, true);
    overlay.remove();
  };

  const addCheck = (): void => {
    const { sheet, address } = host.activeCell();
    void host
      .textOf(sheet, address)
      .then((text) => {
        if (!overlay.isConnected) return;
        selected = upsertCheck(book, { sheet, address, expected: text });
        host.changed();
        void render();
      })
      .catch(() => {
        if (overlay.isConnected) hint.textContent = 'Could not read that cell';
      });
  };

  const removeCheck = (): void => {
    if (selected < 0 || selected >= book.checks.length) return;
    book.checks.splice(selected, 1);
    if (selected >= book.checks.length) selected = book.checks.length - 1;
    host.changed();
    void render();
  };

  const onKey = (event: KeyboardEvent): void => {
    if (event.key === 'Escape') {
      event.preventDefault();
      close();
    } else if (event.key === 'Delete' && selected >= 0) {
      event.preventDefault();
      removeCheck();
    }
  };

  box.querySelector('[data-act="add"]')?.addEventListener('click', addCheck);
  box.querySelector('[data-act="remove"]')?.addEventListener('click', removeCheck);
  box.querySelector('[data-act="close"]')?.addEventListener('click', close);
  overlay.addEventListener('mousedown', (event) => {
    if (event.target === overlay) close();
  });
  document.addEventListener('keydown', onKey, true);

  void render();
  box.querySelector<HTMLButtonElement>('[data-act="add"]')?.focus();
}

// ---- Scratch notes panel (extra J) ----

export interface NotesHost {
  /** File name for the footer, or a plain word for a new sheet. */
  fileName: () => string;
  /** The selected cells as a small table in text, or '' for one cell. */
  selectionText: () => string;
  /** Called on close, on blur and after an insert, with the whole text. */
  onSave: (text: string) => void;
}

/** A side panel for notes and snippets. One at a time. */
export function openNotesPanel(initial: string, host: NotesHost): void {
  document.querySelector('.notes-panel')?.remove();

  const panel = document.createElement('aside');
  panel.className = 'notes-panel';
  panel.innerHTML = `
    <div class="notes-head">
      <span class="notes-title">Notes</span>
      <button class="notes-close" type="button" title="Close" aria-label="Close">×</button>
    </div>
    <textarea class="notes-text" spellcheck="false" placeholder="Type notes here. They stay with the workbook, not inside the sheet."></textarea>
    <div class="notes-foot">
      <button class="notes-insert" type="button">Insert the selection</button>
      <span class="notes-where"></span>
    </div>`;
  document.body.appendChild(panel);

  const text = panel.querySelector('.notes-text') as HTMLTextAreaElement;
  const where = panel.querySelector('.notes-where') as HTMLElement;
  text.value = initial;
  where.textContent = `Saved with ${host.fileName()}`;

  let closed = false;
  const close = (): void => {
    if (closed) return;
    closed = true;
    host.onSave(text.value);
    panel.remove();
  };

  panel.querySelector('.notes-close')?.addEventListener('click', close);
  panel.querySelector('.notes-insert')?.addEventListener('click', () => {
    const snippet = host.selectionText();
    if (!snippet) {
      where.textContent = 'Select more than one cell first';
      return;
    }
    const gap = text.value === '' || text.value.endsWith('\n') ? '' : '\n\n';
    text.value += `${gap}${snippet}\n`;
    where.textContent = `Saved with ${host.fileName()}`;
    host.onSave(text.value);
    text.focus();
  });
  text.addEventListener('blur', () => {
    if (!closed) host.onSave(text.value);
  });
  panel.addEventListener('keydown', (event) => {
    if (event.key === 'Escape') {
      event.preventDefault();
      close();
    }
  });

  text.focus();
}
