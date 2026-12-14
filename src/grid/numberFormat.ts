// Excel-compatible number-format engine (the common subset of the .xlsx
// `numFmt` format codes). Used for every cell on screen, so a file that was
// saved by Excel with "m/d/yy" or "$#,##0.00" shows the same thing here.
//
// Supported: sections (pos;neg;zero;text), quoted literals, \\ escapes, _x / *x
// padding, [Red] and [$-409] tags, # 0 ? digit placeholders, thousands
// grouping and 1,000-scaling, decimals, %, E+ scientific, @ text, and the
// date/time tokens y m d h s AM/PM plus elapsed [h] [m] [s].

const MONTHS = [
  'January', 'February', 'March', 'April', 'May', 'June',
  'July', 'August', 'September', 'October', 'November', 'December',
];
const MONTHS_SHORT = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
const DAYS = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'];
const DAYS_SHORT = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];

/** Split a format code on `;`, ignoring separators inside quotes or brackets. */
function splitSections(code: string): string[] {
  const out: string[] = [];
  let cur = '';
  let quoted = false;
  for (let i = 0; i < code.length; i++) {
    const ch = code[i];
    if (ch === '"') {
      quoted = !quoted;
      cur += ch;
    } else if (!quoted && ch === '\\') {
      cur += ch + (code[i + 1] ?? '');
      i++;
    } else if (!quoted && ch === '[') {
      const j = code.indexOf(']', i);
      if (j < 0) {
        cur += code.slice(i);
        i = code.length;
      } else {
        cur += code.slice(i, j + 1);
        i = j;
      }
    } else if (!quoted && ch === ';') {
      out.push(cur);
      cur = '';
    } else {
      cur += ch;
    }
  }
  out.push(cur);
  return out;
}

/** Remove literals, leaving only the formatting tokens. */
function tokensOnly(code: string): string {
  let out = '';
  for (let i = 0; i < code.length; i++) {
    const ch = code[i];
    if (ch === '"') {
      const j = code.indexOf('"', i + 1);
      i = j < 0 ? code.length : j;
      continue;
    }
    if (ch === '\\' || ch === '_' || ch === '*') {
      i++;
      continue;
    }
    if (ch === '[') {
      const j = code.indexOf(']', i);
      const inner = code.slice(i + 1, j < 0 ? code.length : j);
      if (/^[hms]+$/i.test(inner)) out += inner[0].toUpperCase();
      i = j < 0 ? code.length : j;
      continue;
    }
    out += ch;
  }
  return out;
}

/** True when the format code displays a date/time, not a plain number. */
export function isDateFormat(code?: string | null): boolean {
  if (!code) return false;
  return /[ymdhs]/i.test(tokensOnly(code));
}

/** Excel serial date (1900 date system, including the 1900 leap-year bug) -> parts. */
export function serialToParts(serial: number) {
  const totalSeconds = Math.round(serial * 86400);
  const days = Math.floor(totalSeconds / 86400);
  let rest = totalSeconds - days * 86400;
  const adjusted = days < 60 ? days + 1 : days; // Excel thinks 1900-02-29 existed
  const d = new Date(Date.UTC(1899, 11, 30) + adjusted * 86400000 + rest * 1000);
  return {
    year: d.getUTCFullYear(),
    month: d.getUTCMonth() + 1,
    day: d.getUTCDate(),
    weekday: d.getUTCDay(),
    hours: d.getUTCHours(),
    minutes: d.getUTCMinutes(),
    seconds: d.getUTCSeconds(),
    totalSeconds,
    totalHours: Math.floor(totalSeconds / 3600),
    totalMinutes: Math.floor(totalSeconds / 60),
  };
}

type DateTok =
  | { k: 'letter'; ch: 'y' | 'm' | 'd' | 'h' | 's'; n: number }
  | { k: 'ampm'; text: string }
  | { k: 'elapsed'; ch: 'h' | 'm' | 's'; n: number }
  | { k: 'lit'; text: string };

