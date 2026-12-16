import { Viewport } from './Viewport';
import { SelectionManager } from './SelectionManager';
import { ThemePalette, LIGHT_ERROR_INK, isDarkFill, readableInk } from './palette';
import { formatNumberCode, formatTextCode } from './numberFormat';

export interface CellRenderData {
  raw_value: string;
  evaluated_value: any;
  format?: {
    bold?: boolean;
    italic?: boolean;
    underline?: boolean;
    font_size?: number;
    font_color?: string;
    bg_color?: string;
    align?: string;
    vertical_align?: string;
    wrap_text?: boolean;
    /** Text angle, -90 to 90. Positive turns up, like Excel. */
    text_rotation?: number;
    number_format?: string;
    border_style?: string;
    border_color?: string;
  };
}

/** Visible text of a cell, using the cell's Excel number/date format. */
export function formatCellText(cell: CellRenderData): string {
  const raw = cell.raw_value ?? '';
  const fmt = cell.format?.number_format;
  if (raw.startsWith("'")) return raw.slice(1);
  const ev = cell.evaluated_value;
  if (ev === null || ev === undefined || ev === 'Empty') return raw;
  if (typeof ev === 'object') {
    if ('Number' in ev) return formatNumberCode(ev.Number, fmt);
    if ('Text' in ev) return formatTextCode(ev.Text, fmt);
    if ('Boolean' in ev) return ev.Boolean ? 'TRUE' : 'FALSE';
    // Show only the Excel error code, not our internal detail text.
    if ('Error' in ev) return `#${String(ev.Error).split(/\s+/)[0]}`;
    return '';
  }
  return String(ev);
}

export interface ScrollArea {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** What a media cell draws: a loaded picture, or a video mark. */
export interface MediaDraw {
  image: HTMLImageElement | null;
  video: boolean;
}

/** What a colour rule shows on one cell. */
export interface ConditionalStyle {
  row: number;
  col: number;
  fill?: string;
  font?: string;
  /** Data bar length, 0 to 1. */
  bar?: number;
  bar_color?: string;
}

export class GridRenderer {
  private canvas: HTMLCanvasElement;
  private ctx: CanvasRenderingContext2D;
  private viewport: Viewport;
  private selection: SelectionManager;
  private getCellData: (row: number, col: number) => CellRenderData | undefined;

  /** Range drawn dashed while a fill drag is in progress. */
  public fillPreview: { minRow: number; minCol: number; maxRow: number; maxCol: number } | null = null;

  /** Dashed outline around the copied range. */
  public copyRange: { minRow: number; minCol: number; maxRow: number; maxCol: number } | null = null;

  /** Merged ranges as [top, left, bottom, right]. */
  public merges: Array<[number, number, number, number]> = [];

  /** Pictures and videos that sit on a cell (extra A). */
  public mediaFor: ((row: number, col: number) => MediaDraw | null) | null = null;

  /** What a colour rule shows on a cell, or undefined. */
  public cfFor: ((row: number, col: number) => ConditionalStyle | undefined) | null = null;

  /** True when the cell holds a value that breaks an input check. */
  public invalidFor: ((row: number, col: number) => boolean) | null = null;

  /** True when the cell has a comment. */
  public commentFor: ((row: number, col: number) => boolean) | null = null;

  /** True when the active cell has a list check with a dropdown arrow. */
  public showListArrow = false;

  /** Called once a frame with the rows and columns on screen. */
  public onVisible: ((range: { firstRow: number; lastRow: number; firstCol: number; lastCol: number }) => void) | null = null;

  /** 0 = no filter arrow, 1 = arrow with no rule, 2 = arrow with a rule. */
  public filterFor: ((col: number) => 0 | 1 | 2) | null = null;

  private wrapCache: Map<string, string[]> = new Map();
  /** Background images from a theme file, as tiling patterns. */
  private patternCache: Map<string, CanvasPattern | null> = new Map();

  public setMerges(merges: Array<[number, number, number, number]> | undefined) {
    this.merges = merges ?? [];
  }

  /** Scrollbar geometry from the last frame, for hit testing. */
  public scrollInfo: {
    vTrack: ScrollArea | null;
    vThumb: ScrollArea | null;
    hTrack: ScrollArea | null;
    hThumb: ScrollArea | null;
    maxScrollX: number;
    maxScrollY: number;
  } = { vTrack: null, vThumb: null, hTrack: null, hThumb: null, maxScrollX: 0, maxScrollY: 0 };

  constructor(
    canvas: HTMLCanvasElement,
    viewport: Viewport,
    selection: SelectionManager,
    getCellData: (row: number, col: number) => CellRenderData | undefined
  ) {
    this.canvas = canvas;
    this.ctx = canvas.getContext('2d', { alpha: false })!;
    this.viewport = viewport;
    this.selection = selection;
    this.getCellData = getCellData;
  }

