import { test, expect } from "@playwright/test";
import { setup, setState } from "./helpers";

test.beforeEach(async ({ page }) => {
  await setup(page);
});

test("首页选 PDF 后推荐卡片可路由到 PDF 合并并带入文件", async ({ page }) => {
  await page.goto("/#/");
  await setState(page, { selectFiles: ["/tmp/report.pdf"] });

  await page.getByRole("button", { name: "选择文件" }).click();

  // 出现推荐卡片（PDF 类型 → 4 个建议）；用 .home-card 限定，避免与侧栏导航同名按钮冲突
  const mergeCard = page.locator(".home-card").filter({ hasText: "PDF 合并" });
  await expect(mergeCard).toBeVisible();

  await mergeCard.click();
  await expect(page).toHaveURL(/#\/pdf\/merge$/);

  // handoff 写入了 sessionStorage
  const inputs = await page.evaluate(() =>
    JSON.parse(sessionStorage.getItem("dhlr:pdfMerge.inputs") || "[]"),
  );
  expect(inputs).toContain("/tmp/report.pdf");

  // 目标页输入框显示该文件
  await expect(page.locator(".sortable-file-list")).toContainText("report.pdf");
});

test("首页选图片后推荐卡片路由到图片合并", async ({ page }) => {
  await page.goto("/#/");
  await setState(page, { selectFiles: ["/tmp/photo.png"] });

  await page.getByRole("button", { name: "选择文件" }).click();
  const card = page.locator(".home-card").filter({ hasText: "图片合并" });
  await expect(card).toBeVisible();
  await card.click();

  await expect(page).toHaveURL(/#\/image\/merge$/);
  const inputs = await page.evaluate(() =>
    JSON.parse(sessionStorage.getItem("dhlr:imgMerge.inputs") || "[]"),
  );
  expect(inputs).toContain("/tmp/photo.png");
});

test("首页选 Word 后推荐卡片路由到 Word 转 PDF", async ({ page }) => {
  await page.goto("/#/");
  await setState(page, { selectFiles: ["/tmp/doc.docx"] });

  await page.getByRole("button", { name: "选择文件" }).click();
  const card = page.locator(".home-card").filter({ hasText: "Word 转 PDF" });
  await expect(card).toBeVisible();
  await card.click();

  await expect(page).toHaveURL(/#\/word\/to-pdf$/);
  const inputs = await page.evaluate(() =>
    JSON.parse(sessionStorage.getItem("dhlr:word2pdf.inputs") || "[]"),
  );
  expect(inputs).toContain("/tmp/doc.docx");
});

test("首页'直接浏览功能'跳转不携带文件", async ({ page }) => {
  await page.goto("/#/");
  await page.getByRole("button", { name: "直接浏览功能" }).click();
  await expect(page).toHaveURL(/#\/pdf\/to-image$/);
});
