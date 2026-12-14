// Workbook diff: pick two files and show the cells that differ.
//
// The Rust side reads both files and sends only the changed cells. This file
// draws the report. Nothing here compares values, so a big file stays quick.

export interface CellDiff {
  row: number;
  col: number;
  /** Cell name, e.g. "B7". */
  address: string;
  before: string;
  after: string;
}

export interface SheetDiff {
  name: string;
  /** "same", "changed", "only-left" or "only-right". */
  status: string;
  cells: CellDiff[];
}

export interface DiffReport {
  left: string;
  right: string;
  sheets: SheetDiff[];
  changed_cells: number;
  left_only: number;
  right_only: number;
  truncated: boolean;
}

function baseName(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

/** Short text for one cell value. Long text stops at 50 letters. */
function valueText(value: string): string {
  if (value === '') return '(empty)';
  const flat = value.replace(/\s+/g, ' ');
  return flat.length > 50 ? `${flat.slice(0, 49)}…` : flat;
}

const STATUS_TEXT: Record<string, string> = {
  'only-left': 'only in the first file',
  'only-right': 'only in the second file',
};

/** Show the report. Read only: nothing in the open workbook changes. */
export function openDiff(report: DiffReport) {
  const overlay = document.createElement('div');
  overlay.className = 'dlg-overlay';

  const changed = report.changed_cells;
  const parts: string[] = [];
  parts.push(`${report.sheets.length} sheet${report.sheets.length === 1 ? '' : 's'} compared`);
  if (changed === 0) {
    parts.push('the files match');
  } else {
    parts.push(`${changed} cell${changed === 1 ? '' : 's'} differ`);
  }
  if (report.left_only) parts.push(`${report.left_only} only in the first file`);
  if (report.right_only) parts.push(`${report.right_only} only in the second file`);

  const box = document.createElement('div');
  box.className = 'dlg-box dlg-diff';
  box.innerHTML = `
    <div class="dlg-title">Compare two files</div>
    <div class="diff-files">
      <span class="diff-file"></span>
      <span class="diff-arrow">→</span>
      <span class="diff-file"></span>
    </div>
    <p class="dlg-message"></p>
    <div class="diff-list"></div>
    <div class="dlg-footer">
      <span class="dlg-hint"></span>
      <span class="dlg-buttons">
        <button class="dlg-btn dlg-btn-primary" data-act="close">Close</button>
      </span>
    </div>`;
  overlay.appendChild(box);
  document.body.appendChild(overlay);

  const files = box.querySelectorAll('.diff-file');
  files[0].textContent = baseName(report.left);
  files[1].textContent = baseName(report.right);
  (box.querySelector('.dlg-message') as HTMLElement).textContent = parts.join('. ') + '.';
  (box.querySelector('.dlg-hint') as HTMLElement).textContent = report.truncated
    ? 'List stops after 2,000 cells'
    : changed > 0
      ? 'Values only. Formatting changes are not listed.'
      : '';

  const list = box.querySelector('.diff-list') as HTMLElement;
  if (changed === 0) {
    const empty = document.createElement('div');
    empty.className = 'diff-empty';
    empty.textContent = 'No cell values differ.';
    list.appendChild(empty);
  }

  for (const sheet of report.sheets) {
    if (sheet.status === 'same') continue;

    const head = document.createElement('div');
    head.className = 'diff-sheet';
    const name = document.createElement('span');
    name.className = 'diff-sheet-name';
    name.textContent = sheet.name;
    head.appendChild(name);
    const tag = STATUS_TEXT[sheet.status];
    if (tag) {
      const tagEl = document.createElement('span');
      tagEl.className = 'diff-sheet-tag';
      tagEl.textContent = tag;
      head.appendChild(tagEl);
    }
    list.appendChild(head);

    for (const cell of sheet.cells) {
      const row = document.createElement('div');
      row.className = 'diff-row';

      const address = document.createElement('span');
      address.className = 'diff-address';
      address.textContent = cell.address;

      const before = document.createElement('span');
      before.className = 'diff-before';
      before.textContent = valueText(cell.before);

      const arrow = document.createElement('span');
      arrow.className = 'diff-arrow';
      arrow.textContent = '→';

      const after = document.createElement('span');
      after.className = 'diff-after';
      after.textContent = valueText(cell.after);

      row.append(address, before, arrow, after);
      list.appendChild(row);
    }
  }

  const close = () => {
    document.removeEventListener('keydown', onKey, true);
    overlay.remove();
  };
  const onKey = (event: KeyboardEvent) => {
    if (event.key === 'Escape' || event.key === 'Enter') {
      event.preventDefault();
      close();
    }
  };

  box.querySelector('[data-act="close"]')?.addEventListener('click', close);
  overlay.addEventListener('mousedown', (event) => {
    if (event.target === overlay) close();
  });
  document.addEventListener('keydown', onKey, true);
  (box.querySelector('[data-act="close"]') as HTMLButtonElement | null)?.focus();
}
