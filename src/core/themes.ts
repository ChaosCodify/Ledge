// Theme files: users can add their own colours and patterns.
//
// A theme is one JSON file. It carries a base (light or dark), chrome colours
// (CSS variables), canvas colours (the grid palette) and optional images as
// data URLs, which tile on the header, toolbar, status bar and grid.
//
// Keep this small: it runs on weak machines and must not leak memory.

import { PALETTES, ThemePalette } from '../grid/palette';

export interface ThemeImages {
  header?: string;
  toolbar?: string;
  footer?: string;
  grid?: string;
}

export interface ThemeSpec {
  /** File name without `.json`, or a built-in id. */
  id: string;
  name: string;
  base: 'light' | 'dark';
  /** CSS variable overrides for the chrome, e.g. { 'panel-bg': '#f6f1e5' }. */
  colors: Record<string, string>;
  /** Grid palette overrides, e.g. { text: '#3a352c', gridLine: '#ddd4c1' }. */
  canvas: Partial<ThemePalette>;
  images: ThemeImages;
  /** True for the two themes that ship inside the app. */
  builtIn?: boolean;
}

export const THEME_ID_LIGHT = 'soft-light';
export const THEME_ID_DARK = 'dark';

export const BUILT_IN_THEMES: ThemeSpec[] = [
  { id: THEME_ID_LIGHT, name: 'Soft light', base: 'light', colors: {}, canvas: {}, images: {}, builtIn: true },
  { id: THEME_ID_DARK, name: 'Dark', base: 'dark', colors: {}, canvas: {}, images: {}, builtIn: true },
];

/** CSS variables a theme file may set. Anything else is ignored. */
const COLOR_KEYS = new Set([
  'bg-dark',
  'panel-bg',
  'border-color',
  'header-bg',
  'text-main',
  'text-muted',
  'accent-color',
  'accent-light',
  'selection-bg',
  'selection-border',
  'grid-line',
  'header-text',
  'sheet-bg',
  'sheet-text',
]);

const CANVAS_KEYS: Array<keyof ThemePalette> = [
  'bg',
  'sheetBg',
  'gridLine',
  'headerBg',
  'headerLine',
  'headerText',
  'headerTextSelected',
  'headerSelected',
  'cornerBg',
  'activeRing',
  'selectionFill',
  'selectionBorder',
  'text',
  'errorText',
];

const MAX_IMAGE_CHARS = 2_000_000;

function cleanText(value: unknown, limit = 200): string | null {
  return typeof value === 'string' && value.length > 0 && value.length <= limit ? value : null;
}

function cleanImages(raw: unknown): ThemeImages {
  const images: ThemeImages = {};
  if (!raw || typeof raw !== 'object') return images;
  for (const region of ['header', 'toolbar', 'footer', 'grid'] as const) {
    const value = (raw as Record<string, unknown>)[region];
    if (typeof value !== 'string' || value.length > MAX_IMAGE_CHARS) continue;
    // Only image data URLs. A file path or web link will not load, and a link
    // would be a network call, which this app does not do for a theme.
    if (!/^data:image\/[a-z+]+;base64,/i.test(value)) continue;
    images[region] = value;
  }
  return images;
}

/** Read one theme file. Returns null when the text is not a usable theme. */
export function parseThemeFile(id: string, text: string): ThemeSpec | null {
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch {
    return null;
  }
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) return null;
  const data = raw as Record<string, unknown>;
  const name = cleanText(data.name, 60);
  if (!name) return null;
  if (data.base !== 'light' && data.base !== 'dark') return null;

  const colors: Record<string, string> = {};
  if (data.colors && typeof data.colors === 'object') {
    for (const [key, value] of Object.entries(data.colors as Record<string, unknown>)) {
      if (!COLOR_KEYS.has(key)) continue;
      const text2 = cleanText(value, 64);
      if (text2) colors[key] = text2;
    }
  }

  const canvas: Partial<ThemePalette> = {};
  if (data.canvas && typeof data.canvas === 'object') {
    for (const key of CANVAS_KEYS) {
      const value = cleanText((data.canvas as Record<string, unknown>)[key], 64);
      if (value) (canvas as Record<string, string>)[key] = value;
    }
  }

  return { id, name, base: data.base, colors, canvas, images: cleanImages(data.images) };
}

/** Palette for a theme: built-in base colours with the theme's own on top. */
export function paletteFor(theme: ThemeSpec): ThemePalette {
  return { ...PALETTES[theme.base], ...theme.canvas };
}

let activeImageStyle: HTMLStyleElement | null = null;
let appliedColorKeys: string[] = [];

/** Put a theme on the page: chrome colours, chrome images, canvas palette. */
export function applyThemeToDocument(theme: ThemeSpec) {
  const root = document.documentElement;
  root.setAttribute('data-theme', theme.base);

  for (const key of appliedColorKeys) root.style.removeProperty(`--${key}`);
  appliedColorKeys = Object.keys(theme.colors);
  for (const [key, value] of Object.entries(theme.colors)) root.style.setProperty(`--${key}`, value);

  if (!activeImageStyle) {
    activeImageStyle = document.createElement('style');
    activeImageStyle.id = 'theme-images';
    document.head.appendChild(activeImageStyle);
  }
  const rules: string[] = [];
  const tiled = (selector: string, url: string) =>
    rules.push(`${selector}{background-image:url("${url}");background-repeat:repeat;background-size:auto;}`);
  if (theme.images.header) tiled('.app-header', theme.images.header);
  if (theme.images.toolbar) tiled('.ui-bar', theme.images.toolbar);
  if (theme.images.footer) tiled('.footer-bar', theme.images.footer);
  activeImageStyle.textContent = rules.join('\n');
}

/** A JSON file the user can share, with the theme's own values only. */
export function themeToJson(theme: ThemeSpec): string {
  return JSON.stringify(
    {
      name: theme.name,
      base: theme.base,
      colors: theme.colors,
      canvas: theme.canvas,
      images: theme.images,
    },
    null,
    2
  );
}
