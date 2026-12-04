/** 首页把用户选中的文件"带进"目标页面：写入各页面的 sessionStorage 输入键，再跳转。 */

export type FileKind = "pdf" | "word" | "markdown" | "image" | "other";

export function kindOf(path: string): FileKind {
  const lower = path.toLowerCase();
  if (lower.endsWith(".pdf")) return "pdf";
  if (lower.endsWith(".docx")) return "word";
  if (
    lower.endsWith(".md") ||
    lower.endsWith(".markdown") ||
    lower.endsWith(".txt")
  ) {
    return "markdown";
  }
  if (/\.(png|jpe?g|svg|webp|bmp|gif)$/.test(lower)) return "image";
  return "other";
}

interface Slot {
  /** sessionStorage 键；`useSessionState` 会在页面挂载时读取同一个键。 */
  key: string;
  /** 单值页面只取第一个匹配文件。 */
  multi: boolean;
  accepts: FileKind[];
}

const SLOTS: Record<string, Slot> = {
  "/pdf/to-image": { key: "p2i.inputs", multi: true, accepts: ["pdf"] },
  "/pdf/merge": { key: "pdfMerge.inputs", multi: true, accepts: ["pdf"] },
  "/pdf/split": { key: "pdfSplit.inputs", multi: true, accepts: ["pdf"] },
  "/pdf/print": { key: "pdfPrint.input", multi: false, accepts: ["pdf"] },
  "/pdf/compose": { key: "pdfCompose.pending", multi: true, accepts: ["pdf"] },
  "/image/to-pdf": { key: "i2p.inputs", multi: true, accepts: ["image"] },
  "/image/merge": { key: "imgMerge.inputs", multi: true, accepts: ["image"] },
  "/image/crop": { key: "imgCrop.inputs", multi: true, accepts: ["image"] },
  "/md/to-docx": { key: "md2docx.inputs", multi: true, accepts: ["markdown"] },
  "/md/to-pdf": {
    key: "md2pdf.inputs",
    multi: true,
    accepts: ["markdown", "word", "image"],
  },
  "/word/to-pdf": { key: "word2pdf.inputs", multi: true, accepts: ["word"] },
};

/** 该页面接受的、当前文件里能对上的那些路径。 */
export function compatiblePaths(route: string, paths: string[]): string[] {
  const slot = SLOTS[route];
  if (!slot) return [];
  return paths.filter((path) => slot.accepts.includes(kindOf(path)));
}

/** 写入目标页的输入，返回是否带过去（没有匹配文件时返回 false）。 */
export function handoff(route: string, paths: string[]): boolean {
  const slot = SLOTS[route];
  if (!slot) return false;
  const matched = compatiblePaths(route, paths);
  if (matched.length === 0) return false;
  const value = slot.multi ? matched : matched[0];
  try {
    sessionStorage.setItem(`dhlr:${slot.key}`, JSON.stringify(value));
    // 单独的提示标记，被目标页读取后立即删除
    sessionStorage.setItem(
      `dhlr:handoff:${slot.key}`,
      JSON.stringify(matched.length),
    );
  } catch {
    return false;
  }
  return true;
}
