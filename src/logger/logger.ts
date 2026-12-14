// Framework-agnostic logger singleton. Drop-in for any TS/JS stack —
// works in plain browser JS, Tauri/Electron webviews, and Node without imports.
//
// Levels: info | warn | error | success | debug | user
//  - "user" is for messages intended to surface directly to the UI (toasts).

export type LogLevel = 'info' | 'warn' | 'error' | 'success' | 'debug' | 'user';

export interface LogEntry {
  id: number;
  level: LogLevel;
  message: string;
  data?: unknown;
  timestamp: number;
}

/** Order used so subscribers can filter by severity. Lower = more severe (shown first). */
export const LEVEL_SEVERITY: Record<LogLevel, number> = {
  error: 0,
  warn: 1,
  user: 2,
  success: 3,
  info: 4,
  debug: 5,
};

const MAX_LOGS = 2000;

export type Listener = (entry: LogEntry) => void;

class Logger {
  private entries: LogEntry[] = [];
  private nextId: number = 1;
  private listeners: Set<Listener> = new Set();

  /** All retained entries (newest last). */
  get logs(): readonly LogEntry[] {
    return this.entries;
  }

  get length(): number {
    return this.entries.length;
  }

  /** Subscribe to all entries. Returns an unsubscribe function. */
  subscribe(listener: Listener): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  private push(level: LogLevel, message: string, data?: unknown) {
    const entry: LogEntry = {
      id: this.nextId++,
      level,
      message,
      data,
      timestamp: Date.now(),
    };
    this.entries.push(entry);
    if (this.entries.length > MAX_LOGS) {
      this.entries.splice(0, this.entries.length - MAX_LOGS);
    }
    this.mirrorToConsole(entry);
    for (const listener of this.listeners) {
      try {
        listener(entry);
      } catch {
        // listener errors must never break logging
      }
    }
  }

  private mirrorToConsole(entry: LogEntry) {
    const { level, message, data } = entry;
    switch (level) {
      case 'info':
        console.info(`[info] ${message}`, data ?? '');
        break;
      case 'warn':
        console.warn(`[warn] ${message}`, data ?? '');
        break;
      case 'error':
        console.error(`[error] ${message}`, data ?? '');
        break;
      case 'success':
        console.log(`[success] ${message}`, data ?? '');
        break;
      case 'debug':
        console.debug(`[debug] ${message}`, data ?? '');
        break;
      case 'user':
        console.log(`[user] ${message}`, data ?? '');
        break;
    }
  }

  info(message: string, data?: unknown) { this.push('info', message, data); }
  warn(message: string, data?: unknown) { this.push('warn', message, data); }
  error(message: string, data?: unknown) { this.push('error', message, data); }
  success(message: string, data?: unknown) { this.push('success', message, data); }
  debug(message: string, data?: unknown) { this.push('debug', message, data); }
  /** High-signal, user-visible message rendered as a toast. */
  user(message: string, data?: unknown) { this.push('user', message, data); }

  clear() {
    this.entries = [];
  }

  /** Copy all retained entries to the clipboard as plain text. */
  async toClipboard(): Promise<boolean> {
    const text = this.entries
      .map((e) => `${new Date(e.timestamp).toISOString()} [${e.level}] ${e.message}`)
      .join('\n');
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch {
      return false;
    }
  }

  /** Build a report string you can show via toClipboard() or save. */
  toText(): string {
    return this.entries
      .map((e) => `${new Date(e.timestamp).toISOString()} [${e.level}] ${e.message}`)
      .join('\n');
  }
}

export const logger = new Logger();