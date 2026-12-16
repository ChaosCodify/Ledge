import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { LogicalSize } from '@tauri-apps/api/dpi';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { chooseFile, choiceDialog, confirmDialog, showMessage } from './core/FileDialog';
import { openColorRulesDialog, ColorRuleData, ConditionalStyleData } from './core/ColorRules';
import { openFilterPopup, openSortDialog, FilterColumnData } from './core/FilterSort';
import { openValidationDialog, openValidationList, ValidationData, ValidationNote } from './core/Validation';
import { collectCommands, openCommandPalette } from './core/CommandPalette';

import { logger } from './logger/logger';
import { initDebugShell } from './core/DebugShell';

import { Viewport } from './grid/Viewport';
import { SelectionManager } from './grid/SelectionManager';
import { GridRenderer, CellRenderData, MediaDraw, formatCellText } from './grid/GridRenderer';
import { CellEditor, cycleRef } from './grid/CellEditor';
import { ClipboardManager, PasteCell } from './grid/ClipboardManager';
import { openFindReplace, FindOptions } from './grid/FindReplace';
import { buildFillBlock, FillCell, shiftFormula } from './grid/Autofill';
import { sheetToCsv, sheetToHtml } from './grid/Exporters';
import { printSheet } from './grid/Print';
import { openVersionHistory, VersionInfo } from './core/VersionHistory';
import { openContextMenu } from './core/ContextMenu';
import { showCellHistory, CellChange } from './core/CellHistory';
import { openDiff, DiffReport } from './core/WorkbookDiff';
import {
  Notebook,
  DataSource,
  MediaItem,
  WidgetItem,
  emptyNotebook,
  loadNotebook,
  saveNotebook,
  upsertCheck,
  openChecksDialog,
  openNotesPanel,
} from './core/Notebook';
import { tableFromFile, tableWidth, openDataTablesDialog } from './core/DataTables';
import {
  forgetMedia,
  mediaImage,
  openScriptDialog,
  openVideoPanel,
  openWidgetPanel,
  setMediaReadyHandler,
} from './core/Extras';
import {
  ThemeSpec,
  BUILT_IN_THEMES,
  THEME_ID_DARK,
  THEME_ID_LIGHT,
  parseThemeFile,
  paletteFor,
  applyThemeToDocument,
  themeToJson,
} from './core/themes';
import { SettingsStore, openSettingsDialog, AppSettings } from './core/settings';

interface CommentData {
  row: number;
  col: number;
  text: string;
  author: string;
}

interface SheetDataBackend {
  name: string;
  cells: Record<string, {
    raw_value: string;
    evaluated_value: any;
    format: {
      bold: boolean;
      italic: boolean;
      underline: boolean;
      font_size?: number;
      font_color?: string;
      bg_color?: string;
      align?: string;
      vertical_align?: string;
      wrap_text?: boolean;
      number_format?: string;
      border_style?: string;
      border_color?: string;
    };
  }>;
  row_heights?: Record<string, number>;
  col_widths?: Record<string, number>;
  max_row: number;
  max_col: number;
  freeze_row?: number;
  freeze_col?: number;
  merged?: number[][];
  row_breaks?: number[];
  color_rules?: ColorRuleData[];
  validations?: ValidationData[];
  comments?: CommentData[];
  filter_range?: string;
  filter_columns?: FilterColumnData[];
}

/** A small backend patch: sheet info plus only the cells that changed. */
interface SheetUpdate {
  name: string;
  max_row: number;
  max_col: number;
  row_heights: Record<string, number>;
  col_widths: Record<string, number>;
  freeze_row: number;
  freeze_col: number;
  merged: number[][];
  row_breaks: number[];
  color_rules: ColorRuleData[];
  validations: ValidationData[];
  comments: CommentData[];
  filter_range: string;
  filter_columns: FilterColumnData[];
  hidden_rows: number[];
  reset: boolean;
  cells: Array<{ row: number; col: number; cell: any }>;
  removed: Array<[number, number]>;
}

/** Parts of a workbook that a save cannot write back (Phase 7, trust). */
interface FileHealth {
  charts: number;
  drawings: number;
  comments: number;
  threaded_comments: number;
  macros: boolean;
  pivots: number;
  tables: number;
  conditional_formats: number;
  validations: number;
  other: string[];
  lossy: boolean;
}

/** Parts the desktop app copies back on save (Phase 12). */
function describeKept(health: FileHealth | null): string {
  if (!health) return '';
  const parts: string[] = [];
  const add = (count: number, one: string, many: string) => {
    if (count > 0) parts.push(`${count} ${count === 1 ? one : many}`);
  };
  add(health.charts, 'chart', 'charts');
  add(health.comments, 'comment', 'comments');
  add(health.tables, 'table', 'tables');
  add(health.conditional_formats, 'colour rule set', 'colour rule sets');
  add(health.validations, 'input check', 'input checks');
  add(health.pivots, 'pivot table', 'pivot tables');
  add(health.threaded_comments, 'Excel 365 comment', 'Excel 365 comments');
  return parts.join(', ');
}

/** What a save did with the parts we do not edit (Phase 12). */
interface SaveReport {
  kept: string;
  notes: string[];
}

/** Parts a save still drops, e.g. "2 data validations". */
function describeHealth(health: FileHealth | null): string {
  if (!health) return '';
  const parts: string[] = [];
  const add = (count: number, one: string, many: string) => {
    if (count > 0) parts.push(`${count} ${count === 1 ? one : many}`);
  };
  add(health.pivots, 'pivot table', 'pivot tables');
  add(health.validations, 'data validation', 'data validations');
  add(health.threaded_comments, 'Excel 365 comment', 'Excel 365 comments');
  // Ledge saves .xlsx only, so a macro cannot go back into the file yet.
  if (health.macros) parts.push('a macro');
  return parts.join(', ');
}

/** True only inside the desktop app. A browser has no Tauri commands. */
function inTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

interface WorkbookSummary {
  sheet_names: string[];
  active_sheet: number;
  file_path?: string;
}

class App {
  private viewport: Viewport;
  private selection: SelectionManager;
  private renderer: GridRenderer;
  private editor: CellEditor;

  private activeSheetIndex: number = 0;
  private sheetData?: SheetDataBackend;
  private currentFilePath?: string;
  private dirty: boolean = false;
  private activeSheetName: string = 'Sheet1';
  private autosaveTimer: number | null = null;
  private merges: Array<[number, number, number, number]> = [];
  private lastCopied: PasteCell[][] | null = null;
  private headerDrag: { kind: 'col' | 'row'; anchor: number } | null = null;

  private canvas: HTMLCanvasElement;
  private formulaInput: HTMLInputElement;
  private activeCellIndicator: HTMLElement;
  private statusText: HTMLElement;
  private statusSelection: HTMLElement;
  private statusStats: HTMLElement | null;
  private sheetTabsContainer: HTMLElement;

  // Header resize state
  private resizeTarget: 'col' | 'row' | null = null;
  private resizeIndex: number = 0;
  private resizeStartPx: number = 0;
  private resizeStartPy: number = 0;
  private resizeStartSize: number = 0;

  // Fill-handle drag state
  private fillDrag: { direction: 'down' | 'up' | 'right' | 'left' | null; target: { row: number; col: number } | null } | null = null;

  // Scrollbar drag state
  private scrollDrag: 'v' | 'h' | null = null;

  // Last cell shown in the formula bar, so a blur commits to the right cell.
  private formulaBarRow: number = 1;
  private formulaBarCol: number = 1;
  private zoomLabel: HTMLElement | null = document.getElementById('zoom-label');

  private settingsStore = new SettingsStore();
  /** Notes and self-checks that travel with the workbook (extras J and G). */
  private notebook: Notebook = emptyNotebook();
  /** Cells of this sheet that carry a picture or video, for the grid. */
  private mediaIndex = new Map<string, MediaItem>();
  /** Rule colours for the cells of the last visible range, from Rust. */
  private cfStyles = new Map<string, ConditionalStyleData>();
  private cfVersion = 0;
  private cfKey = '';
  private cfBusy = false;
  private cfRequest = 0;
  /** Input-check marks (red corner) for the cells on screen, and the active cell note. */
  private vMarks = new Set<string>();
  private vVersion = 0;
  private vKey = '';
  private vNote: ValidationNote | null = null;
  private vNoteKey = '';
  private vNoteSeq = 0;
  private validationHint: HTMLElement | null = null;
  /** Rows hidden by the sheet filter, and rows hidden by hand. */
  private hiddenFilter = new Set<number>();
  private hiddenUser = new Set<number>();

  constructor() {
    this.canvas = document.getElementById('grid-canvas') as HTMLCanvasElement;
    this.formulaInput = document.getElementById('formula-input') as HTMLInputElement;
    this.activeCellIndicator = document.getElementById('active-cell-indicator') as HTMLElement;
    this.statusText = document.getElementById('status-text') as HTMLElement;
    this.statusSelection = document.getElementById('status-selection') as HTMLElement;
    this.statusStats = document.getElementById('status-stats');
    this.sheetTabsContainer = document.getElementById('sheet-tabs-container') as HTMLElement;

    this.viewport = new Viewport();
    this.selection = new SelectionManager();
    this.editor = new CellEditor(document.getElementById('cell-editor-overlay') as HTMLTextAreaElement);

    this.renderer = new GridRenderer(
      this.canvas,
      this.viewport,
      this.selection,
      (row, col) => this.getCellData(row, col)
    );
    this.renderer.mediaFor = (row, col) => this.mediaFor(row, col);
    this.renderer.cfFor = (row, col) => this.cfStyles.get(`${row},${col}`);
    this.renderer.onVisible = (range) => {
      this.ensureConditionalStyles(range);
      this.ensureValidationMarks(range);
    };
    this.renderer.filterFor = (col) => this.filterStateFor(col);
    this.renderer.invalidFor = (row, col) => this.vMarks.has(`${row},${col}`);
    this.renderer.commentFor = (row, col) => !!this.sheetData?.comments?.some((c) => c.row === row && c.col === col);
    // A picture that finishes loading must repaint the cell it sits on.
    setMediaReadyHandler(() => this.renderer.render());

    // Zoom belongs to this computer, not to the file, so it is remembered here.
    try {
      const savedZoom = Number(localStorage.getItem('ledger.zoom'));
      if (Number.isFinite(savedZoom) && savedZoom > 0) this.viewport.setZoom(savedZoom);
    } catch {
      // No storage (private mode), so stay at 100%.
    }

    this.initEventListeners();
    initDebugShell();
    this.initToolbar();
    this.initWindowFrame();
    this.initCommandPalette();
    this.applySettings(this.settingsStore.value);
    void this.loadThemes();
    this.installCloseGuard();
    this.updateTitle();
    logger.user('Welcome to Ledge beta. Keep a copy of important files.');
    this.maybeAutoDumpLog();
    this.renderRecentMenu();
    this.installDragDrop();
    void this.startupRecovery();
  }

  private getCellData(row: number, col: number): CellRenderData | undefined {
    if (!this.sheetData) return undefined;
    const key = `(${row}, ${col})`;
    const cell = this.sheetData.cells[key];
    if (!cell) return undefined;

    return {
      raw_value: cell.raw_value,
      evaluated_value: cell.evaluated_value,
      format: cell.format,
    };
  }

  private async loadWorkbookInfo() {
    try {
      const summary: WorkbookSummary = await invoke('get_workbook_info');
      this.activeSheetIndex = summary.active_sheet;
      this.currentFilePath = summary.file_path;
      this.renderSheetTabs(summary.sheet_names, summary.active_sheet);
      await this.loadSheetData(this.activeSheetIndex);
    } catch (err) {
      logger.error('Failed to load workbook info :: ' + JSON.stringify(err));
    }
  }

  // ---- Title / dirty state ----

  private markDirty() {
    this.dirty = true;
    this.updateTitle();
    this.scheduleAutosave();
  }

  private updateTitle() {
    const file = this.currentFilePath
      ? this.currentFilePath.split(/[\\/]/).pop() || 'Untitled'
      : 'Untitled';
    const title = `${this.dirty ? '*' : ''}${file} — ${this.activeSheetName} — Ledge`;
    document.title = title;
    try {
      void getCurrentWindow().setTitle(title).catch(() => undefined);
    } catch {
      // Not running inside Tauri (for example the plain Vite preview).
    }
  }

  private installCloseGuard() {
    try {
      void getCurrentWindow()
        .onCloseRequested((event) => {
          // Hold the window open first, then ask. Asking after an await is too
          // late: Windows is already tearing the window down, the question never
          // paints, and the app hangs on close.
          if (this.closingAllowed || !this.dirty) return;
          event.preventDefault();
          void this.confirmClose();
        })
        .catch(() => undefined);
    } catch {
      // No window API outside Tauri.
    }
    if (!inTauri()) {
      // A page cannot hold its own tab open. The browser shows its own question
      // on close, and only when the page marks the change as unsaved.
      window.addEventListener('beforeunload', (event) => {
        if (this.closingAllowed || !this.dirty) return;
        event.preventDefault();
        event.returnValue = '';
      });
    }
  }

  /** Save, throw away, or stay. Escape and a click outside mean Cancel. */
  private async askUnsaved(message: string): Promise<'save' | 'discard' | 'cancel'> {
    const answer = await choiceDialog(message, {
      title: 'Unsaved changes',
      buttons: [
        { label: 'Save', value: 'save', primary: true },
        { label: 'Do not save', value: 'discard' },
        { label: 'Cancel', value: 'cancel' },
      ],
    });
    return answer === 'save' || answer === 'discard' ? answer : 'cancel';
  }

  /**
   * Ask about unsaved work, then close the window. Used by the close button and
   * by File > Close, so there is always a path that does not rely on the OS.
   */
  private async confirmClose() {
    if (this.closingClosePending) return;
    this.closingClosePending = true;
    try {
      if (this.dirty) {
        const choice = await this.askUnsaved('Save your changes before closing?');
        if (choice === 'cancel') return;
        if (choice === 'save') {
          await this.handleSave();
          // The save dialog was cancelled, or the save failed. Stay open.
          if (this.dirty) return;
        }
      }
      if (!inTauri()) {
        // A page cannot close a tab that it did not open. Say so, and leave the
        // close guard on in case the user uses the tab's own close button.
        await showMessage('Your browser owns this tab. Close it with the tab X.', 'Close Ledge');
        return;
      }
      this.closingAllowed = true;
      try {
        await getCurrentWindow().close();
      } catch {
        // A polite close was refused. The user already agreed, so force it.
        await getCurrentWindow().destroy();
      }
    } catch (err) {
      this.closingAllowed = false;
      logger.error('Could not close the window', err);
      await showMessage(`Could not close the window: ${err}`, 'Close');
    } finally {
      this.closingClosePending = false;
    }
  }

  private maybeAutoDumpLog() {
    if (!this.settingsStore.value.saveDebugLog) return;
    window.setTimeout(() => {
      void (async () => {
        try {
          await invoke('save_debug_log', { content: logger.toText() });
        } catch {
          // The debug log is optional.
        }
      })();
    }, 5000);
  }

  // ---- Settings, recents, autosave ----

  private updateSettings(patch: Partial<AppSettings>) {
    const next: AppSettings = { ...this.settingsStore.value, ...patch };
    this.settingsStore.save(next);
    this.applySettings(next);
  }

  /** Remember the folder and put this path at the top of the recent list. */
  private rememberPath(path: string) {
    const parts = path.split(/[\\/]/);
    const folder = parts.slice(0, -1).join('\\');
    const recents = [path, ...this.settingsStore.value.recentFiles.filter((p) => p !== path)].slice(0, 8);
    this.updateSettings({ lastFolder: folder, recentFiles: recents, lastFile: path });
    this.renderRecentMenu();
  }

  private renderRecentMenu() {
    const box = document.getElementById('recent-files');
    if (!box) return;
    box.innerHTML = '';
    const recents = this.settingsStore.value.recentFiles;
    if (recents.length === 0) {
      const empty = document.createElement('div');
      empty.className = 'menu-empty';
      empty.textContent = 'No recent files';
      box.appendChild(empty);
      return;
    }
    for (const path of recents) {
      const item = document.createElement('button');
      item.className = 'menu-item recent-item';
      item.textContent = path.split(/[\\/]/).pop() || path;
      item.title = path;
      item.addEventListener('click', (e) => {
        e.stopPropagation();
        this.closeAllMenus();
        void this.openPath(path);
      });
      box.appendChild(item);
    }
  }

  private scheduleAutosave() {
    if (this.autosaveTimer !== null) window.clearTimeout(this.autosaveTimer);
    this.autosaveTimer = window.setTimeout(() => {
      this.autosaveTimer = null;
      void this.saveRecoveryNow();
    }, 3000);
  }

  private async saveRecoveryNow() {
    try {
      await invoke('save_recovery');
    } catch (err) {
      logger.warn('Autosave failed', err);
    }
  }

  private async startupRecovery() {
    const recovered = await this.offerRecovery(false);
    if (recovered) return;
    await this.openLastFile();
  }

  /** Open the file from the last run, or the blank workbook if there is none. */
  private async openLastFile() {
    const s = this.settingsStore.value;
    if (!s.reopenLastFile || !s.lastFile) {
      await this.loadWorkbookInfo();
      await this.maybeShowSample();
      return;
    }
    await this.openPath(s.lastFile, true);
  }

  /**
   * First run only: fill the blank sheet with a small sample, so the window is
   * not an empty grid. The cells are written like any edit, so formulas work and
   * the sample saves as a normal file. It is marked not-dirty, so closing it asks
   * nothing. No wizard, no tour: one line in the status bar says what to do.
   */
  private async maybeShowSample() {
    if (this.settingsStore.value.firstRunSeen) return;
    this.updateSettings({ firstRunSeen: true });

    const money = '#,##0.00';
    const head = { bold: true, bg_color: '#EDE4D3' };
    const edits: Array<{ row: number; col: number; raw_value?: string; format?: Record<string, unknown> }> = [
      { row: 1, col: 1, raw_value: 'Ledge sample', format: { bold: true, font_size: 16 } },
      { row: 2, col: 1, raw_value: 'Open a file with File > Open, or drop an .xlsx on the window.', format: { italic: true } },
      { row: 4, col: 1, raw_value: 'Item', format: head },
      { row: 4, col: 2, raw_value: 'Cost', format: head },
      { row: 4, col: 3, raw_value: 'Qty', format: head },
      { row: 4, col: 4, raw_value: 'Total', format: head },
      { row: 5, col: 1, raw_value: 'Coffee' },
      { row: 5, col: 2, raw_value: '4.5', format: { number_format: money } },
      { row: 5, col: 3, raw_value: '2' },
      { row: 5, col: 4, raw_value: '=B5*C5', format: { number_format: money } },
      { row: 6, col: 1, raw_value: 'Tea' },
      { row: 6, col: 2, raw_value: '3.25', format: { number_format: money } },
      { row: 6, col: 3, raw_value: '5' },
      { row: 6, col: 4, raw_value: '=B6*C6', format: { number_format: money } },
      { row: 7, col: 1, raw_value: 'Milk' },
      { row: 7, col: 2, raw_value: '1.8', format: { number_format: money } },
      { row: 7, col: 3, raw_value: '3' },
      { row: 7, col: 4, raw_value: '=B7*C7', format: { number_format: money } },
      { row: 9, col: 1, raw_value: 'Total', format: { bold: true } },
      { row: 9, col: 4, raw_value: '=SUM(D5:D7)', format: { bold: true, number_format: money } },
    ];
    try {
      const update: SheetUpdate = await invoke('edit_cells', { sheetIdx: this.activeSheetIndex, edits });
      this.applyUpdate(update);
    } catch (err) {
      // A sample that fails to write must not stop the app from starting.
      logger.warn('Could not write the sample sheet', err);
      return;
    }
    // The sample is not the user's work: no asterisk, and no close question.
    this.dirty = false;
    this.updateTitle();
    this.statusText.textContent = 'This is a sample. File > Open, or drop an .xlsx here.';
    this.updateUI();
    await invoke('clear_recovery').catch(() => undefined);
  }

