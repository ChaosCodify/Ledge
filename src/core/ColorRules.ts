// Colour rules (conditional formatting) dialog: list rules, add, edit, move
// them up or down, remove, and save the whole list in one step. Rust checks
// and stores the rules; this file only draws the form.

export interface ColorRuleData {
  ranges: string;
  kind: string;
  value: string;
  value2: string;
  rank: number;
  fill: string;
  font: string;
  min_color: string;
  max_color: string;
  bar_color: string;
  priority: number;
  raw_rule?: string;
  raw_dxf?: string;
}

/** What one rule shows on one cell, as the grid draws it. */
export interface ConditionalStyleData {
  row: number;
  col: number;
  fill?: string;
  font?: string;
  /** Data bar length, 0 to 1. */
  bar?: number;
  bar_color?: string;
}

const KIND_LABELS: Array<[string, string]> = [
  ['greater', 'Cell value is greater than'],
  ['less', 'Cell value is less than'],
  ['between', 'Cell value is between'],
  ['equal', 'Cell value is equal to'],
  ['contains', 'Text contains'],
  ['blank', 'Cell is blank'],
  ['formula', 'Formula is true'],
  ['top', 'Top N values'],
  ['bottom', 'Bottom N values'],
  ['color_scale', 'Two-colour scale'],
  ['data_bar', 'Data bar'],
];

export function describeRule(rule: ColorRuleData): string {
  const label = KIND_LABELS.find(([id]) => id === rule.kind)?.[1] ?? 'Excel rule';
  switch (rule.kind) {
    case 'greater':
    case 'less':
    case 'equal':
      return `${label} ${rule.value}`;
    case 'between':
      return `${label} ${rule.value} and ${rule.value2}`;
    case 'contains':
      return `${label} "${rule.value}"`;
    case 'formula':
      return `${label} (${rule.value})`;
    case 'top':
    case 'bottom':
      return `${label} (${rule.rank || 10})`;
    case 'color_scale':
      return `${label} ${rule.min_color} to ${rule.max_color}`;
    case 'data_bar':
      return `${label} ${rule.bar_color}`;
    case 'blank':
      return label;
    default:
      return 'Excel rule, kept as it is in the file';
  }
}

function swatchColor(rule: ColorRuleData): string {
  if (rule.kind === 'data_bar') return rule.bar_color || '#638EC6';
  if (rule.kind === 'color_scale') {
    return rule.min_color && rule.max_color
      ? `linear-gradient(90deg, ${rule.min_color}, ${rule.max_color})`
      : '#F8696B';
  }
  return rule.fill || 'transparent';
}

export function blankRule(ranges: string): ColorRuleData {
  return {
    ranges,
    kind: 'greater',
    value: '',
    value2: '',
    rank: 0,
    fill: '#FFC7CE',
    font: '',
    min_color: '#F8696B',
    max_color: '#63BE7B',
    bar_color: '#638EC6',
    priority: 0,
  };
}

export interface ColorRulesOptions {
  title: string;
  rules: ColorRuleData[];
  /** First cell or range of the selection, for a new rule. */
  selection: string;
  onApply: (rules: ColorRuleData[]) => Promise<void>;
}

function isNumber(text: string): boolean {
  return text.trim() !== '' && Number.isFinite(Number(text));
}

function messageOf(err: unknown): string {
  const text = err instanceof Error ? err.message : String(err);
  return text.replace(/^Error:\s*/, '');
}

