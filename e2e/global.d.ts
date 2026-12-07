export {};

declare global {
  interface Window {
    __E2E_CALLS__: { cmd: string; payload: any }[];
    __E2E_STATE__: {
      selectFiles: string[];
      savePath: string | null;
      folder: string | null;
      pageSizes: { width: number; height: number; rotation: number }[];
      rendered: {
        path: string;
        width: number;
        height: number;
        cached: boolean;
      };
      block: string[];
      _release: (() => void) | null;
      fail: Record<string, string>;
      signatures: Record<string, { mtime: number; size: number }>;
      word2pdfResult: { converted: string[]; skipped: string[] };
      outputs: Record<string, string>;
    };
    __E2E_EMIT__: (event: string, payload: unknown) => void;
    __TAURI_INTERNALS__: unknown;
  }
}
