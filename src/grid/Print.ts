// Print the sheet, or the selection, on paper or as a PDF.
//
// The page shows a real HTML table, so the printer engine does the layout.
// The table fills the page width: column widths keep their ratio to each other.
// Styles live in styles.css under #print-root and @media print.

import { ExportSheet, cellStyle } from './Exporters';
import { formatCellText } from './GridRenderer';

export interface PrintRange {
  minRow: number;
  maxRow: number;
  minCol: number;
  maxCol: number;
}

export interface PrintOptions {
  /** Print only this block. Without it the whole used range prints. */
  range?: PrintRange;
  /** A4 or Letter. Default A4. */
  paper?: 'A4' | 'Letter';
  /** Sideways paper. */
  landscape?: boolean;
  /** Put row 1 in the table head, so every printed page repeats it. */
  repeatHeader?: boolean;
  /** Rows that start a new page, 1-based (manual breaks). */
  rowBreaks?: number[];
}

/** Set the page size and direction for this print. */
function applyPageStyle(options: PrintOptions) {
  let style = document.getElementById('print-page-style') as HTMLStyleElement | null;
  if (!style) {
    style = document.createElement('style');
    style.id = 'print-page-style';
    document.head.appendChild(style);
  }
  const paper = options.paper === 'Letter' ? 'Letter' : 'A4';
  const direction = options.landscape ? 'landscape' : 'portrait';
  style.textContent = `@page { size: ${paper} ${direction}; margin: 10mm; }`;
}

function escapeHtml(value: string): string {
  return value
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

/**
 * Put the sheet into `#print-root` as a table and return that node.
 * Separate from `printSheet` so tests can look at the table.
 */
export function buildPrintSheet(sheet: ExportSheet, docTitle: string, options: PrintOptions = {}): HTMLElement | null {
  const root = document.getElementById('print-root');
  if (!root) return null;

  const range = options.range ?? { minRow: 1, maxRow: sheet.maxRow, minCol: 1, maxCol: sheet.maxCol };
  const cols: string[] = [];
  const rows: string[] = [];

  let totalWidth = 0;
  for (let col = range.minCol; col <= range.maxCol; col++) {
    totalWidth += Math.max(1, sheet.colWidth(col));
  }
  for (let col = range.minCol; col <= range.maxCol; col++) {
    const share = (Math.max(1, sheet.colWidth(col)) / totalWidth) * 100;
    cols.push(`<col style="width:${share.toFixed(3)}%">`);
  }

  const rowHtml = (row: number): string => {
    const first = row === range.minRow;
    const startsPage = !!options.rowBreaks?.includes(row) && !first;
    const cells: string[] = [];
    for (let col = range.minCol; col <= range.maxCol; col++) {
      const cell = sheet.getCell(row, col);
      const text = cell ? formatCellText(cell) : '';
      const content = text === '' ? '&nbsp;' : escapeHtml(text);
      cells.push(`<td style="${cellStyle(cell)}">${content}</td>`);
    }
    return `<tr${startsPage ? ' style="break-before:page;page-break-before:always"' : ''}>${cells.join('')}</tr>`;
  };

  // A table head makes the browser repeat that row on every page.
  const repeat = !!options.repeatHeader && !options.range && range.maxRow > range.minRow;
  const head = repeat ? `<thead>${rowHtml(range.minRow)}</thead>` : '';
  for (let row = repeat ? range.minRow + 1 : range.minRow; row <= range.maxRow; row++) {
    rows.push(rowHtml(row));
  }

  const sheetName = escapeHtml(sheet.name || 'Sheet');
  const title = escapeHtml(docTitle.replace(/^[*\u2022]\s*/, '') || 'Ledge');
  const when = escapeHtml(new Date().toLocaleString());

  root.innerHTML = `
    <div class="print-sheet">
      <div class="print-head">
        <span class="print-title">${title}</span>
        <span class="print-sheet-name">${sheetName}</span>
      </div>
      <table>
        <colgroup>${cols.join('')}</colgroup>
        ${head}
        <tbody>${rows.join('')}</tbody>
      </table>
      <div class="print-foot">Printed from Ledge on ${when}</div>
    </div>`;
  return root;
}

/** Build the print page, open the print dialog, then clear the page. */
export function printSheet(sheet: ExportSheet, docTitle: string, options: PrintOptions = {}): boolean {
  applyPageStyle(options);
  const root = buildPrintSheet(sheet, docTitle, options);
  if (!root) return false;
  const cleanup = () => {
    window.removeEventListener('afterprint', cleanup);
    root.innerHTML = '';
  };
  window.addEventListener('afterprint', cleanup);
  window.print();
  return true;
}
