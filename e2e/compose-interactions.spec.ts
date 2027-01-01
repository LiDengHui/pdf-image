import { test, expect, type Page } from "@playwright/test";
import { setup, calls, setState, gotoCompose, loadDocInto } from "./helpers";

test.beforeEach(async ({ page }) => {
  await setup(page);
});

/** 点击某面板第 N 行（用 Playwright 原生 click，自动等待元素稳定） */
async function clickRow(
  page: Page,
  panel: 0 | 1,
  index: number,
  modifiers: ("Control" | "Shift")[] = [],
) {
  const row = page
    .locator(
      `.doc-panel[data-panel="${panel}"] .virtual-row[data-index="${index}"]`,
    )
    .first();
  await row.scrollIntoViewIfNeeded();
  // 点行左侧区域，避开右下角浮动操作条与选中标记
  await row.click({
    position: { x: 24, y: 12 },
    modifiers,
  });
}

async function loadLeft(page: Page) {
  await gotoCompose(page);
  await setState(page, { selectFiles: ["/tmp/doc.pdf"] });
  await loadDocInto(page, 0);
  await expect(
    page.locator(".doc-panel[data-panel='0'] .virtual-row"),
  ).toHaveCount(2);
}

test("单击选中页、再点取消选中，浮动条计数跟随", async ({ page }) => {
  await loadLeft(page);
  const panel = page.locator(".doc-panel[data-panel='0']");

  await clickRow(page, 0, 0);
  await expect(panel.locator(".virtual-row.is-selected")).toHaveCount(1);
  await expect(panel.locator(".page-check")).toBeVisible();
  await expect(panel.locator(".float-count")).toHaveText("1 页");

  await clickRow(page, 0, 0);
  await expect(panel.locator(".virtual-row.is-selected")).toHaveCount(0);
  await expect(panel.locator(".float-actions")).toHaveCount(0);
});

test("Ctrl 点击多选，点击已选中项（不按 Ctrl）取消该项", async ({ page }) => {
  await loadLeft(page);
  const panel = page.locator(".doc-panel[data-panel='0']");

  await clickRow(page, 0, 0);
  await clickRow(page, 0, 1, ["Control"]);
  await expect(panel.locator(".virtual-row.is-selected")).toHaveCount(2);
  await expect(panel.locator(".float-count")).toHaveText("2 页");

  // 点击任一已选中项（不按 Ctrl）：清空全部选中
  await clickRow(page, 0, 1);
  await expect(panel.locator(".virtual-row.is-selected")).toHaveCount(0);
  await expect(panel.locator(".float-actions")).toHaveCount(0);
});

test("多选删除弹确认框，确认后页数减少并出现脏标记与撤销条", async ({
  page,
}) => {
  await loadLeft(page);
  const panel = page.locator(".doc-panel[data-panel='0']");

  await clickRow(page, 0, 0);
  await clickRow(page, 0, 1, ["Control"]);
  await panel.getByRole("button", { name: /删除选中/ }).click();

  await expect(page.getByText("删除选中的 2 页")).toBeVisible();
  await page.getByRole("button", { name: "删除", exact: true }).click();

  await expect(panel.locator(".virtual-row")).toHaveCount(0);
  await expect(panel.locator(".dirty-badge")).toBeVisible();
  await expect(page.locator(".undo-bar")).toBeVisible();
});

test("撤销条恢复删除的页面", async ({ page }) => {
  await loadLeft(page);
  const panel = page.locator(".doc-panel[data-panel='0']");

  await clickRow(page, 0, 0);
  await clickRow(page, 0, 1, ["Control"]);
  await panel.getByRole("button", { name: /删除选中/ }).click();
  await page.getByRole("button", { name: "删除", exact: true }).click();
  await expect(panel.locator(".virtual-row")).toHaveCount(0);

  await page.locator(".undo-bar").getByRole("button", { name: "撤销" }).click();
  await expect(panel.locator(".virtual-row")).toHaveCount(2);
});

test("撤销全部恢复原始页序列并清除脏标记", async ({ page }) => {
  await loadLeft(page);
  const panel = page.locator(".doc-panel[data-panel='0']");

  await clickRow(page, 0, 0);
  await panel.getByRole("button", { name: /删除选中/ }).click();
  await expect(panel.locator(".virtual-row")).toHaveCount(1);
  await expect(panel.locator(".dirty-badge")).toBeVisible();

  await page.getByRole("button", { name: "撤销全部" }).click();
  await expect(panel.locator(".virtual-row")).toHaveCount(2);
  await expect(panel.locator(".dirty-badge")).toHaveCount(0);
});

test("Ctrl+Delete 快捷键删除选中页", async ({ page }) => {
  await loadLeft(page);
  const panel = page.locator(".doc-panel[data-panel='0']");

  await clickRow(page, 0, 0);
  await page.keyboard.press("Delete");
  await expect(panel.locator(".virtual-row")).toHaveCount(1);
  await expect(page.locator(".undo-bar")).toBeVisible();
});