  public resize(width: number, height: number) {
    const dpr = this.viewport.dpr;
    this.canvas.width = width * dpr;
    this.canvas.height = height * dpr;
    this.canvas.style.width = `${width}px`;
    this.canvas.style.height = `${height}px`;
  }

  /**
   * Break a string into lines that fit maxWidth.
   * Results are cached: measureText is one of the slowest calls in a frame,
   * and the same text wraps the same way on every repaint.
   */
  private wrapText(text: string, maxWidth: number): string[] {
    const key = `${this.ctx.font}|${Math.round(maxWidth)}|${text}`;
    const cached = this.wrapCache.get(key);
    if (cached) return cached;

    const words = text.split(/\s+/).filter(Boolean);
    const lines: string[] = [];
    if (words.length === 0) lines.push('');
    let line = '';
    for (const word of words) {
      const candidate = line ? `${line} ${word}` : word;
      if (this.ctx.measureText(candidate).width <= maxWidth || !line) {
        line = candidate;
      } else {
        lines.push(line);
        line = word;
      }
    }
    if (line) lines.push(line);

    if (this.wrapCache.size > 3000) this.wrapCache.clear();
    this.wrapCache.set(key, lines);
    return lines;
  }

  /** Cached tiling pattern for a background image. Null until the image loads. */
  private patternFor(url: string): CanvasPattern | null {
    const cached = this.patternCache.get(url);
    if (cached !== undefined) return cached;
    this.patternCache.set(url, null);
    const image = new Image();
    image.onload = () => {
      const pattern = this.ctx.createPattern(image, 'repeat');
      this.patternCache.set(url, pattern);
      this.render();
    };
    image.onerror = () => this.patternCache.delete(url);
    image.src = url;
    return null;
  }

