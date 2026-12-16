// The app's own popups: open, save, ask and tell.
//
// Windows draws its own file dialog with system colours, so it cannot follow the
// Ledge theme. These popups are plain DOM inside the app, so they take the
// theme variables and look the same in soft light and dark.

import { invoke } from '@tauri-apps/api/core';

interface FolderEntry {
  name: string;
  path: string;
  is_dir: boolean;
}

interface FolderListing {
  path: string;
  parent: string | null;
  home: string;
  roots: FolderEntry[];
  entries: FolderEntry[];
}

export interface FileDialogRequest {
  title: string;
  mode: 'open' | 'save';
  /** Folder to start in. Empty means the home folder. */
  startFolder?: string;
  /** Name to put in the field, used by Save. */
  fileName?: string;
  /** Extension to add when the name has none, e.g. "xlsx". */
  extension?: string;
}

function joinPath(folder: string, name: string): string {
  const separator = folder.includes('\\') ? '\\' : '/';
  const base = folder.replace(/[\\/]+$/, '');
  return `${base}${separator}${name}`;
}

function withExtension(name: string, extension?: string): string {
  if (!extension || /\.[^.\\/]+$/.test(name)) return name;
  return `${name}.${extension}`;
}

function makeButton(label: string, className: string): HTMLButtonElement {
  const button = document.createElement('button');
  button.className = className;
  button.textContent = label;
  return button;
}

/** True only inside the desktop app. A browser has no Tauri commands. */
function inTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