test("拖拽页面到另一行上半部触发前插，页数不变并提示", async ({ page }) => {
  await loadLeft(page);
  const panel = page.locator(".doc-panel[data-panel='0']");
  const source = panel.locator(".virtual-row[data-index='0']").first();
  const target = panel.locator(".virtual-row[data-index='1']").first();

  const sBox = await source.boundingBox();
  const tBox = await target.boundingBox();
  if (!sBox || !tBox) throw new Error("row not visible");

  await page.mouse.move(sBox.x + sBox.width / 2, sBox.y + sBox.height / 2);
  await page.mouse.down();
  // 拖到目标行上半部（mode=before）；避开底部 ActivityBar 遮挡区域
  await page.mouse.move(tBox.x + tBox.width / 2, tBox.y + tBox.height * 0.2, {
    steps: 10,
  });
  await page.mouse.up();

  // 同面板拖拽是移动，总数不变
  await expect(panel.locator(".virtual-row")).toHaveCount(2);
  await expect(page.locator(".gu-message").last()).toContainText(
    /已插入|已移动/,
  );
});

test("跨面板拖拽复制页面：左不变、右增加", async ({ page }) => {
  await gotoCompose(page);
  await setState(page, { selectFiles: ["/tmp/left.pdf", "/tmp/right.pdf"] });
  await loadDocInto(page, 0);
  await loadDocInto(page, 1);

  const leftRow = page
    .locator(".doc-panel[data-panel='0'] .virtual-row[data-index='0']")
    .first();
  const rightPanel = page.locator(".doc-panel[data-panel='1']");
  const target = rightPanel.locator(".virtual-row[data-index='0']").first();

  const lBox = await leftRow.boundingBox();
  const tBox = await target.boundingBox();
  if (!lBox || !tBox) throw new Error("row not visible");

  await page.mouse.move(lBox.x + lBox.width / 2, lBox.y + lBox.height / 2);
  await page.mouse.down();
  await page.mouse.move(tBox.x + tBox.width / 2, tBox.y + tBox.height * 0.8, {
    steps: 10,
  });
  await page.mouse.up();

  await expect(page.locator(".page-flight")).toHaveCount(1);
  await expect(page.locator(".page-flight")).toHaveCount(0);

  // 左侧页数不变，右侧从 2 变 3
  await expect(
    page.locator(".doc-panel[data-panel='0'] .virtual-row"),
  ).toHaveCount(2);
  await expect(
    page.locator(".doc-panel[data-panel='1'] .virtual-row"),
  ).toHaveCount(3);
  await expect(
    page.locator(".doc-panel[data-panel='1'] .dirty-badge"),
  ).toBeVisible();
});

test("页码跳转：非法页码提示、合法页码滚动", async ({ page }) => {
  await gotoCompose(page);
  await setState(page, {
    selectFiles: ["/tmp/big.pdf"],
    pageSizes: Array.from({ length: 25 }, () => ({
      width: 595,
      height: 842,
      rotation: 0,
    })),
  });
  await loadDocInto(page, 0);

  const jumpInput = page.locator(".doc-panel[data-panel='0'] .jump-bar input");
  await expect(jumpInput).toBeVisible();

  // 非法页码
  await jumpInput.fill("0");
  await jumpInput.press("Enter");
  await expect(page.locator(".gu-message").last()).toContainText(
    "页码需在 1–25 之间",
  );

  // 合法页码
  await jumpInput.fill("25");
  await jumpInput.press("Enter");
  await expect(jumpInput).toHaveValue("");
});

test("密度切换：紧凑视图加 dense 类", async ({ page }) => {
  await loadLeft(page);
  const root = page.locator(".doc-panel[data-panel='0'] .virtual-root");
  await expect(root).not.toHaveClass(/dense/);

  await page.getByRole("button", { name: "紧凑" }).click();
  await expect(root).toHaveClass(/dense/);

  await page.getByRole("button", { name: "舒适" }).click();
  await expect(root).not.toHaveClass(/dense/);
});

test("Ctrl+S 打开左侧保存对话框", async ({ page }) => {
  await loadLeft(page);
  await page.keyboard.press("Control+s");
  await expect(page.getByText("正在保存「左」文档")).toBeVisible();
});

test("编辑后显示未保存修改提示", async ({ page }) => {
  await loadLeft(page);
  await clickRow(page, 0, 0);
  await page.keyboard.press("Delete");

  await expect(page.locator(".dirty-hint")).toContainText("有未保存修改");
  await expect(
    page.locator(".doc-panel[data-panel='0'] .dirty-badge"),
  ).toBeVisible();
});

test("离开页面时清理临时会话", async ({ page }) => {
  await loadLeft(page);
  // 用侧栏导航做 SPA 跳转（不刷新页面，保留 mock 状态）
  await page
    .locator(".app-nav")
    .getByRole("menuitem", { name: "PDF 合并" })
    .click();
  await expect(page).toHaveURL(/#\/pdf\/merge$/);

  const list = await calls(page);
  const cleanup = list.find((c) => c.cmd === "cleanup_compose_session");
  expect(cleanup).toBeDefined();
});