  public render() {
    const dpr = this.viewport.dpr;
    const width = this.canvas.width / dpr;
    const height = this.canvas.height / dpr;

    const pal = this.viewport.palette;

    this.ctx.save();
    this.ctx.scale(dpr, dpr);

    // Background. The chrome takes pal.bg, the sheet takes pal.sheetBg, so
    // dark mode keeps white cells like Excel. A theme may tile a picture
    // behind the cells, inside the sheet only.
    this.ctx.fillStyle = pal.bg;
    this.ctx.fillRect(0, 0, width, height);
    const sheetX = this.viewport.rowHeaderWidth;
    const sheetY = this.viewport.colHeaderHeight;
    const sheetW = width - sheetX;
    const sheetH = height - sheetY;
    this.ctx.fillStyle = pal.sheetBg;
    this.ctx.fillRect(sheetX, sheetY, sheetW, sheetH);
    if (pal.bgImage) {
      const pattern = this.patternFor(pal.bgImage);
      if (pattern) {
        this.ctx.fillStyle = pattern;
        this.ctx.fillRect(sheetX, sheetY, sheetW, sheetH);
      }
    }

    const range = this.viewport.getVisibleRange(width, height);
    const sel = this.selection.getNormalizedRange();

    // Merged cells: the anchor draws the whole block, the rest stay empty.
    const mergeAnchor = new Map<string, [number, number, number, number]>();
    const mergeCovered = new Set<string>();
    for (const [r1, c1, r2, c2] of this.merges) {
      mergeAnchor.set(`${r1},${c1}`, [r1, c1, r2, c2]);
      for (let r = r1; r <= r2 && r - r1 < 200; r++) {
        for (let c = c1; c <= c2 && c - c1 < 100; c++) {
          if (r === r1 && c === c1) continue;
          mergeCovered.add(`${r},${c}`);
        }
      }
    }

    // Effective visible rows/cols, including frozen rows/cols plus the scrolled region.
    const rows: number[] = [];
    for (let r = 1; r <= this.viewport.freezeRow; r++) rows.push(r);
    for (let r = range.startRow; r <= range.endRow; r++) if (!rows.includes(r)) rows.push(r);

    const cols: number[] = [];
    for (let c = 1; c <= this.viewport.freezeCol; c++) cols.push(c);
    for (let c = range.startCol; c <= range.endCol; c++) if (!cols.includes(c)) cols.push(c);

    if (this.onVisible) {
      let firstRow = range.startRow;
      let lastRow = range.endRow;
      let firstCol = range.startCol;
      let lastCol = range.endCol;
      for (const r of rows) {
        if (r < firstRow) firstRow = r;
        if (r > lastRow) lastRow = r;
      }
      for (const c of cols) {
        if (c < firstCol) firstCol = c;
        if (c > lastCol) lastCol = c;
      }
      this.onVisible({ firstRow, lastRow, firstCol, lastCol });
    }

    const defaultFontSize = this.viewport.defaultFontSize;

    // 1. Draw Cell Backgrounds & Content
    this.ctx.textBaseline = 'middle';

    for (let rIdx = 0; rIdx < rows.length; rIdx++) {
      const r = rows[rIdx];
      const y = this.viewport.getRowTop(r);
      const rh = this.viewport.getRowHeight(r);
      // A filtered-out or hidden row has no height and nothing to draw.
      if (rh <= 0) continue;

      for (let cIdx = 0; cIdx < cols.length; cIdx++) {
        const c = cols[cIdx];
        const x = this.viewport.getColLeft(c);
        const cw = this.viewport.colWidth(c);
        if (cw <= 0) continue;

        if (x + cw < this.viewport.rowHeaderWidth || y + rh < this.viewport.colHeaderHeight) {
          continue;
        }

        const cellKey = `${r},${c}`;
        if (mergeCovered.has(cellKey) || mergeAnchor.has(cellKey)) continue;

        const cell = this.getCellData(r, c);
        const cf = this.cfFor?.(r, c);

        // Colour rule fill and data bar first, so a fill the user set stays on
        // top of the rule colour, like Excel.
        if (cf) {
          if (cf.fill) {
            this.ctx.fillStyle = cf.fill;
            this.ctx.fillRect(x, y, cw, rh);
          }
          if (cf.bar !== undefined && cf.bar > 0) {
            const barW = Math.max(1, Math.round((cw - 2) * Math.min(1, cf.bar)));
            this.ctx.fillStyle = cf.bar_color || '#638EC6';
            this.ctx.fillRect(x + 1, y + 1, barW, Math.max(1, rh - 2));
          }
        }

        // Custom Cell Background Color
        if (cell?.format?.bg_color) {
          this.ctx.fillStyle = cell.format.bg_color;
          this.ctx.fillRect(x, y, cw, rh);
        }

        // Selection Highlight Background
        if (this.selection.isCellSelected(r, c)) {
          this.ctx.fillStyle = pal.selectionFill;
          this.ctx.fillRect(x, y, cw, rh);
        }

        // A media cell shows a picture or a video mark instead of text.
        const media = this.mediaFor?.(r, c);
        if (media) {
          this.ctx.save();
          this.ctx.beginPath();
          this.ctx.rect(x + 1, y + 1, Math.max(2, cw - 2), Math.max(2, rh - 2));
          this.ctx.clip();
          const img = media.image;
          if (img && img.complete && img.naturalWidth > 0) {
            const scale = Math.min((cw - 2) / img.naturalWidth, (rh - 2) / img.naturalHeight);
            const dw = Math.max(1, img.naturalWidth * scale);
            const dh = Math.max(1, img.naturalHeight * scale);
            this.ctx.drawImage(img, x + (cw - dw) / 2, y + (rh - dh) / 2, dw, dh);
          } else if (media.video) {
            this.ctx.fillStyle = '#1f2429';
            this.ctx.fillRect(x + 1, y + 1, Math.max(2, cw - 2), Math.max(2, rh - 2));
            const size = Math.min(10, Math.max(4, Math.min(cw, rh) / 4));
            this.ctx.fillStyle = '#f5efe1';
            this.ctx.beginPath();
            this.ctx.moveTo(x + cw / 2 - size / 2, y + rh / 2 - size);
            this.ctx.lineTo(x + cw / 2 - size / 2, y + rh / 2 + size);
            this.ctx.lineTo(x + cw / 2 + size, y + rh / 2);
            this.ctx.closePath();
            this.ctx.fill();
          } else {
            this.ctx.fillStyle = 'rgba(0, 0, 0, 0.06)';
            this.ctx.fillRect(x + 1, y + 1, Math.max(2, cw - 2), Math.max(2, rh - 2));
          }
          this.ctx.restore();
          continue;
        }

        // Cell Text
        if (cell) {
          const fontSize = (cell.format?.font_size || defaultFontSize) * this.viewport.zoom;
          let fontStyle = '';
          if (cell.format?.italic) fontStyle += 'italic ';
          if (cell.format?.bold) fontStyle += 'bold ';
          this.ctx.font = `${fontStyle}${fontSize}px Inter, sans-serif`;

          const text = formatCellText(cell);

          if (text) {
            // Turned text is drawn on its own: the angle replaces the usual
            // left/right/centre layout, so no overflow and no wrapping.
            const rotation = cell.format?.text_rotation ?? 0;
            if (rotation !== 0) {
              const rotationBg = cell.format?.bg_color;
              this.ctx.save();
              this.ctx.beginPath();
              this.ctx.rect(x + 1, y + 1, Math.max(4, cw - 2), Math.max(4, rh - 2));
              this.ctx.clip();
              this.ctx.translate(x + cw / 2, y + rh / 2);
              this.ctx.rotate((-rotation * Math.PI) / 180);
              this.ctx.textAlign = 'center';
              this.ctx.textBaseline = 'middle';
              this.ctx.fillStyle =
                cell.format?.font_color ||
                cf?.font ||
                (rotationBg ? readableInk(rotationBg) : pal.text);
              if (cell.evaluated_value && typeof cell.evaluated_value === 'object' && 'Error' in cell.evaluated_value) {
                this.ctx.fillStyle = rotationBg && isDarkFill(rotationBg) ? LIGHT_ERROR_INK : pal.errorText;
              }
              this.ctx.fillText(text, 0, 0);
              this.ctx.restore();
              continue;
            }

            const isNum = typeof cell.evaluated_value === 'object' && 'Number' in cell.evaluated_value;
            const alignMode = cell.format?.align;

            // Text spills into empty neighbour cells, like Excel.
            let clipRight = x + cw - 1;
            const canOverflow = !isNum && !cell.format?.wrap_text && alignMode !== 'center' && alignMode !== 'right';
            if (canOverflow) {
              let nextCol = c + 1;
              while (nextCol <= this.viewport.maxCol && nextCol - c < 60) {
                const neighbour = this.getCellData(r, nextCol);
                const filled = !!neighbour && (neighbour.raw_value !== '' || !!neighbour.format?.bg_color || !!neighbour.format?.border_style);
                if (filled || this.viewport.colWidth(nextCol) <= 0) break;
                clipRight = this.viewport.getColLeft(nextCol) + this.viewport.colWidth(nextCol) - 1;
                nextCol++;
              }
            }

            this.ctx.save();
            this.ctx.beginPath();
            this.ctx.rect(x + 2, y + 1, Math.max(4, clipRight - (x + 2)), rh - 2);
            this.ctx.clip();

            const fillColor = cell.format?.bg_color || cf?.fill;
            this.ctx.fillStyle =
              cell.format?.font_color ||
              cf?.font ||
              (cell.format?.bg_color ? readableInk(cell.format.bg_color) : pal.text);
            if (cell.evaluated_value && typeof cell.evaluated_value === 'object' && 'Error' in cell.evaluated_value) {
              this.ctx.fillStyle = fillColor && isDarkFill(fillColor) ? LIGHT_ERROR_INK : pal.errorText;
            }

            let textX = x + 6;
            if (alignMode === 'right' || (!alignMode && isNum)) {
              textX = x + cw - 6;
              this.ctx.textAlign = 'right';
            } else if (alignMode === 'center') {
              textX = x + cw / 2;
              this.ctx.textAlign = 'center';
            } else {
              this.ctx.textAlign = 'left';
            }

            // Alt+Enter puts a line break in the cell, so wrap that text too.
            const wrap = !!cell.format?.wrap_text || text.includes('\n');
            if (wrap) {
              const maxTextWidth = cw - 10;
              const lines = this.wrapText(text, maxTextWidth);
              const lineHeight = fontSize * 1.28;
              const totalH = lines.length * lineHeight;
              const vAlign = cell.format?.vertical_align || 'middle';
              let yBase: number;
              if (vAlign === 'top') yBase = y + 2;
              else if (vAlign === 'bottom') yBase = y + rh - 2 - totalH;
              else yBase = y + Math.max(2, (rh - totalH) / 2);
              this.ctx.textBaseline = 'top';
              for (let li = 0; li < lines.length; li++) {
                this.ctx.fillText(lines[li], textX, yBase + li * lineHeight);
              }
            } else {
              const vAlign = cell.format?.vertical_align || 'middle';
              if (vAlign === 'top') {
                this.ctx.textBaseline = 'top';
                this.ctx.fillText(text, textX, y + 2);
              } else if (vAlign === 'bottom') {
                this.ctx.textBaseline = 'alphabetic';
                this.ctx.fillText(text, textX, y + rh - 3);
              } else {
                this.ctx.textBaseline = 'middle';
                this.ctx.fillText(text, textX, y + rh / 2);
              }
            }

            if (cell.format?.underline) {
              this.ctx.textBaseline = 'alphabetic';
              this.ctx.beginPath();
              this.ctx.strokeStyle = this.ctx.fillStyle;
              this.ctx.lineWidth = 1;
              this.ctx.moveTo(x + 4, y + rh - 4);
              this.ctx.lineTo(x + cw - 4, y + rh - 4);
              this.ctx.stroke();
            }

            // Cell border (all sides) when border_style is set
            if (cell.format?.border_style) {
              this.ctx.fillStyle = 'transparent';
              this.ctx.strokeStyle = cell.format.border_color || pal.selectionBorder;
              this.ctx.lineWidth = 1;
              this.ctx.strokeRect(x + 0.5, y + 0.5, cw - 1, rh - 1);
            }

            this.ctx.restore();
          }
        }

        // A value that breaks an input check gets a red corner mark.
        if (this.invalidFor?.(r, c)) {
          const s = Math.min(7, Math.max(4, Math.min(cw, rh) / 3));
          this.ctx.fillStyle = '#D93025';
          this.ctx.beginPath();
          this.ctx.moveTo(x + cw - 1, y + 1);
          this.ctx.lineTo(x + cw - 1 - s, y + 1);
          this.ctx.lineTo(x + cw - 1, y + 1 + s);
          this.ctx.closePath();
          this.ctx.fill();
        }

        // A cell comment gets a small amber note dot in the top-right corner.
        if (this.commentFor?.(r, c)) {
          this.ctx.fillStyle = '#C07800';
          this.ctx.fillRect(x + cw - 7, y + 2, 4, 4);
        }
      }
    }

    // 2. Draw Grid Lines
    if (this.viewport.showGridLines) {
      this.handleGridLines(rows, cols, pal);
    }

    // 2b. Merged cells draw over the grid lines as one block.
    for (const [r1, c1, r2, c2] of this.merges) {
      this.drawMergedCell(r1, c1, r2, c2, pal);
    }

    // 3. Multi-Cell Selection Range Border & Active Cell Ring
    if (sel.minRow <= sel.maxRow && sel.minCol <= sel.maxCol) {
      const startRect = this.viewport.getCellRect(sel.minRow, sel.minCol);
      const endRect = this.viewport.getCellRect(sel.maxRow, sel.maxCol);

      const selX = startRect.x;
      const selY = startRect.y;
      const selW = endRect.x + endRect.width - startRect.x;
      const selH = endRect.y + endRect.height - startRect.y;

      this.ctx.strokeStyle = pal.selectionBorder;
      this.ctx.lineWidth = 2;
      this.ctx.strokeRect(selX + 0.5, selY + 0.5, selW - 1, selH - 1);

      // Active Cell Cursor Box
      const activeRect = this.viewport.getCellRect(this.selection.activeRow, this.selection.activeCol);
      this.ctx.strokeStyle = pal.activeRing;
      this.ctx.lineWidth = 2;
      this.ctx.strokeRect(activeRect.x + 0.5, activeRect.y + 0.5, activeRect.width - 1, activeRect.height - 1);

      // The list arrow on a cell with a list check, like Excel's dropdown.
      if (this.showListArrow && activeRect.width >= 20) {
        const bw = Math.min(18, Math.max(12, activeRect.width * 0.28));
        const bx = activeRect.x + activeRect.width - bw;
        this.ctx.fillStyle = pal.headerBg;
        this.ctx.fillRect(bx, activeRect.y + 1, bw - 1, Math.max(4, activeRect.height - 2));
        this.ctx.strokeStyle = pal.headerLine;
        this.ctx.lineWidth = 1;
        this.ctx.strokeRect(bx + 0.5, activeRect.y + 1.5, bw - 2, Math.max(2, activeRect.height - 3));
        const cx = bx + (bw - 1) / 2;
        const cy = activeRect.y + activeRect.height / 2;
        this.ctx.fillStyle = pal.headerTextSelected;
        this.ctx.beginPath();
        this.ctx.moveTo(cx - 3.5, cy - 1.5);
        this.ctx.lineTo(cx + 3.5, cy - 1.5);
        this.ctx.lineTo(cx, cy + 2.5);
        this.ctx.closePath();
        this.ctx.fill();
      }

      // Copy outline (marching ants, no animation to save CPU).
      if (this.copyRange) {
        const c = this.copyRange;
        const a = this.viewport.getCellRect(c.minRow, c.minCol);
        const b = this.viewport.getCellRect(c.maxRow, c.maxCol);
        this.ctx.save();
        this.ctx.strokeStyle = pal.selectionBorder;
        this.ctx.lineWidth = 1;
        this.ctx.setLineDash([5, 3]);
        this.ctx.strokeRect(a.x + 0.5, a.y + 0.5, b.x + b.width - a.x - 1, b.y + b.height - a.y - 1);
        this.ctx.restore();
      }

      // Fill handle (drag to autofill), like Excel's little square.
      const hx = selX + selW;
      const hy = selY + selH;
      this.ctx.fillStyle = pal.selectionBorder;
      this.ctx.fillRect(hx - 4, hy - 4, 7, 7);
      this.ctx.strokeStyle = pal.bg;
      this.ctx.lineWidth = 1;
      this.ctx.strokeRect(hx - 4.5, hy - 4.5, 8, 8);
    }

    // 4. Draw Column Headers (Top Row: A, B, C...)
    this.ctx.fillStyle = pal.headerBg;
    this.ctx.fillRect(0, 0, width, this.viewport.colHeaderHeight);

    this.ctx.strokeStyle = pal.headerLine;
    this.ctx.lineWidth = 1;
    this.ctx.beginPath();
    this.ctx.moveTo(0, this.viewport.colHeaderHeight - 0.5);
    this.ctx.lineTo(width, this.viewport.colHeaderHeight - 0.5);
    this.ctx.stroke();

    for (let cIdx = 0; cIdx < cols.length; cIdx++) {
      const c = cols[cIdx];
      const x = this.viewport.getColLeft(c);
      const cw = this.viewport.colWidth(c);
      if (cw <= 0) continue;

      const isHeaderSelected = c >= sel.minCol && c <= sel.maxCol;
      this.ctx.fillStyle = isHeaderSelected ? pal.headerSelected : pal.headerBg;
      this.ctx.fillRect(x, 0, cw, this.viewport.colHeaderHeight - 1);

      this.ctx.strokeStyle = pal.headerLine;
      this.ctx.beginPath();
      this.ctx.moveTo(x + cw - 0.5, 0);
      this.ctx.lineTo(x + cw - 0.5, this.viewport.colHeaderHeight);
      this.ctx.stroke();

      this.ctx.font = isHeaderSelected ? `bold ${fontSizeBase(this.viewport)}px Inter, sans-serif` : `${fontSizeBase(this.viewport)}px Inter, sans-serif`;
      this.ctx.fillStyle = isHeaderSelected ? pal.headerTextSelected : pal.headerText;
      this.ctx.textAlign = 'center';
      this.ctx.fillText(this.selection.indexToCol(c), x + cw / 2, this.viewport.colHeaderHeight / 2);

      const filter = this.filterFor?.(c) ?? 0;
      if (filter > 0) {
        const bx = x + cw - 16;
        const by = this.viewport.colHeaderHeight / 2;
        this.ctx.fillStyle = filter === 2 ? pal.headerTextSelected : pal.headerText;
        this.ctx.beginPath();
        this.ctx.moveTo(bx, by - 2.5);
        this.ctx.lineTo(bx + 7, by - 2.5);
        this.ctx.lineTo(bx + 3.5, by + 3);
        this.ctx.closePath();
        this.ctx.fill();
      }
    }

    // 5. Draw Row Headers (Left Column: 1, 2, 3...)
    this.ctx.fillStyle = pal.headerBg;
    this.ctx.fillRect(0, 0, this.viewport.rowHeaderWidth, height);

    this.ctx.strokeStyle = pal.headerLine;
    this.ctx.beginPath();
    this.ctx.moveTo(this.viewport.rowHeaderWidth - 0.5, 0);
    this.ctx.lineTo(this.viewport.rowHeaderWidth - 0.5, height);
    this.ctx.stroke();

    for (let rIdx = 0; rIdx < rows.length; rIdx++) {
      const r = rows[rIdx];
      const y = this.viewport.getRowTop(r);
      const rh = this.viewport.getRowHeight(r);
      if (rh <= 0) continue;

      const isHeaderSelected = r >= sel.minRow && r <= sel.maxRow;
      this.ctx.fillStyle = isHeaderSelected ? pal.headerSelected : pal.headerBg;
      this.ctx.fillRect(0, y, this.viewport.rowHeaderWidth - 1, rh);

      this.ctx.strokeStyle = pal.headerLine;
      this.ctx.beginPath();
      this.ctx.moveTo(0, y + rh - 0.5);
      this.ctx.lineTo(this.viewport.rowHeaderWidth, y + rh - 0.5);
      this.ctx.stroke();

      this.ctx.font = isHeaderSelected ? `bold ${fontSizeBase(this.viewport)}px Inter, sans-serif` : `${fontSizeBase(this.viewport)}px Inter, sans-serif`;
      this.ctx.fillStyle = isHeaderSelected ? pal.headerTextSelected : pal.headerText;
      this.ctx.textAlign = 'center';
      this.ctx.fillText(String(r), this.viewport.rowHeaderWidth / 2, y + rh / 2);
    }

    // 6. Top-Left Corner Box
    this.ctx.fillStyle = pal.cornerBg;
    this.ctx.fillRect(0, 0, this.viewport.rowHeaderWidth, this.viewport.colHeaderHeight);
    this.ctx.strokeStyle = pal.headerLine;
    this.ctx.strokeRect(0, 0, this.viewport.rowHeaderWidth, this.viewport.colHeaderHeight);

    // 7. Fill-drag preview outline
    if (this.fillPreview) {
      const p = this.fillPreview;
      const a = this.viewport.getCellRect(p.minRow, p.minCol);
      const b = this.viewport.getCellRect(p.maxRow, p.maxCol);
      this.ctx.save();
      this.ctx.strokeStyle = pal.selectionBorder;
      this.ctx.lineWidth = 1;
      this.ctx.setLineDash([4, 3]);
      this.ctx.strokeRect(a.x + 0.5, a.y + 0.5, b.x + b.width - a.x - 1, b.y + b.height - a.y - 1);
      this.ctx.restore();
    }

    // 8. Scrollbars (drawn last so they sit above cells and headers)
    this.drawScrollbars(width, height, pal);

    this.ctx.restore();
  }

