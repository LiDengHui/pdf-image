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

export const COLUMNS = 5;
export const THUMB_WIDTH = 400;
export const PREVIEW_MAX_WIDTH = 2400;
