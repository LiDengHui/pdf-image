import { test, expect } from "@playwright/test";
import { setup, calls, setState } from "./helpers";

test.beforeEach(async ({ page }) => {
  await setup(page);
});

test("PDF 打印：页码文本 1-3,5 显示打印 4 页", async ({ page }) => {
  await page.goto("/#/pdf/print");
  await setState(page, {
    selectFiles: ["/tmp/print.pdf"],
    pageSizes: Array.from({ length: 10 }, () => ({
      width: 595,
      height: 842,
      rotation: 0,
    })),
  });

  await page
    .getByRole("button", { name: /选择 PDF|选择文件|添加/ })
    .first()
    .click();
  await expect(page.getByText(/共 10 页/)).toBeVisible();

  const pageInput = page.getByPlaceholder("例如 1-3,5");
  await pageInput.fill("1-3,5");
  await pageInput.press("Enter");

  await expect(page.getByRole("button", { name: "打印 4 页" })).toBeVisible();
});

test("Word 转 PDF：执行后显示结果卡片", async ({ page }) => {
  await page.goto("/#/word/to-pdf");
  await setState(page, {
    selectFiles: ["/tmp/report.docx"],
    word2pdfResult: {
      converted: ["/tmp/report.pdf"],
      skipped: ["/tmp/old.pdf"],
    },
  });

  await page
    .getByRole("button", { name: /添加|选择/ })
    .first()
    .click();
  await page.getByRole("button", { name: "开始转换" }).click();

  await expect(page.getByText("生成 1 个，跳过")).toBeVisible();
  const list = await calls(page);
  expect(list.some((c) => c.cmd === "word2pdf")).toBe(true);
});

test("图片裁剪：切换形状进入预览 payload", async ({ page }) => {
  await page.goto("/#/image/crop");
  await setState(page, { selectFiles: ["/tmp/pic.png"] });

  await page.getByRole("button", { name: /添加图片/ }).click();
  await page.locator(".gu-segmented__item", { hasText: "圆形" }).click();
  await page.getByRole("button", { name: "预览结果" }).click();

  const list = await calls(page);
  const preview = [...list]
    .reverse()
    .find((c) => c.cmd === "preview_operation");
  expect(preview).toBeDefined();
  expect(preview.payload.kind).toBe("image_crop");
  expect(preview.payload.crop_type).toBe("circle");
});

test("外观切换：三次点击循环并写入 data-theme 与 localStorage", async ({
  page,
}) => {
  await page.goto("/#/");
  const themeBtn = page.locator(".app-theme");
  await expect(themeBtn).toHaveText("跟随系统");

  await themeBtn.click();
  await expect(themeBtn).toHaveText("浅色");
  // 浅色模式移除 data-theme 属性
  await expect(page.locator("html")).not.toHaveAttribute("data-theme", "dark");

  await themeBtn.click();
  await expect(themeBtn).toHaveText("深色");
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");

  await themeBtn.click();
  await expect(themeBtn).toHaveText("跟随系统");

  const saved = await page.evaluate(() =>
    localStorage.getItem("dhlr:appearance"),
  );
  expect(saved).toBe("system");
});

test("命令面板：⌘K 打开，搜索并回车跳转，Esc 关闭", async ({ page }) => {
  await page.goto("/#/");
  await page.keyboard.press("Control+k");
  const palette = page.getByRole("dialog", { name: "命令面板" });
  await expect(palette).toBeVisible();

  await page.locator(".palette-input input").fill("合并");
  await expect(
    page.locator(".palette-menu .gu-menu__link").first(),
  ).toBeVisible();

  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/#\/pdf\/merge$/);

  // 重新打开并 Esc 关闭
  await page.keyboard.press("Control+k");
  await expect(palette).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(palette).toHaveCount(0);
});

test("命令面板收藏：点收藏按钮后写入 localStorage 并在首页显示", async ({
  page,
}) => {
  await page.goto("/#/pdf/merge");
  await page.keyboard.press("Control+k");
  const palette = page.getByRole("dialog", { name: "命令面板" });
  await expect(palette).toBeVisible();
  await page.locator(".palette-input input").fill("合并");
  await palette.locator(".palette-favorite").first().click();

  const favs = await page.evaluate(() =>
    JSON.parse(localStorage.getItem("dhlr:favorites") || "[]"),
  );
  expect(favs).toContain("/pdf/merge");

  // 首页出现收藏区块
  await page.goto("/#/");
  await expect(page.getByText("收藏", { exact: true })).toBeVisible();
});