  /** One merged block: background, text, border, drawn as a single cell. */
  private drawMergedCell(r1: number, c1: number, r2: number, c2: number, pal: ThemePalette) {
    if (r2 < r1 || c2 < c1) return;
    const a = this.viewport.getCellRect(r1, c1);
    const b = this.viewport.getCellRect(r2, c2);
    const x = a.x;
    const y = a.y;
    const w = b.x + b.width - a.x;
    const h = b.y + b.height - a.y;
    if (x + w < this.viewport.rowHeaderWidth || y + h < this.viewport.colHeaderHeight) return;

    const cell = this.getCellData(r1, c1);
    const cf = this.cfFor?.(r1, c1);
    if (cf?.fill) {
      this.ctx.fillStyle = cf.fill;
      this.ctx.fillRect(x, y, w, h);
    }
    if (cell?.format?.bg_color) {
      this.ctx.fillStyle = cell.format.bg_color;
      this.ctx.fillRect(x, y, w, h);
    }
    if (this.selection.isSelectedInRange(r1, c1)) {
      this.ctx.fillStyle = pal.selectionFill;
      this.ctx.fillRect(x, y, w, h);
    }

    if (cell) {
      const text = formatCellText(cell);
      const fontSize = (cell.format?.font_size || this.viewport.defaultFontSize) * this.viewport.zoom;
      let fontStyle = '';
      if (cell.format?.italic) fontStyle += 'italic ';
      if (cell.format?.bold) fontStyle += 'bold ';
      this.ctx.font = `${fontStyle}${fontSize}px Inter, sans-serif`;
      this.ctx.textBaseline = 'middle';
      this.ctx.save();
      this.ctx.beginPath();
      this.ctx.rect(x + 2, y + 1, Math.max(4, w - 4), h - 2);
      this.ctx.clip();
      this.ctx.fillStyle =
        cell.format?.font_color ||
        cf?.font ||
        (cell.format?.bg_color ? readableInk(cell.format.bg_color) : pal.text);
      const isNumber =
        cell.evaluated_value && typeof cell.evaluated_value === 'object' && 'Number' in cell.evaluated_value;
      const align = cell.format?.align;
      let textX = x + 6;
      if (align === 'right' || (!align && isNumber)) {
        textX = x + w - 6;
        this.ctx.textAlign = 'right';
      } else if (align === 'center') {
        textX = x + w / 2;
        this.ctx.textAlign = 'center';
      } else {
        this.ctx.textAlign = 'left';
      }
      this.ctx.fillText(text, textX, y + h / 2);
      this.ctx.restore();
    }

    this.ctx.strokeStyle = pal.gridLine;
    this.ctx.lineWidth = 1;
    this.ctx.strokeRect(x + 0.5, y + 0.5, w - 1, h - 1);

    if (cell?.format?.border_style) {
      this.ctx.strokeStyle = cell.format.border_color || pal.selectionBorder;
      this.ctx.strokeRect(x + 0.5, y + 0.5, w - 1, h - 1);
    }
  }

