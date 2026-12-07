import { test, expect, type Page } from "@playwright/test";
import { TAURI_MOCK } from "./tauri-mock";

test.beforeEach(async ({ page }) => {
  await page.addInitScript(TAURI_MOCK);
});

async function gotoCompose(page: Page) {
  await page.goto("/#/pdf/compose");
  await expect(page.locator(".doc-panel")).toHaveCount(2);
}

function calls(page: Page) {
  return page.evaluate(() => window.__E2E_CALLS__);
}

function setState(page: Page, patch: Record<string, unknown>) {
  return page.evaluate((p) => Object.assign(window.__E2E_STATE__, p), patch);
}

/** 点击指定面板的选择/更换按钮 */
async function loadDocInto(page: Page, panel: 0 | 1) {
  const head = page.locator(".doc-panel").nth(panel).locator(".doc-head");
  const choose = head.getByRole("button", { name: /选择|更换/ });
  await choose.click();
}

test("PDF 页面编辑：左右面板各有独立保存按钮", async ({ page }) => {
  await gotoCompose(page);
  await setState(page, {
    selectFiles: ["/tmp/left.pdf", "/tmp/right.pdf"],
  });

  await loadDocInto(page, 0);
  await loadDocInto(page, 1);
  await expect(page.locator(".doc-panel").nth(0)).toContainText("left.pdf");
  await expect(page.locator(".doc-panel").nth(1)).toContainText("right.pdf");

  // 每侧都有“保存”按钮
  const saveButtons = page
    .locator(".doc-head")
    .getByRole("button", { name: "保存" });
  await expect(saveButtons).toHaveCount(2);
});

test("保存左侧时只提交左文档计划", async ({ page }) => {
  await gotoCompose(page);
  await setState(page, {
    selectFiles: ["/tmp/left.pdf", "/tmp/right.pdf"],
    savePath: "/tmp/left-copy.pdf",
  });

  await loadDocInto(page, 0);
  await loadDocInto(page, 1);
  await page
    .locator(".doc-panel")
    .nth(0)
    .getByRole("button", { name: "保存" })
    .click();

  await expect(page.getByText("正在保存「左」文档")).toBeVisible();
  await page.getByRole("button", { name: /另存为新文件/ }).click();

  const list = await calls(page);
  const saveCall = [...list]
    .reverse()
    .find((c) => c.cmd === "pdf_compose_save");
  expect(saveCall).toBeDefined();
  expect(saveCall.payload.left).toBeTruthy();
  expect(saveCall.payload.right).toBeFalsy();
  expect(saveCall.payload.backup).toBe(false);
});

test("保存右侧时只保存右文档（另存为新文件）", async ({ page }) => {
  await gotoCompose(page);
  await setState(page, {
    selectFiles: ["/tmp/right.pdf"],
    savePath: "/tmp/right-copy.pdf",
  });

  await loadDocInto(page, 1);
  await page
    .locator(".doc-panel")
    .nth(1)
    .getByRole("button", { name: "保存" })
    .click();

  await expect(page.getByText("正在保存「右」文档")).toBeVisible();
  await page.getByRole("button", { name: /另存为新文件/ }).click();

  const list = await calls(page);
  const saveCall = [...list]
    .reverse()
    .find((c) => c.cmd === "pdf_compose_save");
  expect(saveCall).toBeDefined();
  expect(saveCall.payload.left).toBeFalsy();
  expect(saveCall.payload.right).toBeTruthy();
  // 已载入文档另存为新文件：自动生成同名后缀 +1
  expect(saveCall.payload.right.output).toBe("/tmp/right1.pdf");
  expect(saveCall.payload.backup).toBe(false);
});

test("新建文档保存时 select_save_file 使用驼峰参数 defaultName", async ({
  page,
}) => {
  await gotoCompose(page);
  await setState(page, {
    selectFiles: ["/tmp/src.pdf"],
    savePath: "/tmp/new-doc.pdf",
  });

  // 载入左侧文档
  await loadDocInto(page, 0);

  // 拖左侧页到空白右侧：用 pointer 事件模拟
  const row = page.locator(".doc-panel").nth(0).locator(".virtual-row").first();
  const target = page.locator(".doc-panel").nth(1);
  const rowBox = await row.boundingBox();
  const targetBox = await target.boundingBox();
  if (!rowBox || !targetBox) throw new Error("missing boxes");
  await page.mouse.move(
    rowBox.x + rowBox.width / 2,
    rowBox.y + rowBox.height / 2,
  );
  await page.mouse.down();
  await page.mouse.move(
    targetBox.x + targetBox.width / 2,
    targetBox.y + targetBox.height / 2,
    { steps: 10 },
  );
  await page.mouse.up();

  // 右侧应变成新建文档，点右侧保存
  await page
    .locator(".doc-panel")
    .nth(1)
    .getByRole("button", { name: "保存" })
    .click();
  await expect(page.getByText("正在保存「右」文档")).toBeVisible();
  await page.getByRole("button", { name: /另存为新文件/ }).click();

  const list = await calls(page);
  const dialogCall = list.find((c) => c.cmd === "select_save_file");
  expect(dialogCall).toBeDefined();
  expect(dialogCall.payload).toHaveProperty("defaultName");
  expect(dialogCall.payload).not.toHaveProperty("default_name");
});

test("四个处理页面都有预览结果按钮", async ({ page }) => {
  const routes = [
    "/#/pdf/merge",
    "/#/pdf/split",
    "/#/image/merge",
    "/#/image/crop",
  ];
  for (const route of routes) {
    await page.goto(route);
    await expect(page.getByRole("button", { name: "预览结果" })).toBeVisible();
  }
});

test("预览结果生成后展示图片网格", async ({ page }) => {
  await page.goto("/#/pdf/merge");
  await setState(page, { selectFiles: ["/tmp/a.pdf"] });

  // 用“添加 PDF”按钮载入文件（FileDropZone 的 mock 不掉 invoke）
  await page.getByRole("button", { name: /添加 PDF/ }).click();
  await page.getByRole("button", { name: "预览结果" }).click();

  await expect(page.getByText("合并结果预览")).toBeVisible();
  await expect(page.locator(".preview-tile")).toHaveCount(2);

  await page.locator(".preview-tile").first().click();
  await expect(
    page.getByRole("dialog").getByText("合并结果 · 第 1 页"),
  ).toBeVisible();
});
