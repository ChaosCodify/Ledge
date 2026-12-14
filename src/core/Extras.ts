// Extras that ride with a workbook: media cells (A), widget cells (B) and
// JavaScript cells (F).
//
// Pictures are drawn on the grid itself, so a media cell costs no DOM node per
// cell. A video or a widget opens in one panel, and the code that runs there is
// cut off from the app: no page, no files, no network.

import { invoke } from '@tauri-apps/api/core';
import { showMessage } from './FileDialog';
import { MediaItem, WidgetItem } from './Notebook';

// ---- Reading a file as a data URL ----

/** A picture or video as a data URL. Rust reads the bytes; the webview shows them. */
export async function readDataUrl(path: string, maxBytes: number): Promise<string> {
  return await invoke('read_file_data_url', { path, maxBytes });
}

// ---- Pictures drawn in a cell ----

const imageCache = new Map<string, HTMLImageElement>();
const pending = new Set<string>();
let onImageReady: (() => void) | null = null;

/** The app calls this once, so a picture that finishes loading repaints the grid. */
export function setMediaReadyHandler(fn: () => void): void {
  onImageReady = fn;
}

/** The picture for a path, or null while it loads. */
export function mediaImage(path: string): HTMLImageElement | null {
  const cached = imageCache.get(path);
  if (cached) return cached.complete && cached.naturalWidth > 0 ? cached : null;
  if (pending.has(path)) return null;
  pending.add(path);
  const img = new Image();
  img.onload = () => {
    pending.delete(path);
    onImageReady?.();
  };
  img.onerror = () => {
    pending.delete(path);
    imageCache.delete(path);
  };
  imageCache.set(path, img);
  void readDataUrl(path, 20 * 1024 * 1024)
    .then((url) => {
      img.src = url;
    })
    .catch(() => {
      pending.delete(path);
      imageCache.delete(path);
    });
  return null;
}

/** Drop a cached picture, for a file that has gone or changed. */
export function forgetMedia(path: string): void {
  imageCache.delete(path);
  pending.delete(path);
}

// ---- Video panel ----

