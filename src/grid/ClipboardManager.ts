import { SelectionManager } from './SelectionManager';
import { readableInk } from './palette';

export interface CopyCell {
  raw: string;
  text: string;
  format?: any;
}

export interface PasteCell {
  text: string;
  format?: Record<string, unknown>;
}

function needsQuoting(value: string): boolean {
  return /[\t\n"]/.test(value);
}

function quoteField(value: string): string {
  return needsQuoting(value) ? `"${value.replace(/"/g, '""')}"` : value;
}

/** Parse a TSV block, honouring quoted fields (newlines and tabs inside cells). */
function parseTsv(text: string): string[][] {
  const rows: string[][] = [];
  let row: string[] = [];
  let field = '';
  let quoted = false;
  for (let i = 0; i < text.length; i++) {
    const ch = text[i];
    if (quoted) {
      if (ch === '"') {
        if (text[i + 1] === '"') {
          field += '"';
          i++;
        } else {
          quoted = false;
        }
      } else {
        field += ch;
      }
      continue;
    }
    if (ch === '"' && field === '') {
      quoted = true;
    } else if (ch === '\t') {
      row.push(field);
      field = '';
    } else if (ch === '\n') {
      row.push(field);
      rows.push(row);
      row = [];
      field = '';
    } else if (ch !== '\r') {
      field += ch;
    }
  }
  if (field !== '' || row.length > 0) {
    row.push(field);
    rows.push(row);
  }
  return rows;
}

function cssColor(value?: string): string | undefined {
  if (!value) return undefined;
  return value;
}

function cellStyle(format: any): string {
  const parts: string[] = ['white-space:pre'];
  if (!format) return parts.join(';');
  if (format.bold) parts.push('font-weight:bold');
  if (format.italic) parts.push('font-style:italic');
  if (format.underline) parts.push('text-decoration:underline');
  if (format.font_size) parts.push(`font-size:${format.font_size}pt`);
  if (cssColor(format.font_color)) parts.push(`color:${cssColor(format.font_color)}`);
  else if (cssColor(format.bg_color)) parts.push(`color:${readableInk(format.bg_color)}`);
  if (cssColor(format.bg_color)) parts.push(`background-color:${cssColor(format.bg_color)}`);
  if (format.align) parts.push(`text-align:${format.align}`);
  if (format.wrap_text) parts.push('white-space:pre-wrap');
  return parts.join(';');
}

function escapeHtml(value: string): string {
  return value
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;');
}

export class ClipboardManager {
  /** Copy the selection as TSV (for other spreadsheets) and HTML (keeps styles). */
  public static async copySelectionToClipboard(
    selection: SelectionManager,
    getCell: (row: number, col: number) => CopyCell | undefined
  ): Promise<void> {
    const range = selection.getNormalizedRange();
    const tsvRows: string[] = [];
    const htmlRows: string[] = [];

    for (let r = range.minRow; r <= range.maxRow; r++) {
      const tsvCols: string[] = [];
      const htmlCols: string[] = [];
      for (let c = range.minCol; c <= range.maxCol; c++) {
        const cell = getCell(r, c);
        const raw = cell?.raw ?? '';
        const text = cell?.text ?? '';
        tsvCols.push(quoteField(raw));
        const extra = cell?.format
          ? encodeURIComponent(
              JSON.stringify({
                number_format: cell.format.number_format,
                border_style: cell.format.border_style,
                border_color: cell.format.border_color,
                vertical_align: cell.format.vertical_align,
                wrap_text: cell.format.wrap_text,
              })
            )
          : '';
        htmlCols.push(
          `<td style="${cellStyle(cell?.format)}" data-ldg="${extra}">${escapeHtml(text)}</td>`
        );
      }
      tsvRows.push(tsvCols.join('\t'));
      htmlRows.push(`<tr>${htmlCols.join('')}</tr>`);
    }

    const tsv = tsvRows.join('\n');
    const html = `<table>${htmlRows.join('')}</table>`;

    if (typeof ClipboardItem !== 'undefined' && navigator.clipboard?.write) {
      try {
        await navigator.clipboard.write([
          new ClipboardItem({
            'text/plain': new Blob([tsv], { type: 'text/plain' }),
            'text/html': new Blob([html], { type: 'text/html' }),
          }),
        ]);
        return;
      } catch {
        // Fall back to plain text below.
      }
    }
    try {
      await navigator.clipboard.writeText(tsv);
    } catch (err) {
      console.error('Failed to copy to clipboard', err);
    }
  }

  /** Read the clipboard as a cell matrix, keeping basic styles from HTML sources. */
  public static async pasteFromClipboard(): Promise<PasteCell[][] | null> {
    let html = '';
    let text = '';
    try {
      if (navigator.clipboard?.read) {
        const items = await navigator.clipboard.read();
        for (const item of items) {
          if (!html && item.types.includes('text/html')) {
            html = await (await item.getType('text/html')).text();
          }
          if (!text && item.types.includes('text/plain')) {
            text = await (await item.getType('text/plain')).text();
          }
        }
      }
    } catch {
      // Permission denied for rich read; try text only.
    }

    if (!text && !html) {
      try {
        text = await navigator.clipboard.readText();
      } catch (err) {
        console.error('Failed to read from clipboard', err);
        return null;
      }
    }

    const textMatrix = text ? parseTsv(text) : null;
    const htmlMatrix = html ? ClipboardManager.parseHtmlTable(html) : null;

    // Values come from the plain text (so formulas survive), styles from the
    // HTML table when the source app provides one.
    if (textMatrix && textMatrix.length > 0) {
      return textMatrix.map((row, r) =>
        row.map((value, c) => ({ text: value, format: htmlMatrix?.[r]?.[c]?.format }))
      );
    }
    if (htmlMatrix && htmlMatrix.length > 0) return htmlMatrix;
    return null;
  }

  /** Pull text plus common inline styles out of an HTML table (Excel/Sheets paste). */
  private static parseHtmlTable(html: string): PasteCell[][] | null {
    try {
      const doc = new DOMParser().parseFromString(html, 'text/html');
      const rows = Array.from(doc.querySelectorAll('tr'));
      if (rows.length === 0) return null;
      return rows.map((tr) => {
        const cells = Array.from(tr.querySelectorAll('td,th'));
        return cells.map((td) => {
          const text = (td.textContent ?? '').replace(/\r\n/g, '\n');
          const format: Record<string, unknown> = {};
          const extra = td.getAttribute('data-ldg');
          if (extra) {
            try {
              for (const [key, value] of Object.entries(JSON.parse(decodeURIComponent(extra)))) {
                if (value !== undefined && value !== null) format[key] = value;
              }
            } catch {
              // ignore a bad attribute
            }
          }
          const style = (td as HTMLElement).style;
          const weight = style.fontWeight || (td.querySelector('b,strong') ? 'bold' : '');
          if (weight === 'bold' || parseInt(weight, 10) >= 600) format.bold = true;
          if (style.fontStyle === 'italic' || td.querySelector('i,em')) format.italic = true;
          const decoration = style.textDecoration || style.textDecorationLine;
          if (decoration && decoration.includes('underline')) format.underline = true;
          if (style.textAlign) format.align = style.textAlign;
          const bg = style.backgroundColor;
          if (bg) format.bg_color = rgbToHex(bg);
          const fg = style.color;
          if (fg) format.font_color = rgbToHex(fg);
          const size = style.fontSize;
          if (size) {
            const pt = parseFloat(size);
            if (Number.isFinite(pt) && pt > 0) {
              format.font_size = size.includes('pt') ? Math.round(pt) : Math.round(pt * 0.75);
            }
          }
          return { text, format: Object.keys(format).length ? format : undefined };
        });
      });
    } catch {
      return null;
    }
  }
}

function rgbToHex(value: string): string {
  const m = value.match(/rgba?\((\d+),\s*(\d+),\s*(\d+)/);
  if (!m) return value;
  const hex = (n: string) => Number(n).toString(16).padStart(2, '0');
  return `#${hex(m[1])}${hex(m[2])}${hex(m[3])}`;
}
