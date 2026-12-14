// Version history: pick a saved copy with a slider, then restore it or save it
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
  box.className = 'dlg-box dlg-ask dlg-versions';
  box.innerHTML = `
    <div class="dlg-title">Version history</div>
    <p class="dlg-message">One copy is kept after each save. Slide to pick an older one.</p>
    <input type="range" class="vh-slider" min="0" max="0" value="0" step="1" aria-label="Version time">
    <div class="vh-readout">
      <span class="vh-time"></span>
      <span class="vh-size"></span>
    </div>
    <div class="dlg-footer">
      <span class="dlg-hint"></span>
      <span class="dlg-buttons">
        <button class="dlg-btn" data-act="copy">Save a copy…</button>
        <button class="dlg-btn dlg-btn-primary" data-act="restore">Restore</button>
      </span>
    </div>`;
  overlay.appendChild(box);
  document.body.appendChild(overlay);

  const slider = box.querySelector('.vh-slider') as HTMLInputElement;
  const timeEl = box.querySelector('.vh-time') as HTMLElement;
  const sizeEl = box.querySelector('.vh-size') as HTMLElement;
  slider.max = String(Math.max(0, versions.length - 1));

  let picked = versions[0];

  const show = () => {
    const index = Math.min(versions.length - 1, Math.max(0, Number(slider.value) || 0));
    picked = versions[index];
    timeEl.textContent = `${index === 0 ? 'Newest' : 'Older'}: ${timeText(picked.time_ms)}`;
    sizeEl.textContent = sizeText(picked.bytes);
  };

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

  slider.addEventListener('input', show);
  box.querySelector('[data-act="restore"]')?.addEventListener('click', () => {
    close();
    actions.onRestore(picked);
  });
  box.querySelector('[data-act="copy"]')?.addEventListener('click', () => {
    close();
    actions.onCopy(picked);
  });
  overlay.addEventListener('mousedown', (event) => {
    if (event.target === overlay) close();
  });
  document.addEventListener('keydown', onKey, true);
  show();
}
