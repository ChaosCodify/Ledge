// Version history: pick a saved copy from the list, then restore it or save it
// elsewhere. The copies come from the Rust side; this file only draws the box.

export interface VersionInfo {
  id: string;
  time_ms: number;
  bytes: number;
}

export interface VersionActions {
  /** Put this version back on disk. */
  onRestore: (version: VersionInfo) => void;
  /** Write this version to a path the user picks. */
  onCopy: (version: VersionInfo) => void;
}

function sizeText(bytes: number): string {
  if (bytes < 1024) return `${bytes} bytes`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(0)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function timeText(ms: number): string {
  if (!ms) return 'unknown time';
  return new Date(ms).toLocaleString();
}

/** Newest first, as the backend returns them. */
export function openVersionHistory(versions: VersionInfo[], actions: VersionActions) {
  const overlay = document.createElement('div');
  overlay.className = 'dlg-overlay';

  const box = document.createElement('div');
  box.className = 'dlg-box dlg-versions';
  box.innerHTML = `
    <div class="dlg-title">Version history</div>
    <p class="dlg-message">One copy is kept after each save, newest first. Pick a copy, then Restore or Save a copy.</p>
    <div class="dlg-list vh-list" role="listbox" tabindex="0" aria-label="Saved copies"></div>
    <div class="dlg-footer">
      <span class="dlg-hint"></span>
      <span class="dlg-buttons">
        <button class="dlg-btn" data-act="copy">Save a copy…</button>
        <button class="dlg-btn dlg-btn-primary" data-act="restore">Restore</button>
      </span>
    </div>`;
  overlay.appendChild(box);
  document.body.appendChild(overlay);

  const list = box.querySelector('.vh-list') as HTMLElement;
  const hint = box.querySelector('.dlg-hint') as HTMLElement;
  let index = 0;

  const rows = versions.map((version, i) => {
    const row = document.createElement('button');
    row.type = 'button';
    row.className = 'dlg-row';
    row.setAttribute('role', 'option');
    row.setAttribute('aria-selected', 'false');
    row.innerHTML = `<span class="dlg-row-name">${i === 0 ? '<b>Newest</b> · ' : ''}${timeText(version.time_ms)}</span><span class="vh-size">${sizeText(version.bytes)}</span>`;
    row.addEventListener('click', () => {
      pick(i);
      list.focus();
    });
    list.appendChild(row);
    return row;
  });

  function pick(next: number) {
    index = Math.max(0, Math.min(versions.length - 1, next));
    rows.forEach((row, i) => {
      row.classList.toggle('active', i === index);
      row.setAttribute('aria-selected', String(i === index));
    });
    hint.textContent = `Copy ${index + 1} of ${versions.length}`;
    rows[index].scrollIntoView({ block: 'nearest' });
  }

  list.addEventListener('keydown', (event) => {
    const step = event.key === 'ArrowDown' ? 1 : event.key === 'ArrowUp' ? -1 : 0;
    if (step) {
      event.preventDefault();
      pick(index + step);
    } else if (event.key === 'Home' || event.key === 'End') {
      event.preventDefault();
      pick(event.key === 'Home' ? 0 : versions.length - 1);
    }
  });

  // Keys inside the box must not reach the grid shortcuts behind it.
  overlay.addEventListener('keydown', (event) => {
    if (event.key !== 'Escape') event.stopPropagation();
  });

  const close = () => {
    document.removeEventListener('keydown', onKey, true);
    overlay.remove();
  };

  const onKey = (event: KeyboardEvent) => {
    if (event.key === 'Escape') {
      event.preventDefault();
      close();
    }
  };

  box.querySelector('[data-act="restore"]')?.addEventListener('click', () => {
    close();
    actions.onRestore(versions[index]);
  });
  box.querySelector('[data-act="copy"]')?.addEventListener('click', () => {
    close();
    actions.onCopy(versions[index]);
  });
  overlay.addEventListener('mousedown', (event) => {
    if (event.target === overlay) close();
  });
  document.addEventListener('keydown', onKey, true);
  pick(0);
  list.focus();
}