  /** Offer the autosaved workbook from the last session. */
  private async offerRecovery(silent: boolean): Promise<boolean> {
    try {
      const info: { exists: boolean; modified_ms: number } = await invoke('recovery_info');
      if (!info.exists) {
        if (!silent) this.statusText.textContent = 'No autosave to recover';
        return false;
      }
      const when = info.modified_ms ? new Date(info.modified_ms).toLocaleString() : 'an unknown time';
      if (!(await confirmDialog(`Unsaved work from ${when} was found. Open it?`, { ok: 'Open', cancel: 'Skip' }))) {
        if (!silent) await invoke('clear_recovery');
        return false;
      }
      const summary: WorkbookSummary = await invoke('load_recovery');
      this.applyWorkbookSummary(summary);
      await this.loadSheetData(summary.active_sheet);
      this.dirty = true;
      this.updateTitle();
      logger.success('Recovered unsaved work');
      return true;
    } catch (err) {
      logger.warn('Recovery failed', err);
      return false;
    }
  }

  private installDragDrop() {
    try {
      void getCurrentWebview()
        .onDragDropEvent((event) => {
          if (event.payload.type === 'drop') {
            const path = event.payload.paths?.[0];
            if (path) void this.openPath(path);
          }
        })
        .catch(() => undefined);
    } catch {
      // Not running inside Tauri.
    }
  }

  // ---- Formatting toolbar ----

  private getActiveFormat() {
    return this.getCellData(this.selection.activeRow, this.selection.activeCol)?.format || {};
  }

  private getRange() {
    return this.selection.getNormalizedRange();
  }

  /** Cells of the current selection, capped so a giant range cannot stall the app. */
  private getCellsInRange(limit = 20000): Array<{ row: number; col: number }> {
    const r = this.getRange();
    const cells: Array<{ row: number; col: number }> = [];
    for (let row = r.minRow; row <= r.maxRow; row++) {
      for (let col = r.minCol; col <= r.maxCol; col++) {
        cells.push({ row, col });
        if (cells.length >= limit) return cells;
      }
    }
    return cells;
  }

  /** True only when every cell in the selection carries this format flag. */
  private selectionAllTrue(key: string): boolean {
    const cells = this.getCellsInRange(5000);
    if (cells.length === 0) return false;
    return cells.every(({ row, col }) => {
      const f = this.getCellData(row, col)?.format as Record<string, unknown> | undefined;
      return !!f?.[key];
    });
  }

  /** Send many cell changes in one call, so undo/redo treats them as one step. */
  private async editCells(
    edits: Array<{ row: number; col: number; raw_value?: string; format?: Record<string, unknown> }>
  ) {
    if (edits.length === 0) return;
    try {
      const update: SheetUpdate = await invoke('edit_cells', {
        sheetIdx: this.activeSheetIndex,
        edits,
      });
      this.applyUpdate(update);
      this.markDirty();
      this.updateUI();
    } catch (err) {
      logger.error('Failed to edit cells', err);
    }
  }

  /**
   * Sort and Remove Duplicates: move rows inside a block in Rust.
   * `sources[i]` is the 1-based row that goes to `firstRow + i`, or null when
   * that place is cleared. Rust moves cells and fixes the moved formulas.
   */
  private async reorderRows(
    firstRow: number,
    lastRow: number,
    firstCol: number,
    lastCol: number,
    sources: Array<number | null>
  ): Promise<boolean> {
    try {
      const update: SheetUpdate = await invoke('reorder_rows', {
        sheetIdx: this.activeSheetIndex,
        firstRow,
        lastRow,
        firstCol,
        lastCol,
        sources,
      });
      this.applyUpdate(update);
      this.markDirty();
      this.updateUI();
      return true;
    } catch (err) {
      logger.error('Failed to move rows', err);
      return false;
    }
  }

  /** Formatting applies to the whole selection, not just the active cell. */
  private async applyFormat(patch: Record<string, unknown>) {
    const edits = this.getCellsInRange().map(({ row, col }) => {
      const current = (this.getCellData(row, col)?.format ?? {}) as Record<string, unknown>;
      return { row, col, format: { ...current, ...patch } };
    });
    await this.editCells(edits);
  }

  private async clearSelectionContents() {
    const edits = this.getCellsInRange().map(({ row, col }) => ({ row, col, raw_value: '' }));
    await this.editCells(edits);
  }

  private selectColumn(col: number, extend = false) {
    const lastRow = Math.max(1, this.sheetData?.max_row ?? 1);
    const a = extend ? this.selection.selectionStartCol : col;
    this.selection.setRange(1, Math.min(a, col), lastRow, Math.max(a, col));
    this.ensureVisible();
    this.updateUI();
  }

  private selectRow(row: number, extend = false) {
    const lastCol = Math.max(1, this.sheetData?.max_col ?? 1);
    const a = extend ? this.selection.selectionStartRow : row;
    this.selection.setRange(Math.min(a, row), 1, Math.max(a, row), lastCol);
    this.ensureVisible();
    this.updateUI();
  }

  private selectAll() {
    const lastRow = Math.max(1, this.sheetData?.max_row ?? 1);
    const lastCol = Math.max(1, this.sheetData?.max_col ?? 1);
    this.selection.setRange(1, 1, lastRow, lastCol);
    this.updateUI();
  }

  /** Finish a fill-handle drag: extend the selection with a series or a copy. */
  private async applyFill() {
    const drag = this.fillDrag;
    this.fillDrag = null;
    this.renderer.fillPreview = null;
    if (!drag || !drag.direction || !drag.target) {
      this.renderer.render();
      return;
    }

    const r = this.getRange();
    const srcRows = r.maxRow - r.minRow + 1;
    const srcCols = r.maxCol - r.minCol + 1;
    const source: FillCell[][] = [];
    for (let row = r.minRow; row <= r.maxRow; row++) {
      const line: FillCell[] = [];
      for (let col = r.minCol; col <= r.maxCol; col++) {
        const cell = this.getCellData(row, col);
        line.push({ raw: cell?.raw_value ?? '', format: cell?.format });
      }
      source.push(line);
    }

    let targetRows = srcRows;
    let targetCols = srcCols;
    let startRow = r.minRow;
    let startCol = r.minCol;
    if (drag.direction === 'down') {
      targetRows = drag.target.row - r.minRow + 1;
    } else if (drag.direction === 'up') {
      targetRows = r.maxRow - drag.target.row + 1;
      startRow = drag.target.row;
    } else if (drag.direction === 'right') {
      targetCols = drag.target.col - r.minCol + 1;
    } else {
      targetCols = r.maxCol - drag.target.col + 1;
      startCol = drag.target.col;
    }
    if (targetRows <= srcRows && targetCols <= srcCols) {
      this.renderer.render();
      return;
    }

    const block = buildFillBlock(
      source,
      Math.max(srcRows, targetRows),
      Math.max(srcCols, targetCols),
      drag.direction
    );

    const edits: Array<{ row: number; col: number; raw_value?: string; format?: Record<string, unknown> }> = [];
    for (let i = 0; i < block.length; i++) {
      for (let j = 0; j < (block[i]?.length ?? 0); j++) {
        const row = startRow + i;
        const col = startCol + j;
        const inSource = row >= r.minRow && row <= r.maxRow && col >= r.minCol && col <= r.maxCol;
        if (inSource) continue;
        const cell = block[i][j];
        if (!cell) continue;
        if (cell.raw === '' && !cell.format) continue;
        const edit: { row: number; col: number; raw_value?: string; format?: Record<string, unknown> } = {
          row,
          col,
          raw_value: cell.raw,
        };
        if (cell.format) edit.format = cell.format;
        edits.push(edit);
      }
    }

    await this.editCells(edits);
    this.selection.setRange(
      Math.min(r.minRow, startRow),
      Math.min(r.minCol, startCol),
      Math.max(r.maxRow, startRow + block.length - 1),
      Math.max(r.maxCol, startCol + (block[0]?.length ?? 1) - 1)
    );
    this.updateUI();
  }

  // ---- Find & Replace ----

  private cellSearchText(row: number, col: number, opts: FindOptions): string {
    const cell = this.getCellData(row, col);
    if (!cell) return '';
    if (cell.raw_value.startsWith('=') && opts.inFormulas) return cell.raw_value;
    return formatCellText(cell);
  }

  private matchesQuery(text: string, query: string, opts: FindOptions): boolean {
    if (!query) return false;
    const hay = opts.matchCase ? text : text.toLowerCase();
    const needle = opts.matchCase ? query : query.toLowerCase();
    return opts.wholeCell ? hay === needle : hay.includes(needle);
  }

  private replacedText(text: string, query: string, replacement: string, opts: FindOptions): string | null {
    if (!this.matchesQuery(text, query, opts)) return null;
    if (opts.wholeCell) return replacement;
    if (opts.matchCase) return text.split(query).join(replacement);
    const escaped = query.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
    return text.replace(new RegExp(escaped, 'gi'), () => replacement);
  }

  /** Every used cell, in reading order. */
  private usedCells(): Array<{ row: number; col: number }> {
    if (!this.sheetData) return [];
    const cells: Array<{ row: number; col: number }> = [];
    for (const key of Object.keys(this.sheetData.cells)) {
      const m = key.match(/\((\d+),\s*(\d+)\)/);
      if (m) cells.push({ row: parseInt(m[1], 10), col: parseInt(m[2], 10) });
    }
    cells.sort((a, b) => a.row - b.row || a.col - b.col);
    return cells;
  }

  private findNext(query: string, opts: FindOptions): boolean {
    const cells = this.usedCells();
    if (cells.length === 0) return false;
    const startRow = this.selection.activeRow;
    const startCol = this.selection.activeCol;
    const idx = cells.findIndex((c) => c.row > startRow || (c.row === startRow && c.col > startCol));
    const ordered = idx >= 0 ? [...cells.slice(idx), ...cells.slice(0, idx)] : cells;
    for (const c of ordered) {
      if (this.matchesQuery(this.cellSearchText(c.row, c.col, opts), query, opts)) {
        this.selection.setSingleCell(c.row, c.col);
        this.ensureVisible();
        this.updateUI();
        return true;
      }
    }
    return false;
  }

  private replaceOne(query: string, replacement: string, opts: FindOptions): number {
    const row = this.selection.activeRow;
    const col = this.selection.activeCol;
    const next = this.replacedText(this.cellSearchText(row, col, opts), query, replacement, opts);
    if (next === null) return 0;
    void this.editCells([{ row, col, raw_value: next }]);
    return 1;
  }

  private replaceAll(query: string, replacement: string, opts: FindOptions): number {
    const edits: Array<{ row: number; col: number; raw_value?: string }> = [];
    for (const { row, col } of this.usedCells()) {
      const next = this.replacedText(this.cellSearchText(row, col, opts), query, replacement, opts);
      if (next !== null) edits.push({ row, col, raw_value: next });
    }
    if (edits.length > 0) void this.editCells(edits);
    return edits.length;
  }

  private initToolbar() {
    document.getElementById('theme-toggle')?.addEventListener('click', () => this.toggleTheme());

    const size = document.getElementById('tb-font-size') as HTMLSelectElement;
    size?.addEventListener('change', () => {
      const v = size.value;
      this.applyFormat(v !== '' ? { font_size: parseInt(v, 10) } : { font_size: null });
    });

    const bindToggle = (id: string, key: string) => {
      const el = document.getElementById(id);
      el?.addEventListener('click', () => {
        // Toggle relative to the whole selection, like Excel does.
        this.applyFormat({ [key]: !this.selectionAllTrue(key) });
      });
    };
    bindToggle('tb-bold', 'bold');
    bindToggle('tb-italic', 'italic');
    bindToggle('tb-underline', 'underline');
    bindToggle('tb-wrap', 'wrap_text');

    const fg = document.getElementById('tb-fg-color') as HTMLInputElement;
    fg?.addEventListener('input', () => this.applyFormat({ font_color: fg.value }));
    const bg = document.getElementById('tb-bg-color') as HTMLInputElement;
    bg?.addEventListener('input', () => this.applyFormat({ bg_color: bg.value }));
    (document.getElementById('tb-clear-color') as HTMLButtonElement)?.addEventListener('click', () => {
      this.applyFormat({ bg_color: null });
    });

    const bindAlign = (id: string, value: string) => {
      (document.getElementById(id) as HTMLButtonElement)?.addEventListener('click', () => {
        this.applyFormat({ align: value });
      });
    };
    bindAlign('tb-align-left', 'left');
    bindAlign('tb-align-center', 'center');
    bindAlign('tb-align-right', 'right');

    const bindVAlign = (id: string, value: string) => {
      (document.getElementById(id) as HTMLButtonElement)?.addEventListener('click', () => {
        this.applyFormat({ vertical_align: value });
      });
    };
    bindVAlign('tb-valign-top', 'top');
    bindVAlign('tb-valign-middle', 'middle');
    bindVAlign('tb-valign-bottom', 'bottom');

    const numFmt = document.getElementById('tb-number-format') as HTMLSelectElement;
    numFmt?.addEventListener('change', () => {
      this.applyFormat({ number_format: numFmt.value || null });
    });

    (document.getElementById('tb-border') as HTMLButtonElement)?.addEventListener('click', () => {
      this.applyFormat(this.selectionAllTrue('border_style') ? { border_style: null } : { border_style: 'solid' });
    });

    (document.getElementById('tb-clear-format') as HTMLButtonElement)?.addEventListener('click', () => {
      this.applyFormat({
        bold: false,
        italic: false,
        underline: false,
        align: null,
        vertical_align: null,
        wrap_text: false,
        number_format: null,
        border_style: null,
        font_size: null,
        font_color: null,
        bg_color: null,
      });
    });
  }

  private syncToolbar() {
    const f = this.getActiveFormat() as any;
    const fontSel = document.getElementById('tb-font-size') as HTMLSelectElement;
    if (fontSel) fontSel.value = f?.font_size ? String(f.font_size) : '';
    (document.getElementById('tb-bold') as HTMLButtonElement)?.classList.toggle('active', !!f?.bold);
    (document.getElementById('tb-italic') as HTMLButtonElement)?.classList.toggle('active', !!f?.italic);
    (document.getElementById('tb-underline') as HTMLButtonElement)?.classList.toggle('active', !!f?.underline);
    (document.getElementById('tb-wrap') as HTMLButtonElement)?.classList.toggle('active', !!f?.wrap_text);
    for (const [id, v] of [['tb-align-left', 'left'], ['tb-align-center', 'center'], ['tb-align-right', 'right']]) {
      (document.getElementById(id) as HTMLButtonElement)?.classList.toggle('active', f?.align === v);
    }
    for (const [id, v] of [['tb-valign-top', 'top'], ['tb-valign-middle', 'middle'], ['tb-valign-bottom', 'bottom']]) {
      (document.getElementById(id) as HTMLButtonElement)?.classList.toggle('active', f?.vertical_align === v);
    }
    const numFmt = document.getElementById('tb-number-format') as HTMLSelectElement;
    if (numFmt) numFmt.value = f?.number_format || '';
    (document.getElementById('tb-border') as HTMLButtonElement)?.classList.toggle('active', !!f?.border_style);
    const bgSwatch = document.getElementById('tb-bg-swatch') as HTMLElement;
    if (bgSwatch) bgSwatch.style.background = f?.bg_color || '#000000';
  }

  /**
   * The window has no system frame, so the app draws its own: minimize,
   * maximize and close buttons, plus thin edges that resize.
   */
  /**
   * Remember the window size between runs, and put it back on start.
   * Size only: a saved position could land on a screen that is gone.
   */
  private restoreWindowSize(win: ReturnType<typeof getCurrentWindow>) {
    const key = 'ledger.window';
    let saved: { w?: number; h?: number; max?: boolean } | null = null;
    try {
      saved = JSON.parse(localStorage.getItem(key) || 'null');
    } catch {
      saved = null;
    }

    const save = async () => {
      try {
        const size = (await win.outerSize()).toLogical(window.devicePixelRatio);
        localStorage.setItem(key, JSON.stringify({
          w: Math.round(size.width),
          h: Math.round(size.height),
          max: await win.isMaximized(),
        }));
      } catch {
        // No window API, or no storage: nothing to remember.
      }
    };

    if (saved && Number.isFinite(saved.w) && Number.isFinite(saved.h)) {
      void win.setSize(new LogicalSize(saved.w as number, saved.h as number)).catch(() => undefined);
      if (saved.max) void win.maximize().catch(() => undefined);
    }

    let timer: number | undefined;
    try {
      void win
        .onResized(() => {
          window.clearTimeout(timer);
          timer = window.setTimeout(() => void save(), 400);
        })
        .catch(() => undefined);
    } catch {
      // No window API outside Tauri.
    }
  }

  private initWindowFrame() {
    try {
      const win = getCurrentWindow();
      const run = (task: () => Promise<void>) => {
        void task().catch(() => undefined);
      };
      document.getElementById('win-min')?.addEventListener('click', () => run(() => win.minimize().then(() => undefined)));
      document.getElementById('win-max')?.addEventListener('click', () => run(() => win.toggleMaximize().then(() => undefined)));
      document.getElementById('win-close')?.addEventListener('click', () => void this.confirmClose());

      this.restoreWindowSize(win);

      const header = document.querySelector('.app-header') as HTMLElement | null;
      header?.addEventListener('dblclick', (event) => {
        // Do not maximize when the click was on a menu button or the controls.
        const target = event.target as HTMLElement;
        if (target.closest('button')) return;
        run(() => win.toggleMaximize().then(() => undefined));
      });
    } catch {
      // No window API outside Tauri.
    }

    const directions = ['North', 'South', 'East', 'West', 'NorthEast', 'NorthWest', 'SouthEast', 'SouthWest'] as const;
    for (const direction of directions) {
      const handle = document.createElement('div');
      handle.className = `resize-handle resize-${direction.toLowerCase()}`;
      handle.addEventListener('pointerdown', (event) => {
        event.preventDefault();
        try {
          void getCurrentWindow()
            .startResizeDragging(direction)
            .catch(() => undefined);
        } catch {
          // No window API outside Tauri.
        }
      });
      document.body.appendChild(handle);
    }
  }

  // ---- Settings ----

  /** Themes found in the app data folder, plus the two built-ins. */
  private themes: ThemeSpec[] = [...BUILT_IN_THEMES];

  private openSettings() {
    openSettingsDialog(this.settingsStore, (s) => this.applySettings(s), {
      themes: this.themes.map((theme) => ({ id: theme.id, name: theme.name, base: theme.base })),
      activeId: this.themeById(this.settingsStore.value.themeId).id,
      onImport: () => void this.importTheme(),
      onExport: () => void this.exportTheme(),
      onOpenFolder: () => void this.openThemesFolder(),
    });
  }

  // ---- Themes ----

  private themeById(id: string | undefined): ThemeSpec {
    return this.themes.find((theme) => theme.id === id) ?? this.themes[0] ?? BUILT_IN_THEMES[0];
  }

  /** Put a theme on the page: chrome, canvas palette, window frame. */
  private applyTheme(id: string | undefined) {
    const theme = this.themeById(id);
    const palette = paletteFor(theme);
    if (theme.images.grid) palette.bgImage = theme.images.grid;
    this.viewport.palette = palette;
    applyThemeToDocument(theme);
    try {
      void getCurrentWindow().setTheme(theme.base).catch(() => undefined);
    } catch {
      // Not inside Tauri.
    }
    const themeBtn = document.getElementById('theme-toggle');
    if (themeBtn) {
      const label = theme.base === 'dark' ? 'Switch to soft light mode' : 'Switch to dark mode';
      themeBtn.setAttribute('title', label);
      themeBtn.setAttribute('aria-label', label);
    }
  }

  /** Theme files live in the app data folder. Read them at start and on import. */
  private async loadThemes() {
    try {
      const files: Array<{ file: string; json: string }> = await invoke('list_themes');
      const loaded: ThemeSpec[] = [];
      for (const entry of files) {
        const id = entry.file.replace(/\.json$/i, '');
        const theme = parseThemeFile(id, entry.json);
        if (theme) loaded.push(theme);
        else logger.warn(`Theme file ignored: ${entry.file}`);
      }
      this.themes = [...BUILT_IN_THEMES, ...loaded];
      this.applySettings(this.settingsStore.value);
    } catch (err) {
      logger.warn('Could not read theme files', err);
    }
  }

