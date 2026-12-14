export interface ThemePalette {
  bg: string;
  /** The sheet itself. A light grey, not white, to rest the eyes. */
  sheetBg: string;
  gridLine: string;
  headerBg: string;
  headerLine: string;
  headerText: string;
  headerTextSelected: string;
  headerSelected: string;
  cornerBg: string;
  activeRing: string;
  selectionFill: string;
  selectionBorder: string;
  text: string;
  errorText: string;
  /** Optional tiling image for the sheet background, from a theme file. */
  bgImage?: string;
}

export function parseHex(hex: string): [number, number, number] | null {
  let value = hex.trim().replace(/^#/, '');
  if (value.length === 8) value = value.slice(2); // AARRGGBB
  if (value.length === 3) value = value.split('').map((ch) => ch + ch).join('');
  if (!/^[0-9a-fA-F]{6}$/.test(value)) return null;
  return [
    parseInt(value.slice(0, 2), 16),
    parseInt(value.slice(2, 4), 16),
    parseInt(value.slice(4, 6), 16),
  ];
}

/** How bright a colour looks, 0 (black) to 1 (white). Uses the WCAG formula. */
export function relativeLuminance(hex: string): number {
  const rgb = parseHex(hex);
  if (!rgb) return 1;
  const channel = (value: number) => {
    const c = value / 255;
    return c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4);
  };
  return 0.2126 * channel(rgb[0]) + 0.7152 * channel(rgb[1]) + 0.0722 * channel(rgb[2]);
}

/** True when light text reads better than dark text on this fill. */
export function isDarkFill(hex: string): boolean {
  return relativeLuminance(hex) < 0.179;
}

/** Warm inks that read on almost any fill. */
export const LIGHT_INK = '#f7f1e4';
export const DARK_INK = '#2a251c';
export const LIGHT_ERROR_INK = '#ffc2b6';

/**
 * Text colour for a filled cell that has no text colour of its own.
 * A cell with an explicit font colour keeps it, even white on white.
 */
export function readableInk(background: string): string {
  return isDarkFill(background) ? LIGHT_INK : DARK_INK;
}

export const PALETTES: Record<string, ThemePalette> = {
  dark: {
    // Dark chrome, pale grey sheet: the cells keep the paper look of a real
    // spreadsheet, so black numbers and colourful fills read the same way.
    // The grey is softer than white, which strains the eyes after a while.
    bg: '#1e1e24',
    sheetBg: '#e0e0e0',
    gridLine: '#c6c6c6',
    headerBg: '#2d2d3a',
    headerLine: '#383848',
    headerText: '#9a9ab0',
    headerTextSelected: '#4da6ff',
    headerSelected: '#3a3a4d',
    cornerBg: '#25252e',
    activeRing: '#4da6ff',
    selectionFill: 'rgba(0, 122, 204, 0.12)',
    selectionBorder: '#007acc',
    text: '#262626',
    errorText: '#a8392b',
  },
  // Light grey, not white paper: low glare on a cheap, bright monitor, and a
  // calm blue-green accent.
  light: {
    bg: '#e0e0e0',
    sheetBg: '#e0e0e0',
    gridLine: '#c9c9c9',
    headerBg: '#d8d8d8',
    headerLine: '#c2c2c2',
    headerText: '#5c5c5c',
    headerTextSelected: '#2c6280',
    headerSelected: '#cfcfcf',
    cornerBg: '#d4d4d4',
    activeRing: '#2c6280',
    selectionFill: 'rgba(44, 98, 128, 0.12)',
    selectionBorder: '#2c6280',
    text: '#2f2f2f',
    errorText: '#9c3b2e',
  },
};