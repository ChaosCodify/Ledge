// A small right-click menu. One at a time; any click outside closes it.

export interface ContextItem {
  label: string;
  run: () => void;
  disabled?: boolean;
}

let openMenu: HTMLElement | null = null;

export function closeContextMenu() {
  openMenu?.remove();
  openMenu = null;
}

/** Show a menu at screen coordinates (clientX/clientY). */
export function openContextMenu(x: number, y: number, items: ContextItem[]) {
  closeContextMenu();

  const menu = document.createElement('div');
  menu.className = 'ctx-menu';

  for (const item of items) {
    const button = document.createElement('button');
    button.className = 'ctx-item';
    button.textContent = item.label;
    if (item.disabled) {
      button.disabled = true;
    } else {
      button.addEventListener('click', () => {
        closeContextMenu();
        item.run();
      });
    }
    menu.appendChild(button);
  }

  document.body.appendChild(menu);
  openMenu = menu;

  // Keep the menu on screen: flip it when it would hang off an edge.
  const rect = menu.getBoundingClientRect();
  const left = Math.min(x, window.innerWidth - rect.width - 6);
  const top = Math.min(y, window.innerHeight - rect.height - 6);
  menu.style.left = `${Math.max(4, left)}px`;
  menu.style.top = `${Math.max(4, top)}px`;

  const away = (event: Event) => {
    if (menu.contains(event.target as Node)) return;
    closeContextMenu();
    window.removeEventListener('mousedown', away, true);
    window.removeEventListener('keydown', onKey, true);
    window.removeEventListener('blur', away);
  };
  const onKey = (event: KeyboardEvent) => {
    if (event.key === 'Escape') {
      closeContextMenu();
      window.removeEventListener('keydown', onKey, true);
      window.removeEventListener('mousedown', away, true);
    }
  };
  window.addEventListener('mousedown', away, true);
  window.addEventListener('keydown', onKey, true);
  window.addEventListener('blur', away);
}
