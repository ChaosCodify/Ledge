// Filter popup and multi-key Sort dialog. The rule engine and the sort order
// live in Rust; this file draws the controls and sends the choice.

export interface FilterColumnData {
  col: number;
  kind: string;
  value: string;
  values: string[];
  rank: number;
  raw?: string;
}

export interface SortKeyData {
  col: number;
  order: string;
  color: string;
  list: string[];
}

export interface SortColumn {
  label: string;
  offset: number;
}

const RULES: Array<[string, string]> = [
  ['values', 'Values in the list'],
  ['contains', 'Text contains'],
  ['greater', 'Number is greater than'],
  ['less', 'Number is less than'],
  ['top10', 'Top N values'],
  ['all', 'Show all rows'],
];

const ORDERS: Array<[string, string]> = [
  ['asc', 'A to Z'],
  ['desc', 'Z to A'],
  ['fill', 'Fill colour on top'],
  ['font', 'Text colour on top'],
  ['list', 'Custom list'],
];

function make(tag: string, cls: string, html = ''): HTMLElement {
  const el = document.createElement(tag);
  el.className = cls;
  el.innerHTML = html;
  return el;
}

function esc(text: string): string {
  return text.replace(/[&<>"']/g, (ch) => `&#${ch.charCodeAt(0)};`);
}

function messageOf(err: unknown): string {
  const text = err instanceof Error ? err.message : String(err);
  return text.replace(/^Error:\s*/, '');
}

/** Close on Escape or a click outside. Returns the close function. */
function closable(el: HTMLElement, cleanup: () => void): () => void {
  let done = false;
  const close = () => {
    if (done) return;
    done = true;
    document.removeEventListener('keydown', onKey, true);
    document.removeEventListener('mousedown', outside, true);
    cleanup();
  };
  const onKey = (event: KeyboardEvent) => {
    if (event.key === 'Escape') {
      event.preventDefault();
      close();
    }
  };
  const outside = (event: MouseEvent) => {
    if (!el.contains(event.target as Node)) close();
  };
  document.addEventListener('keydown', onKey, true);
  // Wait a tick: the click that opened the popup must not close it.
  window.setTimeout(() => {
    if (!done) document.addEventListener('mousedown', outside, true);
  }, 0);
  return close;
}

export interface FilterPopupOptions {
  title: string;
  colId: number;
  left: number;
  top: number;
  values: string[];
  rule: FilterColumnData | null;
  onApply: (rule: FilterColumnData | null) => Promise<void>;
}

/** The little panel under a column filter arrow. */
export function openFilterPopup(o: FilterPopupOptions): void {
  document.querySelector('.fp-pop')?.remove();
  const r = o.rule;
  const pop = make(
    'div',
    'fp-pop',
    `<div class="fp-title"></div>
    <select class="fp-kind">${RULES.map(([id, label]) => `<option value="${id}">${label}</option>`).join('')}</select>
    <div class="fp-values"></div>
    <input class="fp-input" type="text">
    <div class="cf-error fp-err"></div>
    <div class="fp-actions">
      <button class="dlg-btn" data-a="clear">Clear</button>
      <button class="dlg-btn" data-a="close">Cancel</button>
      <button class="dlg-btn dlg-btn-primary" data-a="ok">OK</button>
    </div>`
  );
  pop.style.left = `${Math.max(4, o.left)}px`;
  pop.style.top = `${Math.max(4, o.top)}px`;
  document.body.appendChild(pop);
  const q = (s: string) => pop.querySelector(s) as HTMLElement;
  q('.fp-title').textContent = o.title;
  const kind = q('.fp-kind') as HTMLSelectElement;
  const vals = q('.fp-values');
  const input = q('.fp-input') as HTMLInputElement;
  const err = q('.fp-err');
  kind.value = r && RULES.some(([id]) => id === r.kind) ? r.kind : 'values';
  vals.innerHTML = o.values
    .map((v) => {
      const on = kind.value === 'values' && r ? r.values.includes(v) : true;
      return `<label><input type="checkbox" value="${esc(v)}"${on ? ' checked' : ''}>${v === '' ? '(Blanks)' : esc(v)}</label>`;
    })
    .join('');
  const sync = () => {
    const k = kind.value;
    vals.style.display = k === 'values' ? '' : 'none';
    input.style.display = k === 'values' || k === 'all' ? 'none' : '';
    input.type = k === 'contains' ? 'text' : 'number';
    input.placeholder =
      k === 'contains' ? 'Text to look for' : k === 'top10' ? 'Number of rows (N)' : 'Number';
    if (k === 'contains') input.value = r && r.kind === 'contains' ? r.value : '';
    else if (k === 'top10') input.value = String(r && r.kind === 'top10' ? r.rank : 10);
    else input.value = r && (r.kind === 'greater' || r.kind === 'less') ? r.value : '';
    err.textContent = '';
  };
  sync();
  kind.addEventListener('change', sync);
  const close = closable(pop, () => pop.remove());
  const apply = async (next: FilterColumnData | null) => {
    try {
      await o.onApply(next);
      close();
    } catch (e) {
      err.textContent = messageOf(e);
    }
  };
  pop.addEventListener('click', (event) => {
    const a = (event.target as HTMLElement).closest<HTMLElement>('[data-a]')?.dataset.a;
    if (a === 'close') close();
    if (a === 'clear') void apply(null);
    if (a !== 'ok') return;
    const k = kind.value;
    const text = input.value.trim();
    if (k === 'all') void apply(null);
    else if (k === 'values') {
      const ticked = Array.from(vals.querySelectorAll<HTMLInputElement>('input:checked')).map(
        (el) => el.value
      );
      if (ticked.length === o.values.length) void apply(null);
      else void apply({ col: o.colId, kind: k, value: '', values: ticked, rank: 0 });
    } else if (k === 'contains') {
      if (!text) err.textContent = 'Enter the text to look for';
      else void apply({ col: o.colId, kind: k, value: text, values: [], rank: 0 });
    } else if (k === 'top10') {
      const n = Math.floor(Number(text));
      if (!Number.isFinite(n) || n < 1) err.textContent = 'Enter a whole number, 1 or more';
      else void apply({ col: o.colId, kind: k, value: '', values: [], rank: n });
    } else if (text === '' || !Number.isFinite(Number(text))) {
      err.textContent = 'Enter a number';
    } else void apply({ col: o.colId, kind: k, value: text, values: [], rank: 0 });
  });
}

export interface SortDialogOptions {
  columns: SortColumn[];
  initialCol: number;
  header: boolean;
  onApply: (keys: SortKeyData[], header: boolean) => Promise<void>;
}

interface KeyRow {
  col: number;
  order: string;
  color: string;
  list: string;
}

/** The multi-key Sort dialog: value, colour or custom-list keys, in order. */
export function openSortDialog(o: SortDialogOptions): void {
  if (document.querySelector('.sf-overlay')) return;
  const overlay = make('div', 'dlg-overlay sf-overlay');
  overlay.innerHTML = `<div class="dlg-box sf-box">
    <div class="dlg-title">Sort</div>
    <div class="sf-keys"></div>
    <div class="sf-bar"><button class="dlg-btn sf-add" type="button">Add key</button></div>
    <label class="sf-head"><input type="checkbox" class="sf-hdr"> First row is a header (do not sort it)</label>
    <div class="cf-error sf-err"></div>
    <div class="dlg-footer">
      <span class="dlg-hint">Keys are tried in order: the first one that tells two rows apart decides.</span>
      <span class="dlg-buttons">
        <button class="dlg-btn sf-cancel" type="button">Cancel</button>
        <button class="dlg-btn dlg-btn-primary sf-ok" type="button">Sort</button>
      </span>
    </div>
  </div>`;
  document.body.appendChild(overlay);
  const dlg = overlay.querySelector('.dlg-box') as HTMLElement;
  const keysEl = dlg.querySelector('.sf-keys') as HTMLElement;
  const errEl = dlg.querySelector('.sf-err') as HTMLElement;
  const hdr = dlg.querySelector('.sf-hdr') as HTMLInputElement;
  hdr.checked = o.header;
  const first = o.columns.find((c) => c.offset === o.initialCol) ?? o.columns[0];
  const rows: KeyRow[] = [{ col: first ? first.offset : 0, order: 'asc', color: '#FFC7CE', list: '' }];

  const render = () => {
    keysEl.innerHTML = rows
      .map((row, index) => {
        const cols = o.columns
          .map(
            (c) =>
              `<option value="${c.offset}"${c.offset === row.col ? ' selected' : ''}>${esc(c.label)}</option>`
          )
          .join('');
        const orders = ORDERS.map(
          ([id, label]) => `<option value="${id}"${id === row.order ? ' selected' : ''}>${label}</option>`
        ).join('');
        const extra =
          row.order === 'list'
            ? `<input type="text" data-k="list" value="${esc(row.list)}" placeholder="Low, Medium, High">`
            : row.order === 'fill' || row.order === 'font'
              ? `<input type="color" data-k="color" value="${row.color}">`
              : '';
        const del = `<button type="button" class="cf-mini" data-k="del" title="Remove this key"${rows.length === 1 ? ' disabled' : ''}>×</button>`;
        return `<div class="sf-row" data-i="${index}"><select data-k="col">${cols}</select><select data-k="order">${orders}</select>${extra}${del}</div>`;
      })
      .join('');
  };
  render();
  const indexOf = (target: EventTarget | null) =>
    Number((target as HTMLElement).closest<HTMLElement>('.sf-row')?.dataset.i);
  keysEl.addEventListener('input', (event) => {
    const t = event.target as HTMLInputElement;
    const row = rows[indexOf(t)];
    if (!row) return;
    if (t.dataset.k === 'list') row.list = t.value;
    else row.color = t.value;
  });
  keysEl.addEventListener('change', (event) => {
    const t = event.target as HTMLSelectElement;
    const row = rows[indexOf(t)];
    if (!row) return;
    if (t.dataset.k === 'col') row.col = Number(t.value);
    else if (t.dataset.k === 'order') {
      row.order = t.value;
      render();
    }
  });
  keysEl.addEventListener('click', (event) => {
    const t = event.target as HTMLElement;
    if (t.dataset.k !== 'del' || rows.length === 1) return;
    const index = indexOf(t);
    if (Number.isFinite(index)) {
      rows.splice(index, 1);
      render();
    }
  });
  const close = closable(dlg, () => overlay.remove());
  (dlg.querySelector('.sf-cancel') as HTMLElement).addEventListener('click', close);
  (dlg.querySelector('.sf-add') as HTMLElement).addEventListener('click', () => {
    if (rows.length >= 5) {
      errEl.textContent = 'Five keys are enough';
      return;
    }
    const next = o.columns.find((c) => !rows.some((r) => r.col === c.offset)) ?? o.columns[0];
    rows.push({ col: next ? next.offset : 0, order: 'asc', color: '#FFC7CE', list: '' });
    errEl.textContent = '';
    render();
  });
  (dlg.querySelector('.sf-ok') as HTMLElement).addEventListener('click', () => {
    const keys: SortKeyData[] = [];
    for (const row of rows) {
      if (row.order === 'list') {
        const list = row.list
          .split(',')
          .map((s) => s.trim())
          .filter(Boolean);
        if (list.length === 0) {
          errEl.textContent = 'Type the custom list, separated by commas';
          return;
        }
        keys.push({ col: row.col, order: 'list', color: '', list });
      } else if (row.order === 'fill' || row.order === 'font') {
        keys.push({ col: row.col, order: row.order, color: row.color.toUpperCase(), list: [] });
      } else {
        keys.push({ col: row.col, order: row.order, color: '', list: [] });
      }
    }
    void o.onApply(keys, hdr.checked).then(close, (e) => {
      errEl.textContent = messageOf(e);
    });
  });
}