  private async importTheme() {
    const path = await chooseFile({ title: 'Import theme file', mode: 'open' });
    if (!path) return;
    try {
      const text: string = await invoke('read_text_file', { path });
      const id = (path.split(/[\\/]/).pop() ?? 'theme').replace(/\.json$/i, '');
      const theme = parseThemeFile(id, text);
      if (!theme) {
        await showMessage('That file is not a Ledge theme. It needs "name" and "base" (light or dark).', 'Theme import');
        return;
      }
      await invoke('save_theme', { name: theme.id, json: text });
      await this.loadThemes();
      this.applySettings({ ...this.settingsStore.value, theme: theme.base, themeId: theme.id });
      this.statusText.textContent = `Theme installed: ${theme.name}`;
    } catch (err) {
      await showMessage(`Could not import the theme: ${err}`, 'Theme import');
    }
  }

  private async exportTheme() {
    const theme = this.themeById(this.settingsStore.value.themeId);
    const path = await chooseFile({
      title: 'Save theme file',
      mode: 'save',
      fileName: `${theme.id}.json`,
      extension: 'json',
    });
    if (!path) return;
    try {
      await invoke('write_text_file', { path, contents: themeToJson(theme) });
      this.statusText.textContent = `Theme saved: ${path}`;
    } catch (err) {
      await showMessage(`Could not save the theme: ${err}`, 'Theme export');
    }
  }

  private async openThemesFolder() {
    try {
      const dir: string = await invoke('themes_path');
      await invoke('open_path_external', { path: dir });
    } catch (err) {
      await showMessage(`Could not open the theme folder: ${err}`, 'Themes');
    }
  }

  /** Sun or moon in the header: switch between soft light and dark. */
  /** True while the theme wave runs, so fast clicks do not stack waves. */
  private themeWaving = false;
  /** Parts of the open workbook that a save would drop, from `file_health`. */
  private fileHealth: FileHealth | null = null;
  /** Set once the user agreed to close, so the second close request goes through. */
  private closingAllowed = false;
  private closingClosePending = false;

  private toggleTheme() {
    if (this.themeWaving) return;
    const current = this.themeById(this.settingsStore.value.themeId);
    const next: 'light' | 'dark' = current.base === 'dark' ? 'light' : 'dark';
    const targetId = next === 'dark' ? THEME_ID_DARK : THEME_ID_LIGHT;
    const s = { ...this.settingsStore.value, theme: next, themeId: targetId };

    this.settingsStore.save(s);
    // A window without the toggle button has nothing to fade. Reduced motion is
    // handled in the stylesheet, which turns the transition off, so this path
    // stays the same for everyone.
    if (!document.getElementById('theme-toggle')) {
      this.applySettings(s);
      this.statusText.textContent = next === 'dark' ? 'Dark mode on' : 'Soft light mode on';
      return;
    }

    // The sheet does not change: light and dark both paint it the same pale
    // grey, so there is nothing to draw over the cells. What changes is the
    // chrome, so its colours fade from the old values to the new ones. One
    // class for 0.3 s, then the page is back to its normal speed.
    this.themeWaving = true;
    const button = document.getElementById('theme-toggle') as HTMLElement;
    button.classList.add('pressed');
    window.setTimeout(() => button.classList.remove('pressed'), 300);

    const root = document.documentElement;
    root.classList.add('theme-fade');

    // The next frame flips the colours, so the browser already has the
    // transition in place and fades them instead of jumping.
    window.setTimeout(() => {
      this.applySettings(s);
      this.statusText.textContent = next === 'dark' ? 'Dark mode on' : 'Soft light mode on';
    }, 16);

    window.setTimeout(() => {
      root.classList.remove('theme-fade');
      this.themeWaving = false;
    }, 340);
  }

  private applySettings(s: AppSettings) {
    this.viewport.defaultRowHeight = s.rowHeight;
    this.viewport.defaultColWidth = s.colWidth;
    this.viewport.defaultFontSize = s.fontSize;
    this.viewport.showGridLines = s.showGridLines;
    this.viewport.invalidateLayout();
    this.applyTheme(s.themeId || (s.theme === 'dark' ? THEME_ID_DARK : THEME_ID_LIGHT));
    const fb = document.querySelector<HTMLElement>('.formula-bar-container');
    if (fb) fb.style.display = s.showFormulaBar ? '' : 'none';
    this.updateUI();
  }

  private async loadSheetData(index: number) {
    try {
      this.statusText.textContent = 'Loading sheet...';
      const data: SheetDataBackend = await invoke('get_sheet_data', { sheetIdx: index });
      this.viewport.clearHiddenCols();
      this.sheetData = data;
      this.hiddenUser.clear();
      this.hiddenFilter = new Set(await invoke<number[]>('filter_hidden', { sheetIdx: index }));
      this.refreshHidden();
      this.resetConditional();
      this.activeSheetName = data.name || 'Sheet1';
      this.applySheetLayout(data);
      this.buildMediaIndex();
      this.viewport.scrollX = 0;
      this.viewport.scrollY = 0;
      this.statusText.textContent = 'Ready';
      this.updateUI();
      this.updateTitle();
    } catch (err) {
      this.statusText.textContent = `Error: ${err}`;
      logger.error(`Failed to load sheet ${index} :: ${JSON.stringify(err)}`, err);
    }
  }

  /** Apply per-sheet sizes and frozen panes, and grow the scroll limits. */
  private applySheetLayout(data: SheetDataBackend) {
    this.viewport.maxRow = Math.max(1000, data.max_row + 50);
    this.viewport.maxCol = Math.max(100, data.max_col + 10);
    this.viewport.setSizes(data.col_widths, data.row_heights);
    this.viewport.setFreezePanes(data.freeze_row ?? 0, data.freeze_col ?? 0);
    this.merges = (data.merged ?? []).map(
      (m) => [m[0], m[1], m[2], m[3]] as [number, number, number, number]
    );
    this.renderer.setMerges(this.merges);
  }

  /** Apply a backend patch. `reset` means the whole sheet must be replaced. */
  private applyUpdate(update: SheetUpdate) {
    if (update.reset || !this.sheetData) {
      const cells: Record<string, any> = {};
      for (const patch of update.cells) cells[`(${patch.row}, ${patch.col})`] = patch.cell;
      this.sheetData = {
        name: update.name,
        cells,
        row_heights: update.row_heights,
        col_widths: update.col_widths,
        max_row: update.max_row,
        max_col: update.max_col,
        freeze_row: update.freeze_row,
        freeze_col: update.freeze_col,
        merged: update.merged,
        row_breaks: update.row_breaks,
        color_rules: update.color_rules,
        validations: update.validations,
        comments: update.comments,
        filter_range: update.filter_range,
        filter_columns: update.filter_columns,
      };
    } else {
      const data = this.sheetData;
      const layoutChanged =
        data.max_row !== update.max_row ||
        data.max_col !== update.max_col ||
        (data.freeze_row ?? 0) !== update.freeze_row ||
        (data.freeze_col ?? 0) !== update.freeze_col ||
        JSON.stringify(data.merged ?? []) !== JSON.stringify(update.merged) ||
        JSON.stringify(data.row_heights) !== JSON.stringify(update.row_heights) ||
        JSON.stringify(data.col_widths) !== JSON.stringify(update.col_widths);
      for (const [row, col] of update.removed) delete data.cells[`(${row}, ${col})`];
      for (const patch of update.cells) data.cells[`(${patch.row}, ${patch.col})`] = patch.cell;
      data.name = update.name;
      data.max_row = update.max_row;
      data.max_col = update.max_col;
      data.row_heights = update.row_heights;
      data.col_widths = update.col_widths;
      data.freeze_row = update.freeze_row;
      data.freeze_col = update.freeze_col;
      data.merged = update.merged;
      data.row_breaks = update.row_breaks;
      data.color_rules = update.color_rules;
      data.validations = update.validations;
      data.comments = update.comments;
      data.filter_range = update.filter_range;
      data.filter_columns = update.filter_columns;
      this.hiddenFilter = new Set(update.hidden_rows);
      this.refreshHidden();
      // Most edits keep the layout, so skip the rebuild of the pixel caches.
      if (!layoutChanged) {
        this.resetConditional();
        this.renderer.render();
        return;
      }
    }
    this.activeSheetName = update.name || 'Sheet1';
    this.applySheetLayout(this.sheetData);
    if (update.reset || !this.sheetData) {
      this.hiddenFilter = new Set(update.hidden_rows);
      this.refreshHidden();
    }
    this.resetConditional();
    this.renderer.render();
  }

  /** Drop the cached rule colours and ask for them again for the cells on screen. */
  private resetConditional() {
    this.cfVersion++;
    this.cfRequest++;
    this.cfStyles.clear();
    this.cfKey = '';
    this.cfBusy = false;
    this.vVersion++;
    this.vKey = '';
    this.vMarks.clear();
    this.vNoteKey = '';
    this.vNote = null;
    this.renderer.showListArrow = false;
    this.hideValidationHint();
  }

  /** Ask Rust what the rules show on the cells on screen, once per view. */
  private ensureConditionalStyles(range: { firstRow: number; lastRow: number; firstCol: number; lastCol: number }) {
    const key = `${this.cfVersion}:${range.firstRow}:${range.lastRow}:${range.firstCol}:${range.lastCol}`;
    if (key === this.cfKey || this.cfBusy) return;
    this.cfKey = key;
    this.cfBusy = true;
    const request = ++this.cfRequest;
    const version = this.cfVersion;
    const sheetIdx = this.activeSheetIndex;
    // Leave the render frame before the call, so scrolling stays smooth.
    window.setTimeout(() => {
      void invoke<ConditionalStyleData[]>('conditional_styles', { sheetIdx, ...range })
        .then((list) => {
          if (request !== this.cfRequest) return;
          this.cfBusy = false;
          if (version !== this.cfVersion || sheetIdx !== this.activeSheetIndex) {
            this.cfKey = '';
            return;
          }
          this.cfStyles.clear();
          for (const style of list) this.cfStyles.set(`${style.row},${style.col}`, style);
          this.renderer.render();
        })
        .catch(() => {
          if (request !== this.cfRequest) return;
          this.cfBusy = false;
          this.cfKey = '';
        });
    }, 0);
  }

  /** Ask Rust which cells on screen break an input check, once per view. */
  private ensureValidationMarks(range: { firstRow: number; lastRow: number; firstCol: number; lastCol: number }) {
    const key = `${this.vVersion}:${range.firstRow}:${range.lastRow}:${range.firstCol}:${range.lastCol}`;
    if (key === this.vKey) return;
    this.vKey = key;
    const version = this.vVersion;
    void invoke<[number, number][]>('validation_marks', {
      sheetIdx: this.activeSheetIndex,
      ...range,
    })
      .then((list) => {
        if (version !== this.vVersion) return;
        this.vMarks = new Set(list.map(([row, col]) => `${row},${col}`));
        this.renderer.render();
      })
      .catch(() => {
        if (version === this.vVersion) this.vKey = '';
      });
  }

  /** Ask Rust for the list arrow and the messages of the active cell. */
  private refreshValidationNote() {
    if (!this.sheetData) return;
    const row = this.selection.activeRow;
    const col = this.selection.activeCol;
    const key = `${this.activeSheetIndex}:${row}:${col}`;
    if (key === this.vNoteKey) return;
    this.vNoteKey = key;
    this.vNote = null;
    this.renderer.showListArrow = false;
    this.hideValidationHint();
    const seq = ++this.vNoteSeq;
    void invoke<ValidationNote>('validation_info', { sheetIdx: this.activeSheetIndex, row, col })
      .then((note) => {
        if (seq !== this.vNoteSeq || key !== this.vNoteKey) return;
        this.vNote = note;
        this.renderer.showListArrow = !!note.has_list;
        this.showValidationHint(note);
        this.renderer.render();
      })
      .catch(() => undefined);
  }

  /** The input hint for the active cell, near the cell like Excel's note. */
  private showValidationHint(note: ValidationNote) {
    if (!note.show_input || (!note.prompt && !note.prompt_title)) {
      this.hideValidationHint();
      return;
    }
    if (!this.validationHint) {
      const el = document.createElement('div');
      el.className = 'dv-hint';
      document.body.appendChild(el);
      this.validationHint = el;
    }
    const el = this.validationHint;
    el.textContent = [note.prompt_title, note.prompt].filter(Boolean).join('\n');
    el.hidden = false;
    const box = this.canvas.getBoundingClientRect();
    const cell = this.viewport.getCellRect(this.selection.activeRow, this.selection.activeCol);
    const left = Math.min(window.innerWidth - 260, Math.max(8, box.left + cell.x));
    let top = box.top + cell.y + cell.height + 6;
    if (top + 70 > window.innerHeight) top = Math.max(8, box.top + cell.y - 66);
    el.style.left = `${left}px`;
    el.style.top = `${top}px`;
  }

  private hideValidationHint() {
    if (this.validationHint) this.validationHint.hidden = true;
  }

  /** After an edit: a broken value gets the rule's error alert as a toast. */
  private async warnIfBroken(row: number, col: number) {
    try {
      const note = await invoke<ValidationNote>('validation_info', { sheetIdx: this.activeSheetIndex, row, col });
      if (!note.broken || !note.show_error) return;
      const who =
        note.error_title ||
        (note.error_style === 'warning' ? 'Warning' : note.error_style === 'information' ? 'Note' : 'Not allowed');
      this.statusText.textContent = `${who}: ${note.error}`;
    } catch {
      // The red mark already shows on the cell.
    }
  }

  /** The list dropdown for the active cell, under its arrow. */
  private async openValidationList() {
    const row = this.selection.activeRow;
    const col = this.selection.activeCol;
    try {
      const options = await invoke<string[]>('validation_list', { sheetIdx: this.activeSheetIndex, row, col });
      if (!options.length) {
        this.statusText.textContent = 'This list has no items yet';
        return;
      }
      const rect = this.viewport.getCellRect(row, col);
      const box = this.canvas.getBoundingClientRect();
      const current = this.getCellData(row, col)?.raw_value ?? '';
      openValidationList({
        left: box.left + rect.x,
        top: box.top + rect.y + rect.height + 2,
        options,
        current,
        onPick: (value) => {
          void this.commitCellValue(row, col, value);
        },
      });
    } catch (err) {
      logger.error('Could not read the list', err);
    }
  }

  /** Data > Input checks: list, add, edit and remove the rules of this sheet. */
  private openValidationDialog() {
    const rules = (this.sheetData?.validations ?? []).map((rule) => ({ ...rule }));
    const r = this.getRange();
    const col = (c: number) => this.selection.indexToCol(c);
    const start = `${col(r.minCol)}${r.minRow}`;
    const end = `${col(r.maxCol)}${r.maxRow}`;
    const selection = start === end ? start : `${start}:${end}`;
    openValidationDialog({
      title: `Input checks — ${this.activeSheetName}`,
      rules,
      selection,
      onApply: async (next) => {
        const update: SheetUpdate = await invoke('set_validations', {
          sheetIdx: this.activeSheetIndex,
          validations: next,
        });
        this.applyUpdate(update);
        this.markDirty();
        this.updateUI();
        const count = next.length;
        this.statusText.textContent =
          count === 0 ? 'Input checks cleared' : `Saved ${count} input check${count === 1 ? '' : 's'}`;
      },
    });
  }

