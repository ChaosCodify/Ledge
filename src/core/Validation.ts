// Input checks (data validation): the dialog that lists and edits the rules of
// a sheet, and the dropdown popup for a list rule. Rust checks and stores the
// rules; this file only draws the form and sends the list of rules.

export interface ValidationData {
  ranges: string;
  /** "", "whole", "decimal", "list", "date", "time", "textLength", "custom" or "other". */
  kind: string;
  operator: string;
  formula1: string;
  formula2: string;
  allow_blank: boolean;
  hide_dropdown: boolean;
  show_input: boolean;
  show_error: boolean;
  error_style: string;
  prompt_title: string;
  prompt: string;
  error_title: string;
  error: string;
  raw?: string;
}

/** What the grid shows for the active cell. */
export interface ValidationNote {
  has_list: boolean;
  broken: boolean;
  show_error: boolean;
  error_style: string;
  error_title: string;
  error: string;
  show_input: boolean;
  prompt_title: string;
  prompt: string;
}

const KINDS: Array<[string, string]> = [
  ['', 'Any value'],
  ['whole', 'Whole number'],
  ['decimal', 'Decimal'],
  ['list', 'List (dropdown)'],
  ['date', 'Date'],
  ['time', 'Time'],
  ['textLength', 'Text length'],
  ['custom', 'Custom formula'],
];

const OPS: Array<[string, string]> = [
  ['between', 'is between'],
  ['notBetween', 'is not between'],
  ['equal', 'is equal to'],
  ['notEqual', 'is not equal to'],
  ['greaterThan', 'is greater than'],
  ['lessThan', 'is less than'],
  ['greaterThanOrEqual', 'is greater than or equal to'],
  ['lessThanOrEqual', 'is less than or equal to'],
];

const STYLES: Array<[string, string]> = [
  ['stop', 'Stop (red)'],
  ['warning', 'Warning (yellow)'],
  ['information', 'Information (blue)'],
];

