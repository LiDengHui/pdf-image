import type { PageSizeInfo, PanelPage } from "./pageList";

export interface FileSignature {
  mtime: number;
  size: number;
}

export interface DocState {
  path: string;
  workPath: string;
  signature: FileSignature | null;
  label: string;
  sizes: PageSizeInfo[];
  pages: PanelPage[];
  dirty: boolean;
}

export interface RenderedPageDto {
  path: string;
  width: number;
  height: number;
}

export interface PreviewState {
  src: string;
  label: string;
  loading: boolean;
  zoom: number;
  box: HTMLDivElement | null;
  visible: boolean;
}

export const THUMB_WIDTH = 400;
export const PREVIEW_MAX_WIDTH = 2400;
