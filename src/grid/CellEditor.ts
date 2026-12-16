import { Viewport } from './Viewport';

/** F4: flip the $ locks on the A1 reference that ends at the caret.
 *  A1 -> $A$1 -> A$1 -> $A1 -> A1. Returns the new text and caret, or null. */
export function cycleRef(text: string, caret: number): [string, number] | null {
  const before = text.slice(0, caret);
  const m = before.match(/(^|[^A-Za-z0-9_$.!])(\$?)([A-Za-z]{1,3})(\$?)([1-9][0-9]*)$/);
  if (!m) return null;
  // Lock bits: 2 = column, 1 = row. Order: A1, $A$1, A$1, $A1.
  const next = [3, 2, 0, 1][(m[2] ? 2 : 0) | (m[4] ? 1 : 0)];
  const ref = (next & 2 ? '$' : '') + m[3] + (next & 1 ? '$' : '') + m[5];
  const start = caret - (m[2] + m[3] + m[4] + m[5]).length;
  return [before.slice(0, start) + ref + text.slice(caret), start + ref.length];
}

export class CellEditor {
  private textarea: HTMLTextAreaElement;
  public isEditing: boolean = false;
  private currentRow: number = 1;
  private currentCol: number = 1;
  private onCommitCallback?: (row: number, col: number, value: string) => void;
  private onCancelCallback?: () => void;
  private onMoveCallback?: (direction: 'up' | 'down' | 'left' | 'right') => void;

  constructor(textareaElement: HTMLTextAreaElement) {
    this.textarea = textareaElement;
    this.initEvents();
  }

  private initEvents() {
    this.textarea.addEventListener('keydown', (e) => {
      if (e.key === 'Enter' && !e.shiftKey && !e.altKey) {
        e.preventDefault();
        this.commit();
        this.onMoveCallback?.('down');
      } else if (e.key === 'Enter' && e.shiftKey) {
        e.preventDefault();
        this.commit();
        this.onMoveCallback?.('up');
      } else if (e.key === 'Escape') {
        e.preventDefault();
        this.cancel();
      } else if (e.key === 'Tab' && !e.shiftKey) {
        e.preventDefault();
        this.commit();
        this.onMoveCallback?.('right');
      } else if (e.key === 'Tab' && e.shiftKey) {
        e.preventDefault();
        this.commit();
        this.onMoveCallback?.('left');
      } else if (e.key === 'F4' && this.textarea.selectionStart === this.textarea.selectionEnd) {
        const hit = cycleRef(this.textarea.value, this.textarea.selectionStart);
        if (hit) {
          e.preventDefault();
          this.textarea.value = hit[0];
          this.textarea.setSelectionRange(hit[1], hit[1]);
        }
      }
    });

    this.textarea.addEventListener('blur', () => {
      if (this.isEditing) {
        this.commit();
      }
    });
  }

  public startEditing(
    row: number,
    col: number,
    initialValue: string,
    viewport: Viewport,
    onCommit: (row: number, col: number, value: string) => void,
    onCancel?: () => void,
    onMove?: (direction: 'up' | 'down' | 'left' | 'right') => void
  ) {
    this.isEditing = true;
    this.currentRow = row;
    this.currentCol = col;
    this.onCommitCallback = onCommit;
    this.onCancelCallback = onCancel;
    this.onMoveCallback = onMove;

    const rect = viewport.getCellRect(row, col);
    this.textarea.style.left = `${rect.x + 1}px`;
    this.textarea.style.top = `${rect.y + 1}px`;
    this.textarea.style.width = `${Math.max(rect.width - 2, 100)}px`;
    this.textarea.style.height = `${Math.max(rect.height - 2, 28)}px`;
    this.textarea.style.fontSize = `${CellEditor.fontPx(viewport)}px`;
    this.textarea.value = initialValue;
    this.textarea.style.display = 'block';
    this.textarea.focus();
    this.textarea.setSelectionRange(initialValue.length, initialValue.length);
  }

  public commit() {
    if (!this.isEditing) return;
    const value = this.textarea.value;
    const r = this.currentRow;
    const c = this.currentCol;
    this.stopEditing();
    if (this.onCommitCallback) {
      this.onCommitCallback(r, c, value);
    }
  }

  public cancel() {
    if (!this.isEditing) return;
    this.stopEditing();
    if (this.onCancelCallback) {
      this.onCancelCallback();
    }
  }

  public stopEditing() {
    this.isEditing = false;
    this.textarea.style.display = 'none';
    this.textarea.value = '';
  }

  public updatePosition(viewport: Viewport) {
    if (!this.isEditing) return;
    const rect = viewport.getCellRect(this.currentRow, this.currentCol);
    this.textarea.style.left = `${rect.x + 1}px`;
    this.textarea.style.top = `${rect.y + 1}px`;
    this.textarea.style.width = `${Math.max(rect.width - 2, 100)}px`;
    this.textarea.style.height = `${Math.max(rect.height - 2, 28)}px`;
    this.textarea.style.fontSize = `${CellEditor.fontPx(viewport)}px`;
  }

  /** Editor text follows the sheet zoom, so it matches the canvas. */
  private static fontPx(viewport: Viewport): number {
    return Math.max(9, Math.round(viewport.defaultFontSize * viewport.zoom));
  }
}
