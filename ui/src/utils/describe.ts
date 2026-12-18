/** 把命令名 + 参数翻译成用户能读懂的短标题，用于任务列表。 */

function baseName(path: unknown): string {
  if (typeof path !== "string" || !path) return "";
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

function count(value: unknown): number {
  return Array.isArray(value) ? value.length : 0;
}

export function describeCommand(command: string, payload: any): string {
  const p = payload ?? {};
  switch (command) {
    case "pdf2image":
      return p.input ? `PDF 转图片 · ${baseName(p.input)}` : "PDF 转图片";
    case "image2pdf": {
      const n = count(p.inputs);
      return n > 1
        ? `图片转 PDF · ${n} 张`
        : `图片转 PDF · ${baseName(p.inputs?.[0]) || "1 张"}`;
    }
    case "pdf_merge": {
      const n = count(p.inputs);
      return n > 1
        ? `PDF 合并 · ${n} 个文件`
        : `PDF 合并 · ${baseName(p.inputs?.[0])}`;
    }
    case "pdf_split":
      return p.input ? `PDF 拆分 · ${baseName(p.input)}` : "PDF 拆分";
    case "image_merge": {
      const n = count(p.inputs);
      return n > 1
        ? `图片合并 · ${n} 张`
        : `图片合并 · ${baseName(p.inputs?.[0]) || "1 张"}`;
    }
    case "image_crop":
      return p.input ? `图片裁剪 · ${baseName(p.input)}` : "图片裁剪";
    case "md2docx":
      return p.input ? `MD 转 Word · ${baseName(p.input)}` : "MD 转 Word";
    case "md2pdf": {
      const n = count(p.inputs);
      return n > 1
        ? `MD 转 PDF · ${n} 个输入`
        : `MD 转 PDF · ${baseName(p.inputs?.[0])}`;
    }
    case "word2pdf": {
      const n = count(p.inputs);
      if (n > 1) return `Word 转 PDF · ${n} 个文件`;
      const first = p.inputs?.[0];
      return first ? `Word 转 PDF · ${baseName(first)}` : "Word 转 PDF";
    }
    case "pdf_compose":
      return `PDF 页面编辑 · ${count(p.order)} 页`;
    case "pdf_print": {
      const pages = typeof p.pages === "string" ? p.pages.split(",").length : 0;
      return pages ? `打印 · ${pages} 段页码` : "打印 PDF";
    }
    case "add_path":
      return "写入 PATH";
    case "remove_path":
      return "从 PATH 移除";
    default:
      return command;
  }
}
