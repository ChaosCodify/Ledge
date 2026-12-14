import { ThemePalette, PALETTES } from './palette';

/**
 * Maps cell coordinates to pixels and back.
 *
 * Row tops and column lefts are cached as running totals, so finding the row
 * under the mouse or the visible range is a binary search, not a loop from
 * row 1. On a 50k row sheet that is the difference between smooth and sticky.
 */
export class Viewport {
  public scrollX: number = 0;
  public scrollY: number = 0;

  public defaultRowHeight: number = 24;
  public defaultColWidth: number = 84;
  public rowHeaderWidth: number = 46;
  public colHeaderHeight: number = 26;
  public scrollbarSize: number = 12;

  public defaultFontSize: number = 12;
  public showGridLines: boolean = true;
  public palette: ThemePalette = PALETTES.light;

  public customRowHeights: Map<number, number> = new Map();
  public customColWidths: Map<number, number> = new Map();

  /** Rows that a filter or a hide action keeps out of the grid. */
  public hiddenRows: Set<number> = new Set();
  /** Columns hidden by the user. */
  public hiddenCols: Set<number> = new Set();

  public maxRow: number = 1000;
  public maxCol: number = 100;

  public dpr: number = window.devicePixelRatio || 1;

  /** Screen scale, 0.5 to 2. Row heights, column widths and text scale by it. */
  public zoom: number = 1;

  /** Number of frozen rows/columns (frozen pane = rows 1..freezeRow, cols 1..freezeCol). */
  public freezeRow: number = 0;
  public freezeCol: number = 0;

  /** rowOffsets[r] = total height of rows 1..r. colOffsets[c] likewise. */
  private rowOffsets: Float64Array = new Float64Array(1);
  private colOffsets: Float64Array = new Float64Array(1);
  private cachedMaxRow: number = -1;
  private cachedMaxCol: number = -1;
  private layoutDirty: boolean = true;

  public setFreezePanes(rows: number, cols: number) {
    this.freezeRow = Math.max(0, Math.min(rows, this.maxRow - 1));
    this.freezeCol = Math.max(0, Math.min(cols, this.maxCol - 1));
  }

  /** Call after a default size changes, so the running totals rebuild. */
  public invalidateLayout() {
    this.layoutDirty = true;
  }

  /** Set the screen scale, kept between 50% and 200%. */
  public setZoom(value: number) {
    const next = Math.max(0.5, Math.min(2, Math.round(value * 100) / 100));
    if (next === this.zoom) return;
    this.zoom = next;
    this.layoutDirty = true;
  }

  public setUserColWidth(col: number, width: number) {
    this.customColWidths.set(col, width);
    this.layoutDirty = true;
  }

  public setUserRowHeight(row: number, height: number) {
    this.customRowHeights.set(row, height);
    this.layoutDirty = true;
  }

  /** Hide these rows. Their height becomes zero, so the grid closes up. */
  public setHiddenRows(rows: Iterable<number>) {
    this.hiddenRows = new Set(rows);
    this.layoutDirty = true;
  }

  public clearHiddenRows() {
    if (this.hiddenRows.size === 0) return;
    this.hiddenRows.clear();
    this.layoutDirty = true;
  }

  /** Hide these columns. Their width becomes zero, so the grid closes up. */
  public setHiddenCols(cols: Iterable<number>) {
    this.hiddenCols = new Set(cols);
    this.layoutDirty = true;
  }

  public clearHiddenCols() {
    if (this.hiddenCols.size === 0) return;
    this.hiddenCols.clear();
    this.layoutDirty = true;
  }

