// Export a sheet to CSV or a self-contained HTML snapshot. Both use the same
// number/date formatting as the grid, so the output matches the screen.

import { CellRenderData, formatCellText } from './GridRenderer';
import { isDateFormat } from './numberFormat';
import { readableInk } from './palette';

export interface ExportSheet {
  name: string;
  maxRow: number;
  maxCol: number;
  getCell: (row: number, col: number) => CellRenderData | undefined;
  colWidth: (col: number) => number;
  rowHeight: (row: number) => number;
}

function escapeHtml(value: string): string {
  return value
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

function csvField(value: string): string {
  return /[",\n\r]/.test(value) ? `"${value.replace(/"/g, '""')}"` : value;
}

/** Plain value for CSV: numbers stay machine-readable, dates show as dates. */
function csvValue(cell: CellRenderData | undefined): string {
  if (!cell) return '';
  const ev = cell.evaluated_value;
  const format = cell.format?.number_format;
  if (ev && typeof ev === 'object' && 'Number' in ev && !isDateFormat(format)) {
    return String(ev.Number);
  }
  return formatCellText(cell);
}

/** CSV of the used range. Starts with a BOM so Excel reads UTF-8 right. */
export function sheetToCsv(sheet: ExportSheet): string {
  const lines: string[] = [];
  for (let row = 1; row <= sheet.maxRow; row++) {
    const fields: string[] = [];
    for (let col = 1; col <= sheet.maxCol; col++) {
      fields.push(csvField(csvValue(sheet.getCell(row, col))));
    }
    lines.push(fields.join(','));
  }
  return `\uFEFF${lines.join('\r\n')}\r\n`;
}

export function cellStyle(cell: CellRenderData | undefined): string {
  const f = cell?.format ?? {};
  const styles: string[] = [];
  const isNumber =
    !!cell && typeof cell.evaluated_value === 'object' && cell.evaluated_value !== null && 'Number' in cell.evaluated_value;

  if (f.bold) styles.push('font-weight:700');
  if (f.italic) styles.push('font-style:italic');
  if (f.underline) styles.push('text-decoration:underline');
  if (f.font_size) styles.push(`font-size:${f.font_size}pt`);
  if (f.font_color) styles.push(`color:${f.font_color}`);
  else if (f.bg_color) styles.push(`color:${readableInk(f.bg_color)}`);
  if (f.bg_color) styles.push(`background-color:${f.bg_color}`);
  if (f.text_rotation) styles.push(`transform:rotate(${-f.text_rotation}deg)`);
  if (f.align) styles.push(`text-align:${f.align}`);
  else if (isNumber) styles.push('text-align:right');
  styles.push(f.wrap_text ? 'white-space:pre-wrap' : 'white-space:pre');
  return styles.join(';');
}

/** One self-contained HTML file: no scripts, no network, opens anywhere. */
export function sheetToHtml(sheet: ExportSheet, docTitle: string): string {
  const rows: string[] = [];
  for (let row = 1; row <= sheet.maxRow; row++) {
    const cells: string[] = [];
    for (let col = 1; col <= sheet.maxCol; col++) {
      const cell = sheet.getCell(row, col);
      const text = cell ? formatCellText(cell) : '';
      const height = Math.round(sheet.rowHeight(row));
      const content = text === '' ? '&nbsp;' : escapeHtml(text);
      cells.push(`<td style="${cellStyle(cell)};height:${height}px">${content}</td>`);
    }
    rows.push(`<tr>${cells.join('')}</tr>`);
  }

  const cols: string[] = [];
  for (let col = 1; col <= sheet.maxCol; col++) {
    cols.push(`<col style="width:${Math.round(sheet.colWidth(col))}px">`);
  }

  const title = escapeHtml(sheet.name || 'Sheet');
  const date = new Date().toLocaleString();

  return `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${title} — ${escapeHtml(docTitle)}</title>
<style>
  :root { color-scheme: light; }
  body { margin: 24px; font-family: "Segoe UI", Arial, sans-serif; color: #1c1c1e; background: #fff; }
  h1 { font-size: 18px; margin: 0 0 4px; }
  .meta { font-size: 11px; color: #6b6b76; margin: 0 0 16px; }
  table { border-collapse: collapse; table-layout: fixed; }
  td { border: 1px solid #c8c8c8; padding: 2px 6px; font-size: 12px; vertical-align: middle; overflow: hidden; }
  tbody tr:first-child td { background: #f3f3f5; font-weight: 600; }
  @media print {
    body { margin: 0; }
    .meta { color: #555; }
    td { border-color: #999; }
  }
</style>
</head>
<body>
<h1>${title}</h1>
<p class="meta">Exported from Ledge on ${escapeHtml(date)}. Values only, no macros, no scripts.</p>
<table>
<colgroup>${cols.join('')}</colgroup>
<tbody>
${rows.join('\n')}
</tbody>
</table>
</body>
</html>
`;
}
