// Find & Replace panel (Ctrl+F). The panel is pure UI; the app supplies the
// search/replace callbacks so this file stays independent of the backend.

export interface FindOptions {
  matchCase: boolean;
  wholeCell: boolean;
  inFormulas: boolean;
}

export interface FindReplaceCallbacks {
  findNext: (query: string, opts: FindOptions) => boolean;
  replaceOne: (query: string, replacement: string, opts: FindOptions) => number;
  replaceAll: (query: string, replacement: string, opts: FindOptions) => number;
}

let panel: HTMLElement | null = null;

function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  props: Partial<HTMLElementTagNameMap[K]> = {},
  children: (Node | string)[] = []
): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  Object.assign(node, props);
  for (const child of children) node.append(child);
  return node;
}

export function closeFindReplace(): void {
  panel?.remove();
  panel = null;
}

export function openFindReplace(callbacks: FindReplaceCallbacks): void {
  if (panel) {
    (panel.querySelector('.find-input') as HTMLInputElement | null)?.focus();
    (panel.querySelector('.find-input') as HTMLInputElement | null)?.select();
    return;
  }

  const root = el('div', { className: 'find-panel' });

  const header = el('div', { className: 'find-header' }, [
    el('span', { className: 'find-title' }, ['Find & Replace']),
  ]);
  const closeBtn = el('button', { className: 'find-close', textContent: '✕' });
  closeBtn.title = 'Close (Esc)';
  closeBtn.addEventListener('click', () => closeFindReplace());
  header.appendChild(closeBtn);

  const findInput = el('input', {
    className: 'find-input',
    type: 'text',
    placeholder: 'Find',
    spellcheck: false,
  } as any) as HTMLInputElement;

  const replaceInput = el('input', {
    className: 'find-replace',
    type: 'text',
    placeholder: 'Replace with',
    spellcheck: false,
  } as any) as HTMLInputElement;

  const opts: FindOptions = { matchCase: false, wholeCell: false, inFormulas: true };

  const check = (label: string, key: keyof FindOptions) => {
    const input = el('input', { type: 'checkbox' } as any) as HTMLInputElement;
    input.checked = opts[key];
    input.addEventListener('change', () => {
      (opts as any)[key] = input.checked;
    });
    const wrap = el('label', { className: 'find-check' }, [input, label]);
    return wrap;
  };

  const findBtn = el('button', { className: 'find-btn', textContent: 'Find Next' });
  const replaceBtn = el('button', { className: 'find-btn', textContent: 'Replace' });
  const allBtn = el('button', { className: 'find-btn find-btn-primary', textContent: 'Replace All' });
  const status = el('span', { className: 'find-status' });

  const query = () => findInput.value;
  const setStatus = (text: string, bad = false) => {
    status.textContent = text;
    status.classList.toggle('bad', bad);
  };

  findBtn.addEventListener('click', () => {
    if (!query()) return;
    const found = callbacks.findNext(query(), opts);
    setStatus(found ? '' : 'No match', !found);
  });

  replaceBtn.addEventListener('click', () => {
    if (!query()) return;
    const n = callbacks.replaceOne(query(), replaceInput.value, opts);
    setStatus(n ? 'Replaced 1' : 'No match', !n);
  });

  allBtn.addEventListener('click', () => {
    if (!query()) return;
    const n = callbacks.replaceAll(query(), replaceInput.value, opts);
    setStatus(n ? `Replaced ${n} cell${n === 1 ? '' : 's'}` : 'No match', !n);
  });

  findInput.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') {
      e.preventDefault();
      findBtn.click();
    } else if (e.key === 'Escape') {
      e.preventDefault();
      closeFindReplace();
    }
  });
  replaceInput.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') {
      e.preventDefault();
      replaceBtn.click();
    } else if (e.key === 'Escape') {
      e.preventDefault();
      closeFindReplace();
    }
  });

  const checks = el('div', { className: 'find-checks' }, [
    check('Match case', 'matchCase'),
    check('Whole cell', 'wholeCell'),
    check('In formulas', 'inFormulas'),
  ]);

  root.append(
    header,
    findInput,
    replaceInput,
    checks,
    el('div', { className: 'find-actions' }, [findBtn, replaceBtn, allBtn]),
    status
  );

  document.body.appendChild(root);
  panel = root;
  findInput.focus();
  findInput.select();
}
