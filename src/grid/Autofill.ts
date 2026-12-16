// Drag-fill (autofill handle) logic: extends numeric series, text-with-number
// series and formulas, and copies everything else — like Excel's fill handle.

export interface FillCell {
  raw: string;
  format?: any;
}

/** Move relative A1 references in a formula by dRow/dCol; `$` locks and sheet names stay put. */
export function shiftFormula(formula: string, dRow: number, dCol: number): string {
  if (!formula.startsWith('=') || (dRow === 0 && dCol === 0)) return formula;

  // A sheet name in front of a reference stays exactly as written; only the
  // cell address after it moves. Handles Sheet2!, 'My Sheet'! and Sheet1:Sheet3!.
  const SHEET_PREFIX = /^(?:'(?:[^']|'')*'|[A-Za-z_][A-Za-z0-9_.]*)(?::(?:'(?:[^']|'')*'|[A-Za-z_][A-Za-z0-9_.]*))?!/;
  const CELL = /^\$?[A-Za-z]{1,3}\$?\d{1,7}(?![A-Za-z0-9_(])/;
  const shiftRef = (ref: string): string => {
    const m = /^(\$?)([A-Za-z]{1,3})(\$?)(\d{1,7})$/.exec(ref);
    if (!m) return ref;
    let col = 0;
    for (const ch of m[2].toUpperCase()) col = col * 26 + (ch.charCodeAt(0) - 64);
    let row = parseInt(m[4], 10);
    if (!m[1]) col = Math.max(1, col + dCol);
    if (!m[3]) row = Math.max(1, row + dRow);
    let name = '';
    let c = col;
    while (c > 0) {
      const rem = (c - 1) % 26;
      name = String.fromCharCode(65 + rem) + name;
      c = Math.floor((c - 1) / 26);
    }
    return `${m[1]}${name}${m[3]}${row}`;
  };
  const shiftPart = (part: string): string => {
    let out = '';
    let i = 0;
    while (i < part.length) {
      const rest = part.slice(i);
      const sheet = SHEET_PREFIX.exec(rest);
      if (sheet) {
        out += sheet[0];
        i += sheet[0].length;
        continue;
      }
      const cell = CELL.exec(rest);
      if (cell) {
        out += shiftRef(cell[0]);
        i += cell[0].length;
        continue;
      }
      out += part[i];
      i += 1;
    }
    return out;
  };

  // Leave string literals inside the formula alone.
  const body = formula.slice(1);
  let out = '';
  let i = 0;
  while (i < body.length) {
    if (body[i] === '"') {
      const j = body.indexOf('"', i + 1);
      const end = j < 0 ? body.length : j + 1;
      out += body.slice(i, end);
      i = end;
    } else {
      let j = i;
      while (j < body.length && body[j] !== '"') j++;
      out += shiftPart(body.slice(i, j));
      i = j;
    }
  }
  return `=${out}`;
}

function numberToText(n: number): string {
  return String(Number(n.toFixed(10)));
}

/** Lists that Excel's fill handle knows: weekdays and months, short and long. */
const FILL_LISTS: string[][] = [
  ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'],
  ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday'],
  ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'],
  ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'],
];

/** Find the list that holds every value, with the position of each value in it. */
function matchFillList(raws: string[]): { list: string[]; indices: number[] } | null {
  for (const list of FILL_LISTS) {
    const indices: number[] = [];
    let all = true;
    for (const raw of raws) {
      const text = raw.trim().toLowerCase();
      const at = list.findIndex((word) => word.toLowerCase() === text);
      if (at < 0) {
        all = false;
        break;
      }
      indices.push(at);
    }
    if (all) return { list, indices };
  }
  return null;
}

/**
 * Extend a one-dimensional run of cells by `count` cells.
 * `dr`/`dc` is the step taken per filled cell (used for formula references).
 * `isVertical` decides whether the formula step moves down or right.
 */