function tokenizeDate(code: string): DateTok[] {
  const toks: DateTok[] = [];
  let i = 0;
  while (i < code.length) {
    const ch = code[i];
    if (ch === '"') {
      const j = code.indexOf('"', i + 1);
      toks.push({ k: 'lit', text: code.slice(i + 1, j < 0 ? code.length : j) });
      i = j < 0 ? code.length : j + 1;
      continue;
    }
    if (ch === '\\') {
      toks.push({ k: 'lit', text: code[i + 1] ?? '' });
      i += 2;
      continue;
    }
    if (ch === '_') {
      toks.push({ k: 'lit', text: ' ' });
      i += 2;
      continue;
    }
    if (ch === '*') {
      i += 2;
      continue;
    }
    if (ch === '[') {
      const j = code.indexOf(']', i);
      const inner = code.slice(i + 1, j < 0 ? code.length : j);
      if (/^[hms]+$/i.test(inner)) {
        toks.push({ k: 'elapsed', ch: inner[0].toLowerCase() as 'h' | 'm' | 's', n: inner.length });
      }
      i = j < 0 ? code.length : j + 1;
      continue;
    }
    const lower = ch.toLowerCase();
    if (lower === 'a') {
      const rest = code.slice(i).toUpperCase();
      if (rest.startsWith('AM/PM')) {
        toks.push({ k: 'ampm', text: code.slice(i, i + 5) });
        i += 5;
        continue;
      }
      if (rest.startsWith('A/P')) {
        toks.push({ k: 'ampm', text: code.slice(i, i + 3) });
        i += 3;
        continue;
      }
    }
    if (lower === 'y' || lower === 'm' || lower === 'd' || lower === 'h' || lower === 's') {
      let n = 0;
      while (i < code.length && code[i].toLowerCase() === lower) {
        n++;
        i++;
      }
      toks.push({ k: 'letter', ch: lower as 'y' | 'm' | 'd' | 'h' | 's', n });
      continue;
    }
    toks.push({ k: 'lit', text: ch });
    i++;
  }
  return toks;
}

function pad2(n: number): string {
  return n < 10 ? `0${n}` : String(n);
}

function formatDateSerial(serial: number, code: string): string {
  const p = serialToParts(serial);
  const toks = tokenizeDate(code);
  const usesAmPm = toks.some((t) => t.k === 'ampm');

  // An `m` is a minute when it follows an hour token or precedes a seconds
  // token; otherwise it is a month (this is how Excel decides).
  const isMinute: boolean[] = toks.map((t, idx) => {
    if (t.k !== 'letter' || t.ch !== 'm') return false;
    let prev: DateTok | undefined;
    for (let j = idx - 1; j >= 0; j--) {
      const c = toks[j];
      if (c.k === 'letter' || c.k === 'elapsed') {
        prev = c;
        break;
      }
      if (c.k === 'lit' && c.text !== ':' && c.text !== ',') break;
    }
    let next: DateTok | undefined;
    for (let j = idx + 1; j < toks.length; j++) {
      const c = toks[j];
      if (c.k === 'letter' || c.k === 'elapsed') {
        next = c;
        break;
      }
      if (c.k === 'lit' && c.text !== ':' && c.text !== '.') break;
    }
    const hourBefore = prev?.k === 'letter' && prev.ch === 'h';
    const secondAfter = next?.k === 'letter' && next.ch === 's';
    return hourBefore || secondAfter;
  });

  let out = '';
  for (let idx = 0; idx < toks.length; idx++) {
    const t = toks[idx];
    if (t.k === 'lit') {
      out += t.text;
      continue;
    }
    if (t.k === 'ampm') {
      const am = p.hours < 12;
      if (t.text.toUpperCase() === 'A/P') {
        out += am ? t.text[0] : t.text[2];
      } else {
        const label = am ? 'AM' : 'PM';
        out += t.text === t.text.toLowerCase() ? label.toLowerCase() : label;
      }
      continue;
    }
    if (t.k === 'elapsed') {
      const v = t.ch === 'h' ? p.totalHours : t.ch === 'm' ? p.totalMinutes : p.totalSeconds;
      const s = String(v);
      out += t.n > 1 ? s.padStart(t.n, '0') : s;
      continue;
    }
    switch (t.ch) {
      case 'y':
        out += t.n <= 2 ? pad2(p.year % 100) : String(p.year).padStart(t.n, '0');
        break;
      case 'd':
        if (t.n >= 4) out += DAYS[p.weekday];
        else if (t.n === 3) out += DAYS_SHORT[p.weekday];
        else if (t.n === 2) out += pad2(p.day);
        else out += String(p.day);
        break;
      case 'm':
        if (isMinute[idx]) {
          out += t.n >= 2 ? pad2(p.minutes) : String(p.minutes);
        } else if (t.n >= 5) out += MONTHS[p.month - 1][0];
        else if (t.n === 4) out += MONTHS[p.month - 1];
        else if (t.n === 3) out += MONTHS_SHORT[p.month - 1];
        else if (t.n === 2) out += pad2(p.month);
        else out += String(p.month);
        break;
      case 'h': {
        let h = p.hours;
        if (usesAmPm) h = h % 12 === 0 ? 12 : h % 12;
        out += t.n >= 2 ? pad2(h) : String(h);
        break;
      }
      case 's': {
        // Fractional seconds: a '.' right after the seconds token plus 0 placeholders.
        out += t.n >= 2 ? pad2(p.seconds) : String(p.seconds);
        const next = toks[idx + 1];
        if (next && next.k === 'lit' && next.text === '.') {
          const fracTok = toks[idx + 2];
          if (fracTok && fracTok.k === 'lit' && /^0+$/.test(fracTok.text)) {
            const digits = Math.min(3, fracTok.text.length);
            const ms = Math.round((serial - Math.floor(serial)) * 86400 * 1000) % 1000;
            out += `.${String(ms).padStart(3, '0').slice(0, digits)}`;
          }
        }
        break;
      }
    }
  }
  return out;
}