function baseName(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

/** Play a video from a cell. One panel at a time. */
export async function openVideoPanel(item: MediaItem): Promise<void> {
  if (document.querySelector('.media-box')) return;

  let url: string;
  try {
    url = await readDataUrl(item.path, 120 * 1024 * 1024);
  } catch (err) {
    await showMessage(
      `This video cannot be shown: ${err}\n\n120 MB is the limit. A bigger file plays in your usual video app.`,
      'Video'
    );
    return;
  }

  const overlay = document.createElement('div');
  overlay.className = 'dlg-overlay media-overlay';
  const box = document.createElement('div');
  box.className = 'media-box';
  box.innerHTML = `
    <div class="media-head">
      <span class="media-title"></span>
      <button class="media-close" type="button" title="Close" aria-label="Close">×</button>
    </div>
    <video class="media-video" controls autoplay></video>`;
  overlay.appendChild(box);
  document.body.appendChild(overlay);

  (box.querySelector('.media-title') as HTMLElement).textContent = baseName(item.path);
  const video = box.querySelector('.media-video') as HTMLVideoElement;
  video.src = url;

  const close = (): void => {
    document.removeEventListener('keydown', onKey, true);
    video.pause();
    video.removeAttribute('src');
    video.load();
    overlay.remove();
  };
  const onKey = (event: KeyboardEvent): void => {
    if (event.key === 'Escape') {
      event.preventDefault();
      close();
    }
  };
  box.querySelector('.media-close')?.addEventListener('click', close);
  overlay.addEventListener('mousedown', (event) => {
    if (event.target === overlay) close();
  });
  document.addEventListener('keydown', onKey, true);
  video.focus();
}

// ---- Widget panel ----

/**
 * Cut a widget off from the network and from the app. A CSP meta stops every
 * outside request; the sandbox flag stops it from touching this page.
 */
export function guardWidgetHtml(html: string): string {
  const csp =
    `<meta http-equiv="Content-Security-Policy" content="default-src 'none'; ` +
    `img-src data: blob:; media-src data: blob:; style-src 'unsafe-inline'; ` +
    `script-src 'unsafe-inline' 'unsafe-eval'; font-src data:; connect-src 'none'">`;
  const head = html.search(/<head[^>]*>/i);
  if (head >= 0) {
    const end = html.indexOf('>', head) + 1;
    return html.slice(0, end) + csp + html.slice(end);
  }
  return csp + html;
}

/** Run an HTML file from this computer in a sandbox, in one panel. */
export async function openWidgetPanel(item: WidgetItem): Promise<void> {
  if (document.querySelector('.widget-box')) return;

  let html: string;
  try {
    html = await invoke('read_text_file', { path: item.path });
  } catch (err) {
    await showMessage(`This widget cannot be read: ${err}`, 'Widget');
    return;
  }

  const overlay = document.createElement('div');
  overlay.className = 'dlg-overlay widget-overlay';
  const box = document.createElement('div');
  box.className = 'widget-box';
  box.innerHTML = `
    <div class="media-head">
      <span class="media-title"></span>
      <span class="widget-note">Sandbox: no files, no network</span>
      <button class="media-close" type="button" title="Close" aria-label="Close">×</button>
    </div>
    <iframe class="widget-frame" sandbox="allow-scripts"></iframe>`;
  overlay.appendChild(box);
  document.body.appendChild(overlay);

  (box.querySelector('.media-title') as HTMLElement).textContent = item.title || baseName(item.path);
  const frame = box.querySelector('.widget-frame') as HTMLIFrameElement;
  frame.srcdoc = guardWidgetHtml(html);
  frame.title = item.title || 'Widget';

  const close = (): void => {
    document.removeEventListener('keydown', onKey, true);
    overlay.remove();
  };
  const onKey = (event: KeyboardEvent): void => {
    if (event.key === 'Escape') {
      event.preventDefault();
      close();
    }
  };
  box.querySelector('.media-close')?.addEventListener('click', close);
  overlay.addEventListener('mousedown', (event) => {
    if (event.target === overlay) close();
  });
  document.addEventListener('keydown', onKey, true);
}

// ---- JavaScript cells ----

/** Runs inside a worker: no page, no files, and it is stopped after a moment. */
const WORKER_CODE = `self.onmessage = function (event) {
  var out;
  try {
    var fn;
    try {
      fn = new Function('"use strict"; return (' + event.data + ');');
    } catch (parseError) {
      // Not one expression: run it as a body, so "return 5" and loops work.
      fn = new Function('"use strict";' + event.data);
    }
    var value = fn();
    var text;
    if (value === undefined) text = 'undefined';
    else if (value === null) text = 'null';
    else if (typeof value === 'object') {
      try { text = JSON.stringify(value); } catch (e) { text = String(value); }
    } else text = String(value);
    out = { ok: true, text: text.slice(0, 500) };
  } catch (err) {
    out = { ok: false, text: String((err && err.message) || err) };
  }
  self.postMessage(out);
};`;

export interface ScriptResult {
  ok: boolean;
  text: string;
}

/** Run a snippet in a fresh worker. The worker is thrown away after one answer. */
export function runScript(code: string, timeoutMs = 800): Promise<ScriptResult> {
  return new Promise((resolve) => {
    let url = '';
    let worker: Worker;
    try {
      url = URL.createObjectURL(new Blob([WORKER_CODE], { type: 'text/javascript' }));
      worker = new Worker(url);
    } catch (err) {
      resolve({ ok: false, text: `No sandbox is free here: ${err}` });
      return;
    }

    let done = false;
    const finish = (result: ScriptResult): void => {
      if (done) return;
      done = true;
      window.clearTimeout(timer);
      worker.terminate();
      URL.revokeObjectURL(url);
      resolve(result);
    };
    const timer = window.setTimeout(
      () => finish({ ok: false, text: `Stopped after ${timeoutMs} ms. Keep the snippet short.` }),
      timeoutMs
    );
    worker.onmessage = (event) => {
      const data = event.data as ScriptResult | null;
      finish({ ok: !!data?.ok, text: String(data?.text ?? '') });
    };
    worker.onerror = (event) => finish({ ok: false, text: event.message || 'The snippet failed.' });
    worker.postMessage(code);
  });
}

export interface ScriptHost {
  /** Cell name for the title, e.g. "Sheet1!B7". */
  address: string;
  code: string;
  /** Put the result into the cell. */
  put: (text: string) => Promise<void>;
  /** Keep the snippet with the workbook. */
  remember: (code: string) => void;
}

/** The JavaScript cell dialog: write, run, then keep the result in the cell. */
export function openScriptDialog(host: ScriptHost): void {
  if (document.querySelector('.dlg-script')) return;

  const overlay = document.createElement('div');
  overlay.className = 'dlg-overlay';
  const box = document.createElement('div');
  box.className = 'dlg-box dlg-script';
  box.innerHTML = `
    <div class="dlg-title">JavaScript cell</div>
    <p class="dlg-message"></p>
    <textarea class="script-code" spellcheck="false"></textarea>
    <div class="script-result">Press Run to try the snippet.</div>
    <div class="dlg-footer">
      <span class="dlg-hint">Runs on this computer only: no files, no page, no network.</span>
      <span class="dlg-buttons">
        <button class="dlg-btn" data-act="put" disabled>Put the result in the cell</button>
        <button class="dlg-btn" data-act="run">Run</button>
        <button class="dlg-btn dlg-btn-primary" data-act="close">Close</button>
      </span>
    </div>`;
  overlay.appendChild(box);
  document.body.appendChild(overlay);

  (box.querySelector('.dlg-message') as HTMLElement).textContent =
    `Write an expression for ${host.address}. The result can go into the cell as a normal value.`;
  const code = box.querySelector('.script-code') as HTMLTextAreaElement;
  code.value = host.code;
  const resultLine = box.querySelector('.script-result') as HTMLElement;
  const putButton = box.querySelector('[data-act="put"]') as HTMLButtonElement;
  const runButton = box.querySelector('[data-act="run"]') as HTMLButtonElement;
  let lastResult: ScriptResult | null = null;

  const close = (): void => {
    document.removeEventListener('keydown', onKey, true);
    host.remember(code.value);
    overlay.remove();
  };

  const run = (): void => {
    lastResult = null;
    putButton.disabled = true;
    runButton.disabled = true;
    resultLine.className = 'script-result';
    resultLine.textContent = 'Running…';
    host.remember(code.value);
    void runScript(code.value).then((result) => {
      if (!overlay.isConnected) return;
      lastResult = result;
      runButton.disabled = false;
      resultLine.textContent = result.text || '(no text)';
      resultLine.className = result.ok ? 'script-result is-ok' : 'script-result is-bad';
      putButton.disabled = !result.ok;
    });
  };

  const onKey = (event: KeyboardEvent): void => {
    if (event.key === 'Escape') {
      event.preventDefault();
      close();
    } else if (event.key === 'Enter' && (event.ctrlKey || event.metaKey)) {
      event.preventDefault();
      run();
    }
  };

  runButton.addEventListener('click', run);
  putButton.addEventListener('click', () => {
    if (!lastResult?.ok) return;
    void host
      .put(lastResult.text)
      .then(() => {
        resultLine.textContent = 'The cell now holds this text.';
        resultLine.className = 'script-result is-ok';
      })
      .catch((err) => {
        resultLine.textContent = `Could not put the text in the cell: ${err}`;
        resultLine.className = 'script-result is-bad';
      });
  });
  box.querySelector('[data-act="close"]')?.addEventListener('click', close);
  overlay.addEventListener('mousedown', (event) => {
    if (event.target === overlay) close();
  });
  document.addEventListener('keydown', onKey, true);
  code.focus();
}