/** Open a spinner-free file browser. Resolves with a full path, or null. */
export function chooseFile(request: FileDialogRequest): Promise<string | null> {
  if (!inTauri()) {
    // The web build uses the browser's own picker. Loaded on demand, so the
    // desktop app never carries that code.
    return import('../web/files').then((web) => web.pickFile(request));
  }
  return new Promise((resolve) => {
    const overlay = document.createElement('div');
    overlay.className = 'dlg-overlay';

    const box = document.createElement('div');
    box.className = 'dlg-box dlg-file';
    box.innerHTML = `
      <div class="dlg-title"></div>
      <div class="dlg-bar">
        <button class="dlg-mini" data-act="up" title="One folder up">&#8593;</button>
        <button class="dlg-mini" data-act="home" title="Home folder">Home</button>
        <input class="dlg-path" type="text" spellcheck="false" />
        <button class="dlg-mini" data-act="go" title="Go to this folder">Go</button>
      </div>
      <div class="dlg-roots"></div>
      <div class="dlg-list"></div>
      <label class="dlg-name-row"><span>File name</span><input class="dlg-name" type="text" spellcheck="false" /></label>
      <div class="dlg-footer">
        <span class="dlg-hint"></span>
        <span class="dlg-buttons">
          <button class="dlg-btn" data-act="cancel">Cancel</button>
          <button class="dlg-btn dlg-btn-primary" data-act="ok"></button>
        </span>
      </div>`;
    overlay.appendChild(box);
    document.body.appendChild(overlay);

    const title = box.querySelector('.dlg-title') as HTMLElement;
    const pathInput = box.querySelector('.dlg-path') as HTMLInputElement;
    const rootsBox = box.querySelector('.dlg-roots') as HTMLElement;
    const listBox = box.querySelector('.dlg-list') as HTMLElement;
    const nameInput = box.querySelector('.dlg-name') as HTMLInputElement;
    const hint = box.querySelector('.dlg-hint') as HTMLElement;
    const okBtn = box.querySelector('[data-act="ok"]') as HTMLButtonElement;

    title.textContent = request.title;
    okBtn.textContent = request.mode === 'open' ? 'Open' : 'Save';
    nameInput.value = request.fileName ?? '';

    let folder = '';
    let pickedFile: string | null = null;

    const close = (value: string | null) => {
      document.removeEventListener('keydown', onKey, true);
      overlay.remove();
      resolve(value);
    };

    const setHint = (text: string) => {
      hint.textContent = text;
    };

    const select = (entry: FolderEntry) => {
      pickedFile = entry.is_dir ? null : entry.path;
      nameInput.value = entry.is_dir ? '' : entry.name;
      for (const row of Array.from(listBox.children) as HTMLElement[]) {
        row.classList.toggle('active', row.dataset.path === entry.path);
      }
    };

    const confirm = (path?: string) => {
      if (request.mode === 'open') {
        const target = path ?? pickedFile;
        if (!target) {
          setHint('Pick a file first');
          return;
        }
        close(target);
        return;
      }
      const name = withExtension(nameInput.value.trim(), request.extension);
      if (!name) {
        setHint('Type a file name');
        nameInput.focus();
        return;
      }
      close(joinPath(folder || pathInput.value, name));
    };

    const activate = (entry: FolderEntry) => {
      if (entry.is_dir) {
        void load(entry.path);
      } else {
        select(entry);
        confirm(entry.path);
      }
    };

    const load = async (path?: string) => {
      setHint('');
      try {
        const listing: FolderListing = await invoke('list_folder', { path: path ?? null });
        folder = listing.path;
        pickedFile = null;
        pathInput.value = listing.path;
        listBox.innerHTML = '';

        if (listing.entries.length === 0) {
          setHint('No folders or spreadsheets here');
        }

        for (const entry of listing.entries) {
          const row = document.createElement('button');
          row.className = 'dlg-row';
          row.dataset.path = entry.path;
          const icon = document.createElement('span');
          icon.className = 'dlg-icon';
          icon.textContent = entry.is_dir ? '\u25B8' : '\u00B7';
          const name = document.createElement('span');
          name.className = 'dlg-row-name';
          name.textContent = entry.name;
          row.append(icon, name);
          row.addEventListener('click', () => select(entry));
          row.addEventListener('dblclick', () => activate(entry));
          listBox.appendChild(row);
        }

        rootsBox.innerHTML = '';
        for (const root of listing.roots) {
          const chip = makeButton(root.name, 'dlg-chip');
          chip.addEventListener('click', () => void load(root.path));
          rootsBox.appendChild(chip);
        }
        rootsBox.dataset.parent = listing.parent ?? '';
        rootsBox.dataset.home = listing.home;
        listBox.scrollTop = 0;
      } catch (err) {
        setHint(String(err));
      }
    };

    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        close(null);
      } else if (event.key === 'Enter') {
        event.preventDefault();
        if (event.target === pathInput) {
          void load(pathInput.value.trim());
        } else {
          confirm();
        }
      }
    };

    box.addEventListener('click', (event) => {
      const target = event.target as HTMLElement;
      const action = target.dataset.act;
      if (action === 'cancel') close(null);
      else if (action === 'ok') confirm();
      else if (action === 'up') {
        const parent = rootsBox.dataset.parent;
        if (parent) void load(parent);
      } else if (action === 'home') void load(rootsBox.dataset.home);
      else if (action === 'go') void load(pathInput.value.trim());
    });

    overlay.addEventListener('mousedown', (event) => {
      if (event.target === overlay) close(null);
    });
    // Keys typed in the box must not reach the grid shortcuts behind it.
    box.addEventListener('keydown', (event) => {
      if (event.key !== 'Escape') event.stopPropagation();
    });

    document.addEventListener('keydown', onKey, true);
    void load(request.startFolder);
    nameInput.focus();
    nameInput.select();
  });
}

/** Yes or no question in the Ledge theme. */
export function confirmDialog(message: string, options: { title?: string; ok?: string; cancel?: string } = {}): Promise<boolean> {
  return new Promise((resolve) => {
    const overlay = document.createElement('div');
    overlay.className = 'dlg-overlay';

    const box = document.createElement('div');
    box.className = 'dlg-box dlg-ask';
    box.innerHTML = `
      <div class="dlg-title"></div>
      <p class="dlg-message"></p>
      <div class="dlg-footer">
        <span class="dlg-hint"></span>
        <span class="dlg-buttons">
          <button class="dlg-btn" data-act="cancel"></button>
          <button class="dlg-btn dlg-btn-primary" data-act="ok"></button>
        </span>
      </div>`;
    overlay.appendChild(box);
    document.body.appendChild(overlay);

    (box.querySelector('.dlg-title') as HTMLElement).textContent = options.title ?? 'Ledge';
    (box.querySelector('.dlg-message') as HTMLElement).textContent = message;

    const finish = (value: boolean) => {
      document.removeEventListener('keydown', onKey, true);
      overlay.remove();
      resolve(value);
    };

    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        finish(false);
      } else if (event.key === 'Enter') {
        event.preventDefault();
        finish(true);
      }
    };

    const okBtn = box.querySelector('[data-act="ok"]') as HTMLButtonElement;
    const cancelBtn = box.querySelector('[data-act="cancel"]') as HTMLButtonElement;
    okBtn.textContent = options.ok ?? 'OK';
    cancelBtn.textContent = options.cancel ?? 'Cancel';
    okBtn.addEventListener('click', () => finish(true));
    cancelBtn.addEventListener('click', () => finish(false));
    overlay.addEventListener('mousedown', (event) => {
      if (event.target === overlay) finish(false);
    });
    box.addEventListener('keydown', (event) => {
      if (event.key !== 'Escape') event.stopPropagation();
    });

    document.addEventListener('keydown', onKey, true);
    okBtn.focus();
  });
}