function esc(text: string): string {
  return text.replace(/[&<>"']/g, (ch) => `&#${ch.charCodeAt(0)};`);
}

function messageOf(err: unknown): string {
  const text = err instanceof Error ? err.message : String(err);
  return text.replace(/^Error:\s*/, '');
}

function kindLabel(kind: string): string {
  return KINDS.find(([id]) => id === kind)?.[1] ?? 'Excel rule, kept as it is in the file';
}

function opLabel(op: string): string {
  return OPS.find(([id]) => id === op)?.[1] ?? op;
}

/** A date serial or time part as it reads in a field. */
function showLimit(kind: string, text: string): string {
  const t = text.trim();
  if (t !== '' && Number.isFinite(Number(t))) {
    if (kind === 'date') {
      const d = new Date(Date.UTC(1899, 11, 30) + Math.round(Number(t)) * 86400000);
      return d.toISOString().slice(0, 10);
    }
    if (kind === 'time') {
      const mins = Math.round(Number(t) * 1440);
      return `${String(Math.floor(mins / 60)).padStart(2, '0')}:${String(mins % 60).padStart(2, '0')}`;
    }
  }
  return t;
}

/** Excel stores a typed list like 1,2,3 as "1,2,3". Do the same for a bare list. */
function normalizeSource(kind: string, text: string): string {
  const t = text.trim();
  if (kind === 'list' && t.includes(',') && !t.startsWith('"')) return `"${t}"`;
  return t;
}

export function describeValidation(r: ValidationData): string {
  if (r.kind === 'other') return 'Excel rule, kept as it is in the file';
  if (r.kind === '') return 'Any value';
  if (r.kind === 'list') return `List: ${r.formula1 || '(no source)'}`;
  if (r.kind === 'custom') return `Custom: =${r.formula1.replace(/^=/, '')}`;
  const two = r.operator === 'between' || r.operator === 'notBetween';
  const limits = `${showLimit(r.kind, r.formula1)}${two ? ` and ${showLimit(r.kind, r.formula2)}` : ''}`;
  return `${kindLabel(r.kind)} ${opLabel(r.operator || 'between')} ${limits}`;
}

function blankRule(selection: string): ValidationData {
  return {
    ranges: selection,
    kind: 'list',
    operator: 'between',
    formula1: '',
    formula2: '',
    allow_blank: false,
    hide_dropdown: false,
    show_input: true,
    show_error: true,
    error_style: 'stop',
    prompt_title: '',
    prompt: '',
    error_title: '',
    error: '',
  };
}

function field(label: string, inner: string): string {
  return `<label class="cf-field"><span>${label}</span>${inner}</label>`;
}

function extraHtml(r: ValidationData): string {
  const k = r.kind;
  let html = '';
  if (k === 'list') {
    html += field('Source', `<input type="text" data-f="formula1" value="${esc(r.formula1)}" placeholder="A1:A10 or &quot;Yes,No&quot;">`);
  } else if (k === 'custom') {
    html += field('Formula', `<input type="text" data-f="formula1" value="${esc(r.formula1 ? `=${r.formula1.replace(/^=/, '')}` : '')}" placeholder="=A1&gt;10">`);
  } else if (k !== '' && k !== 'other') {
    const op = r.operator || 'between';
    const two = op === 'between' || op === 'notBetween';
    const ph = k === 'date' ? '2026-01-01' : k === 'time' ? '09:00' : '10';
    html += field(
      'Condition',
      `<select data-f="operator">${OPS.map(([id, label]) => `<option value="${id}"${id === op ? ' selected' : ''}>${label}</option>`).join('')}</select>`
    );
    html += field(
      two ? 'Minimum' : 'Value',
      `<input type="text" data-f="formula1" value="${esc(showLimit(k, r.formula1))}" placeholder="${ph}">`
    );
    if (two) {
      html += field('Maximum', `<input type="text" data-f="formula2" value="${esc(showLimit(k, r.formula2))}" placeholder="${ph}">`);
    }
  }
  const checks: string[] = [];
  if (k === 'list') {
    checks.push(`<label class="cf-check"><input type="checkbox" data-f="show_dropdown"${r.hide_dropdown ? '' : ' checked'}><span>Show the ▼ arrow in the cell</span></label>`);
  }
  checks.push(`<label class="cf-check"><input type="checkbox" data-f="allow_blank"${r.allow_blank ? ' checked' : ''}><span>Ignore blank cells</span></label>`);
  checks.push(`<label class="cf-check"><input type="checkbox" data-f="show_input"${r.show_input ? ' checked' : ''}><span>Show input hint</span></label>`);
  checks.push(`<label class="cf-check"><input type="checkbox" data-f="show_error"${r.show_error ? ' checked' : ''}><span>Show error alert</span></label>`);
  html += `<div class="cf-fields">${checks.join('')}</div>`;
  html += field('Hint title', `<input type="text" data-f="prompt_title" value="${esc(r.prompt_title)}" placeholder="Pick one">`);
  html += field('Hint message', `<input type="text" data-f="prompt" value="${esc(r.prompt)}" placeholder="Shown when the cell is picked">`);
  html += field(
    'Alert style',
    `<select data-f="error_style">${STYLES.map(([id, label]) => `<option value="${id}"${id === (r.error_style || 'stop') ? ' selected' : ''}>${label}</option>`).join('')}</select>`
  );
  html += field('Error title', `<input type="text" data-f="error_title" value="${esc(r.error_title)}" placeholder="Not allowed">`);
  html += field('Error message', `<input type="text" data-f="error" value="${esc(r.error)}" placeholder="This value breaks the rule.">`);
  return html;
}

export interface ValidationDialogOptions {
  title: string;
  rules: ValidationData[];
  /** First cell or range of the selection, for a new rule. */
  selection: string;
  onApply: (rules: ValidationData[]) => Promise<void>;
}

export function openValidationDialog(opts: ValidationDialogOptions): void {
  if (document.querySelector('.dv-overlay')) return;
  let rules: ValidationData[] = opts.rules.map((rule) => ({ ...rule }));
  let editing: number | null = null;

  const overlay = document.createElement('div');
  overlay.className = 'dlg-overlay dv-overlay';
  overlay.innerHTML = `<div class="dlg-box cf-box dv-box">
    <div class="dlg-title"></div>
    <div class="cf-list"></div>
    <div class="cf-editor" hidden></div>
    <div class="cf-error"></div>
    <div class="dlg-footer">
      <span class="dlg-hint">Values that break a rule are marked, never blocked.</span>
      <span class="dlg-buttons">
        <button class="dlg-btn" data-act="clear">Remove all</button>
        <button class="dlg-btn" data-act="add">Add rule…</button>
        <button class="dlg-btn" data-act="close">Close</button>
        <button class="dlg-btn dlg-btn-primary" data-act="save">Save rules</button>
      </span>
    </div>
  </div>`;
  document.body.appendChild(overlay);
  const box = overlay.querySelector('.dlg-box') as HTMLElement;
  (box.querySelector('.dlg-title') as HTMLElement).textContent = opts.title;
  const listEl = box.querySelector('.cf-list') as HTMLElement;
  const editorEl = box.querySelector('.cf-editor') as HTMLElement;
  const errorEl = box.querySelector('.cf-error') as HTMLElement;
  const showError = (message: string) => {
    errorEl.textContent = message;
  };

  const close = () => {
    document.removeEventListener('keydown', onKey, true);
    overlay.remove();
  };
  const onKey = (event: KeyboardEvent) => {
    if (event.key !== 'Escape') return;
    event.preventDefault();
    if (editing !== null) {
      editing = null;
      render();
    } else close();
  };
  document.addEventListener('keydown', onKey, true);
  overlay.addEventListener('mousedown', (event) => {
    if (event.target === overlay) close();
  });
  // Keys typed in the form must not reach the grid shortcuts behind it.
  overlay.addEventListener('keydown', (event) => {
    if (event.key !== 'Escape') event.stopPropagation();
  });

  const renderList = () => {
    if (rules.length === 0) {
      listEl.innerHTML = '<p class="cf-empty">No input checks on this sheet.</p>';
      return;
    }
    listEl.innerHTML = rules
      .map((rule, index) => {
        const buttons =
          (rule.kind !== 'other' ? '<button class="cf-mini" data-op="edit" title="Change this rule">Edit</button>' : '') +
          '<button class="cf-mini" data-op="remove" title="Delete this rule">Remove</button>';
        return `<div class="cf-row" data-i="${index}"><span class="cf-num">${index + 1}</span><span class="cf-text"><b>${esc(rule.ranges)}</b> · ${esc(describeValidation(rule))}</span>${buttons}</div>`;
      })
      .join('');
  };

  const fieldIn = <T extends HTMLElement>(name: string) =>
    editorEl.querySelector(`[data-f="${name}"]`) as T | null;

  editorEl.addEventListener('change', (event) => {
    const target = event.target as HTMLElement;
    if (target.dataset?.f !== 'kind' && target.dataset?.f !== 'operator') return;
    const k = fieldIn<HTMLSelectElement>('kind')!.value;
    const r = blankRule(fieldIn<HTMLInputElement>('ranges')?.value ?? '');
    r.kind = k;
    r.formula1 = (fieldIn<HTMLInputElement>('formula1')?.value ?? '').trim();
    r.formula2 = (fieldIn<HTMLInputElement>('formula2')?.value ?? '').trim();
    r.operator = fieldIn<HTMLSelectElement>('operator')?.value ?? 'between';
    r.allow_blank = fieldIn<HTMLInputElement>('allow_blank')?.checked ?? false;
    r.hide_dropdown = !(fieldIn<HTMLInputElement>('show_dropdown')?.checked ?? true);
    r.show_input = fieldIn<HTMLInputElement>('show_input')?.checked ?? true;
    r.show_error = fieldIn<HTMLInputElement>('show_error')?.checked ?? true;
    r.error_style = fieldIn<HTMLSelectElement>('error_style')?.value ?? 'stop';
    r.prompt_title = fieldIn<HTMLInputElement>('prompt_title')?.value ?? '';
    r.prompt = fieldIn<HTMLInputElement>('prompt')?.value ?? '';
    r.error_title = fieldIn<HTMLInputElement>('error_title')?.value ?? '';
    r.error = fieldIn<HTMLInputElement>('error')?.value ?? '';
    (editorEl.querySelector('.cf-dvfields') as HTMLElement).innerHTML = extraHtml(r);
  });

  listEl.addEventListener('click', (event) => {
    const target = (event.target as HTMLElement).closest<HTMLButtonElement>('[data-op]');
    if (!target || target.disabled) return;
    const index = Number(target.closest<HTMLElement>('.cf-row')?.dataset.i);
    const op = target.dataset.op;
    if (op === 'edit') {
      editing = index;
      buildEditor({ ...rules[index] });
      renderList();
      return;
    }
    if (op === 'remove') {
      rules.splice(index, 1);
    } else return;
    editing = null;
    showError('');
    render();
  });

  /** Show the form for one rule (new or existing). */
  const buildEditor = (rule: ValidationData) => {
    editorEl.hidden = false;
    showError('');
    const kinds = KINDS.filter(([id]) => id !== 'other')
      .map(([id, label]) => `<option value="${id}"${id === rule.kind ? ' selected' : ''}>${label}</option>`)
      .join('');
    editorEl.innerHTML =
      field('Apply to', `<input type="text" data-f="ranges" value="${esc(rule.ranges)}" placeholder="A1:A10">`) +
      field('Allow', `<select data-f="kind">${kinds}</select>`) +
      `<div class="cf-dvfields">${extraHtml(rule)}</div>` +
      `<div class="cf-editor-actions"><button class="dlg-btn dlg-btn-primary" data-act="use">${editing === -1 ? 'Add this check' : 'Use this check'}</button><button class="dlg-btn" data-act="cancel">Cancel</button></div>`;
  };

  editorEl.addEventListener('click', (event) => {
    const act = (event.target as HTMLElement).closest<HTMLElement>('[data-act]')?.dataset.act;
    if (act === 'cancel') {
      editing = null;
      showError('');
      render();
      return;
    }
    if (act !== 'use') return;
    const rangeText = (fieldIn<HTMLInputElement>('ranges')?.value ?? '').trim().replace(/\s+/g, ' ');
    if (!rangeText) {
      showError('Enter a cell range, for example A1:A10.');
      return;
    }
    const k = fieldIn<HTMLSelectElement>('kind')?.value ?? '';
    const next = blankRule(rangeText);
    next.kind = k;
    next.operator = fieldIn<HTMLSelectElement>('operator')?.value ?? 'between';
    next.formula1 = normalizeSource(k, fieldIn<HTMLInputElement>('formula1')?.value ?? '');
    next.formula2 = (fieldIn<HTMLInputElement>('formula2')?.value ?? '').trim();
    if (k === 'list' && !next.formula1) {
      showError('Enter the list source: a range like A1:A10, or values like "Yes,No".');
      return;
    }
    if (k === 'custom' && !next.formula1) {
      showError('Enter a formula, for example =A1>10.');
      return;
    }
    if (k !== '' && k !== 'list' && k !== 'custom') {
      if (!next.formula1) {
        showError('Enter the value for the limit.');
        return;
      }
      if ((next.operator === 'between' || next.operator === 'notBetween') && !next.formula2) {
        showError('Enter the second limit.');
        return;
      }
    }
    next.allow_blank = fieldIn<HTMLInputElement>('allow_blank')?.checked ?? false;
    next.hide_dropdown = !(fieldIn<HTMLInputElement>('show_dropdown')?.checked ?? true);
    next.show_input = fieldIn<HTMLInputElement>('show_input')?.checked ?? true;
    next.show_error = fieldIn<HTMLInputElement>('show_error')?.checked ?? true;
    next.error_style = fieldIn<HTMLSelectElement>('error_style')?.value ?? 'stop';
    next.prompt_title = (fieldIn<HTMLInputElement>('prompt_title')?.value ?? '').trim();
    next.prompt = (fieldIn<HTMLInputElement>('prompt')?.value ?? '').trim();
    next.error_title = (fieldIn<HTMLInputElement>('error_title')?.value ?? '').trim();
    next.error = (fieldIn<HTMLInputElement>('error')?.value ?? '').trim();
    next.raw = '';
    if (editing !== null && editing >= 0) rules[editing] = next;
    else rules.push(next);
    editing = null;
    showError('');
    render();
  });

  const render = () => {
    renderList();
    if (editing === null) {
      editorEl.hidden = true;
      editorEl.innerHTML = '';
    }
  };

  const save = async (button: HTMLButtonElement) => {
    if (editing !== null) {
      showError('Use or cancel the check you are editing first.');
      return;
    }
    button.disabled = true;
    try {
      await opts.onApply(rules.map((rule) => ({ ...rule })));
      close();
    } catch (err) {
      showError(messageOf(err));
      button.disabled = false;
    }
  };

  box.addEventListener('click', (event) => {
    const button = (event.target as HTMLElement).closest<HTMLButtonElement>('[data-act]');
    const act = button?.dataset.act;
    if (act === 'close') close();
    else if (act === 'clear') {
      rules = [];
      editing = null;
      showError('');
      render();
    } else if (act === 'add') {
      editing = -1;
      buildEditor(blankRule(opts.selection));
      renderList();
    } else if (act === 'save') void save(button!);
  });

  render();
}

export interface ValidationListOptions {
  left: number;
  top: number;
  options: string[];
  current: string;
  onPick: (value: string) => void;
}

/** The dropdown for a list check, under the cell. Keys: Up, Down, Enter, Esc. */
export function openValidationList(o: ValidationListOptions): void {
  document.querySelector('.vl-pop')?.remove();
  if (o.options.length === 0) return;
  const pop = document.createElement('div');
  pop.className = 'vl-pop';
  pop.style.left = `${Math.max(4, Math.min(window.innerWidth - 204, o.left))}px`;
  pop.style.top = `${Math.max(4, Math.min(window.innerHeight - 210, o.top))}px`;
  pop.innerHTML = o.options.map((v, i) => `<button type="button" class="vl-item" data-i="${i}">${esc(v)}</button>`).join('');
  document.body.appendChild(pop);
  const buttons = Array.from(pop.querySelectorAll<HTMLButtonElement>('.vl-item'));
  let active = Math.max(0, o.options.findIndex((v) => v.trim().toLowerCase() === o.current.trim().toLowerCase()));
  const mark = () => buttons.forEach((b, i) => b.classList.toggle('active', i === active));
  const close = () => {
    document.removeEventListener('keydown', onKey, true);
    document.removeEventListener('mousedown', outside, true);
    pop.remove();
  };
  const pick = (i: number) => {
    const value = o.options[i];
    close();
    if (value !== undefined) o.onPick(value);
  };
  const onKey = (event: KeyboardEvent) => {
    if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      close();
    } else if (event.key === 'ArrowDown') {
      event.preventDefault();
      event.stopPropagation();
      active = (active + 1) % buttons.length;
      mark();
    } else if (event.key === 'ArrowUp') {
      event.preventDefault();
      event.stopPropagation();
      active = (active - 1 + buttons.length) % buttons.length;
      mark();
    } else if (event.key === 'Enter') {
      event.preventDefault();
      event.stopPropagation();
      pick(active);
    } else if (event.key !== 'Tab') {
      // Any other key goes back to the grid (typing starts a new value).
      close();
    }
  };
  const outside = (event: MouseEvent) => {
    if (!pop.contains(event.target as Node)) close();
  };
  pop.addEventListener('click', (event) => {
    const button = (event.target as HTMLElement).closest<HTMLElement>('.vl-item');
    if (button) pick(Number(button.dataset.i));
  });
  pop.addEventListener('mousedown', (event) => event.preventDefault());
  document.addEventListener('keydown', onKey, true);
  window.setTimeout(() => {
    if (pop.isConnected) document.addEventListener('mousedown', outside, true);
  }, 0);
  mark();
  buttons[active]?.scrollIntoView({ block: 'nearest' });
}
