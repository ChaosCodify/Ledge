// One cell's own edit history. Read-only: it shows what changed and when.

export interface CellChange {
  row: number;
  col: number;
  before: string;
  after: string;
  at_ms: number;
}

function textOf(value: string): string {
  return value === '' ? '(empty)' : value;
}

function timeText(ms: number): string {
  return ms ? new Date(ms).toLocaleTimeString() : '';
}

/** Show the changes for one cell, newest first. */
export function showCellHistory(address: string, changes: CellChange[]) {
  const overlay = document.createElement('div');
  overlay.className = 'dlg-overlay';

  const box = document.createElement('div');
  box.className = 'dlg-box dlg-history';
  box.innerHTML = `
    <div class="dlg-title">History of ${address}</div>
    <p class="dlg-message">Changes in this session, newest first. Nothing leaves this computer.</p>
    <div class="hist-list"></div>
    <div class="dlg-footer">
      <span class="dlg-hint">${changes.length > 99 ? 'Newest 100 shown' : ''}</span>
      <span class="dlg-buttons">
        <button class="dlg-btn dlg-btn-primary" data-act="close">Close</button>
      </span>
    </div>`;
  overlay.appendChild(box);

  const list = box.querySelector('.hist-list') as HTMLElement;
  if (changes.length === 0) {
    const empty = document.createElement('div');
    empty.className = 'hist-empty';
    empty.textContent = 'No changes recorded for this cell yet.';
    list.appendChild(empty);
  }
  for (const change of changes) {
    const row = document.createElement('div');
    row.className = 'hist-row';
    const time = document.createElement('span');
    time.className = 'hist-time';
    time.textContent = timeText(change.at_ms);
    const text = document.createElement('span');
    text.className = 'hist-text';
    text.textContent = `${textOf(change.before)}  →  ${textOf(change.after)}`;
    row.append(time, text);
    list.appendChild(row);
  }

  document.body.appendChild(overlay);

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
  box.querySelector('[data-act="close"]')?.addEventListener('click', close);
  overlay.addEventListener('mousedown', (event) => {
    if (event.target === overlay) close();
  });
  document.addEventListener('keydown', onKey, true);
}