interface NumFormat {
  prefix: string;
  suffix: string;
  intPattern: string;
  decPattern: string;
  percent: number;
  scale: number;
  grouping: boolean;
  scientific: boolean;
  text: boolean;
}

function parseNumSection(sec: string): NumFormat {
  const f: NumFormat = {
    prefix: '',
    suffix: '',
    intPattern: '',
    decPattern: '',
    percent: 0,
    scale: 1,
    grouping: false,
    scientific: false,
    text: false,
  };
  let stage: 0 | 1 | 2 = 0;
  let i = 0;
  const pushLiteral = (text: string) => {
    if (stage === 0) f.prefix += text;
    else f.suffix += text;
  };
  while (i < sec.length) {
    const ch = sec[i];
    if (ch === '"') {
      const j = sec.indexOf('"', i + 1);
      pushLiteral(sec.slice(i + 1, j < 0 ? sec.length : j));
      i = j < 0 ? sec.length : j + 1;
      continue;
    }
    if (ch === '\\') {
      pushLiteral(sec[i + 1] ?? '');
      i += 2;
      continue;
    }
    if (ch === '_') {
      pushLiteral(' ');
      i += 2;
      continue;
    }
    if (ch === '*') {
      i += 2;
      continue;
    }
    if (ch === '[') {
      const j = sec.indexOf(']', i);
      i = j < 0 ? sec.length : j + 1;
      continue;
    }
    if (ch === '#') {
      if (stage === 0) stage = 1;
      if (stage === 1) f.intPattern += '#';
      else f.decPattern += '#';
      i++;
      continue;
    }
    if (ch === '0' || ch === '?') {
      if (stage === 0) stage = 1;
      if (stage === 1) f.intPattern += ch;
      else f.decPattern += ch;
      i++;
      continue;
    }
    if (ch === '.') {
      if (stage <= 1) stage = 2;
      else pushLiteral('.');
      i++;
      continue;
    }
    if (ch === ',') {
      if (stage === 0) pushLiteral(',');
      else if (stage === 1) f.intPattern += ',';
      else pushLiteral(',');
      i++;
      continue;
    }
    if (ch === '%') {
      f.percent++;
      pushLiteral('%');
      i++;
      continue;
    }
    if ((ch === 'E' || ch === 'e') && (sec[i + 1] === '+' || sec[i + 1] === '-')) {
      f.scientific = true;
      i += 2;
      while (i < sec.length && (sec[i] === '0' || sec[i] === '#')) i++;
      continue;
    }
    if (ch === '@') {
      f.text = true;
      i++;
      continue;
    }
    pushLiteral(ch);
    i++;
  }

  // Trailing commas scale by 1000 each ("#,##0," shows thousands).
  const trailing = f.intPattern.match(/,+$/);
  if (trailing) {
    f.scale = Math.pow(1000, trailing[0].length);
    f.intPattern = f.intPattern.slice(0, -trailing[0].length);
  }
  f.grouping = f.intPattern.includes(',');
  f.intPattern = f.intPattern.replace(/,/g, '');
  return f;
}

