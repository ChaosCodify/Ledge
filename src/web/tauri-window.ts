// The window in a browser tab: a page cannot move a real window, so the calls
// that would do that do nothing. The title and the theme still change.

export class LogicalSize {
  constructor(public width: number, public height: number) {}
}

interface PhysicalSize {
  width: number;
  height: number;
  toLogical: (scale: number) => { width: number; height: number };
}

function currentSize(): PhysicalSize {
  const width = window.innerWidth;
  const height = window.innerHeight;
  return { width, height, toLogical: () => ({ width, height }) };
}

let maximized = false;

export function getCurrentWindow() {
  return {
    setTitle: async (title: string) => {
      document.title = title;
    },
    onCloseRequested: async (_handler: (event: { preventDefault: () => void }) => void) => () => {},
    onResized: async (_handler: () => void) => () => {},
    close: async () => window.close(),
    destroy: async () => window.close(),
    minimize: async () => {},
    toggleMaximize: async () => {
      maximized = !maximized;
    },
    isMaximized: async () => maximized,
    outerSize: async () => currentSize(),
    innerSize: async () => currentSize(),
    setSize: async (_size: LogicalSize) => {},
    setTheme: async (_theme: 'light' | 'dark' | null) => {
      document.documentElement.dataset.theme = _theme === 'dark' ? 'dark' : 'light';
    },
    startDragging: async () => {},
    startResizeDragging: async () => {},
  };
}