  private ensureLayout() {
    const rows = Math.max(1, this.maxRow);
    const cols = Math.max(1, this.maxCol);
    if (!this.layoutDirty && this.cachedMaxRow === rows && this.cachedMaxCol === cols) return;

    const rowOffsets = new Float64Array(rows + 1);
    for (let r = 1; r <= rows; r++) rowOffsets[r] = rowOffsets[r - 1] + this.getRowHeight(r);
    const colOffsets = new Float64Array(cols + 1);
    for (let c = 1; c <= cols; c++) colOffsets[c] = colOffsets[c - 1] + this.colWidth(c);

    this.rowOffsets = rowOffsets;
    this.colOffsets = colOffsets;
    this.cachedMaxRow = rows;
    this.cachedMaxCol = cols;
    this.layoutDirty = false;
  }

  /** First index in 1..last whose running total is greater than target. */
  private static lowerBound(offsets: Float64Array, target: number): number {
    const last = offsets.length - 1;
    if (last < 1) return 1;
    if (offsets[last] <= target) return last;
    let lo = 1;
    let hi = last;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (offsets[mid] > target) hi = mid;
      else lo = mid + 1;
    }
    return lo;
  }

  public getFrozenWidth(): number {
    return this.frozenColsWidth();
  }

  public getFrozenHeight(): number {
    return this.frozenRowsHeight();
  }

  private frozenRowsHeight(): number {
    if (this.freezeRow <= 0) return 0;
    this.ensureLayout();
    return this.rowOffsets[Math.min(this.freezeRow, this.rowOffsets.length - 1)];
  }

  private frozenColsWidth(): number {
    if (this.freezeCol <= 0) return 0;
    this.ensureLayout();
    return this.colOffsets[Math.min(this.freezeCol, this.colOffsets.length - 1)];
  }

  /** Size of all content, in pixels. */
  public contentWidth(): number {
    this.ensureLayout();
    return this.colOffsets[this.colOffsets.length - 1];
  }

  public contentHeight(): number {
    this.ensureLayout();
    return this.rowOffsets[this.rowOffsets.length - 1];
  }

  /** Largest useful scrollX for a canvas of this width. */
  public maxScrollXFor(canvasWidth: number): number {
    const visible = Math.max(1, canvasWidth - this.rowHeaderWidth - this.getFrozenWidth() - this.scrollbarSize);
    return Math.max(0, this.contentWidth() - this.getFrozenWidth() - visible);
  }

  /** Largest useful scrollY for a canvas of this height. */
  public maxScrollYFor(canvasHeight: number): number {
    const visible = Math.max(1, canvasHeight - this.colHeaderHeight - this.getFrozenHeight() - this.scrollbarSize);
    return Math.max(0, this.contentHeight() - this.getFrozenHeight() - visible);
  }

  /** Replace per-sheet column widths and row heights. */
  public setSizes(colWidths?: Record<string, number>, rowHeights?: Record<string, number>) {
    this.customColWidths.clear();
    this.customRowHeights.clear();
    for (const [key, value] of Object.entries(colWidths ?? {})) {
      const index = Number(key);
      if (Number.isFinite(index) && Number.isFinite(value)) this.customColWidths.set(index, value);
    }
    for (const [key, value] of Object.entries(rowHeights ?? {})) {
      const index = Number(key);
      if (Number.isFinite(index) && Number.isFinite(value)) this.customRowHeights.set(index, value);
    }
    this.layoutDirty = true;
  }

  /** How many rows fit on screen. Used by Page Up / Page Down. */
  public visibleRowCount(canvasHeight: number): number {
    const range = this.getVisibleRange(100000, canvasHeight);
    return Math.max(1, range.endRow - range.startRow);
  }

  /** Screen height of a row. A hidden row is 0. */
  public getRowHeight(row: number): number {
    if (this.hiddenRows.has(row)) return 0;
    return (this.customRowHeights.get(row) || this.defaultRowHeight) * this.zoom;
  }

  /** Screen width of a column. A hidden column is 0. */
  public colWidth(col: number): number {
    if (this.hiddenCols.has(col)) return 0;
    return (this.customColWidths.get(col) || this.defaultColWidth) * this.zoom;
  }

  /** Size in the file's own units, without zoom. Row and column drags use this. */
  public getRowHeightBase(row: number): number {
    return this.customRowHeights.get(row) || this.defaultRowHeight;
  }

  public colWidthBase(col: number): number {
    return this.customColWidths.get(col) || this.defaultColWidth;
  }

  public getRowTop(targetRow: number): number {
    this.ensureLayout();
    const row = Math.max(1, Math.min(targetRow, this.maxRow));
    const top = this.rowOffsets[row - 1];
    return this.colHeaderHeight + top - (row > this.freezeRow ? this.scrollY : 0);
  }

  public getColLeft(targetCol: number): number {
    this.ensureLayout();
    const col = Math.max(1, Math.min(targetCol, this.maxCol));
    const left = this.colOffsets[col - 1];
    return this.rowHeaderWidth + left - (col > this.freezeCol ? this.scrollX : 0);
  }

  public getCellRect(row: number, col: number): { x: number; y: number; width: number; height: number } {
    const x = this.getColLeft(col);
    const y = this.getRowTop(row);
    const width = this.colWidth(col);
    const height = this.getRowHeight(row);
    return { x, y, width, height };
  }

  public getCellAtPixel(px: number, py: number): { row: number; col: number } | null {
    if (px < this.rowHeaderWidth || py < this.colHeaderHeight) {
      return null;
    }
    this.ensureLayout();

    const frozenH = this.getFrozenHeight();
    let row: number;
    if (this.freezeRow > 0 && py < this.colHeaderHeight + frozenH) {
      row = Math.min(this.freezeRow, Viewport.lowerBound(this.rowOffsets, py - this.colHeaderHeight));
    } else {
      const absolute = py - this.colHeaderHeight + this.scrollY;
      row = Math.max(this.freezeRow + 1, Viewport.lowerBound(this.rowOffsets, absolute));
    }

    const frozenW = this.getFrozenWidth();
    let col: number;
    if (this.freezeCol > 0 && px < this.rowHeaderWidth + frozenW) {
      col = Math.min(this.freezeCol, Viewport.lowerBound(this.colOffsets, px - this.rowHeaderWidth));
    } else {
      const absolute = px - this.rowHeaderWidth + this.scrollX;
      col = Math.max(this.freezeCol + 1, Viewport.lowerBound(this.colOffsets, absolute));
    }

    return { row: Math.min(row, this.maxRow), col: Math.min(col, this.maxCol) };
  }

  public getVisibleRange(viewportWidth: number, viewportHeight: number): {
    startRow: number;
    endRow: number;
    startCol: number;
    endCol: number;
  } {
    this.ensureLayout();

    const topTarget = this.scrollY + this.getFrozenHeight();
    let startRow = Math.max(this.freezeRow + 1, Viewport.lowerBound(this.rowOffsets, topTarget));
    const bottomTarget = topTarget + Math.max(0, viewportHeight - this.colHeaderHeight);
    let endRow = Viewport.lowerBound(this.rowOffsets, bottomTarget) + 1;
    endRow = Math.min(this.maxRow, Math.max(startRow, endRow));

    const leftTarget = this.scrollX + this.getFrozenWidth();
    let startCol = Math.max(this.freezeCol + 1, Viewport.lowerBound(this.colOffsets, leftTarget));
    const rightTarget = leftTarget + Math.max(0, viewportWidth - this.rowHeaderWidth);
    let endCol = Viewport.lowerBound(this.colOffsets, rightTarget) + 1;
    endCol = Math.min(this.maxCol, Math.max(startCol, endCol));

    return {
      startRow: Math.max(this.freezeRow + 1, startRow - 1),
      endRow: Math.min(this.maxRow, endRow + 2),
      startCol: Math.max(this.freezeCol + 1, startCol - 1),
      endCol: Math.min(this.maxCol, endCol + 2),
    };
  }
}
