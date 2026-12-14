// Toast + Shell debug UI. Subscribes to the logger singleton and renders
// two things:
//  1. A transient toast (top-right) for high-signal user messages.
//  2. A collapsible "shell" panel (bottom-right) with the full log stream.
//
// Framework-agnostic: pure DOM, no dependencies.

import { logger, LogEntry, LogLevel } from '../logger/logger';
import { invoke } from '@tauri-apps/api/core';

const TOAST_DURATION_MS = 3500;
const TOAST_STACK_LIMIT = 4;

const LEVEL_CLASS: Record<LogLevel, string> = {
  info: 'toast-info',
  warn: 'toast-warn',
  error: 'toast-error',
  success: 'toast-success',
  debug: 'toast-debug',
  user: 'toast-user',
};

export class DebugShell {
  private static instance: DebugShell | null = null;

  private toastStack: HTMLDivElement;
  private shell: HTMLDivElement;
  private shellLog: HTMLDivElement;
  private shellToggle: HTMLButtonElement;
  private shellCopyBtn: HTMLButtonElement;
  private shellClearBtn: HTMLButtonElement;
  private shellCount: HTMLSpanElement;
  private shellVisible: boolean = false;
  private visibleCount: number = 0;
  private filter: LogLevel | 'all' = 'all';

  private constructor(container: HTMLElement) {
    this.toastStack = document.createElement('div');
    this.toastStack.className = 'toast-stack';

    this.shell = document.createElement('div');
    this.shell.className = 'debug-shell';

    const header = document.createElement('div');
    header.className = 'debug-shell-header';

    const title = document.createElement('span');
    title.className = 'debug-shell-title';
    title.textContent = 'Debug Shell';

    this.shellCount = document.createElement('span');
    this.shellCount.className = 'debug-shell-count';

    this.shellToggle = this.makeBtn('Toggle (Ctrl+` )', 'debug-shell-toggle');
    this.shellCopyBtn = this.makeBtn('Copy', 'debug-shell-copy');
    this.shellClearBtn = this.makeBtn('Clear', 'debug-shell-clear');
    this.shellClearBtn.addEventListener('click', () => {
      logger.clear();
      this.renderShell();
    });
    this.shellCopyBtn.addEventListener('click', async () => {
      const ok = await logger.toClipboard();
      this.pushToast(ok ? 'Logs copied to clipboard' : 'Clipboard unavailable', ok ? 'success' : 'error');
    });

    // Filter dropdown
    const filterSelect = document.createElement('select');
    filterSelect.className = 'debug-shell-filter';
    const opts: Array<LogLevel | 'all'> = ['all', 'error', 'warn', 'user', 'success', 'info', 'debug'];
    for (const opt of opts) {
      const o = document.createElement('option');
      o.value = opt;
      o.textContent = opt === 'all' ? 'all levels' : opt;
      if (opt === this.filter) o.selected = true;
      filterSelect.appendChild(o);
    }
    filterSelect.addEventListener('change', () => {
      this.filter = filterSelect.value as LogLevel | 'all';
      this.renderShell();
    });

    header.append(title, this.shellCount, filterSelect, this.shellCopyBtn, this.shellClearBtn, this.shellToggle);

    this.shellLog = document.createElement('div');
    this.shellLog.className = 'debug-shell-log';

    this.shell.append(header, this.shellLog);
    container.append(this.toastStack, this.shell);

    this.subscribe();

    // Keyboard: Ctrl+` toggles shell
    window.addEventListener('keydown', (e) => {
      if ((e.ctrlKey || e.metaKey) && e.key === '`') {
        e.preventDefault();
        this.toggleShell();
      }
    });
  }

  static init(container?: HTMLElement): DebugShell {
    if (!DebugShell.instance) {
      const host = container || document.body;
      DebugShell.instance = new DebugShell(host);
    }
    return DebugShell.instance;
  }

  static get(): DebugShell | null {
    return DebugShell.instance;
  }

  /** Open the shell panel (no-op if already open). */
  open() {
    if (!this.shellVisible) this.toggleShell();
  }

  /** Write the full log to a file via the backend. Returns the file path. */
  async saveToFile(): Promise<string | null> {
    try {
      const text = logger.toText();
      const path: string = await invoke('save_debug_log', { content: text });
      return path;
    } catch (err) {
      logger.error('Failed to save log file', err);
      return null;
    }
  }

  private makeBtn(label: string, className: string): HTMLButtonElement {
    const btn = document.createElement('button');
    btn.className = className;
    btn.textContent = label;
    return btn;
  }

  private subscribe() {
    logger.subscribe((entry) => {
      // Show a toast for high-signal levels
      if (entry.level === 'user' || entry.level === 'error' || entry.level === 'success' || entry.level === 'warn') {
        this.pushToast(entry.message, entry.level);
      }
      // Shell live-updates only when visible
      if (this.shellVisible) {
        this.appendShellRow(entry);
        this.pruneShellRows();
      }
      this.updateCount();
    });
  }

  private updateCount() {
    this.shellCount.textContent = `${logger.length} logs`;
  }

  private matchesFilter(entry: LogEntry): boolean {
    return this.filter === 'all' || entry.level === this.filter;
  }

  private renderShell() {
    this.shellLog.innerHTML = '';
    this.visibleCount = 0;
    for (const entry of logger.logs) {
      if (!this.matchesFilter(entry)) continue;
      this.appendShellRow(entry);
    }
    this.pruneShellRows();
  }

  private appendShellRow(entry: LogEntry) {
    if (!this.matchesFilter(entry)) return;
    const row = document.createElement('div');
    row.className = `shell-row shell-row-${entry.level}`;
    const time = new Date(entry.timestamp).toLocaleTimeString();
    const badge = document.createElement('span');
    badge.className = 'shell-badge';
    badge.textContent = entry.level.toUpperCase();
    const msg = document.createElement('span');
    msg.className = 'shell-message';
    msg.textContent = `${time} ${entry.message}`;
    row.append(badge, msg);
    this.shellLog.appendChild(row);
    this.visibleCount++;
  }

  private pruneShellRows() {
    while (this.shellLog.childElementCount > 500) {
      this.shellLog.removeChild(this.shellLog.firstChild!);
    }
  }

  private toggleShell() {
    this.shellVisible = !this.shellVisible;
    this.shell.classList.toggle('open', this.shellVisible);
    if (this.shellVisible) {
      this.renderShell();
      this.shellLog.scrollTop = this.shellLog.scrollHeight;
    }
  }

  private pushToast(message: string, level: LogLevel) {
    const toast = document.createElement('div');
    toast.className = `toast ${LEVEL_CLASS[level]}`;
    toast.textContent = message;

    // Keep at most N toasts visible at once
    while (this.toastStack.childElementCount >= TOAST_STACK_LIMIT) {
      this.toastStack.removeChild(this.toastStack.firstChild!);
    }

    this.toastStack.appendChild(toast);
    requestAnimationFrame(() => toast.classList.add('show'));

    setTimeout(() => {
      toast.classList.remove('show');
      setTimeout(() => toast.remove(), 300);
    }, TOAST_DURATION_MS);
  }
}

export function initDebugShell(): DebugShell {
  return DebugShell.init();
}