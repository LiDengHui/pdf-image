export interface PageSizeInfo {
  width: number;
  height: number;
  rotation?: number;
}

export type PanelPage =
  | { id: number; kind: "pdf"; sourceDoc: 0 | 1; page: number }
  | { id: number; kind: "image"; path: string };

export type DropMode = "before" | "after";

export interface DropTarget {
  doc: number;
  index: number;
  mode: DropMode;
}
