export class SelectionManager {
  public activeRow: number = 1;
  public activeCol: number = 1;

  public selectionStartRow: number = 1;
  public selectionStartCol: number = 1;
  public selectionEndRow: number = 1;
  public selectionEndCol: number = 1;

  public isSelecting: boolean = false;

  public setSingleCell(row: number, col: number) {
    this.activeRow = row;
    this.activeCol = col;
    this.selectionStartRow = row;
    this.selectionStartCol = col;
    this.selectionEndRow = row;
    this.selectionEndCol = col;
  }

  /** Select a range; the top-left cell becomes the active cell. */
  public setRange(startRow: number, startCol: number, endRow: number, endCol: number) {
    this.selectionStartRow = startRow;
    this.selectionStartCol = startCol;
    this.selectionEndRow = endRow;
    this.selectionEndCol = endCol;
    this.activeRow = startRow;
    this.activeCol = startCol;
  }

  public updateDragEnd(row: number, col: number) {
    this.selectionEndRow = row;
    this.selectionEndCol = col;
  }

  public getNormalizedRange() {
    return {
      minRow: Math.min(this.selectionStartRow, this.selectionEndRow),
      maxRow: Math.max(this.selectionStartRow, this.selectionEndRow),
      minCol: Math.min(this.selectionStartCol, this.selectionEndCol),
      maxCol: Math.max(this.selectionStartCol, this.selectionEndCol),
    };
  }

  public isCellSelected(row: number, col: number): boolean {
    const r = this.getNormalizedRange();
    return row >= r.minRow && row <= r.maxRow && col >= r.minCol && col <= r.maxCol;
  }

  /** Same check, with a name that reads well for merged blocks. */
  public isSelectedInRange(row: number, col: number): boolean {
    return this.isCellSelected(row, col);
  }

  public indexToCol(colIdx: number): string {

    let result = '';
    let c = colIdx;
    while (c > 0) {
      const rem = (c - 1) % 26;
      result = String.fromCharCode(65 + rem) + result;
      c = Math.floor((c - 1) / 26);
    }
    return result;
  }

  public getActiveCellAddress(): string {

    return `${this.indexToCol(this.activeCol)}${this.activeRow}`;
  }
}
