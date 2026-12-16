// Small helpers shared by the dialogs.

/** Close on a backdrop click or a key in `keys`. Other keys go to `more`. Returns an unsubscribe. */
export function closeOn(
  overlay: HTMLElement,
  close: () => void,
  keys = 'Escape',
  more?: (event: KeyboardEvent) => void
): () => void {
  const onKey = (event: KeyboardEvent) => {
    if (keys.includes(event.key)) {
      event.preventDefault();
      close();
    } else {
      more?.(event);
    }
  };
  overlay.addEventListener('mousedown', (event) => {
    if (event.target === overlay) close();
  });
  document.addEventListener('keydown', onKey, true);
  return () => document.removeEventListener('keydown', onKey, true);
}

/** Escape text for safe use inside HTML. */
export function esc(text: string): string {
  return text.replace(/[&<>"']/g, (ch) => `&#${ch.charCodeAt(0)};`);
}

/** Last part of a path, for a title or a label. */
export function baseName(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}
