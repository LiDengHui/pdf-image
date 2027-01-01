export interface PageSizeDto {
  width: number;
  height: number;
  rotation: number;
}

export interface RenderedPageDto {
  path: string;
  width: number;
  height: number;
  cached: boolean;
}

export interface PrintResultDto {
  printed_pages: number;
  printer: string | null;
  silent: boolean;
  hint: string | null;
}

export type Orientation = "auto" | "portrait" | "landscape";
export type PaperSize = "auto" | "a4" | "letter" | "a3";
export type ScaleMode = "fit" | "shrink" | "actual";

export interface PageRule {
  pages: string;
  orientation: Orientation;
  paper: PaperSize;
  scale: ScaleMode;
  margin_mm: number;
}

export interface OrientationRule {
  pages: string;
  orientation: "portrait" | "landscape";
}

export const COLUMNS = 5;
export const THUMB_WIDTH = 400;
export const PREVIEW_MAX_WIDTH = 2400;