function esc(text: string): string {
  return text.replace(/[&<>"']/g, (ch) => `&#${ch.charCodeAt(0)};`);
}

function colorValue(value: string, fallback: string): string {
  return /^#[0-9a-fA-F]{6}$/.test(value) ? value : fallback;
}

function fieldHtml(label: string, inner: string): string {
  return `<label class="cf-field"><span>${label}</span>${inner}</label>`;
}

/** The fields that belong to one rule type. */
function extraHtml(rule: ColorRuleData, kind: string): string {
  let html = '';
  if (kind === 'greater' || kind === 'less' || kind === 'equal') {
    html += fieldHtml(
      kind === 'equal' ? 'Value' : 'Compare with',
      `<input type="text" data-f="value" value="${esc(rule.value)}" placeholder="${kind === 'equal' ? '10 or text' : '10'}">`
    );
  } else if (kind === 'between') {
    html +=
      fieldHtml(
        'From',
        `<input type="text" data-f="value" value="${esc(rule.value)}" placeholder="10">`
      ) +
      fieldHtml('To', `<input type="text" data-f="value2" value="${esc(rule.value2)}" placeholder="20">`);
  } else if (kind === 'contains') {
    html += fieldHtml(
      'Text',
      `<input type="text" data-f="value" value="${esc(rule.value)}" placeholder="text">`
    );
  } else if (kind === 'formula') {
    html += fieldHtml(
      'Formula for the first cell of the range',
      `<input type="text" data-f="value" value="${esc(rule.value)}" placeholder="=A1>10">`
    );
  } else if (kind === 'top' || kind === 'bottom') {
    html += fieldHtml('N', `<input type="number" min="1" data-f="rank" value="${rule.rank || 10}">`);
  } else if (kind === 'color_scale') {
    html +=
      fieldHtml(
        'Low colour',
        `<input type="color" data-f="min_color" value="${colorValue(rule.min_color, '#F8696B')}">`
      ) +
      fieldHtml(
        'High colour',
        `<input type="color" data-f="max_color" value="${colorValue(rule.max_color, '#63BE7B')}">`
      );
  } else if (kind === 'data_bar') {
    html += fieldHtml(
      'Bar colour',
      `<input type="color" data-f="bar_color" value="${colorValue(rule.bar_color, '#638EC6')}">`
    );
  }
  if (kind !== 'color_scale' && kind !== 'data_bar') {
    html +=
      `<label class="cf-check"><input type="checkbox" data-f="fill_on"${rule.fill ? ' checked' : ''}><span>Fill</span><input type="color" data-f="fill" value="${colorValue(rule.fill, '#FFC7CE')}"></label>` +
      `<label class="cf-check"><input type="checkbox" data-f="font_on"${rule.font ? ' checked' : ''}><span>Text</span><input type="color" data-f="font" value="${colorValue(rule.font, '#9C0006')}"></label>`;
  }
  return html;
}

export function openColorRulesDialog(opts: ColorRulesOptions): void {
  if (document.querySelector('.cf-overlay')) return;
  let rules: ColorRuleData[] = opts.rules.map((rule) => ({ ...rule }));
  // null: no editor open. -1: a new rule. 0 and up: index of a rule in `rules`.
  let editing: number | null = null;
  let draft: ColorRuleData = blankRule('');

  const overlay = document.createElement('div');
  overlay.className = 'dlg-overlay cf-overlay';
  overlay.innerHTML = `<div class="dlg-box cf-box">
    <div class="dlg-title"></div>
    <div class="cf-list"></div>
    <div class="cf-editor" hidden></div>
    <div class="cf-error"></div>
    <div class="dlg-footer">
      <span class="dlg-hint">Rule 1 wins over rule 2. Your own cell fill stays on top.</span>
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

  const renderList = () => {
    if (rules.length === 0) {
      listEl.innerHTML = '<p class="cf-empty">No colour rules on this sheet.</p>';
      return;
    }
    listEl.innerHTML = rules
      .map((rule, index) => {
        const buttons =
          `<button class="cf-mini" data-op="up" title="Move up (higher priority)"${index === 0 ? ' disabled' : ''}>↑</button>` +
          `<button class="cf-mini" data-op="down" title="Move down (lower priority)"${index === rules.length - 1 ? ' disabled' : ''}>↓</button>` +
          (rule.kind !== 'other'
            ? '<button class="cf-mini" data-op="edit" title="Change this rule">Edit</button>'
            : '') +
          '<button class="cf-mini" data-op="remove" title="Delete this rule">Remove</button>';
        return `<div class="cf-row" data-i="${index}"><span class="cf-num">${index + 1}</span><span class="cf-swatch" style="background:${swatchColor(rule)}"></span><span class="cf-text"><b>${esc(rule.ranges)}</b> · ${esc(describeRule(rule))}</span>${buttons}</div>`;
      })
      .join('');
  };

  const fieldIn = <T extends HTMLElement>(name: string) =>
    editorEl.querySelector(`[data-f="${name}"]`) as T | null;

  /** Copy what the fields hold into `draft`, with no checks. */
  const syncDraft = () => {
    const get = <T extends HTMLElement>(name: string) => fieldIn<T>(name);
    const el = get<HTMLInputElement>('ranges');
    if (!el) return;
    draft.ranges = el.value;
    draft.kind = get<HTMLSelectElement>('kind')?.value ?? draft.kind;
    if (get('value')) draft.value = get<HTMLInputElement>('value')!.value;
    if (get('value2')) draft.value2 = get<HTMLInputElement>('value2')!.value;
    if (get('rank')) draft.rank = Number(get<HTMLInputElement>('rank')!.value) || 0;
    if (get('min_color')) draft.min_color = get<HTMLInputElement>('min_color')!.value;
    if (get('max_color')) draft.max_color = get<HTMLInputElement>('max_color')!.value;
    if (get('bar_color')) draft.bar_color = get<HTMLInputElement>('bar_color')!.value;
    const fillOn = get<HTMLInputElement>('fill_on');
    if (fillOn) draft.fill = fillOn.checked ? get<HTMLInputElement>('fill')!.value : '';
    const fontOn = get<HTMLInputElement>('font_on');
    if (fontOn) draft.font = fontOn.checked ? get<HTMLInputElement>('font')!.value : '';
  };

  editorEl.addEventListener('input', syncDraft);
  editorEl.addEventListener('change', (event) => {
    syncDraft();
    if ((event.target as HTMLElement).dataset?.f !== 'kind') return;
    (editorEl.querySelector('.cf-fields') as HTMLElement).innerHTML = extraHtml(draft, draft.kind);
  });

  listEl.addEventListener('click', (event) => {
    const target = (event.target as HTMLElement).closest<HTMLButtonElement>('[data-op]');
    if (!target || target.disabled) return;
    const index = Number(target.closest<HTMLElement>('.cf-row')?.dataset.i);
    const op = target.dataset.op;
    if (op === 'up' && index > 0) {
      [rules[index - 1], rules[index]] = [rules[index], rules[index - 1]];
    } else if (op === 'down' && index < rules.length - 1) {
      [rules[index + 1], rules[index]] = [rules[index], rules[index + 1]];
    } else if (op === 'edit') {
      editing = index;
      buildEditor({ ...rules[index] });
      renderList();
      return;
    } else if (op === 'remove') {
      rules.splice(index, 1);
    } else {
      return;
    }
    editing = null;
    showError('');
    render();
  });

  /** Show the form for one rule (new or existing). */
  const buildEditor = (rule: ColorRuleData) => {
    draft = { ...rule };
    editorEl.hidden = false;
    showError('');
    const options = KIND_LABELS.map(
      ([id, label]) => `<option value="${id}"${id === rule.kind ? ' selected' : ''}>${label}</option>`
    ).join('');
    editorEl.innerHTML =
      fieldHtml(
        'Apply to',
        `<input type="text" data-f="ranges" value="${esc(rule.ranges)}" placeholder="A1:A10">`
      ) +
      fieldHtml('Rule type', `<select data-f="kind">${options}</select>`) +
      `<div class="cf-fields">${extraHtml(rule, rule.kind)}</div>` +
      `<div class="cf-editor-actions"><button class="dlg-btn dlg-btn-primary" data-act="use">${editing === -1 ? 'Add this rule' : 'Use this rule'}</button><button class="dlg-btn" data-act="cancel">Cancel</button></div>`;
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
    const k = fieldIn<HTMLSelectElement>('kind')!.value;
    const next = blankRule(rangeText);
    next.kind = k;
    next.value = (fieldIn<HTMLInputElement>('value')?.value ?? '').trim();
    next.value2 = (fieldIn<HTMLInputElement>('value2')?.value ?? '').trim();
    if (k === 'greater' || k === 'less') {
      if (!isNumber(next.value)) {
        showError('Enter a number to compare the cell with.');
        return;
      }
    } else if (k === 'between') {
      if (!isNumber(next.value) || !isNumber(next.value2)) {
        showError('Enter two numbers for the range.');
        return;
      }
    } else if (k === 'equal' || k === 'contains') {
      if (!next.value) {
        showError(k === 'contains' ? 'Enter the text to look for.' : 'Enter a value to compare with.');
        return;
      }
    } else if (k === 'formula') {
      if (!next.value) {
        showError('Enter a formula, for example =A1>10.');
        return;
      }
      if (!next.value.startsWith('=')) next.value = `=${next.value}`;
    } else if (k === 'top' || k === 'bottom') {
      next.rank = Math.max(1, Math.floor(Number(fieldIn<HTMLInputElement>('rank')?.value) || 10));
    } else if (k === 'color_scale') {
      next.min_color = fieldIn<HTMLInputElement>('min_color')!.value.toUpperCase();
      next.max_color = fieldIn<HTMLInputElement>('max_color')!.value.toUpperCase();
    } else if (k === 'data_bar') {
      next.bar_color = fieldIn<HTMLInputElement>('bar_color')!.value.toUpperCase();
    }
    if (k !== 'color_scale' && k !== 'data_bar') {
      next.fill = fieldIn<HTMLInputElement>('fill_on')!.checked
        ? fieldIn<HTMLInputElement>('fill')!.value.toUpperCase()
        : '';
      next.font = fieldIn<HTMLInputElement>('font_on')!.checked
        ? fieldIn<HTMLInputElement>('font')!.value.toUpperCase()
        : '';
      if (!next.fill && !next.font) {
        showError('Pick a fill colour, a text colour, or both.');
        return;
      }
    }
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
      showError('Use or cancel the rule you are editing first.');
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