  /** Insert > Comment: add, change or remove the note on the active cell. */
  private openCommentDialog() {
    const dlg = document.getElementById('comment-dialog') as HTMLElement;
    const box = document.getElementById('comment-text') as HTMLTextAreaElement;
    const row = this.selection.activeRow;
    const col = this.selection.activeCol;
    const existing = (this.sheetData?.comments ?? []).find((c) => c.row === row && c.col === col);
    (document.getElementById('comment-cell') as HTMLElement).textContent = `${this.selection.indexToCol(col)}${row}`;
    box.value = existing?.text ?? '';
    dlg.hidden = false;
    box.focus();
    box.select();
    const finish = () => {
      dlg.hidden = true;
    };
    const apply = async (text: string) => {
      finish();
      try {
        const update: SheetUpdate = await invoke('set_comment', { sheetIdx: this.activeSheetIndex, row, col, text });
        this.applyUpdate(update);
        this.markDirty();
        this.updateUI();
        this.statusText.textContent = text.trim() ? 'Comment saved' : 'Comment removed';
      } catch (err) {
        logger.error('Could not save the comment', err);
        this.statusText.textContent = String(err);
      }
    };
    (document.getElementById('comment-save') as HTMLButtonElement).onclick = () => void apply(box.value);
    (document.getElementById('comment-delete') as HTMLButtonElement).onclick = () => void apply('');
    (document.getElementById('comment-cancel') as HTMLButtonElement).onclick = finish;
    dlg.onmousedown = (e) => {
      if (e.target === dlg) finish();
    };
    dlg.onkeydown = (e) => {
      e.stopPropagation();
      if (e.key === 'Escape') {
        e.preventDefault();
        finish();
      } else if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') {
        e.preventDefault();
        void apply(box.value);
      }
    };
  }

  /** Format > Colour rules: list, add, edit and remove the rules of this sheet. */
  private openColorRules() {
    const rules = (this.sheetData?.color_rules ?? []).map((rule) => ({ ...rule }));
    const r = this.getRange();
    const col = (c: number) => this.selection.indexToCol(c);
    const start = `${col(r.minCol)}${r.minRow}`;
    const end = `${col(r.maxCol)}${r.maxRow}`;
    const selection = start === end ? start : `${start}:${end}`;
    openColorRulesDialog({
      title: `Colour rules — ${this.activeSheetName}`,
      rules,
      selection,
      onApply: async (next) => {
        const update: SheetUpdate = await invoke('set_color_rules', {
          sheetIdx: this.activeSheetIndex,
          rules: next,
        });
        this.applyUpdate(update);
        this.markDirty();
        this.updateUI();
        const count = next.length;
        this.statusText.textContent = count === 0 ? 'Colour rules cleared' : `Saved ${count} colour rule${count === 1 ? '' : 's'}`;
      },
    });
  }

  /** Replace this sheet's manual page breaks. Rows are 1-based. */
  private async setPageBreaks(rows: number[]) {
    try {
      const update: SheetUpdate = await invoke('set_page_breaks', {
        sheetIdx: this.activeSheetIndex,
        rows,
      });
      this.applyUpdate(update);
      this.markDirty();
      this.renderer.render();
    } catch (err) {
      logger.error('Could not set the page breaks', err);
    }
  }

  /** A break above the active row; run it again to remove that break. */
  private togglePageBreakAtActiveRow() {
    const row = this.selection.activeRow;
    if (row < 2) return;
    const current = this.sheetData?.row_breaks ?? [];
    const next = current.includes(row) ? current.filter((r) => r !== row) : [...current, row];
    void this.setPageBreaks(next);
  }

  /** Merged cells select as one block, so clicks always land on the anchor. */
  private anchorOf(row: number, col: number): { row: number; col: number } {
    for (const [r1, c1, r2, c2] of this.merges) {
      if (row >= r1 && row <= r2 && col >= c1 && col <= c2) return { row: r1, col: c1 };
    }
    return { row, col };
  }

  /** Insert/delete rows and columns, and merge/unmerge, in one call each. */
  private async structural(
    action: 'insert-row' | 'delete-row' | 'insert-col' | 'delete-col' | 'merge' | 'unmerge'
  ) {
    const r = this.getRange();
    const rows = r.maxRow - r.minRow + 1;
    const cols = r.maxCol - r.minCol + 1;
    const sheetIdx = this.activeSheetIndex;
    try {
      let update: SheetUpdate;
      switch (action) {
        case 'insert-row':
          update = await invoke('insert_rows', { sheetIdx, at: r.minRow, count: rows });
          this.shiftHidden(true, r.minRow, rows, true);
          break;
        case 'delete-row':
          update = await invoke('delete_rows', { sheetIdx, at: r.minRow, count: rows });
          this.shiftHidden(true, r.minRow, rows, false);
          break;
        case 'insert-col':
          update = await invoke('insert_cols', { sheetIdx, at: r.minCol, count: cols });
          this.shiftHidden(false, r.minCol, cols, true);
          break;
        case 'delete-col':
          update = await invoke('delete_cols', { sheetIdx, at: r.minCol, count: cols });
          this.shiftHidden(false, r.minCol, cols, false);
          break;
        case 'merge':
          update = await invoke('merge_cells', {
            sheetIdx,
            r1: r.minRow,
            c1: r.minCol,
            r2: r.maxRow,
            c2: r.maxCol,
          });
          break;
        default:
          update = await invoke('unmerge_cells', {
            sheetIdx,
            row: this.selection.activeRow,
            col: this.selection.activeCol,
          });
      }
      this.applyUpdate(update);
      this.markDirty();
      this.updateUI();
      this.statusText.textContent = 'Sheet updated';
    } catch (err) {
      logger.error(`Could not ${action}`, err);
      this.statusText.textContent = String(err);
    }
  }

  /** Ctrl+D / Ctrl+R: copy the first row or column over the rest of the range. */
  private async fillFromSelection(direction: 'down' | 'right') {
    const r = this.getRange();
    const edits: Array<{ row: number; col: number; raw_value?: string; format?: Record<string, unknown> }> = [];
    if (direction === 'down') {
      if (r.maxRow <= r.minRow) return;
      for (let col = r.minCol; col <= r.maxCol; col++) {
        const base = this.getCellData(r.minRow, col);
        const raw = base?.raw_value ?? '';
        for (let row = r.minRow + 1; row <= r.maxRow; row++) {
          const k = row - r.minRow;
          edits.push({
            row,
            col,
            raw_value: raw.startsWith('=') ? shiftFormula(raw, k, 0) : raw,
            format: base ? { ...(base.format as Record<string, unknown>) } : undefined,
          });
        }
      }
    } else {
      if (r.maxCol <= r.minCol) return;
      for (let row = r.minRow; row <= r.maxRow; row++) {
        const base = this.getCellData(row, r.minCol);
        const raw = base?.raw_value ?? '';
        for (let col = r.minCol + 1; col <= r.maxCol; col++) {
          const k = col - r.minCol;
          edits.push({
            row,
            col,
            raw_value: raw.startsWith('=') ? shiftFormula(raw, 0, k) : raw,
            format: base ? { ...(base.format as Record<string, unknown>) } : undefined,
          });
        }
      }
    }
    await this.editCells(edits);
  }

  // ---- Data tools: sort, duplicate rows, text to columns ----

  private isNumericText(raw: string): boolean {
    const text = raw.trim();
    return text !== '' && !Number.isNaN(Number(text));
  }

  /** A first row counts as a header when it is text and the rows below are numbers. */
  private looksLikeHeader(r: { minRow: number; maxRow: number; minCol: number; maxCol: number }): boolean {
    if (r.maxRow <= r.minRow) return false;
    let headerCells = 0;
    let numbersBelow = 0;
    for (let col = r.minCol; col <= r.maxCol; col++) {
      const first = (this.getCellData(r.minRow, col)?.raw_value ?? '').trim();
      if (first === '') continue;
      if (first.startsWith('=') || this.isNumericText(first)) return false;
      headerCells++;
      for (let row = r.minRow + 1; row <= Math.min(r.maxRow, r.minRow + 5); row++) {
        if (this.isNumericText(this.getCellData(row, col)?.raw_value ?? '')) {
          numbersBelow++;
          break;
        }
      }
    }
    return headerCells > 0 && numbersBelow > 0;
  }

  /** Sort A to Z or Z to A by the active column; Rust does the order. */
  private async sortSelection(descending: boolean) {
    const r = this.getRange();
    if (r.maxRow <= r.minRow) {
      this.statusText.textContent = 'Select two or more rows first';
      return;
    }
    const header = this.looksLikeHeader(r);
    if (header && r.minRow + 1 >= r.maxRow) {
      this.statusText.textContent = 'Nothing to sort below the header';
      return;
    }
    const keyCol = Math.min(Math.max(this.selection.activeCol, r.minCol), r.maxCol);
    try {
      const update: SheetUpdate = await invoke('sort_range', {
        sheetIdx: this.activeSheetIndex,
        firstRow: r.minRow,
        lastRow: r.maxRow,
        firstCol: r.minCol,
        lastCol: r.maxCol,
        header,
        keys: [{ col: keyCol - r.minCol, order: descending ? 'desc' : 'asc', color: '', list: [] }],
      });
      this.applyUpdate(update);
      this.markDirty();
      this.updateUI();
      this.statusText.textContent = `Sorted by column ${this.selection.indexToCol(keyCol)}${header ? ' (header kept)' : ''}`;
    } catch (err) {
      this.statusText.textContent = String(err);
    }
  }

  private async removeDuplicates() {
    const r = this.getRange();
    if (r.maxRow <= r.minRow) {
      this.statusText.textContent = 'Select two or more rows first';
      return;
    }
    const header = this.looksLikeHeader(r);
    const startRow = header ? r.minRow + 1 : r.minRow;

    const seen = new Set<string>();
    const kept: number[] = [];
    let removed = 0;
    for (let row = startRow; row <= r.maxRow; row++) {
      const parts: string[] = [];
      for (let col = r.minCol; col <= r.maxCol; col++) {
        const cell = this.getCellData(row, col);
        parts.push(cell ? formatCellText(cell) : '');
      }
      const key = parts.join('\u0001');
      if (seen.has(key)) {
        removed++;
        continue;
      }
      seen.add(key);
      kept.push(row);
    }

    if (removed === 0) {
      this.statusText.textContent = 'No duplicate rows found';
      return;
    }

    const totalRows = r.maxRow - startRow + 1;
    const sources: Array<number | null> = Array.from({ length: totalRows }, (_, i) => kept[i] ?? null);
    const moved = await this.reorderRows(startRow, r.maxRow, r.minCol, r.maxCol, sources);
    if (!moved) return;
    this.statusText.textContent = `Removed ${removed} duplicate row${removed === 1 ? '' : 's'}`;
  }

  /** Parse "A1:C10" back to 1-based corners, or null. */
  private parseRangeText(text: string): { r1: number; c1: number; r2: number; c2: number } | null {
    const m = /^([A-Za-z]+)(\d+):([A-Za-z]+)(\d+)$/.exec(text.trim());
    if (!m) return null;
    const col = (letters: string) => {
      let n = 0;
      for (const ch of letters.toUpperCase()) n = n * 26 + ch.charCodeAt(0) - 64;
      return n;
    };
    const r1 = Number(m[2]);
    const c1 = col(m[1]);
    const r2 = Number(m[4]);
    const c2 = col(m[3]);
    return { r1: Math.min(r1, r2), c1: Math.min(c1, c2), r2: Math.max(r1, r2), c2: Math.max(c1, c2) };
  }

  /** 0 = no filter arrow, 1 = arrow with no rule, 2 = arrow with a rule. */
  private filterStateFor(col: number): 0 | 1 | 2 {
    const rect = this.parseRangeText(this.sheetData?.filter_range ?? '');
    if (!rect || col < rect.c1 || col > rect.c2) return 0;
    return (this.sheetData?.filter_columns ?? []).some((rule) => rule.col === col - rect.c1) ? 2 : 1;
  }

  /** Keep hand-hidden rows and columns on the same data after insert or delete. */
  private shiftHidden(rows: boolean, at: number, count: number, insert: boolean) {
    const src = rows ? this.hiddenUser : this.viewport.hiddenCols;
    const out = new Set<number>();
    for (const n of src) {
      if (!insert && n >= at && n < at + count) continue;
      out.add(insert ? (n >= at ? n + count : n) : (n >= at + count ? n - count : n));
    }
    if (rows) this.hiddenUser = out;
    else this.viewport.setHiddenCols(out);
  }

  /** Hide rows of the filter and rows hidden by hand together. */
  private refreshHidden() {
    const all = new Set(this.hiddenUser);
    for (const row of this.hiddenFilter) all.add(row);
    this.viewport.setHiddenRows(all);
    this.clampScroll();
  }

  /** Data > Filter: put filter arrows on the header row of the data block. */
  private async startFilter() {
    const rect = this.parseRangeText(this.sheetData?.filter_range ?? '');
    const activeRow = this.selection.activeRow;
    const activeCol = this.selection.activeCol;
    if (rect) {
      if (activeRow === rect.r1 && activeCol >= rect.c1 && activeCol <= rect.c2) {
        await this.openFilterPopupAt(activeCol);
      } else {
        this.statusText.textContent = 'This sheet has a filter: click an arrow on its header row';
      }
      return;
    }
    const r = this.getRange();
    const rowHas = (row: number) => {
      for (let c = r.minCol; c <= r.maxCol; c++) if ((this.getCellData(row, c)?.raw_value ?? '') !== '') return true;
      return false;
    };
    const colHas = (col: number) => {
      for (let row = r.minRow; row <= r.maxRow; row++) if ((this.getCellData(row, col)?.raw_value ?? '') !== '') return true;
      return false;
    };
    while (r.maxRow < this.viewport.maxRow && rowHas(r.maxRow + 1)) r.maxRow++;
    while (r.maxCol < this.viewport.maxCol && colHas(r.maxCol + 1)) r.maxCol++;
    while (r.minRow > 1 && rowHas(r.minRow - 1)) r.minRow--;
    while (r.minCol > 1 && colHas(r.minCol - 1)) r.minCol--;
    if (r.maxRow <= r.minRow) {
      this.statusText.textContent = 'Put the cursor in the table first';
      return;
    }
    const range = `${this.selection.indexToCol(r.minCol)}${r.minRow}:${this.selection.indexToCol(r.maxCol)}${r.maxRow}`;
    try {
      const update: SheetUpdate = await invoke('set_filter', { sheetIdx: this.activeSheetIndex, range, columns: [] });
      this.applyUpdate(update);
      this.markDirty();
      this.updateUI();
      this.statusText.textContent = 'Filter ready: click the arrow on a column header';
    } catch (err) {
      this.statusText.textContent = String(err);
    }
  }

  /** Open the filter popup under the arrow of one column. */
  private async openFilterPopupAt(col: number) {
    const rect = this.parseRangeText(this.sheetData?.filter_range ?? '');
    if (!rect || col < rect.c1 || col > rect.c2) return;
    const colId = col - rect.c1;
    let values: string[] = [];
    try {
      values = await invoke<string[]>('filter_values', { sheetIdx: this.activeSheetIndex, col });
    } catch (err) {
      logger.error('Could not read the filter values', err);
      return;
    }
    const rule = (this.sheetData?.filter_columns ?? []).find((r) => r.col === colId) ?? null;
    const right = this.viewport.getColLeft(col) + this.viewport.colWidth(col);
    openFilterPopup({
      title: `Filter — column ${this.selection.indexToCol(col)}`,
      colId,
      left: right - 230,
      top: this.viewport.colHeaderHeight + 4,
      values,
      rule: rule ? { ...rule } : null,
      onApply: async (next) => {
        const columns = (this.sheetData?.filter_columns ?? []).filter((r) => r.col !== colId);
        if (next) columns.push(next);
        const update: SheetUpdate = await invoke('set_filter', {
          sheetIdx: this.activeSheetIndex,
          range: this.sheetData?.filter_range ?? '',
          columns,
        });
        this.applyUpdate(update);
        this.markDirty();
        this.updateUI();
        const hidden = update.hidden_rows.length;
        this.statusText.textContent = hidden === 0 ? 'Filter: all rows shown' : `Filter: ${hidden} row${hidden === 1 ? '' : 's'} hidden (Data > Clear Filter)`;
      },
    });
  }

  private async clearFilter() {
    if (!this.parseRangeText(this.sheetData?.filter_range ?? '')) {
      this.statusText.textContent = 'No filter on this sheet';
      return;
    }
    const had = (this.sheetData?.filter_columns ?? []).length > 0;
    try {
      const update: SheetUpdate = await invoke('clear_filter', { sheetIdx: this.activeSheetIndex });
      this.applyUpdate(update);
      if (had) this.markDirty();
      this.updateUI();
      this.statusText.textContent = 'Filter cleared';
    } catch (err) {
      this.statusText.textContent = String(err);
    }
  }

  /** Data > Sort…: several keys, each with a direction, colour or custom list. */
  private openSortDialog() {
    const r = this.getRange();
    if (r.maxRow <= r.minRow) {
      this.statusText.textContent = 'Select two or more rows first';
      return;
    }
    const header = this.looksLikeHeader(r);
    const active = Math.min(Math.max(this.selection.activeCol, r.minCol), r.maxCol);
    const columns = [];
    for (let c = r.minCol; c <= r.maxCol; c++) {
      const name = header ? this.getCellData(r.minRow, c)?.raw_value ?? '' : '';
      columns.push({ label: name.trim() || this.selection.indexToCol(c), offset: c - r.minCol });
    }
    openSortDialog({
      columns,
      initialCol: active - r.minCol,
      header,
      onApply: async (keys, withHeader) => {
        const update: SheetUpdate = await invoke('sort_range', {
          sheetIdx: this.activeSheetIndex,
          firstRow: r.minRow,
          lastRow: r.maxRow,
          firstCol: r.minCol,
          lastCol: r.maxCol,
          header: withHeader,
          keys,
        });
        this.applyUpdate(update);
        this.markDirty();
        this.updateUI();
        const count = r.maxRow - r.minRow + (withHeader ? 0 : 1);
        this.statusText.textContent = `Sorted ${count} rows by ${keys.length} key${keys.length === 1 ? '' : 's'}`;
      },
    });
  }

  /** Hide the selected rows. It is a view setting, so it is not saved in the file. */
  private hideSelectedRows() {
    const r = this.getRange();
    const total = r.maxRow - r.minRow + 1;
    if (total >= this.viewport.maxRow) {
      this.statusText.textContent = 'Cannot hide every row';
      return;
    }
    for (let row = r.minRow; row <= r.maxRow; row++) this.hiddenUser.add(row);
    this.refreshHidden();
    this.updateUI();
    this.statusText.textContent = `Hid ${total} row${total === 1 ? '' : 's'} (Sheet > Unhide Rows brings them back)`;
  }

  /** Hide the selected columns. A view setting, so it is not saved in the file. */
  private hideSelectedCols() {
    const r = this.getRange();
    const total = r.maxCol - r.minCol + 1;
    if (total >= this.viewport.maxCol) {
      this.statusText.textContent = 'Cannot hide every column';
      return;
    }
    const hidden = new Set(this.viewport.hiddenCols);
    for (let col = r.minCol; col <= r.maxCol; col++) hidden.add(col);
    this.viewport.setHiddenCols(hidden);
    this.clampScroll();
    this.updateUI();
    this.statusText.textContent = `Hid ${total} column${total === 1 ? '' : 's'} (Sheet > Unhide Columns brings them back)`;
  }

  /** Unhide the rows or columns hidden by hand that sit in the selection. */
  private unhideSelected(cols: boolean) {
    const r = this.getRange();
    let shown = 0;
    if (cols) {
      const hidden = new Set(this.viewport.hiddenCols);
      for (let col = r.minCol; col <= r.maxCol; col++) if (hidden.delete(col)) shown++;
      if (shown > 0) {
        this.viewport.setHiddenCols(hidden);
        this.clampScroll();
      }
    } else {
      for (const row of this.hiddenUser) {
        if (row >= r.minRow && row <= r.maxRow && this.hiddenUser.delete(row)) shown++;
      }
      if (shown > 0) this.refreshHidden();
    }
    this.updateUI();
    const what = cols ? 'column' : 'row';
    this.statusText.textContent = shown
      ? `Showed ${shown} ${what}${shown === 1 ? '' : 's'}`
      : `No hidden ${what}s in the selection`;
  }

  private showAllHidden() {
    this.hiddenUser.clear();
    this.viewport.clearHiddenCols();
    this.refreshHidden();
    this.updateUI();
    this.statusText.textContent = 'All hidden rows and columns are shown';
  }

  private clampScroll() {
    const width = this.canvas.clientWidth;
    const height = this.canvas.clientHeight;
    this.viewport.scrollX = Math.min(Math.max(0, this.viewport.scrollX), this.viewport.maxScrollXFor(width));
    this.viewport.scrollY = Math.min(Math.max(0, this.viewport.scrollY), this.viewport.maxScrollYFor(height));
  }

  private async textToColumns(delimiter: string) {
    const r = this.getRange();
    const pending: Array<{ row: number; col: number; parts: string[] }> = [];
    let widest = 1;
    for (let row = r.minRow; row <= r.maxRow; row++) {
      for (let col = r.minCol; col <= r.maxCol; col++) {
        const raw = this.getCellData(row, col)?.raw_value ?? '';
        if (raw === '' || raw.startsWith('=')) continue;
        const parts = raw.split(delimiter).map((part) => part.trim());
        if (parts.length < 2) continue;
        widest = Math.max(widest, parts.length);
        pending.push({ row, col, parts });
      }
    }
    if (pending.length === 0) {
      this.statusText.textContent = 'No text with that delimiter in the selection';
      return;
    }

    // Work out every write first, so one split cannot overwrite another.
    const writes = new Map<string, string>();
    for (const item of pending) {
      item.parts.forEach((part, index) => {
        writes.set(`${item.row},${item.col + index}`, part);
      });
    }
    const edits = Array.from(writes.entries()).map(([key, raw]) => {
      const [row, col] = key.split(',').map(Number);
      return { row, col, raw_value: raw };
    });
    await this.editCells(edits);
    this.statusText.textContent = `Split ${pending.length} cell${pending.length === 1 ? '' : 's'} into up to ${widest} columns`;
  }

  private renderSheetTabs(sheetNames: string[], activeIdx: number) {
    this.sheetTabsContainer.innerHTML = '';
    let dragFrom: number | null = null;
    sheetNames.forEach((name, idx) => {
      const tab = document.createElement('div');
      tab.className = `sheet-tab ${idx === activeIdx ? 'active' : ''}`;
      tab.textContent = name;
      tab.title = 'Double-click to rename, right-click to delete';
      tab.draggable = true;

      tab.addEventListener('dragstart', (e) => {
        dragFrom = idx;
        e.dataTransfer?.setData('text/plain', String(idx));
      });
      tab.addEventListener('dragover', (e) => e.preventDefault());
      tab.addEventListener('drop', async (e) => {
        e.preventDefault();
        const from = dragFrom ?? Number(e.dataTransfer?.getData('text/plain'));
        if (Number.isNaN(from) || from === idx) return;
        try {
          const summary: WorkbookSummary = await invoke('move_sheet', { from, to: idx });
          this.activeSheetIndex = summary.active_sheet;
          this.markDirty();
          this.renderSheetTabs(summary.sheet_names, summary.active_sheet);
        } catch (err) {
          logger.error('Could not move sheet', err);
        }
      });

      tab.addEventListener('click', async () => {
        if (idx !== this.activeSheetIndex) {
          try {
            await invoke('switch_active_sheet', { sheetIdx: idx });
            this.activeSheetIndex = idx;
            this.renderSheetTabs(sheetNames, idx);
            await this.loadSheetData(idx);
          } catch (err) {
            logger.error('Could not switch sheet', err);
            this.statusText.textContent = String(err);
          }
        }
      });

      tab.addEventListener('dblclick', () => this.startTabRename(tab, idx, name));

      tab.addEventListener('contextmenu', async (e) => {
        e.preventDefault();
        if (!(await confirmDialog(`Delete sheet "${name}"?`, { ok: 'Delete' }))) return;
        try {
          const summary: WorkbookSummary = await invoke('delete_sheet', { sheetIdx: idx });
          this.activeSheetIndex = summary.active_sheet;
          this.currentFilePath = summary.file_path;
          this.markDirty();
          this.renderSheetTabs(summary.sheet_names, summary.active_sheet);
          await this.loadSheetData(summary.active_sheet);
        } catch (err) {
          logger.error('Could not delete sheet', err);
          this.statusText.textContent = String(err);
        }
      });

      this.sheetTabsContainer.appendChild(tab);
    });

    const addBtn = document.createElement('button');
    addBtn.className = 'add-sheet-btn';
    addBtn.id = 'btn-add-sheet';
    addBtn.textContent = '+';
    addBtn.title = 'Add a sheet';
    addBtn.addEventListener('click', async () => {
      try {
        const summary: WorkbookSummary = await invoke('create_new_sheet', { name: '' });
        this.activeSheetIndex = summary.active_sheet;
        this.markDirty();
        this.renderSheetTabs(summary.sheet_names, summary.active_sheet);
        await this.loadSheetData(summary.active_sheet);
      } catch (err) {
        logger.error('Could not add a sheet', err);
        this.statusText.textContent = String(err);
      }
    });
    this.sheetTabsContainer.appendChild(addBtn);

    // Debug tab: open the logger shell and save the log to a file.
    const debugTab = document.createElement('div');
    debugTab.className = 'sheet-tab debug-tab';
    debugTab.textContent = 'Debug';
    debugTab.title = 'Open the debug logger shell (Ctrl+`)';
    debugTab.addEventListener('click', async () => {
      const shell = (await import('./core/DebugShell')).DebugShell.get();
      shell?.open();
      if (shell) {
        const path = await shell.saveToFile();
        if (path) {
          logger.success(`Debug log saved: ${path}`);
          this.statusText.textContent = `Log: ${path}`;
        } else {
          logger.warn('Could not save debug log file');
        }
      }
    });
    this.sheetTabsContainer.appendChild(debugTab);
  }

  private startTabRename(tab: HTMLElement, idx: number, name: string) {
    if (tab.querySelector('input')) return;
    const input = document.createElement('input');
    input.className = 'tab-rename';
    input.value = name;
    tab.textContent = '';
    tab.appendChild(input);
    input.focus();
    input.select();

    let done = false;
    const finish = async (commit: boolean) => {
      if (done) return;
      done = true;
      const next = input.value.trim();
      if (!commit || !next || next === name) {
        await this.loadWorkbookInfo();
        return;
      }
      try {
        const summary: WorkbookSummary = await invoke('rename_sheet', { sheetIdx: idx, name: next });
        this.markDirty();
        this.renderSheetTabs(summary.sheet_names, this.activeSheetIndex);
        // Formulas on this sheet may now use the new name; reload their text.
        const update: SheetUpdate = await invoke('switch_active_sheet', { sheetIdx: this.activeSheetIndex });
        this.applyUpdate(update);
        this.updateUI();
        this.renderer.render();
      } catch (err) {
        logger.error('Could not rename sheet', err);
        this.statusText.textContent = String(err);
        await this.loadWorkbookInfo();
      }
    };

    input.addEventListener('click', (e) => e.stopPropagation());
    input.addEventListener('dblclick', (e) => e.stopPropagation());
    input.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') {
        e.preventDefault();
        void finish(true);
      } else if (e.key === 'Escape') {
        e.preventDefault();
        void finish(false);
      }
    });
    input.addEventListener('blur', () => void finish(true));
  }

  private updateUI() {
    this.resizeCanvas();
    const addr = this.selection.getActiveCellAddress();
    this.activeCellIndicator.textContent = addr;
    this.statusSelection.textContent = `Cell: ${addr}`;

    const cell = this.getCellData(this.selection.activeRow, this.selection.activeCol);
    this.formulaBarRow = this.selection.activeRow;
    this.formulaBarCol = this.selection.activeCol;
    this.formulaInput.value = cell ? this.formulaBarText(cell) : '';

    this.updateStats();
    this.refreshValidationNote();
    this.renderer.render();
    this.syncToolbar();
  }

  private updateStats() {
    if (!this.statusStats) return;
    const cells = this.getCellsInRange(20000);
    let count = 0;
    let numericCount = 0;
    let sum = 0;
    for (const { row, col } of cells) {
      const cell = this.getCellData(row, col);
      if (!cell || cell.raw_value === '') continue;
      count++;
      const ev = cell.evaluated_value;
      if (ev && typeof ev === 'object' && 'Number' in ev) {
        numericCount++;
        sum += ev.Number;
      }
    }
    if (numericCount > 0) {
      this.statusStats.textContent = `Sum: ${formatStat(sum)}  Avg: ${formatStat(sum / numericCount)}  Count: ${count}`;
    } else if (count > 0) {
      this.statusStats.textContent = `Count: ${count}`;
    } else {
      this.statusStats.textContent = '';
    }
  }

  private resizeCanvas() {
    const container = document.getElementById('grid-container');
    if (container) {
      this.renderer.resize(container.clientWidth, container.clientHeight);
    }
  }

  /**
   * Zoom the sheet between 50% and 200%. When given a point, the cell under it
   * stays under it, so Ctrl+wheel zooms where the pointer is.
   */
  private setZoom(target: number, anchor?: { x: number; y: number }) {
    const vp = this.viewport;
    const hit = anchor ? vp.getCellAtPixel(anchor.x, anchor.y) : null;
    const before = hit ? vp.getCellRect(hit.row, hit.col) : null;
    vp.setZoom(target);

    if (hit && before && anchor && before.width > 0 && before.height > 0) {
      const fx = (anchor.x - before.x) / before.width;
      const fy = (anchor.y - before.y) / before.height;
      const after = vp.getCellRect(hit.row, hit.col);
      vp.scrollX += after.x + fx * after.width - anchor.x;
      vp.scrollY += after.y + fy * after.height - anchor.y;
    }

    const maxX = vp.maxScrollXFor(this.canvas.clientWidth);
    const maxY = vp.maxScrollYFor(this.canvas.clientHeight);
    vp.scrollX = Math.max(0, Math.min(maxX, vp.scrollX));
    vp.scrollY = Math.max(0, Math.min(maxY, vp.scrollY));

    this.editor.updatePosition(vp);
    this.renderer.render();
    this.updateZoomLabel();
    try {
      localStorage.setItem('ledger.zoom', String(vp.zoom));
    } catch {
      // No storage, so zoom lasts for this run only.
    }
  }

  private updateZoomLabel() {
    if (this.zoomLabel) this.zoomLabel.textContent = `${Math.round(this.viewport.zoom * 100)}%`;
  }

  /** If hovering a header boundary, return the resize target for that column/row. */
  private getResizeTarget(px: number, py: number): { kind: 'col' | 'row'; index: number } | null {
    // Column header boundary (top strip)
    if (py >= 0 && py <= this.viewport.colHeaderHeight) {
      const range = this.viewport.getVisibleRange(this.canvas.clientWidth, this.canvas.clientHeight);
      const cols = this.visibleCols(range);
      for (const c of cols) {
        const right = this.viewport.getColLeft(c) + this.viewport.colWidth(c);
        if (Math.abs(px - right) <= 4) {
          return { kind: 'col', index: c };
        }
      }
      return null;
    }
    // Row header boundary (left strip)
    if (px >= 0 && px <= this.viewport.rowHeaderWidth) {
      const range = this.viewport.getVisibleRange(this.canvas.clientWidth, this.canvas.clientHeight);
      const rows = this.visibleRows(range);
      for (const r of rows) {
        const bottom = this.viewport.getRowTop(r) + this.viewport.getRowHeight(r);
        if (Math.abs(py - bottom) <= 4) {
          return { kind: 'row', index: r };
        }
      }
    }
    return null;
  }

  /** Distinguish header hover (col/row resize) vs plain cell hover. */
  private getViewportTarget(px: number, py: number): { kind: 'col' | 'row'; index: number } | null {
    return this.getResizeTarget(px, py);
  }

  private visibleRows(range: { startRow: number; endRow: number; startCol: number; endCol: number }): number[] {
    const rows: number[] = [];
    for (let r = 1; r <= this.viewport.freezeRow; r++) rows.push(r);
    for (let r = range.startRow; r <= range.endRow; r++) if (!rows.includes(r)) rows.push(r);
    return rows;
  }

  private visibleCols(range: { startRow: number; endRow: number; startCol: number; endCol: number }): number[] {
    const cols: number[] = [];
    for (let c = 1; c <= this.viewport.freezeCol; c++) cols.push(c);
    for (let c = range.startCol; c <= range.endCol; c++) if (!cols.includes(c)) cols.push(c);
    return cols;
  }

  private performResize(px: number, py: number) {
    if (!this.resizeTarget) return;
    const delta = this.resizeTarget === 'col' ? px - this.resizeStartPx : py - this.resizeStartPy;
    // The drag is in screen pixels; the stored size is in file pixels.
    const newSize = Math.max(20, this.resizeStartSize + delta / this.viewport.zoom);
    if (this.resizeTarget === 'col') {
      this.viewport.setUserColWidth(this.resizeIndex, newSize);
    } else {
      this.viewport.setUserRowHeight(this.resizeIndex, newSize);
    }
    this.editor.updatePosition(this.viewport);
    this.renderer.render();
  }

  /** Store the new column width / row height with the sheet, so it survives save. */
  private async persistSize(kind: 'col' | 'row', index: number, size: number) {
    try {
      const update: SheetUpdate = await invoke(
        kind === 'col' ? 'set_col_width' : 'set_row_height',
        kind === 'col'
          ? { sheetIdx: this.activeSheetIndex, col: index, width: size }
          : { sheetIdx: this.activeSheetIndex, row: index, height: size }
      );
      this.applyUpdate(update);
      this.markDirty();
    } catch (err) {
      logger.error('Could not save the new size', err);
    }
  }

  /** Map a pointer position on a scrollbar track to a scroll offset. */
  private scrollToPointer(px: number, py: number, kind: 'v' | 'h') {
    const info = this.renderer.scrollInfo;
    const track = kind === 'v' ? info.vTrack : info.hTrack;
    const thumb = kind === 'v' ? info.vThumb : info.hThumb;
    if (!track || !thumb) return;
    const pos = kind === 'v' ? py - track.y - thumb.h / 2 : px - track.x - thumb.w / 2;
    const span = Math.max(1, (kind === 'v' ? track.h - thumb.h : track.w - thumb.w));
    const frac = Math.min(1, Math.max(0, pos / span));
    if (kind === 'v') {
      this.viewport.scrollY = frac * info.maxScrollY;
    } else {
      this.viewport.scrollX = frac * info.maxScrollX;
    }
    this.editor.updatePosition(this.viewport);
    this.renderer.render();
  }

  private initEventListeners() {
    window.addEventListener('resize', () => {
      this.updateUI();
    });

    // Scroll handling
    this.canvas.addEventListener('wheel', (e) => {
      e.preventDefault();
      // Ctrl+wheel zooms, like Excel.
      if (e.ctrlKey || e.metaKey) {
        const rect = this.canvas.getBoundingClientRect();
        const step = e.deltaY < 0 ? 0.1 : -0.1;
        this.setZoom(this.viewport.zoom + step, { x: e.clientX - rect.left, y: e.clientY - rect.top });
        return;
      }
      const maxY = this.viewport.maxScrollYFor(this.canvas.clientHeight);
      const maxX = this.viewport.maxScrollXFor(this.canvas.clientWidth);
      if (e.shiftKey) {
        this.viewport.scrollX = Math.min(maxX, Math.max(0, this.viewport.scrollX + e.deltaY));
      } else {
        this.viewport.scrollY = Math.min(maxY, Math.max(0, this.viewport.scrollY + e.deltaY));
      }
      this.editor.updatePosition(this.viewport);
      this.renderer.render();
    }, { passive: false });

    // Zoom buttons in the status bar.
    document.getElementById('zoom-in')?.addEventListener('click', () => this.setZoom(this.viewport.zoom + 0.1));
    document.getElementById('zoom-out')?.addEventListener('click', () => this.setZoom(this.viewport.zoom - 0.1));
    this.zoomLabel?.addEventListener('click', () => this.setZoom(1));
    this.updateZoomLabel();

    // Mouse Selection & Drag
    this.canvas.addEventListener('mousedown', (e) => {
      if (e.button !== 0) return;
      const rect = this.canvas.getBoundingClientRect();
      const clickX = e.clientX - rect.left;
      const clickY = e.clientY - rect.top;

      // A pending edit in the formula bar belongs to the cell it was started on.
      if (document.activeElement === this.formulaInput) {
        void this.commitFormulaBar(false);
      }

      // Scrollbars sit on top of the grid.
      const info = this.renderer.scrollInfo;
      if (info.vTrack && clickX >= info.vTrack.x) {
        e.preventDefault();
        this.scrollDrag = 'v';
        this.scrollToPointer(clickX, clickY, 'v');
        return;
      }
      if (info.hTrack && clickY >= info.hTrack.y) {
        e.preventDefault();
        this.scrollDrag = 'h';
        this.scrollToPointer(clickX, clickY, 'h');
        return;
      }

      // Fill handle: the small square at the selection's bottom-right corner.
      const range = this.selection.getNormalizedRange();
      const corner = this.viewport.getCellRect(range.maxRow, range.maxCol);
      const hx = corner.x + corner.width;
      const hy = corner.y + corner.height;
      if (Math.abs(clickX - hx) <= 6 && Math.abs(clickY - hy) <= 6) {
        e.preventDefault();
        if (this.editor.isEditing) this.editor.commit();
        this.fillDrag = { direction: null, target: null };
        this.canvas.style.cursor = 'crosshair';
        return;
      }

      // Resize column/row from a header boundary
      const resizeHit = this.getResizeTarget(clickX, clickY);
      if (resizeHit) {
        e.preventDefault();
        this.resizeTarget = resizeHit.kind;
        this.resizeIndex = resizeHit.index;
        this.resizeStartPx = clickX;
        this.resizeStartPy = clickY;
        this.resizeStartSize = resizeHit.kind === 'col'
          ? this.viewport.colWidthBase(resizeHit.index)
          : this.viewport.getRowHeightBase(resizeHit.index);
        this.canvas.style.cursor = resizeHit.kind === 'col' ? 'col-resize' : 'row-resize';
        return;
      }

      // Header clicks select a whole column or row, like Excel.
      if (clickX > this.viewport.rowHeaderWidth && clickY <= this.viewport.colHeaderHeight) {
        const hit = this.viewport.getCellAtPixel(clickX, this.viewport.colHeaderHeight + 4);
        if (hit) {
          const right = this.viewport.getColLeft(hit.col) + this.viewport.colWidth(hit.col);
          if (clickX >= right - 18 && this.filterStateFor(hit.col) > 0) {
            e.preventDefault();
            void this.openFilterPopupAt(hit.col);
            return;
          }
          e.preventDefault();
          this.selectColumn(hit.col, e.shiftKey);
          this.headerDrag = { kind: 'col', anchor: this.selection.selectionStartCol };
          return;
        }
      }
      if (clickY > this.viewport.colHeaderHeight && clickX <= this.viewport.rowHeaderWidth) {
        const hit = this.viewport.getCellAtPixel(this.viewport.rowHeaderWidth + 4, clickY);
        if (hit) {
          e.preventDefault();
          this.selectRow(hit.row, e.shiftKey);
          this.headerDrag = { kind: 'row', anchor: this.selection.selectionStartRow };
          return;
        }
      }

      const cell = this.viewport.getCellAtPixel(clickX, clickY);
      if (cell) {
        // The list arrow of the active cell opens the dropdown.
        if (cell.row === this.selection.activeRow && cell.col === this.selection.activeCol && this.vNote?.has_list) {
          const ar = this.viewport.getCellRect(cell.row, cell.col);
          if (clickX >= ar.x + ar.width - 20 && clickX <= ar.x + ar.width && clickY >= ar.y && clickY <= ar.y + ar.height) {
            e.preventDefault();
            if (this.editor.isEditing) this.editor.commit();
            void this.openValidationList();
            return;
          }
        }
        if (this.editor.isEditing) {
          this.editor.commit();
        }
        const anchor = this.anchorOf(cell.row, cell.col);
        if (e.shiftKey) {
          this.selection.updateDragEnd(anchor.row, anchor.col);
        } else {
          this.selection.setSingleCell(anchor.row, anchor.col);
          this.selection.isSelecting = true;
        }
        this.updateUI();
      }
    });

    // Right-click: a menu for a row or column header, or for the cell under the pointer.
    this.canvas.addEventListener('contextmenu', (e) => {
      e.preventDefault();
      const rect = this.canvas.getBoundingClientRect();
      const px = e.clientX - rect.left;
      const py = e.clientY - rect.top;
      const rows = px <= this.viewport.rowHeaderWidth && py > this.viewport.colHeaderHeight;
      const cols = py <= this.viewport.colHeaderHeight && px > this.viewport.rowHeaderWidth;
      if (rows || cols) {
        const hit = this.viewport.getCellAtPixel(
          rows ? this.viewport.rowHeaderWidth + 4 : px,
          rows ? py : this.viewport.colHeaderHeight + 4
        );
        if (!hit) return;
        const r = this.selection.getNormalizedRange();
        if (rows) {
          if (!(r.minCol === 1 && r.maxCol >= (this.sheetData?.max_col ?? 1) && hit.row >= r.minRow && hit.row <= r.maxRow)) {
            this.selectRow(hit.row);
          }
        } else if (!(r.minRow === 1 && r.maxRow >= (this.sheetData?.max_row ?? 1) && hit.col >= r.minCol && hit.col <= r.maxCol)) {
          this.selectColumn(hit.col);
        }
        if (this.editor.isEditing) this.editor.commit();
        const actions = rows
          ? ['insert-row', 'delete-row', 'hide-rows', 'unhide-rows']
          : ['insert-col', 'delete-col', 'hide-cols', 'unhide-cols'];
        openContextMenu(
          e.clientX,
          e.clientY,
          actions.map((action) => ({
            label: (document.querySelector(`[data-action="${action}"]`) as HTMLElement).textContent!,
            run: () => this.handleMenuAction(action),
          }))
        );
        return;
      }
      const hit = this.viewport.getCellAtPixel(px, py);
      if (!hit) return;
      const anchor = this.anchorOf(hit.row, hit.col);
      if (!this.selection.isCellSelected(anchor.row, anchor.col)) {
        this.selection.setSingleCell(anchor.row, anchor.col);
        this.updateUI();
      }
      if (this.editor.isEditing) this.editor.commit();
      const extra = this.cellExtra(anchor.row, anchor.col);
      openContextMenu(e.clientX, e.clientY, [
        { label: 'Cut', run: () => void this.handleCut() },
        { label: 'Copy', run: () => void this.copySelection() },
        { label: 'Paste', run: () => this.handlePaste() },
        { label: 'Clear contents', run: () => void this.clearSelectionContents() },
        { label: 'Cell history…', run: () => void this.showCellHistoryFor(anchor.row, anchor.col) },
        { label: 'Mark as expected value', run: () => void this.markCheckOnActiveCell() },
        { label: 'JavaScript cell…', run: () => this.openScriptCell() },
        ...(extra.media?.kind === 'video'
          ? [{ label: 'Play the video', run: () => void openVideoPanel(extra.media as MediaItem) }]
          : []),
        ...(extra.widget
          ? [{ label: 'Open the widget', run: () => void openWidgetPanel(extra.widget as WidgetItem) }]
          : []),
        ...(extra.media || extra.widget || this.scriptAt(anchor.row, anchor.col)
          ? [{ label: 'Remove the extra on this cell', run: () => void this.clearExtraOnActiveCell() }]
          : []),
      ]);
    });

    // Double-click a video or a widget cell to open it. Pictures need no click.
    this.canvas.addEventListener('dblclick', (e) => {
      const rect = this.canvas.getBoundingClientRect();
      const hit = this.viewport.getCellAtPixel(e.clientX - rect.left, e.clientY - rect.top);
      if (!hit) return;
      const extra = this.cellExtra(hit.row, hit.col);
      if (!extra.media && !extra.widget) return;
      e.preventDefault();
      if (this.editor.isEditing) this.editor.cancel();
      if (extra.media?.kind === 'video') void openVideoPanel(extra.media);
      else if (extra.widget) void openWidgetPanel(extra.widget);
    });

    window.addEventListener('mousemove', (e) => {
      const rect = this.canvas.getBoundingClientRect();
      const px = e.clientX - rect.left;
      const py = e.clientY - rect.top;

      if (this.scrollDrag) {
        this.scrollToPointer(px, py, this.scrollDrag);
        return;
      }

      if (this.resizeTarget) {
        this.performResize(px, py);
        return;
      }

      if (this.headerDrag) {
        const hit = this.headerDrag.kind === 'col'
          ? this.viewport.getCellAtPixel(Math.max(px, this.viewport.rowHeaderWidth + 1), this.viewport.colHeaderHeight + 4)
          : this.viewport.getCellAtPixel(this.viewport.rowHeaderWidth + 4, Math.max(py, this.viewport.colHeaderHeight + 1));
        if (hit) {
          const lastRow = Math.max(1, this.sheetData?.max_row ?? 1);
          const lastCol = Math.max(1, this.sheetData?.max_col ?? 1);
          if (this.headerDrag.kind === 'col') {
            const c1 = Math.min(this.headerDrag.anchor, hit.col);
            const c2 = Math.max(this.headerDrag.anchor, hit.col);
            this.selection.setRange(1, c1, lastRow, c2);
          } else {
            const r1 = Math.min(this.headerDrag.anchor, hit.row);
            const r2 = Math.max(this.headerDrag.anchor, hit.row);
            this.selection.setRange(r1, 1, r2, lastCol);
          }
          this.updateUI();
        }
        return;
      }

      if (this.fillDrag) {
        const hit = this.viewport.getCellAtPixel(
          Math.max(px, this.viewport.rowHeaderWidth + 1),
          Math.max(py, this.viewport.colHeaderHeight + 1)
        );
        if (hit) {
          const r = this.selection.getNormalizedRange();
          const dRow = hit.row > r.maxRow ? hit.row - r.maxRow : hit.row < r.minRow ? hit.row - r.minRow : 0;
          const dCol = hit.col > r.maxCol ? hit.col - r.maxCol : hit.col < r.minCol ? hit.col - r.minCol : 0;
          if (Math.abs(dRow) >= Math.abs(dCol) && dRow !== 0) {
            this.fillDrag.direction = dRow > 0 ? 'down' : 'up';
            this.fillDrag.target = { row: hit.row, col: hit.col };
          } else if (dCol !== 0) {
            this.fillDrag.direction = dCol > 0 ? 'right' : 'left';
            this.fillDrag.target = { row: hit.row, col: hit.col };
          }
          if (this.fillDrag.target) {
            this.renderer.fillPreview = {
              minRow: Math.min(r.minRow, this.fillDrag.target.row),
              minCol: Math.min(r.minCol, this.fillDrag.target.col),
              maxRow: Math.max(r.maxRow, this.fillDrag.target.row),
              maxCol: Math.max(r.maxCol, this.fillDrag.target.col),
            };
            this.renderer.render();
          }
        }
        this.canvas.style.cursor = 'crosshair';
        return;
      }

      if (this.selection.isSelecting) {
        const cell = this.viewport.getCellAtPixel(px, py);
        if (cell) {
          this.selection.updateDragEnd(cell.row, cell.col);
          this.updateUI();
        }
        return;
      }

      // Update resize cursor when hovering a header boundary
      const hover = this.getViewportTarget(px, py);
      if (hover && typeof hover === 'object' && (hover.kind === 'col' || hover.kind === 'row')) {
        this.canvas.style.cursor = hover.kind === 'col' ? 'col-resize' : 'row-resize';
      } else {
        this.canvas.style.cursor = 'default';
      }
    });

    window.addEventListener('mouseup', () => {
      this.scrollDrag = null;
      this.headerDrag = null;
      if (this.resizeTarget) {
        const kind = this.resizeTarget;
        const index = this.resizeIndex;
        this.resizeTarget = null;
        this.canvas.style.cursor = 'default';
        const size = kind === 'col'
          ? this.viewport.customColWidths.get(index) || this.viewport.defaultColWidth
          : this.viewport.customRowHeights.get(index) || this.viewport.defaultRowHeight;
        void this.persistSize(kind, index, size);
      }
      this.selection.isSelecting = false;
      if (this.fillDrag) {
        this.canvas.style.cursor = 'default';
        void this.applyFill();
      }
    });

    // Double-click cell editing
    this.canvas.addEventListener('dblclick', (e) => {
      const rect = this.canvas.getBoundingClientRect();
      const cell = this.viewport.getCellAtPixel(e.clientX - rect.left, e.clientY - rect.top);
      if (cell) {
        this.startEditingCell(cell.row, cell.col);
      }
    });

    // Formula bar: Enter commits and moves down, Escape cancels, blur commits.
    this.formulaInput.addEventListener('keydown', async (e) => {
      if (e.key === 'Enter') {
        e.preventDefault();
        await this.commitFormulaBar(true);
      } else if (e.key === 'Escape') {
        e.preventDefault();
        this.cancelFormulaBar();
      } else if (e.key === 'F4' && this.formulaInput.selectionStart === this.formulaInput.selectionEnd) {
        const hit = cycleRef(this.formulaInput.value, this.formulaInput.selectionStart ?? 0);
        if (hit) {
          e.preventDefault();
          this.formulaInput.value = hit[0];
          this.formulaInput.setSelectionRange(hit[1], hit[1]);
        }
      }
    });
    this.formulaInput.addEventListener('blur', () => {
      if (document.activeElement !== this.formulaInput) {
        void this.commitFormulaBar(false);
      }
    });

    // Keyboard navigation & shortcuts
    window.addEventListener('keydown', async (e) => {
      if (this.editor.isEditing || document.activeElement === this.formulaInput) {
        return;
      }
      if ((document.activeElement as HTMLElement | null)?.closest?.('.find-panel')) {
        return;
      }

      // A text field in a dialog (file name, folder, rule) or a toolbar box
      // takes its own keys. They must not start a cell edit behind it.
      const focused = document.activeElement as HTMLElement | null;
      if (
        focused &&
        (focused.tagName === 'INPUT' ||
          focused.tagName === 'TEXTAREA' ||
          focused.tagName === 'SELECT' ||
          focused.isContentEditable)
      ) {
        return;
      }

      // Alt+Down opens the list check on the active cell, like Excel.
      if (e.altKey && e.key === 'ArrowDown' && this.vNote?.has_list) {
        e.preventDefault();
        void this.openValidationList();
        return;
      }

      if (e.ctrlKey || e.metaKey) {
        if (e.key.toLowerCase() === 'z') {
          e.preventDefault();
          this.handleUndo();
        } else if (e.key.toLowerCase() === 'y') {
          e.preventDefault();
          this.handleRedo();
        } else if (e.key.toLowerCase() === 'c') {
          e.preventDefault();
          void this.copySelection();
        } else if (e.key.toLowerCase() === 'x') {
          e.preventDefault();
          void this.handleCut();
        } else if (e.key.toLowerCase() === 'a') {
          e.preventDefault();
          this.selectAll();
        } else if (e.key.toLowerCase() === 'v') {
          e.preventDefault();
          this.handlePaste();
        } else if (e.key.toLowerCase() === 's') {
          e.preventDefault();
          this.handleSave();
        } else if (e.key.toLowerCase() === 'o') {
          e.preventDefault();
          this.handleOpen();
        } else if (e.key.toLowerCase() === 'f') {
          e.preventDefault();
          this.handleFind();
        } else if (e.key.toLowerCase() === 'd') {
          e.preventDefault();
          void this.fillFromSelection('down');
        } else if (e.key.toLowerCase() === 'r') {
          e.preventDefault();
          void this.fillFromSelection('right');
        } else if (e.key === '=' || e.key === '+') {
          e.preventDefault();
          this.setZoom(this.viewport.zoom + 0.1);
        } else if (e.key === '-' || e.key === '_') {
          e.preventDefault();
          this.setZoom(this.viewport.zoom - 0.1);
        } else if (e.key === '0') {
          e.preventDefault();
          this.setZoom(1);
        } else if (e.key.toLowerCase() === 'p') {
          e.preventDefault();
          this.handlePrint();
        }

        // Ctrl+Arrow: data-boundary navigation; Ctrl+Home/End: corners
        if (e.key === 'ArrowUp' || e.key === 'ArrowDown' || e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
          e.preventDefault();
          this.jumpToDataEdge(e.key);
        } else if (e.key === 'Home' || e.key === 'End') {
          e.preventDefault();
          this.jumpToCorner(e.key);
        }
        return;
      }

      switch (e.key) {
        case 'F2':
          e.preventDefault();
          this.startEditingCell(this.selection.activeRow, this.selection.activeCol);
          break;
        case 'Enter':
          e.preventDefault();
          if (e.shiftKey) {
            this.moveSelection('up');
          } else {
            this.moveSelection('down');
          }
          break;
        case 'Tab':
          e.preventDefault();
          this.moveSelection(e.shiftKey ? 'left' : 'right');
          break;
        case 'PageUp': {
          e.preventDefault();
          const step = this.viewport.visibleRowCount(this.canvas.clientHeight);
          this.selection.setSingleCell(Math.max(1, this.selection.activeRow - step), this.selection.activeCol);
          this.ensureVisible();
          this.updateUI();
          break;
        }
        case 'PageDown': {
          e.preventDefault();
          const step = this.viewport.visibleRowCount(this.canvas.clientHeight);
          this.selection.setSingleCell(Math.min(this.viewport.maxRow, this.selection.activeRow + step), this.selection.activeCol);
          this.ensureVisible();
          this.updateUI();
          break;
        }
        case 'ArrowUp':
          e.preventDefault();
          if (e.shiftKey) this.extendSelection(-1, 0);
          else this.moveSelection('up');
          break;
        case 'ArrowDown':
          e.preventDefault();
          if (e.shiftKey) this.extendSelection(1, 0);
          else this.moveSelection('down');
          break;
        case 'ArrowLeft':
          e.preventDefault();
          if (e.shiftKey) this.extendSelection(0, -1);
          else this.moveSelection('left');
          break;
        case 'ArrowRight':
          e.preventDefault();
          if (e.shiftKey) this.extendSelection(0, 1);
          else this.moveSelection('right');
          break;
        case 'Home':
          e.preventDefault();
          this.selection.setSingleCell(this.selection.activeRow, 1);
          this.ensureVisible();
          this.updateUI();
          break;
        case 'End':
          e.preventDefault();
          this.selection.setSingleCell(this.selection.activeRow, this.viewport.maxCol);
          this.ensureVisible();
          this.updateUI();
          break;
        case 'Delete':
        case 'Backspace':
          e.preventDefault();
          this.renderer.copyRange = null;
          void this.clearSelectionContents();
          break;
        case 'Escape':
          this.renderer.copyRange = null;
          this.renderer.render();
          break;
        default:
          if (e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey) {
            e.preventDefault();
            this.startEditingCell(this.selection.activeRow, this.selection.activeCol, e.key);
          }
          break;
      }
    });

    // Dropdown menus
    this.initMenus();
  }

  private initMenus() {
    const menus = document.querySelectorAll<HTMLElement>('.menu');
    menus.forEach((menu) => {
      const title = menu.querySelector('.menu-title')!;
      title.addEventListener('click', (e) => {
        e.stopPropagation();
        const wasOpen = menu.classList.contains('open');
        this.closeAllMenus();
        if (!wasOpen) menu.classList.add('open');
      });
      title.addEventListener('mouseenter', () => {
        if (document.querySelector('.menu.open')) {
          this.closeAllMenus();
          menu.classList.add('open');
        }
      });
      menu.addEventListener('mouseleave', () => {
        menu.classList.remove('open');
      });
    });

    document.addEventListener('click', () => this.closeAllMenus());
    document.addEventListener('keydown', (e) => {
      if (e.key === 'Escape') this.closeAllMenus();
    });

    // The Save row only opens its list of file types, so it must not close the
    // menu it sits in. The list shows on hover and on focus.
    document.querySelectorAll<HTMLElement>('.menu-sub-title').forEach((row) => {
      row.addEventListener('click', (e) => e.stopPropagation());
    });

    document.querySelectorAll<HTMLElement>('.menu-item[data-action]').forEach((item) => {
      item.addEventListener('click', (e) => {
        e.stopPropagation();
        this.closeAllMenus();
        const action = item.dataset.action;
        if (action) this.handleMenuAction(action);
      });
    });
  }

  /** Every menu command, so the palette and the menus share one path. */
  private handleMenuAction(actionIn: string) {
        switch (actionIn) {
          case 'new': void this.handleNew(); break;
          case 'open': void this.handleOpen(); break;
          case 'save': void this.handleSave(); break;
          case 'save-as': void this.handleSaveAs(); break;
          case 'settings': this.openSettings(); break;
          case 'print': this.handlePrint(); break;
          case 'versions': void this.showVersionHistory(); break;
          case 'compare': void this.handleCompare(); break;
          case 'checks': this.openChecks(); break;
          case 'check-cell': void this.markCheckOnActiveCell(); break;
          case 'notes': this.openScratchNotes(); break;
          case 'data-tables': this.openDataTables(); break;
          case 'link-data': void this.linkDataFile(); break;
          case 'media-image': void this.attachMedia('image'); break;
          case 'media-video': void this.attachMedia('video'); break;
          case 'widget-attach': void this.attachWidget(); break;
          case 'widget-open': void this.openWidgetOnActiveCell(); break;
          case 'js-cell': this.openScriptCell(); break;
          case 'extra-clear': void this.clearExtraOnActiveCell(); break;
          case 'export-html': void this.exportHtml(); break;
          case 'export-csv': void this.exportCsv(); break;
          case 'recover': void this.offerRecovery(true); break;
          case 'insert-row': void this.structural('insert-row'); break;
          case 'delete-row': void this.structural('delete-row'); break;
          case 'insert-col': void this.structural('insert-col'); break;
          case 'delete-col': void this.structural('delete-col'); break;
          case 'merge': void this.structural('merge'); break;
          case 'unmerge': void this.structural('unmerge'); break;
          case 'paste-values': void this.handlePasteSpecial('values'); break;
          case 'paste-formats': void this.handlePasteSpecial('formats'); break;
          case 'paste-transpose': void this.handlePasteSpecial('transpose'); break;
          case 'freeze-top': void this.freezeTopRow(); break;
          case 'fill-down': void this.fillFromSelection('down'); break;
          case 'fill-right': void this.fillFromSelection('right'); break;
          case 'find': this.handleFind(); break;
          case 'clear-contents': void this.clearSelectionContents(); break;
          case 'undo': void this.handleUndo(); break;
          case 'redo': void this.handleRedo(); break;
          case 'cut': void this.handleCut(); break;
          case 'copy': void this.copySelection(); break;
          case 'paste': void this.handlePaste(); break;
          case 'rotate-up': void this.applyFormat({ text_rotation: 45 }); break;
          case 'rotate-down': void this.applyFormat({ text_rotation: -45 }); break;
          case 'rotate-vertical': void this.applyFormat({ text_rotation: 90 }); break;
          case 'rotate-none': void this.applyFormat({ text_rotation: null }); break;
          case 'color-rules': this.openColorRules(); break;
          case 'bold': void this.toggleFormat('bold'); break;
          case 'italic': void this.toggleFormat('italic'); break;
          case 'underline': void this.toggleFormat('underline'); break;
          case 'freeze': void this.freezePanes(); break;
          case 'unfreeze': void this.handleUnfreeze(); break;
          case 'sort-asc': void this.sortSelection(false); break;
          case 'sort-desc': void this.sortSelection(true); break;
          case 'sort-dialog': this.openSortDialog(); break;
          case 'remove-duplicates': void this.removeDuplicates(); break;
          case 'split-comma': void this.textToColumns(','); break;
          case 'split-tab': void this.textToColumns('\t'); break;
          case 'split-semicolon': void this.textToColumns(';'); break;
          case 'split-space': void this.textToColumns(' '); break;
          case 'filter-start': void this.startFilter(); break;
          case 'validations': this.openValidationDialog(); break;
          case 'comment': this.openCommentDialog(); break;
          case 'clear-filter': void this.clearFilter(); break;
          case 'close-window': void this.confirmClose(); break;
          case 'break-above': this.togglePageBreakAtActiveRow(); break;
          case 'break-clear': void this.setPageBreaks([]); break;
          case 'hide-rows': this.hideSelectedRows(); break;
          case 'hide-cols': this.hideSelectedCols(); break;
          case 'unhide-rows': this.unhideSelected(false); break;
          case 'unhide-cols': this.unhideSelected(true); break;
          case 'show-rows': this.showAllHidden(); break;
          case 'palette': this.openCommandPalette(); break;
          case 'zoom-in': this.setZoom(this.viewport.zoom + 0.1); break;
          case 'zoom-out': this.setZoom(this.viewport.zoom - 0.1); break;
          case 'zoom-100': this.setZoom(1); break;
        }
  }

  private initCommandPalette() {
    document.addEventListener('keydown', (event) => {
      if ((event.ctrlKey || event.metaKey) && !event.shiftKey && event.key.toLowerCase() === 'k') {
        event.preventDefault();
        this.openCommandPalette();
      }
    });
  }

  /** Ctrl+K: type a command instead of hunting through menus. */
  private openCommandPalette() {
    openCommandPalette(collectCommands(), (action) => this.handleMenuAction(action));
  }

  private closeAllMenus() {
    document.querySelectorAll<HTMLElement>('.menu.open').forEach((m) => m.classList.remove('open'));
  }

  /** Freeze all rows above and columns left of the active cell. */
  private async freezePanes() {
    const rows = this.selection.activeRow - 1;
    const cols = this.selection.activeCol - 1;
    this.viewport.setFreezePanes(rows, cols);
    this.markDirty();
    this.statusText.textContent = `Frozen: rows 1-${this.viewport.freezeRow}, cols 1-${this.viewport.freezeCol}`;
    this.updateUI();
    await this.saveFreeze();
  }

  private async handleUnfreeze() {
    this.viewport.setFreezePanes(0, 0);
    this.markDirty();
    this.statusText.textContent = 'Frozen: none';
    this.updateUI();
    await this.saveFreeze();
  }

  private async saveFreeze() {
    try {
      const update: SheetUpdate = await invoke('set_freeze_panes', {
        sheetIdx: this.activeSheetIndex,
        rows: this.viewport.freezeRow,
        cols: this.viewport.freezeCol,
      });
      this.applyUpdate(update);
    } catch (err) {
      logger.error('Could not save freeze panes', err);
    }
  }

  private startEditingCell(row: number, col: number, initialKey?: string) {
    const currentCell = this.getCellData(row, col);
    const initialText = initialKey !== undefined ? initialKey : (currentCell?.raw_value || '');
    this.editor.startEditing(
      row,
      col,
      initialText,
      this.viewport,
      async (r, c, val) => {
        await this.commitCellValue(r, c, val);
        this.renderer.render();
      },
      undefined,
      (direction) => {
        this.moveSelection(direction);
      }
    );
  }

  private moveSelection(direction: 'up' | 'down' | 'left' | 'right') {
    switch (direction) {
      case 'up':
        this.selection.setSingleCell(Math.max(1, this.selection.activeRow - 1), this.selection.activeCol);
        break;
      case 'down':
        this.selection.setSingleCell(Math.min(this.viewport.maxRow, this.selection.activeRow + 1), this.selection.activeCol);
        break;
      case 'left':
        this.selection.setSingleCell(this.selection.activeRow, Math.max(1, this.selection.activeCol - 1));
        break;
      case 'right':
        this.selection.setSingleCell(this.selection.activeRow, Math.min(this.viewport.maxCol, this.selection.activeCol + 1));
        break;
    }
    this.ensureVisible();
    this.updateUI();
  }

  /** Shift+Arrow: grow the range from the anchor cell. */
  private extendSelection(dRow: number, dCol: number) {
    const row = Math.min(this.viewport.maxRow, Math.max(1, this.selection.activeRow + dRow));
    const col = Math.min(this.viewport.maxCol, Math.max(1, this.selection.activeCol + dCol));
    this.selection.selectionEndRow = row;
    this.selection.selectionEndCol = col;
    this.selection.activeRow = row;
    this.selection.activeCol = col;
    this.ensureVisible();
    this.updateUI();
  }

  private ensureVisible() {
    const rect = this.viewport.getCellRect(this.selection.activeRow, this.selection.activeCol);
    const width = this.canvas.clientWidth;
    const height = this.canvas.clientHeight;
    if (rect.y < this.viewport.colHeaderHeight) {
      this.viewport.scrollY = Math.max(0, this.viewport.getRowTop(this.selection.activeRow) - this.viewport.colHeaderHeight);
    } else if (rect.y + rect.height > height) {
      this.viewport.scrollY = this.viewport.getRowTop(this.selection.activeRow) + rect.height - height;
    }
    if (rect.x < this.viewport.rowHeaderWidth) {
      this.viewport.scrollX = Math.max(0, this.viewport.getColLeft(this.selection.activeCol) - this.viewport.rowHeaderWidth);
    } else if (rect.x + rect.width > width) {
      this.viewport.scrollX = this.viewport.getColLeft(this.selection.activeCol) + rect.width - width;
    }
    this.viewport.scrollX = Math.min(this.viewport.maxScrollXFor(width), Math.max(0, this.viewport.scrollX));
    this.viewport.scrollY = Math.min(this.viewport.maxScrollYFor(height), Math.max(0, this.viewport.scrollY));
    this.editor.updatePosition(this.viewport);
  }

  /** Ctrl+Arrow: move to the edge of the contiguous data block in the given direction. */
  private jumpToDataEdge(key: string) {
    let row = this.selection.activeRow;
    let col = this.selection.activeCol;

    const hasData = (r: number, c: number) => {
      const cell = this.getCellData(r, c);
      return !!cell && cell.raw_value !== '';
    };

    const isActiveData = hasData(row, col);

    if (isActiveData) {
      switch (key) {
        case 'ArrowUp':
          while (row > 1 && hasData(row - 1, col)) row--;
          break;
        case 'ArrowDown':
          while (row < this.viewport.maxRow && hasData(row + 1, col)) row++;
          break;
        case 'ArrowLeft':
          while (col > 1 && hasData(row, col - 1)) col--;
          break;
        case 'ArrowRight':
          while (col < this.viewport.maxCol && hasData(row, col + 1)) col++;
          break;
      }
    } else {
      switch (key) {
        case 'ArrowUp':
          while (row > 1 && !hasData(row - 1, col)) row--;
          break;
        case 'ArrowDown':
          while (row < this.viewport.maxRow && !hasData(row + 1, col)) row++;
          break;
        case 'ArrowLeft':
          while (col > 1 && !hasData(row, col - 1)) col--;
          break;
        case 'ArrowRight':
          while (col < this.viewport.maxCol && !hasData(row, col + 1)) col++;
          break;
      }
    }

    this.selection.setSingleCell(Math.min(Math.max(row, 1), this.viewport.maxRow), Math.min(Math.max(col, 1), this.viewport.maxCol));
    this.ensureVisible();
    this.updateUI();
  }

  /** Ctrl+Home -> A1, Ctrl+End -> last used cell. */
  private jumpToCorner(key: string) {
    let row = 1;
    let col = 1;
    if (key === 'End') {
      row = this.viewport.maxRow;
      col = this.viewport.maxCol;
      if (this.sheetData) {
        for (const keyCell of Object.keys(this.sheetData.cells)) {
          const m = keyCell.match(/\((\d+),\s*(\d+)\)/);
          if (m) {
            row = Math.max(row, parseInt(m[1], 10));
            col = Math.max(col, parseInt(m[2], 10));
          }
        }
      }
    }
    this.selection.setSingleCell(row, col);
    this.ensureVisible();
    this.updateUI();
  }

  private handleFind() {
    openFindReplace({
      findNext: (query, opts) => this.findNext(query, opts),
      replaceOne: (query, replacement, opts) => this.replaceOne(query, replacement, opts),
      replaceAll: (query, replacement, opts) => this.replaceAll(query, replacement, opts),
    });
  }

  // ---- Formula bar ----

  private formulaBarChanged(): boolean {
    const cell = this.getCellData(this.formulaBarRow, this.formulaBarCol);
    const shown = cell ? this.formulaBarText(cell) : '';
    return shown !== this.formulaInput.value;
  }

  /** A date shows in the formula bar as a date, not as its day number. */
  private formulaBarText(cell: CellRenderData): string {
    const format = cell.format?.number_format;
    const value = cell.evaluated_value;
    const isNumber = value && typeof value === 'object' && 'Number' in value;
    if (format && isNumber && /[ydhs]/i.test(format) && !/[#0]/.test(format)) {
      return formatCellText(cell);
    }
    return cell.raw_value;
  }

  private async commitFormulaBar(moveDown: boolean) {
    if (!this.formulaBarChanged()) return;
    const row = this.formulaBarRow;
    const col = this.formulaBarCol;
    const value = this.formulaInput.value;
    await this.commitCellValue(row, col, value);
    if (moveDown) {
      this.selection.setSingleCell(row + 1, col);
      this.updateUI();
    }
  }

  private cancelFormulaBar() {
    const cell = this.getCellData(this.formulaBarRow, this.formulaBarCol);
    this.formulaInput.value = cell ? cell.raw_value : '';
    this.formulaInput.blur();
    this.canvas.focus();
  }

  private async commitCellValue(row: number, col: number, rawValue: string) {
    try {
      const update: SheetUpdate = await invoke('set_cell_value', {
        sheetIdx: this.activeSheetIndex,
        row,
        col,
        rawValue,
      });
      this.applyUpdate(update);
      this.markDirty();
      this.updateUI();
      void this.warnIfBroken(row, col);
    } catch (err) {
      logger.error(`Failed to set cell value`, err);
    }
  }

  private async handleUndo() {
    try {
      const update: SheetUpdate = await invoke('undo');
      // A structural step sends a full reset, which also restores sizes and merges.
      this.applyUpdate(update);
      this.markDirty();
      this.updateUI();
    } catch (err) {
      console.error(err);
    }
  }

  private async handleRedo() {
    try {
      const update: SheetUpdate = await invoke('redo');
      this.applyUpdate(update);
      this.markDirty();
      this.updateUI();
    } catch (err) {
      console.error(err);
    }
  }

  private async copySelection() {
    const range = this.getRange();
    const matrix: PasteCell[][] = [];
    for (let row = range.minRow; row <= range.maxRow; row++) {
      const line: PasteCell[] = [];
      for (let col = range.minCol; col <= range.maxCol; col++) {
        const cell = this.getCellData(row, col);
        line.push({ text: cell?.raw_value ?? '', format: cell?.format as Record<string, unknown> | undefined });
      }
      matrix.push(line);
    }
    this.lastCopied = matrix;
    this.renderer.copyRange = { ...range };
    this.renderer.render();

    await ClipboardManager.copySelectionToClipboard(this.selection, (r, c) => {
      const data = this.getCellData(r, c);
      if (!data) return undefined;
      return { raw: data.raw_value, text: formatCellText(data), format: data.format };
    });
  }

  private transposeMatrix(matrix: PasteCell[][]): PasteCell[][] {
    const rows = matrix.length;
    const cols = Math.max(...matrix.map((line) => line.length));
    const out: PasteCell[][] = [];
    for (let c = 0; c < cols; c++) {
      const line: PasteCell[] = [];
      for (let r = 0; r < rows; r++) line.push(matrix[r]?.[c] ?? { text: '' });
      out.push(line);
    }
    return out;
  }

  /** Values only, formats only, or transposed. Uses the last copied block. */
  private async handlePasteSpecial(mode: 'values' | 'formats' | 'transpose') {
    let matrix = this.lastCopied;
    if (!matrix) matrix = await ClipboardManager.pasteFromClipboard();
    if (!matrix || matrix.length === 0) {
      this.statusText.textContent = 'Nothing to paste';
      return;
    }
    if (mode === 'transpose') matrix = this.transposeMatrix(matrix);

    const startRow = this.selection.activeRow;
    const startCol = this.selection.activeCol;
    const edits: Array<{ row: number; col: number; raw_value?: string; format?: Record<string, unknown> }> = [];

    for (let r = 0; r < matrix.length; r++) {
      for (let c = 0; c < (matrix[r]?.length ?? 0); c++) {
        const cell = matrix[r][c];
        const row = startRow + r;
        const col = startCol + c;
        const current = (this.getCellData(row, col)?.format ?? {}) as Record<string, unknown>;
        if (mode === 'formats') {
          if (!cell.format) continue;
          edits.push({ row, col, format: { ...current, ...cell.format } });
        } else {
          edits.push({
            row,
            col,
            raw_value: cell.text,
            format: mode === 'transpose' && cell.format ? { ...current, ...cell.format } : undefined,
          });
        }
      }
    }

    await this.editCells(edits);
    this.statusText.textContent = `Pasted ${edits.length} cell${edits.length === 1 ? '' : 's'}`;
  }

  /** Freeze just the first row (a common header pattern). */
  private async freezeTopRow() {
    this.viewport.setFreezePanes(1, 0);
    this.markDirty();
    this.statusText.textContent = 'Frozen: top row';
    this.updateUI();
    await this.saveFreeze();
  }

  private async handleCut() {
    await this.copySelection();
    await this.clearSelectionContents();
  }

  private async handlePaste() {
    const matrix = await ClipboardManager.pasteFromClipboard();
    if (!matrix || matrix.length === 0) return;

    const startRow = this.selection.activeRow;
    const startCol = this.selection.activeCol;
    const edits: Array<{ row: number; col: number; raw_value?: string; format?: Record<string, unknown> }> = [];

    for (let r = 0; r < matrix.length; r++) {
      for (let c = 0; c < matrix[r].length; c++) {
        const cell = matrix[r][c];
        const row = startRow + r;
        const col = startCol + c;
        const edit: { row: number; col: number; raw_value?: string; format?: Record<string, unknown> } = {
          row,
          col,
          raw_value: cell.text,
        };
        if (cell.format) {
          const current = (this.getCellData(row, col)?.format ?? {}) as Record<string, unknown>;
          edit.format = { ...current, ...cell.format };
        }
        edits.push(edit);
      }
    }

    const width = Math.max(...matrix.map((row) => row.length));
    await this.editCells(edits);
    this.renderer.copyRange = null;
    this.selection.setRange(startRow, startCol, startRow + matrix.length - 1, startCol + width - 1);
    this.updateUI();
  }

  private async toggleFormat(styleProp: 'bold' | 'italic' | 'underline') {
    await this.applyFormat({ [styleProp]: !this.selectionAllTrue(styleProp) });
  }

  private async handleNew() {
    try {
      const choice = this.dirty ? await this.askUnsaved('Save your changes before starting a new workbook?') : 'discard';
      if (choice === 'cancel') return;
      if (choice === 'save') {
        await this.handleSave();
        if (this.dirty) return;
      }
      const summary: WorkbookSummary = await invoke('new_workbook');
      this.currentFilePath = undefined;
      this.dirty = false;
      this.activeSheetIndex = summary.active_sheet;
      this.renderSheetTabs(summary.sheet_names, summary.active_sheet);
      await this.loadSheetData(summary.active_sheet);
      await invoke('clear_recovery').catch(() => undefined);
      this.notebook = emptyNotebook();
      document.querySelector('.notes-panel')?.remove();
      this.buildMediaIndex();
      this.updateTitle();
    } catch (err) {
      logger.error('Could not start a new workbook', err);
      await showMessage(`Could not start a new workbook: ${err}`, 'New');
    }
  }

  // ---- File dialogs ----

  private async pickOpenPath(): Promise<string | null> {
    return chooseFile({
      title: 'Open spreadsheet',
      mode: 'open',
      startFolder: this.settingsStore.value.lastFolder || undefined,
    });
  }

  private defaultSavePath(extension: string): string {
    const base = this.currentFilePath
      ? (this.currentFilePath.split(/[\\/]/).pop() || 'Untitled').replace(/\.[^.]+$/, '')
      : 'Untitled';
    const folder = this.settingsStore.value.lastFolder;
    return folder ? `${folder}/${base}.${extension}` : `${base}.${extension}`;
  }

  private async askSavePath(extension: string): Promise<string | null> {
    const suggested = this.defaultSavePath(extension);
    const cut = Math.max(suggested.lastIndexOf('/'), suggested.lastIndexOf('\\'));
    return chooseFile({
      title: extension === 'html' ? 'Export HTML' : `Save as .${extension}`,
      mode: 'save',
      startFolder: this.settingsStore.value.lastFolder || undefined,
      fileName: suggested.slice(cut + 1),
      extension,
    });
  }

  private applyWorkbookSummary(summary: WorkbookSummary) {
    this.activeSheetIndex = summary.active_sheet;
    this.currentFilePath = summary.file_path;
    this.renderSheetTabs(summary.sheet_names, summary.active_sheet);
  }

  /** Open any supported file: .xlsx family, or a .csv we import into sheet 1. */
  private async openPath(path: string, quiet = false) {
    if (!quiet && this.dirty) {
      const choice = await this.askUnsaved('Save your changes before opening another file?');
      if (choice === 'cancel') return;
      if (choice === 'save') {
        await this.handleSave();
        if (this.dirty) return;
      }
    }
    try {
      if (/\.csv$/i.test(path)) {
        const update: SheetUpdate = await invoke('import_csv_file', { filePath: path, sheetIdx: 0 });
        this.currentFilePath = undefined;
        this.applyUpdate(update);
        this.updateUI();
        const summary: WorkbookSummary = await invoke('get_workbook_info');
        this.renderSheetTabs(summary.sheet_names, summary.active_sheet);
        this.dirty = true;
        this.statusText.textContent = `Imported CSV: ${path}`;
        this.updateTitle();
      } else {
        const summary: WorkbookSummary = await invoke('open_xlsx_file', { filePath: path });
        this.applyWorkbookSummary(summary);
        await this.loadSheetData(summary.active_sheet);
        await this.loadNotesFor(path);
        this.dirty = false;
        this.statusText.textContent = `Opened: ${path}`;
        if (/\.(xlsx|xlsm)$/i.test(path)) {
          // After the plain line, so the parts a save keeps stay on screen.
          await this.readFileHealth(path);
        } else {
          // .xls, .xlsb and .ods are read for their values. They cannot hold our
          // parts, and the save always asks for a new .xlsx name.
          this.statusText.textContent = `Opened: ${path} - values only. Save asks for a new .xlsx name.`;
        }
        this.updateTitle();
      }
      this.rememberPath(path);
      await invoke('clear_recovery').catch(() => undefined);
    } catch (err) {
      logger.error(`Failed to open file: ${path}`, err);
      if (quiet) {
        // Start-up reopen: a moved or deleted file must not stop the app.
        this.statusText.textContent = 'Last file not found. Opened a blank sheet.';
        await this.loadWorkbookInfo();
        return;
      }
      await showMessage(`Failed to open file: ${err}`, 'Open');
    }
  }

  /** Read what the file holds that we cannot write back, and say it once. */
  private async readFileHealth(path: string) {
    this.fileHealth = null;
    try {
      const health: FileHealth = await invoke('file_health', { path });
      this.fileHealth = health;
      const kept = describeKept(health);
      const note = health.lossy ? describeHealth(health) : '';
      if (kept && note) {
        this.statusText.textContent = `Opened: ${path} - keeps ${kept}, but ${note} cannot be written back`;
      } else if (kept) {
        this.statusText.textContent = `Opened: ${path} - keeps ${kept} on save`;
      } else if (note) {
        this.statusText.textContent = `Opened: ${path} - has ${note}, kept in a backup copy`;
      }
    } catch (err) {
      logger.warn('Could not read the file parts', err);
    }
  }

  /** Same file? Windows paths differ in case and slashes. */
  private samePath(a: string, b: string | undefined): boolean {
    if (!b) return false;
    const clean = (value: string) => value.replace(/\//g, '\\').toLowerCase();
    return clean(a) === clean(b);
  }

  private async handleOpen() {
    try {
      const path = await this.pickOpenPath();
      if (path) await this.openPath(path);
    } catch (err) {
      logger.error('Could not open the file picker', err);
      await showMessage(`Could not open the file picker: ${err}`, 'Open');
    }
  }

  /** File ▸ Compare two files: list the cells that differ. */
  private async handleCompare() {
    const folder = this.settingsStore.value.lastFolder || undefined;
    const left = await chooseFile({ title: 'Compare: first file', mode: 'open', startFolder: folder });
    if (!left) return;
    const cut = Math.max(left.lastIndexOf('/'), left.lastIndexOf('\\'));
    const nearLeft = cut > 0 ? left.slice(0, cut) : folder;
    const right = await chooseFile({ title: 'Compare: second file', mode: 'open', startFolder: nearLeft });
    if (!right) return;
    if (left === right) {
      this.statusText.textContent = 'Pick two different files';
      return;
    }
    try {
      const report: DiffReport = await invoke('diff_workbooks', { left, right });
      this.statusText.textContent = report.changed_cells === 0
        ? 'The files match'
        : `${report.changed_cells} cells differ`;
      openDiff(report);
    } catch (err) {
      logger.error('Could not compare the files', err);
      await showMessage(String(err), 'Compare two files');
    }
  }

  /** We can only write real .xlsx right now, so never save under another name. */
  private savePathOk(path: string): boolean {
    if (/\.xlsx$/i.test(path.trim())) return true;
    void showMessage('Ledge saves .xlsx files only. Give the name an .xlsx end.', 'Save');
    return false;
  }

  private async saveTo(path: string) {
    // Trust rule: never quietly drop a part of the file. Charts, comments,
    // tables and macros are copied back by the desktop app (Phase 12), so the
    // question now covers only what a save still cannot write.
    const loss = this.fileHealth?.lossy ? describeHealth(this.fileHealth) : '';
    if (loss && this.samePath(path, this.currentFilePath)) {
      const choice = await choiceDialog(
        `This file has ${loss}. Ledge cannot write those back, so saving over it loses them.\n\nA copy keeps everything. Ledge also keeps a backup of the old file in its backups folder.`,
        {
          title: 'Save and lose parts?',
          buttons: [
            { label: 'Save a copy…', value: 'copy', primary: true },
            { label: 'Overwrite', value: 'overwrite' },
            { label: 'Cancel', value: 'cancel' },
          ],
        }
      );
      if (!choice || choice === 'cancel') {
        this.statusText.textContent = 'Save cancelled: nothing was written';
        return;
      }
      if (choice === 'copy') {
        const copyPath = await this.askSavePath('xlsx');
        if (!copyPath || !this.savePathOk(copyPath)) return;
        await this.saveTo(copyPath);
        return;
      }
    }

    try {
      const report = await invoke<SaveReport>('save_xlsx_file', { filePath: path });
      this.currentFilePath = path;
      this.dirty = false;
      this.fileHealth = null;
      const kept = report?.kept ? ` - kept ${report.kept}` : '';
      this.statusText.textContent = `Saved: ${path}${kept}`;
      for (const note of report?.notes ?? []) logger.warn(`On save: ${note}`);
      this.updateTitle();
      this.rememberPath(path);
      await invoke('clear_recovery').catch(() => undefined);
      // One copy per save makes the local version history.
      await invoke('version_snapshot', { filePath: path }).catch(() => undefined);
      await this.saveNotebookSidecar();
      if (loss) logger.warn(`Saved to ${path} and lost: ${loss}`);
    } catch (err) {
      logger.error(`Failed to save file: ${path}`, err);
      await showMessage(`Failed to save file: ${err}`, 'Save');
    }
  }

  private async handleSave() {
    try {
      let path: string | undefined = this.currentFilePath;
      // Only a real .xlsx path can be overwritten in place. A .xlsm or .xls source
      // would otherwise turn into an .xlsx with the wrong name.
      if (!path || !/\.xlsx$/i.test(path)) path = (await this.askSavePath('xlsx')) ?? undefined;
      if (!path) return;
      if (!this.savePathOk(path)) return;
      await this.saveTo(path);
    } catch (err) {
      logger.error('Could not save the workbook', err);
      await showMessage(`Could not save the workbook: ${err}`, 'Save');
    }
  }

  private async handleSaveAs() {
    const path = await this.askSavePath('xlsx');
    if (!path) return;
    if (!this.savePathOk(path)) return;
    await this.saveTo(path);
  }

  // ---- Exports ----

  private usedBounds() {
    let maxRow = 1;
    let maxCol = 1;
    if (this.sheetData) {
      for (const key of Object.keys(this.sheetData.cells)) {
        const m = key.match(/\((\d+),\s*(\d+)\)/);
        if (!m) continue;
        maxRow = Math.max(maxRow, parseInt(m[1], 10));
        maxCol = Math.max(maxCol, parseInt(m[2], 10));
      }
    }
    return { maxRow, maxCol };
  }

  private exportSheetData() {
    const bounds = this.usedBounds();
    return {
      name: this.activeSheetName,
      maxRow: bounds.maxRow,
      maxCol: bounds.maxCol,
      getCell: (row: number, col: number) => this.getCellData(row, col),
      colWidth: (col: number) => this.viewport.colWidth(col),
      rowHeight: (row: number) => this.viewport.getRowHeight(row),
    };
  }

  // ---- Notes and self-check (extras J and G) ----

  /** Load the notes and checks that sit next to this workbook. */
  private async loadNotesFor(path: string | undefined) {
    this.notebook = await loadNotebook(path);
    document.querySelector('.notes-panel')?.remove();
    this.buildMediaIndex();
  }

  /** Write notes and checks next to the workbook. Never blocks the sheet. */
  private async saveNotebookSidecar() {
    const where = await saveNotebook(this.currentFilePath, this.notebook);
    if (where === 'local' && this.currentFilePath) {
      logger.warn('Could not write the notes file next to the workbook; kept it here only');
    }
  }

  private activeCellAddress(): string {
    return this.selection.getActiveCellAddress();
  }

  /** The cell as plain text, on this sheet or on another one. */
  private async cellTextAt(sheet: string, address: string): Promise<string> {
    const at = parseCellAddress(address);
    if (!at) return '';
    if (sheet.toLowerCase() === this.activeSheetName.toLowerCase()) {
      const cell = this.getCellData(at.row, at.col);
      return cell ? formatCellText(cell) : '';
    }
    try {
      const info: WorkbookSummary = await invoke('get_workbook_info');
      const index = info.sheet_names.findIndex((n) => n.toLowerCase() === sheet.toLowerCase());
      if (index < 0) return '';
      const data: SheetDataBackend = await invoke('get_sheet_data', { sheetIdx: index });
      const cell = data.cells[`(${at.row}, ${at.col})`];
      return cell ? formatCellText(cell as unknown as CellRenderData) : '';
    } catch (err) {
      logger.warn('Could not read a cell for the self-check', err);
      return '';
    }
  }

  /** Data ▸ Self-check: mark cells and see which ones still hold their value. */
  private openChecks() {
    openChecksDialog(this.notebook, {
      activeCell: () => ({ sheet: this.activeSheetName, address: this.activeCellAddress() }),
      textOf: (sheet, address) => this.cellTextAt(sheet, address),
      changed: () => void this.saveNotebookSidecar(),
    });
  }

  /** Right-click ▸ Mark as expected value: no dialog, just one line of status. */
  private async markCheckOnActiveCell() {
    const sheet = this.activeSheetName;
    const address = this.activeCellAddress();
    const expected = await this.cellTextAt(sheet, address);
    upsertCheck(this.notebook, { sheet, address, expected });
    await this.saveNotebookSidecar();
    this.statusText.textContent = `Check added: ${sheet}!${address} must stay "${expected || 'empty'}"`;
  }

  /** View ▸ Notes panel: notes and snippets that stay with the file. */
  private openScratchNotes() {
    openNotesPanel(this.notebook.notes, {
      fileName: () => this.currentFilePath?.split(/[\\/]/).pop() || 'this workbook',
      selectionText: () => this.selectionAsNote(),
      onSave: (text) => {
        if (text === this.notebook.notes) return;
        this.notebook.notes = text;
        void this.saveNotebookSidecar();
      },
    });
  }

  /** The selection as a small text table, for the notes panel. */
  private selectionAsNote(): string {
    const r = this.getRange();
    if (r.minRow === r.maxRow && r.minCol === r.maxCol) return '';
    const lastRow = Math.min(r.maxRow, r.minRow + 19);
    const lastCol = Math.min(r.maxCol, r.minCol + 7);
    const from = `${this.selection.indexToCol(r.minCol)}${r.minRow}`;
    const to = `${this.selection.indexToCol(lastCol)}${lastRow}`;
    const lines = [`From ${this.activeSheetName} ${from}:${to}`];
    for (let row = r.minRow; row <= lastRow; row++) {
      const cells: string[] = [];
      for (let col = r.minCol; col <= lastCol; col++) {
        const cell = this.getCellData(row, col);
        const value = cell ? formatCellText(cell) : '';
        cells.push(value.replace(/\|/g, '\\|').replace(/\s*\n\s*/g, ' '));
      }
      lines.push(`| ${cells.join(' | ')} |`);
    }
    if (lastRow < r.maxRow || lastCol < r.maxCol) lines.push('(more cells were not taken)');
    return lines.join('\n');
  }

  // ---- Local data tables (extra I) ----

  /** Data ▸ Data tables: the list of linked files, with one Refresh button. */
  private openDataTables() {
    openDataTablesDialog(this.notebook.sources, {
      refreshAll: () => this.refreshSources(),
      remove: (source) => {
        const at = this.notebook.sources.indexOf(source);
        if (at >= 0) this.notebook.sources.splice(at, 1);
        void this.saveNotebookSidecar();
      },
      add: () => void this.linkDataFile(),
    });
  }

  /** Data ▸ Link a data file: put a CSV or JSON file into the sheet as values. */
  private async linkDataFile() {
    const path = await chooseFile({
      title: 'Link a data file',
      mode: 'open',
      startFolder: this.settingsStore.value.lastFolder || undefined,
    });
    if (!path) return;

    const kind: 'csv' | 'json' = /\.json$/i.test(path) ? 'json' : 'csv';
    let table: string[][];
    try {
      const text: string = await invoke('read_text_file', { path });
      table = tableFromFile(text, kind);
    } catch (err) {
      logger.error('Could not read the data file', err);
      await showMessage(`Could not read that file: ${err}`, 'Data file');
      return;
    }
    if (table.length === 0) {
      await showMessage(
        'No rows to read. Use a CSV with a header row, or a JSON list of objects.',
        'Data file'
      );
      return;
    }

    const sheet = this.activeSheetName;
    const row = this.selection.activeRow;
    const col = this.selection.activeCol;
    const source: DataSource = {
      path,
      sheet,
      row,
      col,
      rows: table.length,
      cols: tableWidth(table),
      kind,
      time: Date.now(),
    };
    // A second link on the same cell replaces the first one.
    const at = this.notebook.sources.findIndex(
      (s) => s.sheet.toLowerCase() === sheet.toLowerCase() && s.row === row && s.col === col
    );
    if (at >= 0) this.notebook.sources[at] = source;
    else this.notebook.sources.push(source);

    await this.writeTableAt(row, col, table);
    await this.saveNotebookSidecar();
    this.statusText.textContent = `Linked ${table.length} rows from ${path}`;
  }

  /** Write a table at a cell. Cells of a bigger earlier copy are cleared. */
  private async writeTableAt(
    row: number,
    col: number,
    table: string[][],
    previous?: { rows: number; cols: number }
  ) {
    const height = Math.max(table.length, previous?.rows ?? 0);
    const width = Math.max(tableWidth(table), previous?.cols ?? 0);
    const edits: Array<{ row: number; col: number; raw_value?: string }> = [];
    for (let r = 0; r < height; r++) {
      for (let c = 0; c < width; c++) {
        edits.push({ row: row + r, col: col + c, raw_value: table[r]?.[c] ?? '' });
      }
    }
    await this.editCells(edits);
  }

  /** Read every linked file again. Resolves with one plain sentence. */
  private async refreshSources(): Promise<string> {
    const sources = this.notebook.sources;
    if (sources.length === 0) return 'No data files are linked yet.';

    let info: WorkbookSummary;
    try {
      info = await invoke('get_workbook_info');
    } catch (err) {
      logger.error('Could not list the sheets', err);
      return 'Could not read the sheet list.';
    }

    let done = 0;
    let failed = 0;
    for (const source of sources) {
      const index = info.sheet_names.findIndex((n) => n.toLowerCase() === source.sheet.toLowerCase());
      if (index < 0) {
        failed++;
        continue;
      }
      let table: string[][];
      try {
        const text: string = await invoke('read_text_file', { path: source.path });
        table = tableFromFile(text, source.kind);
      } catch (err) {
        logger.warn(`Could not read ${source.path}`, err);
        failed++;
        continue;
      }
      if (table.length === 0) {
        failed++;
        continue;
      }
      const height = Math.max(table.length, source.rows);
      const width = Math.max(tableWidth(table), source.cols);
      const edits: Array<{ row: number; col: number; raw_value?: string }> = [];
      for (let r = 0; r < height; r++) {
        for (let c = 0; c < width; c++) {
          edits.push({ row: source.row + r, col: source.col + c, raw_value: table[r]?.[c] ?? '' });
        }
      }
      try {
        const update: SheetUpdate = await invoke('edit_cells', { sheetIdx: index, edits });
        // A refresh on another sheet must not overwrite the open one.
        if (index === this.activeSheetIndex) this.applyUpdate(update);
        source.rows = table.length;
        source.cols = tableWidth(table);
        source.time = Date.now();
        done++;
      } catch (err) {
        logger.warn(`Could not write the data rows from ${source.path}`, err);
        failed++;
      }
    }

    if (done > 0) {
      this.markDirty();
      this.updateUI();
    }
    await this.saveNotebookSidecar();
    const parts = [`${done} file${done === 1 ? '' : 's'} refreshed`];
    if (failed > 0) parts.push(`${failed} failed, the cells kept their old values`);
    return `${parts.join('. ')}.`;
  }

  // ---- Extras on a cell: media (A), widget (B), JavaScript (F) ----

  /** Rebuild the list of media cells for the open sheet. */
  private buildMediaIndex() {
    this.mediaIndex.clear();
    const sheet = this.activeSheetName.toLowerCase();
    for (const item of this.notebook.media) {
      if (item.sheet.toLowerCase() !== sheet) continue;
      const at = parseCellAddress(item.address);
      if (at) this.mediaIndex.set(`${at.row},${at.col}`, item);
    }
    this.renderer.render();
  }

  /** What the grid draws on a cell: a picture, a video mark, or nothing. */
  private mediaFor(row: number, col: number): MediaDraw | null {
    const item = this.mediaIndex.get(`${row},${col}`);
    if (!item) return null;
    if (item.kind === 'video') return { image: null, video: true };
    return { image: mediaImage(item.path), video: false };
  }

  /** Extras that sit on one cell of the open sheet. */
  private cellExtra(row: number, col: number): { media?: MediaItem; widget?: WidgetItem } {
    const address = `${this.selection.indexToCol(col)}${row}`;
    const sheet = this.activeSheetName.toLowerCase();
    return {
      media: this.notebook.media.find(
        (m) => m.sheet.toLowerCase() === sheet && m.address === address
      ),
      widget: this.notebook.widgets.find(
        (w) => w.sheet.toLowerCase() === sheet && w.address === address
      ),
    };
  }

  private scriptAt(row: number, col: number) {
    const address = `${this.selection.indexToCol(col)}${row}`;
    const sheet = this.activeSheetName.toLowerCase();
    return this.notebook.scripts.find(
      (s) => s.sheet.toLowerCase() === sheet && s.address === address
    );
  }

  /** Insert ▸ Picture or Video in this cell. One extra per cell. */
  private async attachMedia(kind: 'image' | 'video') {
    const path = await chooseFile({
      title: kind === 'image' ? 'Pick a picture' : 'Pick a video',
      mode: 'open',
      startFolder: this.settingsStore.value.lastFolder || undefined,
    });
    if (!path) return;

    const sheet = this.activeSheetName;
    const address = this.activeCellAddress();
    this.dropExtra(sheet, address);
    this.notebook.media.push({ sheet, address, path, kind });
    forgetMedia(path);
    await this.saveNotebookSidecar();
    this.buildMediaIndex();
    this.statusText.textContent =
      kind === 'image' ? `Picture on ${sheet}!${address}` : `Video on ${sheet}!${address}. Double-click it to play.`;
  }

  /** Insert ▸ Widget in this cell: an HTML file, run in a sandbox. */
  private async attachWidget() {
    const path = await chooseFile({
      title: 'Pick an HTML file',
      mode: 'open',
      startFolder: this.settingsStore.value.lastFolder || undefined,
    });
    if (!path) return;

    let html: string;
    try {
      html = await invoke('read_text_file', { path });
    } catch (err) {
      await showMessage(`Could not read that file: ${err}`, 'Widget');
      return;
    }
    if (!/<(html|body|div|canvas|script|h1)\b/i.test(html)) {
      await showMessage('That file does not look like an HTML page.', 'Widget');
      return;
    }

    const sheet = this.activeSheetName;
    const address = this.activeCellAddress();
    const title = path.split(/[\\/]/).pop() || 'Widget';
    this.dropExtra(sheet, address);
    this.notebook.widgets.push({ sheet, address, path, title });
    await this.saveNotebookSidecar();
    this.sessionStatus(`Widget on ${sheet}!${address}. Double-click it to open.`);
  }

  private sessionStatus(text: string) {
    this.statusText.textContent = text;
  }

  private async openWidgetOnActiveCell() {
    const extra = this.cellExtra(this.selection.activeRow, this.selection.activeCol);
    if (!extra.widget) {
      await showMessage('No widget on the active cell. Use Insert ▸ Widget in this cell…', 'Widget');
      return;
    }
    await openWidgetPanel(extra.widget);
  }

  /** Insert ▸ JavaScript cell: a snippet for the active cell, run in a sandbox. */
  private openScriptCell() {
    const sheet = this.activeSheetName;
    const address = this.activeCellAddress();
    const saved = this.scriptAt(this.selection.activeRow, this.selection.activeCol);
    openScriptDialog({
      address: `${sheet}!${address}`,
      code: saved?.code ?? '2 + 2',
      put: async (text) => {
        const at = parseCellAddress(address);
        if (!at) return;
        await this.editCells([{ row: at.row, col: at.col, raw_value: text }]);
      },
      remember: (code) => {
        const at = this.notebook.scripts.findIndex(
          (s) => s.sheet.toLowerCase() === sheet.toLowerCase() && s.address === address
        );
        if (at >= 0) this.notebook.scripts[at] = { ...this.notebook.scripts[at], code, time: Date.now() };
        else this.notebook.scripts.push({ sheet, address, code, time: Date.now() });
        void this.saveNotebookSidecar();
      },
    });
  }

  /** Remove the picture, video, widget or snippet that sits on one cell. */
  private dropExtra(sheet: string, address: string) {
    const same = (item: { sheet: string; address: string }) =>
      item.sheet.toLowerCase() === sheet.toLowerCase() && item.address === address;
    const media = this.notebook.media.filter(same);
    for (const item of media) forgetMedia(item.path);
    this.notebook.media = this.notebook.media.filter((item) => !same(item));
    this.notebook.widgets = this.notebook.widgets.filter((item) => !same(item));
    this.notebook.scripts = this.notebook.scripts.filter((item) => !same(item));
  }

  private async clearExtraOnActiveCell() {
    const sheet = this.activeSheetName;
    const address = this.activeCellAddress();
    this.dropExtra(sheet, address);
    await this.saveNotebookSidecar();
    this.buildMediaIndex();
    this.statusText.textContent = `Removed the extra on ${sheet}!${address}`;
  }

  /** Every value change kept for one cell, newest first. */
  private async showCellHistoryFor(row: number, col: number) {
    const address = `${this.selection.indexToCol(col)}${row}`;
    try {
      const changes: CellChange[] = await invoke('cell_history', {
        sheetIdx: this.activeSheetIndex,
        row,
        col,
      });
      showCellHistory(address, changes);
    } catch (err) {
      logger.error('Could not read the cell history', err);
      await showMessage(`Could not read the cell history: ${err}`, 'OK');
    }
  }

  /** Local version history for the open file, newest first. */
  private async showVersionHistory() {
    const path = this.currentFilePath;
    if (!path) {
      await showMessage('Save the file once. A copy is kept after each save.', 'OK');
      return;
    }
    let versions: VersionInfo[] = [];
    try {
      versions = await invoke('version_list', { filePath: path });
    } catch (err) {
      logger.error('Could not read the version history', err);
    }
    if (versions.length === 0) {
      await showMessage('No versions yet. Each save keeps one copy.', 'OK');
      return;
    }

    openVersionHistory(versions, {
      onRestore: async (version) => {
        const ok = await confirmDialog(
          `Restore the copy from ${new Date(version.time_ms).toLocaleString()}? The current file goes to backups first.`,
          { ok: 'Restore', title: 'Version history' }
        );
        if (!ok) return;
        try {
          await invoke('version_restore', { filePath: path, id: version.id });
          this.dirty = false;
          await this.openPath(path, true);
          logger.success(`Restored the version from ${new Date(version.time_ms).toLocaleString()}`);
        } catch (err) {
          logger.error('Could not restore the version', err);
          await showMessage(`Could not restore the version: ${err}`, 'Restore');
        }
      },
      onCopy: async (version) => {
        const target = await this.askSavePath('xlsx');
        if (!target) return;
        try {
          await invoke('version_copy_out', { filePath: path, id: version.id, target });
          this.statusText.textContent = `Saved a copy: ${target}`;
        } catch (err) {
          logger.error('Could not write the version copy', err);
          await showMessage(`Could not write the copy: ${err}`, 'Save');
        }
      },
    });
  }

  /** Ctrl+P: print the selected block, or the whole used range. */
  private handlePrint() {
    const range = this.selection.getNormalizedRange();
    const many = range.minRow !== range.maxRow || range.minCol !== range.maxCol;
    const settings = this.settingsStore.value;
    const printed = printSheet(this.exportSheetData(), document.title.replace(/^\*/, ''), {
      ...(many ? { range } : {}),
      paper: settings.printPaper,
      landscape: settings.printLandscape,
      repeatHeader: settings.printRepeatHeader,
      rowBreaks: many ? [] : (this.sheetData?.row_breaks ?? []),
    });
    if (printed) logger.user(many ? 'Printing the selection' : 'Printing the sheet');
  }

  private async exportHtml() {
    const path = await this.askSavePath('html');
    if (!path) return;
    const html = sheetToHtml(this.exportSheetData(), document.title.replace(/^\*/, ''));
    try {
      await invoke('write_text_file', { path, contents: html });
      this.statusText.textContent = `Exported: ${path}`;
      this.rememberPath(path);
      if (await confirmDialog('HTML file written. Open it now?', { ok: 'Open' })) {
        await invoke('open_path_external', { path });
      }
    } catch (err) {
      logger.error('HTML export failed', err);
      await showMessage(`Could not write the HTML file: ${err}`);
    }
  }

  private async exportCsv() {
    const path = await this.askSavePath('csv');
    if (!path) return;
    const csv = sheetToCsv(this.exportSheetData());
    try {
      await invoke('write_text_file', { path, contents: csv });
      this.statusText.textContent = `Exported: ${path}`;
      this.rememberPath(path);
    } catch (err) {
      logger.error('CSV export failed', err);
      alert(`Could not write the CSV file: ${err}`);
    }
  }
}

/** "B7" -> row 7, column 2. A "$" and any case are allowed. */
function parseCellAddress(address: string): { row: number; col: number } | null {
  const match = /^\$?([A-Za-z]{1,3})\$?(\d{1,7})$/.exec(address.trim());
  if (!match) return null;
  let col = 0;
  for (const ch of match[1].toUpperCase()) col = col * 26 + (ch.charCodeAt(0) - 64);
  const row = parseInt(match[2], 10);
  return col > 0 && row > 0 ? { row, col } : null;
}

function formatStat(n: number): string {
  if (Number.isInteger(n)) return n.toLocaleString();
  return n.toLocaleString(undefined, { maximumFractionDigits: 4 });
}

window.addEventListener('error', (e) => {
  logger.error('Uncaught window error', e.error?.stack || e.error?.message || e.message);
});
/** One short line from an error, so the message on screen says what failed. */
function shortReason(reason: unknown): string {
  const raw = reason instanceof Error ? reason.message : String(reason ?? '');
  const line = raw.split('\n')[0].trim();
  if (!line) return 'no reason given';
  return line.length > 160 ? `${line.slice(0, 157)}...` : line;
}

/** Log files written by this run, so a loop of errors cannot fill the disk. */
let errorLogDumps = 0;

window.addEventListener('unhandledrejection', (e) => {
  // Keep the stack in the log data, and put the reason in the message itself:
  // the toast shows only the message, and "Unhandled rejection" alone says nothing.
  const reason = shortReason(e.reason);
  logger.error(`Unhandled rejection: ${reason}`, String(e.reason?.stack || e.reason));
  // The toast fades. The status bar keeps the reason until the next action.
  const status = document.getElementById('status-text');
  if (status) status.textContent = `Error: ${reason}`;
  // Also write the log to the app data folder, so the reason is not lost when
  // the window is closed. Two files per run at most.
  if (errorLogDumps < 2 && inTauri()) {
    errorLogDumps++;
    void invoke('save_debug_log', { content: logger.toText() }).catch(() => undefined);
  }
});

window.addEventListener('DOMContentLoaded', () => {
  try {
    new App();
  } catch (err) {
    logger.error('App constructor threw', err);
  }
});
