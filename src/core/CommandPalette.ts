// Command palette: Ctrl+K, type a few letters, press Enter.
//
// The list is read from the menus themselves, so a new menu item appears here
// with no second list to keep in step. No framework, no stored state.

export interface PaletteCommand {
  action: string;
  label: string;
  group: string;
  shortcut: string;
  keywords: string;
}

/** One command per menu item, with its menu name and shortcut. */
export function collectCommands(root: ParentNode = document): PaletteCommand[] {
  const commands: PaletteCommand[] = [];
  for (const menu of Array.from(root.querySelectorAll<HTMLElement>('.menu'))) {
    const group = menu.querySelector('.menu-title')?.textContent?.trim() ?? '';
    for (const item of Array.from(menu.querySelectorAll<HTMLElement>('.menu-item[data-action]'))) {
      const shortcut = item.querySelector('.shortcut')?.textContent?.trim() ?? '';
      const label = (item.textContent ?? '').replace(/\s+/g, ' ').replace(shortcut, '').trim();
      const action = item.dataset.action;
      if (!action || !label) continue;
      commands.push({
        action,
        label,
        group,
        shortcut,
        keywords: `${group} ${label} ${shortcut}`.toLowerCase(),
      });
    }
  }
  return commands;
}

/** Higher is better; -1 means "no match". A word start beats a stray letter. */
function score(command: PaletteCommand, query: string): number {
  const text = command.keywords;
  const at = text.indexOf(query);
  if (at < 0) return -1;
  const startOfWord = at === 0 || text[at - 1] === ' ';
  return (startOfWord ? 1000 : 500) - at;
}

export function openCommandPalette(commands: PaletteCommand[], onRun: (action: string) => void): void {
  if (document.querySelector('.palette-overlay')) return;

  const overlay = document.createElement('div');
  overlay.className = 'palette-overlay';

  const box = document.createElement('div');
  box.className = 'palette-box';
  box.innerHTML = `
    <input class="palette-input" type="text" spellcheck="false" placeholder="Type a command, then press Enter" />
    <div class="palette-list"></div>
    <div class="palette-foot"><span class="palette-count"></span><span>Up / Down to move, Enter to run, Esc to close</span></div>`;
  overlay.appendChild(box);
  document.body.appendChild(overlay);

  const input = box.querySelector('.palette-input') as HTMLInputElement;
  const list = box.querySelector('.palette-list') as HTMLElement;
  const count = box.querySelector('.palette-count') as HTMLElement;

  let shown: PaletteCommand[] = [];
  let active = 0;

  const close = () => {
    document.removeEventListener('keydown', onKey, true);
    overlay.remove();
  };

  const run = (command: PaletteCommand | undefined) => {
    if (!command) return;
    close();
    onRun(command.action);
  };

  const paint = () => {
    list.innerHTML = '';
    const row = (command: PaletteCommand, index: number) => {
      const button = document.createElement('button');
      button.className = `palette-row${index === active ? ' active' : ''}`;
      const name = document.createElement('span');
      name.className = 'palette-label';
      name.textContent = command.label;
      const tail = document.createElement('span');
      tail.className = 'palette-tail';
      tail.textContent = command.shortcut || command.group;
      button.append(name, tail);
      button.addEventListener('mouseenter', () => {
        active = index;
        for (const [i, node] of Array.from(list.children).entries()) {
          node.classList.toggle('active', i === index);
        }
      });
      button.addEventListener('click', () => run(command));
      return button;
    };
    shown.forEach((command, index) => list.appendChild(row(command, index)));
    if (shown.length === 0) {
      const empty = document.createElement('div');
      empty.className = 'palette-empty';
      empty.textContent = 'No command with that name';
      list.appendChild(empty);
    }
    count.textContent = `${shown.length} command${shown.length === 1 ? '' : 's'}`;
    const activeNode = list.children[active] as HTMLElement | undefined;
    activeNode?.scrollIntoView({ block: 'nearest' });
  };

  const filter = () => {
    const query = input.value.trim().toLowerCase();
    shown = commands
      .map((command) => ({ command, rank: query ? score(command, query) : 1 }))
      .filter((entry) => entry.rank >= 0)
      .sort((a, b) => (query ? b.rank - a.rank : a.command.keywords.localeCompare(b.command.keywords)))
      .map((entry) => entry.command);
    active = 0;
    paint();
  };

  const onKey = (event: KeyboardEvent) => {
    if (event.key === 'Escape') {
      event.preventDefault();
      close();
    } else if (event.key === 'ArrowDown') {
      event.preventDefault();
      active = Math.min(active + 1, shown.length - 1);
      paint();
    } else if (event.key === 'ArrowUp') {
      event.preventDefault();
      active = Math.max(active - 1, 0);
      paint();
    } else if (event.key === 'Enter') {
      event.preventDefault();
      run(shown[active]);
    }
  };

  input.addEventListener('input', filter);
  overlay.addEventListener('mousedown', (event) => {
    if (event.target === overlay) close();
  });
  document.addEventListener('keydown', onKey, true);
  input.focus();
  filter();
}