export function extendSeries(src: FillCell[], count: number, isVertical: boolean): FillCell[] {
  const out: FillCell[] = [];
  const n = src.length;
  if (n === 0 || count <= 0) return out;

  const raws = src.map((c) => c.raw);
  const last = src[n - 1];

  // Formulas: shift the reference of the last source cell for each new cell.
  if (raws.some((r) => r.startsWith('='))) {
    for (let k = 1; k <= count; k++) {
      out.push({
        format: last.format,
        raw: shiftFormula(last.raw, isVertical ? k : 0, isVertical ? 0 : k),
      });
    }
    return out;
  }

  const nums = raws.map((r) => (r.trim() === '' ? NaN : Number(r)));
  const allNumeric = nums.every((v) => Number.isFinite(v));

  if (allNumeric && n >= 2) {
    const step = (nums[n - 1] - nums[0]) / (n - 1);
    const base = nums[n - 1];
    for (let k = 1; k <= count; k++) {
      out.push({ raw: numberToText(base + step * k), format: last.format });
    }
    return out;
  }

  // Known lists: Mon..Sun, Jan..Dec. "Jan" becomes "Feb", "Feb" becomes "Mar".
  const listed = matchFillList(raws);
  if (listed) {
    const { list, indices } = listed;
    const step = n >= 2 ? indices[n - 1] - indices[0] : 1;
    const steady = n < 2 || indices.every((value, i) => i === 0 || value - indices[i - 1] === step);
    if (steady && step % list.length !== 0) {
      const lower = raws.every((raw) => raw.trim() === raw.trim().toLowerCase());
      for (let k = 1; k <= count; k++) {
        const at = (((indices[n - 1] + step * k) % list.length) + list.length) % list.length;
        const word = list[at];
        out.push({ raw: lower ? word.toLowerCase() : word, format: last.format });
      }
      return out;
    }
  }

  // Text with a trailing number: "Item 1", "Item 2" -> "Item 3"...
  const parts = raws.map((r) => r.match(/^(.*?)(\d+)(\D*)$/));
  if (parts.every((p) => p)) {
    const first = parts[0]!;
    const tail = parts[n - 1]!;
    if (first[1] === tail[1] && first[3] === tail[3]) {
      const a = Number(first[2]);
      const b = Number(tail[2]);
      const step = n >= 2 ? (b - a) / (n - 1) : 1;
      const width = tail[2].length;
      for (let k = 1; k <= count; k++) {
        const value = Math.round(b + step * k);
        const digits = width > 1 ? String(value).padStart(width, '0') : String(value);
        out.push({ raw: `${tail[1]}${digits}${tail[3]}`, format: last.format });
      }
      return out;
    }
  }

  // Nothing to detect: repeat the source pattern.
  for (let k = 0; k < count; k++) out.push({ ...src[k % n] });
  return out;
}

export type FillDirection = 'down' | 'up' | 'right' | 'left';

/**
 * Build the full replacement block for a fill drag.
 * `source` is the selected range (row-major). The result has
 * `targetRows` x `targetCols`, aligned to the same corner.
 */
export function buildFillBlock(
  source: FillCell[][],
  targetRows: number,
  targetCols: number,
  direction: FillDirection
): FillCell[][] {
  const srcRows = source.length;
  const srcCols = source[0]?.length ?? 0;
  const block: FillCell[][] = Array.from({ length: targetRows }, () =>
    Array.from({ length: targetCols }, () => ({ raw: '' }))
  );

  if (direction === 'down' || direction === 'up') {
    for (let c = 0; c < srcCols; c++) {
      const column = source.map((r) => r[c] ?? { raw: '' });
      const extra = targetRows - srcRows;
      const appended = extendSeries(column, Math.max(0, extra), true);
      const full = direction === 'down' ? [...column, ...appended] : [...[...appended].reverse(), ...column];
      for (let r = 0; r < targetRows; r++) block[r][c] = full[r] ?? { raw: '' };
    }
  } else {
    for (let r = 0; r < srcRows; r++) {
      const row = source[r] ?? [];
      const extra = targetCols - srcCols;
      const appended = extendSeries(row, Math.max(0, extra), false);
      const full = direction === 'right' ? [...row, ...appended] : [...[...appended].reverse(), ...row];
      for (let c = 0; c < targetCols; c++) block[r][c] = full[c] ?? { raw: '' };
    }
  }
  return block;
}
