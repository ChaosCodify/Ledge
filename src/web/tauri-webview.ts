// Drag and drop in the browser build.
//
// Tauri reports a dropped file as a path. A browser has no path, so the file is
// kept in memory and gets a made-up path. The app then opens it the usual way.

import { registerFile } from './files';

type Payload =
  | { type: 'over'; position?: { x: number; y: number } }
  | { type: 'drop'; paths: string[]; position?: { x: number; y: number } }
  | { type: 'leave' };

export function getCurrentWebview() {
  return {
    onDragDropEvent: async (handler: (event: { payload: Payload }) => void) => {
      const onOver = (event: DragEvent) => {
        event.preventDefault();
        handler({ payload: { type: 'over' } });
      };
      const onDrop = (event: DragEvent) => {
        event.preventDefault();
        const files = Array.from(event.dataTransfer?.files ?? []);
        if (files.length === 0) return;
        handler({ payload: { type: 'drop', paths: files.map((file) => registerFile(file)) } });
      };
      const onLeave = () => handler({ payload: { type: 'leave' } });

      window.addEventListener('dragover', onOver);
      window.addEventListener('drop', onDrop);
      window.addEventListener('dragleave', onLeave);

      return () => {
        window.removeEventListener('dragover', onOver);
        window.removeEventListener('drop', onDrop);
        window.removeEventListener('dragleave', onLeave);
      };
    },
  };
}