export interface ChoiceButton {
  label: string;
  value: string;
  primary?: boolean;
}

/** A question with two or three answers, in the Ledge theme. */
export function choiceDialog(message: string, options: { title?: string; buttons: ChoiceButton[] }): Promise<string | null> {
  return new Promise((resolve) => {
    const overlay = document.createElement('div');
    overlay.className = 'dlg-overlay';

    const box = document.createElement('div');
    box.className = 'dlg-box dlg-ask';
    box.innerHTML = `
      <div class="dlg-title"></div>
      <p class="dlg-message"></p>
      <div class="dlg-footer">
        <span class="dlg-hint"></span>
        <span class="dlg-buttons"></span>
      </div>`;
    overlay.appendChild(box);
    document.body.appendChild(overlay);

    (box.querySelector('.dlg-title') as HTMLElement).textContent = options.title ?? 'Ledge';
    (box.querySelector('.dlg-message') as HTMLElement).textContent = message;

    const buttons = box.querySelector('.dlg-buttons') as HTMLElement;
    const finish = (value: string | null) => {
      document.removeEventListener('keydown', onKey, true);
      overlay.remove();
      resolve(value);
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        finish(null);
      }
    };

    let first: HTMLButtonElement | null = null;
    for (const spec of options.buttons) {
      const button = document.createElement('button');
      button.className = spec.primary ? 'dlg-btn dlg-btn-primary' : 'dlg-btn';
      button.textContent = spec.label;
      button.addEventListener('click', () => finish(spec.value));
      buttons.appendChild(button);
      if (!first) first = button;
    }
    overlay.addEventListener('mousedown', (event) => {
      if (event.target === overlay) finish(null);
    });
    box.addEventListener('keydown', (event) => {
      if (event.key !== 'Escape') event.stopPropagation();
    });

    document.addEventListener('keydown', onKey, true);
    first?.focus();
  });
}

/** One message with one button, in the Ledge theme. */
export function showMessage(message: string, title = 'Ledge'): Promise<void> {
  return new Promise((resolve) => {
    const overlay = document.createElement('div');
    overlay.className = 'dlg-overlay';

    const box = document.createElement('div');
    box.className = 'dlg-box dlg-ask';
    box.innerHTML = `
      <div class="dlg-title"></div>
      <p class="dlg-message"></p>
      <div class="dlg-footer">
        <span class="dlg-hint"></span>
        <span class="dlg-buttons"><button class="dlg-btn dlg-btn-primary" data-act="ok">OK</button></span>
      </div>`;
    overlay.appendChild(box);
    document.body.appendChild(overlay);

    (box.querySelector('.dlg-title') as HTMLElement).textContent = title;
    (box.querySelector('.dlg-message') as HTMLElement).textContent = message;

    const finish = () => {
      document.removeEventListener('keydown', onKey, true);
      overlay.remove();
      resolve();
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape' || event.key === 'Enter') {
        event.preventDefault();
        finish();
      }
    };

    (box.querySelector('[data-act="ok"]') as HTMLElement).addEventListener('click', finish);
    overlay.addEventListener('mousedown', (event) => {
      if (event.target === overlay) finish();
    });
    box.addEventListener('keydown', (event) => {
      if (event.key !== 'Escape') event.stopPropagation();
    });
    document.addEventListener('keydown', onKey, true);
    (box.querySelector('[data-act="ok"]') as HTMLElement).focus();
  });
}