  private drawScrollbars(width: number, height: number, pal: ThemePalette) {
    const vp = this.viewport;
    const sb = vp.scrollbarSize;
    const gridW = width - sb;
    const gridH = height - sb;

    const areaW = Math.max(1, gridW - vp.rowHeaderWidth - vp.getFrozenWidth());
    const areaH = Math.max(1, gridH - vp.colHeaderHeight - vp.getFrozenHeight());
    const contentW = Math.max(0, vp.contentWidth() - vp.getFrozenWidth());
    const contentH = Math.max(0, vp.contentHeight() - vp.getFrozenHeight());
    const maxScrollX = Math.max(0, contentW - areaW);
    const maxScrollY = Math.max(0, contentH - areaH);

    this.scrollInfo = { vTrack: null, vThumb: null, hTrack: null, hThumb: null, maxScrollX, maxScrollY };

    // Track background
    this.ctx.fillStyle = pal.cornerBg;
    this.ctx.fillRect(gridW, vp.colHeaderHeight, sb, gridH - vp.colHeaderHeight);
    this.ctx.fillRect(vp.rowHeaderWidth, gridH, gridW - vp.rowHeaderWidth, sb);
    this.ctx.fillRect(gridW, gridH, sb, sb);

    if (contentH > areaH) {
      const trackY = vp.colHeaderHeight;
      const trackH = gridH - vp.colHeaderHeight;
      const thumbH = Math.max(24, (trackH * areaH) / contentH);
      const frac = maxScrollY === 0 ? 0 : Math.min(1, Math.max(0, vp.scrollY / maxScrollY));
      const thumbY = trackY + frac * (trackH - thumbH);
      const track: ScrollArea = { x: gridW, y: trackY, w: sb, h: trackH };
      const thumb: ScrollArea = { x: gridW + 2, y: thumbY, w: sb - 4, h: thumbH };
      this.ctx.fillStyle = pal.headerBg;
      this.ctx.fillRect(track.x, track.y, track.w, track.h);
      this.ctx.fillStyle = pal.headerText;
      this.ctx.globalAlpha = 0.55;
      this.ctx.fillRect(thumb.x, thumb.y, thumb.w, thumb.h);
      this.ctx.globalAlpha = 1;
      this.scrollInfo.vTrack = track;
      this.scrollInfo.vThumb = thumb;
    }

    if (contentW > areaW) {
      const trackX = vp.rowHeaderWidth;
      const trackW = gridW - vp.rowHeaderWidth;
      const thumbW = Math.max(24, (trackW * areaW) / contentW);
      const frac = maxScrollX === 0 ? 0 : Math.min(1, Math.max(0, vp.scrollX / maxScrollX));
      const thumbX = trackX + frac * (trackW - thumbW);
      const track: ScrollArea = { x: trackX, y: gridH, w: trackW, h: sb };
      const thumb: ScrollArea = { x: thumbX, y: gridH + 2, w: thumbW, h: sb - 4 };
      this.ctx.fillStyle = pal.headerBg;
      this.ctx.fillRect(track.x, track.y, track.w, track.h);
      this.ctx.fillStyle = pal.headerText;
      this.ctx.globalAlpha = 0.55;
      this.ctx.fillRect(thumb.x, thumb.y, thumb.w, thumb.h);
      this.ctx.globalAlpha = 1;
      this.scrollInfo.hTrack = track;
      this.scrollInfo.hThumb = thumb;
    }
  }

