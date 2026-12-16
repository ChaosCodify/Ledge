// App settings: persisted to localStorage and applied live to the viewport/chrome.
import { invoke } from '@tauri-apps/api/core';
export interface AppSettings {
  rowHeight: number;
  colWidth: number;
  fontSize: number;
  showGridLines: boolean;
  showFormulaBar: boolean;
  theme: 'dark' | 'light';
  /** Theme file id, e.g. "soft-light", "dark" or a name from a theme file. */
  themeId: string;
  /** Write a debug log file on start (off by default, saves disk work). */
  saveDebugLog: boolean;
  /** Last folder used in an open/save dialog. */
  lastFolder: string;
  /** Newest first, at most 8 entries. */
  recentFiles: string[];
  /** Paper for printing: A4 or Letter. */
  printPaper: 'A4' | 'Letter';
  /** Print sideways (wider than tall). */
  printLandscape: boolean;
  /** Show row 1 again at the top of every printed page. */
  printRepeatHeader: boolean;
  /** Open the last used file when the app starts. */
  reopenLastFile: boolean;
  /** Full path of the last opened or saved file, for the line above. */
  lastFile: string;
  /** The first-run sample sheet was shown once, so it never comes back. */
  firstRunSeen: boolean;
}

export const DEFAULT_SETTINGS: AppSettings = {
  rowHeight: 24,
  colWidth: 84,
  fontSize: 12,
  showGridLines: true,
  showFormulaBar: true,
  theme: 'light',
  themeId: 'soft-light',
  saveDebugLog: false,
  lastFolder: '',
  recentFiles: [],
  printPaper: 'A4',
  printLandscape: false,
  printRepeatHeader: false,
  reopenLastFile: true,
  lastFile: '',
  firstRunSeen: false,
};

const STORAGE_KEY = 'ledger.settings.v1';

export class SettingsStore {
  private settings: AppSettings;

  constructor() {
    this.settings = this.load();
  }

  private load(): AppSettings {
    try {
      const raw = localStorage.getItem(STORAGE_KEY);
      if (raw) {
        const parsed = JSON.parse(raw);
        return { ...DEFAULT_SETTINGS, ...parsed };
      }
    } catch {
      // ignore corrupt settings
    }
    return { ...DEFAULT_SETTINGS };
  }

  get value(): AppSettings {
    return { ...this.settings };
  }

  save(next: AppSettings) {
    this.settings = { ...next };
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(this.settings));
    } catch {
      // storage may be unavailable
    }
  }
}

export interface ThemeOption {
  id: string;
  name: string;
  base: 'light' | 'dark';
}

export interface ThemeOptions {
  themes: ThemeOption[];
  activeId: string;
  onImport: () => void;
  onExport: () => void;
  onOpenFolder: () => void;
}

