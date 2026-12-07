import { test, expect } from "@playwright/test";
import { setup, calls, setState, release } from "./helpers";

test.beforeEach(async ({ page }) => {
  await setup(page);
});

test("任务提交后 ActivityBar 显示成功记录与输出路径", async ({ page }) => {
  await page.goto("/#/pdf/merge");
  await setState(page, { selectFiles: ["/tmp/a.pdf"] });

  await page.getByRole("button", { name: /添加 PDF/ }).click();
  await page.getByRole("button", { name: "开始执行" }).click();

  // 等任务完成
  await expect(page.locator(".activity-text")).toContainText(
    "最近完成：pdf_merge",
    {
      timeout: 10_000,
    },
  );

  const list = await calls(page);
  expect(list.some((c) => c.cmd === "reset_cancel")).toBe(true);
  expect(list.some((c) => c.cmd === "pdf_merge")).toBe(true);

  // 展开详情看任务记录（task-title 显示的是英文 kind）
  await page.locator(".activity-summary").click();
  const row = page.locator(".task-row.task-success").first();
  await expect(row.locator(".task-title")).toHaveText("pdf_merge");
  await expect(row.locator(".task-output")).toBeVisible();
});

test("闸门阻塞时显示执行中状态，释放后完成", async ({ page }) => {
  await page.goto("/#/pdf/merge");
  await setState(page, {
    selectFiles: ["/tmp/a.pdf"],
    block: ["pdf_merge"],
  });

  await page.getByRole("button", { name: /添加 PDF/ }).click();
  await page.getByRole("button", { name: "开始执行" }).click();

  // 闸门命中 → 执行中
  await expect(page.locator(".activity-bar")).toHaveClass(/running/, {
    timeout: 10_000,
  });
  await expect(page.locator(".activity-text")).toHaveText("处理中…");
  await expect(page.locator(".app-queue")).toHaveText("执行中");

  await release(page);
  await expect(page.locator(".activity-text")).toContainText(
    "最近完成：pdf_merge",
    { timeout: 10_000 },
  );
});

test("闸门期间可取消任务", async ({ page }) => {
  await page.goto("/#/pdf/merge");
  await setState(page, {
    selectFiles: ["/tmp/a.pdf"],
    block: ["pdf_merge"],
  });

  await page.getByRole("button", { name: /添加 PDF/ }).click();
  await page.getByRole("button", { name: "开始执行" }).click();
  await expect(page.locator(".activity-bar")).toHaveClass(/running/, {
    timeout: 10_000,
  });

  await page.locator(".activity-stop").click();
  await release(page);

  await page.locator(".activity-summary").click();
  await expect(page.locator(".task-row.task-cancelled").first()).toBeVisible();
  const list = await calls(page);
  expect(list.some((c) => c.cmd === "cancel_task")).toBe(true);
});

test("PdfSplit 多文件排队执行多条任务", async ({ page }) => {
  await page.goto("/#/pdf/split");
  await setState(page, {
    selectFiles: ["/tmp/a.pdf", "/tmp/b.pdf", "/tmp/c.pdf"],
  });

  // 三次“添加 PDF”把三个文件都加进去
  await page.getByRole("button", { name: /添加 PDF/ }).click();
  await page.getByRole("button", { name: /添加 PDF/ }).click();
  await page.getByRole("button", { name: /添加 PDF/ }).click();

  await page.getByRole("button", { name: "开始执行" }).click();

  await expect(page.locator(".activity-text")).toContainText(
    "最近完成：pdf_split",
    { timeout: 10_000 },
  );
  const list = await calls(page);
  expect(list.filter((c) => c.cmd === "pdf_split").length).toBe(3);
});

test("任务完成后首页出现最近使用记录", async ({ page }) => {
  await page.goto("/#/pdf/merge");
  await setState(page, { selectFiles: ["/tmp/a.pdf"] });

  await page.getByRole("button", { name: /添加 PDF/ }).click();
  await page.getByRole("button", { name: "开始执行" }).click();
  await expect(page.locator(".activity-text")).toContainText("最近完成", {
    timeout: 10_000,
  });

  await page.goto("/#/");
  const recent = await page.evaluate(() =>
    JSON.parse(localStorage.getItem("dhlr:recent-pages") || "[]"),
  );
  expect(recent).toContain("/pdf/merge");
});