  private handleGridLines(rows: number[], cols: number[], pal: ThemePalette) {
    const width = this.canvas.width / this.viewport.dpr;
    const height = this.canvas.height / this.viewport.dpr;

    this.ctx.strokeStyle = pal.gridLine;
    this.ctx.lineWidth = 1;
    this.ctx.beginPath();

    // Horizontal grid lines
    for (let rIdx = 0; rIdx < rows.length; rIdx++) {
      const r = rows[rIdx];
      if (this.viewport.getRowHeight(r) <= 0) continue;
      const y = Math.floor(this.viewport.getRowTop(r)) + 0.5;
      this.ctx.moveTo(this.viewport.rowHeaderWidth, y);
      this.ctx.lineTo(width, y);
    }
    // Bottom line of last visible row
    const lastVisibleRow = rows[rows.length - 1];
    const lastRowBottom = Math.floor(this.viewport.getRowTop(lastVisibleRow) + this.viewport.getRowHeight(lastVisibleRow)) + 0.5;
    this.ctx.moveTo(this.viewport.rowHeaderWidth, lastRowBottom);
    this.ctx.lineTo(width, lastRowBottom);

    // Vertical grid lines
    for (let cIdx = 0; cIdx < cols.length; cIdx++) {
      const c = cols[cIdx];
      if (this.viewport.colWidth(c) <= 0) continue;
      const x = Math.floor(this.viewport.getColLeft(c)) + 0.5;
      this.ctx.moveTo(x, this.viewport.colHeaderHeight);
      this.ctx.lineTo(x, height);
    }
    const lastVisibleCol = cols[cols.length - 1];
    const lastColRight = Math.floor(this.viewport.getColLeft(lastVisibleCol) + this.viewport.colWidth(lastVisibleCol)) + 0.5;
    this.ctx.moveTo(lastColRight, this.viewport.colHeaderHeight);
    this.ctx.lineTo(lastColRight, height);
    this.ctx.stroke();
  }
}

function fontSizeBase(viewport: Viewport): number {
  return Math.max(8, Math.min(13, viewport.defaultFontSize + 2));
}