import {
  Document,
  DocumentCopy,
  Files,
  Picture,
  Collection,
  Crop,
  Setting,
  Monitor,
  AlarmClock,
  Notebook,
  MagicStick,
  Printer,
  Connection,
  DocumentAdd,
  EditPen,
} from "@element-plus/icons-vue";

export interface NavItem {
  path: string;
  label: string;
  icon: unknown;
  /** 补充搜索词：用户可能用这些词找它 */
  keywords: string[];
  desc?: string;
}

export interface NavSection {
  key: string;
  label: string;
  items: NavItem[];
}

export const navSections: NavSection[] = [
  {
    key: "pdf",
    label: "PDF",
    items: [
      {
        path: "/pdf/to-image",
        label: "PDF 转图片",
        icon: Document,
        keywords: ["pdf", "图片", "png", "渲染", "网格"],
      },
      {
        path: "/pdf/merge",
        label: "PDF 合并",
        icon: DocumentCopy,
        keywords: ["pdf", "合并", "拼接", "merge"],
      },
      {
        path: "/pdf/split",
        label: "PDF 拆分",
        icon: Files,
        keywords: ["pdf", "拆分", "分割", "split"],
      },
      {
        path: "/pdf/compose",
        label: "PDF 页面编辑",
        icon: DocumentAdd,
        keywords: ["pdf", "页面", "插入", "删除", "重排", "编辑"],
      },
      {
        path: "/pdf/print",
        label: "PDF 打印",
        icon: Printer,
        keywords: ["pdf", "打印", "print", "选页"],
      },
    ],
  },
  {
    key: "image",
    label: "图片",
    items: [
      {
        path: "/image/to-pdf",
        label: "图片转 PDF",
        icon: Picture,
        keywords: ["图片", "pdf", "合并", "image"],
      },
      {
        path: "/image/merge",
        label: "图片合并",
        icon: Collection,
        keywords: ["图片", "合并", "长图", "拼接"],
      },
      {
        path: "/image/crop",
        label: "图片裁剪",
        icon: Crop,
        keywords: ["图片", "裁剪", "裁切", "crop"],
      },
      {
        path: "/image/crop2",
        label: "图片剪裁二",
        icon: Crop,
        keywords: ["图片", "裁剪", "拖拽", "选区"],
      },
    ],
  },
  {
    key: "doc",
    label: "文档",
    items: [
      {
        path: "/word/to-pdf",
        label: "Word 转 PDF",
        icon: Document,
        keywords: ["word", "docx", "pdf", "批量", "目录"],
      },
      {
        path: "/md/to-docx",
        label: "MD 转 Word",
        icon: EditPen,
        keywords: ["markdown", "md", "word", "docx"],
      },
      {
        path: "/md/to-pdf",
        label: "MD 转 PDF",
        icon: EditPen,
        keywords: ["markdown", "md", "pdf"],
      },
      {
        path: "/md/word-editor",
        label: "Word 与 MD 互转",
        icon: EditPen,
        keywords: ["markdown", "md", "word", "docx", "编辑", "双向"],
      },
    ],
  },
  {
    key: "system",
    label: "系统",
    items: [
      {
        path: "/system",
        label: "环境配置",
        icon: Setting,
        keywords: ["设置", "环境", "pandoc", "浏览器", "配置"],
      },
      {
        path: "/system/process",
        label: "进程管理",
        icon: Monitor,
        keywords: ["进程", "端口", "结束", "kill"],
      },
      {
        path: "/system/schedule",
        label: "作息时间表",
        icon: AlarmClock,
        keywords: ["提醒", "作息", "定时"],
      },
      {
        path: "/system/network-split",
        label: "网络分流",
        icon: Connection,
        keywords: ["网络", "路由", "分流", "网卡"],
      },
    ],
  },
  {
    key: "other",
    label: "其他",
    items: [
      {
        path: "/leave",
        label: "请假登记",
        icon: Notebook,
        keywords: ["请假", "假期", "额度"],
      },
      {
        path: "/demo/dialog",
        label: "弹框示例",
        icon: MagicStick,
        keywords: ["示例", "弹框", "dialog"],
      },
    ],
  },
];

export const allNavItems: NavItem[] = navSections.flatMap((section) =>
  section.items.map((item) => ({ ...item, section: section.label }) as NavItem),
);

export function findNavItem(path: string): NavItem | undefined {
  return allNavItems.find((item) => item.path === path);
}

/** 按标题、路径、关键词做简单的包含匹配；返回按相关度排序的结果。 */
export function searchNav(query: string): NavItem[] {
  const q = query.trim().toLowerCase();
  if (!q) return [];
  const scored = allNavItems
    .map((item) => {
      const label = item.label.toLowerCase();
      let score = 0;
      if (label === q) score = 100;
      else if (label.startsWith(q)) score = 80;
      else if (label.includes(q)) score = 60;
      else if (item.path.toLowerCase().includes(q)) score = 40;
      else if (item.keywords.some((word) => word.toLowerCase().includes(q)))
        score = 30;
      return { item, score };
    })
    .filter((entry) => entry.score > 0);
  scored.sort(
    (a, b) => b.score - a.score || a.item.label.localeCompare(b.item.label),
  );
  return scored.map((entry) => entry.item);
}
