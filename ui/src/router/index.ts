import { createRouter, createWebHashHistory } from "vue-router";
import type { RouteLocationNormalized } from "vue-router";

declare module "vue-router" {
  interface RouteMeta {
    label?: string;
    group?: string;
    desc?: string;
  }
}

// 路由级代码分割：各视图按需加载，避免打进单个超大 chunk
const PdfToImage = () => import("../views/PdfToImage.vue");
const PdfMerge = () => import("../views/PdfMerge.vue");
const PdfSplit = () => import("../views/PdfSplit.vue");
const PdfPrint = () => import("../views/PdfPrint.vue");
const PdfCompose = () => import("../views/PdfCompose.vue");
const Word2Pdf = () => import("../views/Word2Pdf.vue");
const HomeView = () => import("../views/HomeView.vue");
const Image2Pdf = () => import("../views/Image2Pdf.vue");
const ImageMerge = () => import("../views/ImageMerge.vue");
const ImageCrop = () => import("../views/ImageCrop.vue");
const ImageCrop2 = () => import("../views/ImageCrop2.vue");
const Md2Docx = () => import("../views/Md2Docx.vue");
const Md2Pdf = () => import("../views/Md2Pdf.vue");
const SystemPanel = () => import("../views/SystemPanel.vue");
const ProcessManager = () => import("../views/ProcessManager.vue");
const ScheduleView = () => import("../views/ScheduleView.vue");
const NetworkSplit = () => import("../views/NetworkSplit.vue");
const LeaveView = () => import("../views/LeaveView.vue");
const DialogDemo = () => import("../views/DialogDemo.vue");

export const routes = [
  {
    path: "/",
    name: "home",
    component: HomeView,
    meta: { label: "开始", desc: "拖入文件，或从收藏与侧栏进入具体功能。" },
  },
  {
    path: "/pdf/to-image",
    name: "pdf-to-image",
    component: PdfToImage,
    meta: {
      label: "PDF 转图片",
      group: "PDF 工具",
      desc: "把整份 PDF 渲染成网格长图，或按页导出 PNG。",
    },
  },
  {
    path: "/pdf/merge",
    name: "pdf-merge",
    component: PdfMerge,
    meta: {
      label: "PDF 合并",
      group: "PDF 工具",
      desc: "多个 PDF 按列表顺序合并成一个文件。",
    },
  },
  {
    path: "/pdf/split",
    name: "pdf-split",
    component: PdfSplit,
    meta: {
      label: "PDF 拆分",
      group: "PDF 工具",
      desc: "按页码标记把一个 PDF 拆成多个文件。",
    },
  },
  {
    path: "/pdf/compose",
    name: "pdf-compose",
    component: PdfCompose,
    meta: {
      label: "PDF 页面编辑",
      group: "PDF 工具",
      desc: "两个 PDF 并排浏览，把任意页插入结果、调序或删除，另存为新文件。",
    },
  },
  {
    path: "/pdf/print",
    name: "pdf-print",
    component: PdfPrint,
    meta: {
      label: "PDF 打印",
      group: "PDF 工具",
      desc: "勾选要打印的页，预览确认后只打印选中页。",
    },
  },
  {
    path: "/image/to-pdf",
    name: "image-to-pdf",
    component: Image2Pdf,
    meta: {
      label: "图片转 PDF",
      group: "图片工具",
      desc: "多张图片合成一个 PDF，可指定纸张与 DPI。",
    },
  },
  {
    path: "/image/merge",
    name: "image-merge",
    component: ImageMerge,
    meta: {
      label: "图片合并",
      group: "图片工具",
      desc: "按顺序把多张图片纵向拼成一张长图。",
    },
  },
  {
    path: "/image/crop",
    name: "image-crop",
    component: ImageCrop,
    meta: {
      label: "图片裁剪",
      group: "图片工具",
      desc: "按矩形、圆形或椭圆裁剪单张图片。",
    },
  },
  {
    path: "/image/crop2",
    name: "image-crop2",
    component: ImageCrop2,
    meta: {
      label: "图片剪裁二",
      group: "图片工具",
      desc: "可视化拖拽选区后再裁剪。",
    },
  },
  {
    path: "/word/to-pdf",
    name: "word-to-pdf",
    component: Word2Pdf,
    meta: {
      label: "Word 转 PDF",
      group: "文档",
      desc: "单个或整个目录批量转换，PDF 与源文件同名同目录。",
    },
  },
  {
    path: "/md/to-docx",
    name: "md-to-docx",
    component: Md2Docx,
    meta: {
      label: "Markdown 转 Word",
      group: "文档",
      desc: "Markdown 转 docx，保留公式与 mermaid 图。",
    },
  },
  {
    path: "/md/to-pdf",
    name: "md-to-pdf",
    component: Md2Pdf,
    meta: {
      label: "Markdown 转 PDF",
      group: "文档",
      desc: "Markdown、Word、图片合并排版后输出 PDF。",
    },
  },
  {
    path: "/system",
    name: "system",
    component: SystemPanel,
    meta: { label: "环境配置", group: "系统" },
  },
  {
    path: "/system/process",
    name: "process-manager",
    component: ProcessManager,
    meta: { label: "进程管理", group: "系统" },
  },
  {
    path: "/system/schedule",
    name: "system-schedule",
    component: ScheduleView,
    meta: { label: "作息时间表", group: "系统" },
  },
  {
    path: "/system/network-split",
    name: "network-split",
    component: NetworkSplit,
    meta: { label: "网络分流", group: "系统" },
  },
  {
    path: "/leave",
    name: "leave",
    component: LeaveView,
    meta: { label: "请假登记", group: "假期管理" },
  },
  {
    path: "/demo/dialog",
    name: "dialog-demo",
    component: DialogDemo,
    meta: { label: "弹框示例", group: "组件示例" },
  },
  // 旧路径兼容重定向
  { path: "/pdf2image", redirect: "/pdf/to-image" },
  { path: "/image2pdf", redirect: "/image/to-pdf" },
  { path: "/pdftools", redirect: "/pdf/merge" },
  { path: "/imagetools", redirect: "/image/merge" },
];

// 全局状态引用（由 App.vue 注入）
let _isRunning = () => false;
let _setStatus: ((tone: any, title: string, detail: string) => void) | null =
  null;

export function setRouteGuards(
  isRunning: () => boolean,
  setStatus: (tone: any, title: string, detail: string) => void,
) {
  _isRunning = isRunning;
  _setStatus = setStatus;
}

const router = createRouter({
  history: createWebHashHistory(),
  routes,
});

// 导航守卫：执行中时阻止离开（vue-router 5 起用返回值代替 next 回调）
router.beforeEach(
  (_to: RouteLocationNormalized, _from: RouteLocationNormalized) => {
    if (_isRunning()) {
      if (_setStatus) {
        _setStatus(
          "error",
          "操作被阻止",
          "任务正在执行中，请等待完成后再切换页面。",
        );
      }
      return false;
    }
    return true;
  },
);

export default router;