/** Build and open the in-app Preferences dialog. Returns null if built already. */
export function openSettingsDialog(
  store: SettingsStore,
  onApply: (s: AppSettings) => void,
  themeOptions?: ThemeOptions
): void {
  if (document.querySelector('.settings-overlay')) return;

  const s = store.value;
  const overlay = document.createElement('div');
  overlay.className = 'settings-overlay';

  const box = document.createElement('div');
  box.className = 'settings-dialog';

  const title = document.createElement('h2');
  title.textContent = 'Settings';

  const fields: Array<{ label: string; input: HTMLInputElement }> = [];

  const addNumber = (label: string, value: number, min: number, max: number) => {
    const row = document.createElement('label');
    row.className = 'settings-row';
    row.textContent = label;
    const input = document.createElement('input');
    input.type = 'number';
    input.min = String(min);
    input.max = String(max);
    input.value = String(value);
    row.appendChild(input);
    box.appendChild(row);
    fields.push({ label, input });
    return input;
  };

  addNumber('Row height (px)', s.rowHeight, 14, 120);
  addNumber('Column width (px)', s.colWidth, 40, 400);
  addNumber('Default font size', s.fontSize, 8, 24);
  const fontSizeInput = fields[fields.length - 1].input;

  const themeList: ThemeOption[] = themeOptions?.themes ?? [
    { id: 'soft-light', name: 'Soft light', base: 'light' },
    { id: 'dark', name: 'Dark', base: 'dark' },
  ];
  const activeTheme = themeOptions?.activeId ?? s.themeId;

  const themeRow = document.createElement('label');
  themeRow.className = 'settings-row';
  themeRow.textContent = 'Theme';
  const themeSel = document.createElement('select');
  for (const t of themeList) {
    const o = document.createElement('option');
    o.value = t.id;
    o.textContent = t.name;
    if (t.id === activeTheme) o.selected = true;
    themeSel.appendChild(o);
  }
  themeRow.appendChild(themeSel);
  box.appendChild(themeRow);

  if (themeOptions) {
    const themeActions = document.createElement('div');
    themeActions.className = 'settings-row settings-theme-actions';
    const buttons: Array<[string, () => void]> = [
      ['Import theme…', themeOptions.onImport],
      ['Export theme…', themeOptions.onExport],
      ['Themes folder', themeOptions.onOpenFolder],
    ];
    for (const [label, run] of buttons) {
      const button = document.createElement('button');
      button.type = 'button';
      button.className = 'settings-btn';
      button.textContent = label;
      button.addEventListener('click', run);
      themeActions.appendChild(button);
    }
    box.appendChild(themeActions);
  }

  const makeCheck = (label: string, value: boolean) => {
    const row = document.createElement('label');
    row.className = 'settings-row settings-check';
    const cb = document.createElement('input');
    cb.type = 'checkbox';
    cb.checked = value;
    row.appendChild(cb);
    row.appendChild(document.createTextNode(label));
    box.appendChild(row);
    return cb;
  };

  const paperRow = document.createElement('label');
  paperRow.className = 'settings-row';
  paperRow.textContent = 'Print paper';
  const paperSel = document.createElement('select');
  for (const size of ['A4', 'Letter']) {
    const o = document.createElement('option');
    o.value = size;
    o.textContent = size;
    if (size === s.printPaper) o.selected = true;
    paperSel.appendChild(o);
  }
  paperRow.appendChild(paperSel);
  box.appendChild(paperRow);

  const gridLinesCb = makeCheck('Show grid lines', s.showGridLines);
  const landscapeCb = makeCheck('Print sideways (landscape)', s.printLandscape);
  const repeatHeaderCb = makeCheck('Repeat the first row on each printed page', s.printRepeatHeader);
  const reopenCb = makeCheck('Open the last file on start', s.reopenLastFile);
  const formulaBarCb = makeCheck('Show formula bar', s.showFormulaBar);
  const debugLogCb = makeCheck('Save debug log on start', s.saveDebugLog);

  const actions = document.createElement('div');
  actions.className = 'settings-actions';
  const cancelBtn = document.createElement('button');
  cancelBtn.className = 'settings-btn';
  cancelBtn.textContent = 'Cancel';
  const applyBtn = document.createElement('button');
  applyBtn.className = 'settings-btn settings-btn-primary';
  applyBtn.textContent = 'Apply';
  actions.append(cancelBtn, applyBtn);
  // The title goes first: the rows were built before it.
  box.prepend(title);
  const support = document.createElement('p');
  support.className = 'settings-support';
  support.append('Free, offline, no ads. ');
  const tip = document.createElement('a');
  tip.href = 'https://ko-fi.com/chaoscodify';
  tip.target = '_blank';
  tip.rel = 'noopener noreferrer';
  tip.textContent = 'Buy me a coffee';
  tip.addEventListener('click', (e) => {
    e.preventDefault();
    void invoke('open_path_external', { path: tip.href }).catch(() => {
      window.open(tip.href, '_blank', 'noopener');
    });
  });
  support.appendChild(tip);
  box.appendChild(support);
  box.appendChild(actions);
  overlay.appendChild(box);
  document.body.appendChild(overlay);

  const close = () => overlay.remove();

  cancelBtn.addEventListener('click', close);
  applyBtn.addEventListener('click', () => {
    const next: AppSettings = {
      ...s,
      rowHeight: clampNum(fontValue(fields[0].input.value, DEFAULT_SETTINGS.rowHeight), 14, 120),
      colWidth: clampNum(fontValue(fields[1].input.value, DEFAULT_SETTINGS.colWidth), 40, 400),
      fontSize: clampNum(fontValue(fontSizeInput.value, DEFAULT_SETTINGS.fontSize), 8, 24),
      showGridLines: gridLinesCb.checked,
      showFormulaBar: formulaBarCb.checked,
      printPaper: paperSel.value === 'Letter' ? 'Letter' : 'A4',
      printLandscape: landscapeCb.checked,
      printRepeatHeader: repeatHeaderCb.checked,
      reopenLastFile: reopenCb.checked,
      theme: themeList.find((t) => t.id === themeSel.value)?.base ?? 'light',
      themeId: themeSel.value,
      saveDebugLog: debugLogCb.checked,
    };
    store.save(next);
    onApply(next);
    close();
  });

  overlay.addEventListener('click', (e) => {
    if (e.target === overlay) close();
  });
}

function fontValue(raw: string, fallback: number): number {
  const n = parseFloat(raw);
  return Number.isFinite(n) ? n : fallback;
}
function clampNum(n: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, n));
}