function generalNumber(n: number): string {
  if (!Number.isFinite(n)) return '#NUM!';
  if (Number.isInteger(n) && Math.abs(n) < 1e15) return n.toFixed(0);
  const abs = Math.abs(n);
  if (abs !== 0 && (abs < 1e-9 || abs >= 1e11)) {
    return n.toExponential(5).replace(/\.?0+e/, 'e');
  }
  return String(Number(n.toPrecision(11)));
}

function applyNumFormat(value: number, f: NumFormat): string {
  const scaled = Math.abs(value) * Math.pow(100, f.percent) / f.scale;
  if (f.scientific) {
    const decs = f.decPattern.length;
    const s = scaled.toExponential(decs).toUpperCase().replace('E', 'E');
    return f.prefix + s + f.suffix;
  }

  const maxDec = f.decPattern.length;
  const fixed = scaled.toFixed(maxDec);
  let [ip, fp = ''] = fixed.split('.');

  if (f.intPattern.length > 0) {
    const minInt = (f.intPattern.match(/0/g) ?? []).length;
    const maxInt = f.intPattern.length;
    const question = (f.intPattern.match(/\?/g) ?? []).length;
    ip = ip.padStart(minInt, '0');
    if (minInt === 0) ip = ip.replace(/^0+/, '');
    if (ip === '' && scaled < 1 && question === 0) ip = '';
    if (ip.length > maxInt && minInt > 0) {
      // Grow the number instead of cutting digits; maxInt is a minimum here.
    }
  }

  if (f.grouping && ip.length > 3) {
    ip = ip.replace(/\B(?=(\d{3})+(?!\d))/g, ',');
  }

  let dec = fp;
  const minDec = (f.decPattern.match(/0/g) ?? []).length;
  while (dec.length > minDec && dec.endsWith('0')) dec = dec.slice(0, -1);

  const sign = value < 0 ? '-' : '';
  const body = dec.length > 0 ? `${ip}.${dec}` : ip;
  return `${sign}${f.prefix}${body}${f.suffix}`;
}

/** Format a number with an Excel format code. */
export function formatNumberCode(value: number, code?: string | null): string {
  if (!Number.isFinite(value)) return '#NUM!';
  const trimmed = (code ?? '').trim();
  if (trimmed === '' || /^general$/i.test(trimmed)) return generalNumber(value);
  if (isDateFormat(trimmed)) return formatDateSerial(value, trimmed);

  const sections = splitSections(trimmed);
  let sec: string;
  let v = value;
  if (sections.length === 1) {
    sec = sections[0];
  } else if (value > 0) {
    sec = sections[0];
  } else if (value < 0) {
    sec = sections[1] ?? sections[0];
    v = Math.abs(value);
  } else {
    sec = sections[2] ?? sections[0];
  }
  const f = parseNumSection(sec);
  try {
    return applyNumFormat(v, f);
  } catch {
    return generalNumber(value);
  }
}

/** Format text with an Excel format code (handles the `@` text section). */
export function formatTextCode(text: string, code?: string | null): string {
  if (!code) return text;
  const sections = splitSections(code);
  const sec = sections.length >= 4 ? sections[3] : sections.length === 1 ? sections[0] : '';
  if (!sec || !sec.includes('@')) return text;
  // Keep surrounding literals, replace @ with the text.
  let out = '';
  let i = 0;
  while (i < sec.length) {
    const ch = sec[i];
    if (ch === '@') {
      out += text;
      i++;
    } else if (ch === '"') {
      const j = sec.indexOf('"', i + 1);
      out += sec.slice(i + 1, j < 0 ? sec.length : j);
      i = j < 0 ? sec.length : j + 1;
    } else if (ch === '\\') {
      out += sec[i + 1] ?? '';
      i += 2;
    } else if (ch === '_') {
      out += ' ';
      i += 2;
    } else if (ch === '*') {
      i += 2;
    } else if (ch === '[') {
      const j = sec.indexOf(']', i);
      i = j < 0 ? sec.length : j + 1;
    } else {
      out += ch;
      i++;
    }
  }
  return out;
}

/** True when the format aligns text to the right like Excel does for numbers. */
export function isNumericFormat(code?: string | null): boolean {
  if (!code) return false;
  return !isDateFormat(code) && /[0#?]/.test(code);
}
