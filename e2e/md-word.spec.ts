import { test, expect } from "@playwright/test";
import { setup, setState, calls } from "./helpers";

test.beforeEach(async ({ page }) => {
  await setup(page);
});

test("默认展示 Markdown 与渲染 Word 双栏", async ({ page }) => {
  await page.goto("/#/md/word-editor");
  const panes = page.locator(".editor-pane");
  await expect(panes).toHaveCount(2);
  await expect(panes.nth(0).locator(".pane-title")).toHaveText("Markdown");
  await expect(panes.nth(1).locator(".pane-title")).toHaveText("Word");
  await expect(page.locator(".pane-md")).toHaveValue(/示例文档/);
  await expect(page.locator(".pane-word")).toContainText("示例文档");
});

test("编辑 Markdown 后 Word 实时更新", async ({ page }) => {
  await page.goto("/#/md/word-editor");
  await expect(page.locator(".pane-word")).toContainText("示例文档");
  await page.locator(".pane-md").fill("# 新标题\n\n新段落内容");
  await expect(page.locator(".pane-word")).toContainText("新段落内容");
});

test("编辑 Word 后 Markdown 同步更新", async ({ page }) => {
  await page.goto("/#/md/word-editor");
  const word = page.locator(".pane-word");
  await expect(word).toContainText("示例文档");
  await word.click();
  await page.keyboard.press("End");
  await page.keyboard.type("追加内容");
  await expect(page.locator(".pane-md")).toHaveValue(/追加内容/);
});

test("切换 Word → Markdown 方向后左右顺序互换", async ({ page }) => {
  await page.goto("/#/md/word-editor");
  await page
    .locator(".el-radio-button", { hasText: "Word → Markdown" })
    .click();
  const panes = page.locator(".editor-pane");
  await expect(panes.nth(0).locator(".pane-title")).toHaveText("Word");
  await expect(panes.nth(1).locator(".pane-title")).toHaveText("Markdown");
});

test("两侧都可以复制内容", async ({ page }) => {
  await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.goto("/#/md/word-editor");
  await expect(page.locator(".pane-word")).toContainText("示例文档");
  const copyButtons = page.getByRole("button", { name: "复制" });
  await expect(copyButtons).toHaveCount(2);

  await copyButtons.first().click();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toContain(
    "示例文档",
  );

  await copyButtons.nth(1).click();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toContain(
    "示例文档",
  );
});

test("导入 Word 文档后两侧同步填充", async ({ page }) => {
  await page.goto("/#/md/word-editor");
  await expect(page.locator(".pane-word")).toContainText("示例文档");
  await setState(page, { selectFiles: ["/tmp/mock.docx"] });
  await page.getByRole("button", { name: "导入 Word" }).click();
  await expect(page.locator(".pane-word")).toContainText("导入的 Word");
  await expect(page.locator(".pane-md")).toHaveValue(/# 导入的 Word/);
});

test("保存 Word 与 Markdown 会调用对应命令", async ({ page }) => {
  await page.goto("/#/md/word-editor");
  await expect(page.locator(".pane-word")).toContainText("示例文档");

  await setState(page, { savePath: "/tmp/out/doc.docx" });
  const saveWord = page.getByRole("button", { name: "保存为 Word" });
  await saveWord.click();
  await expect
    .poll(async () =>
      (await calls(page)).some(
        (c) =>
          c.cmd === "md_text_to_docx" &&
          c.payload.output === "/tmp/out/doc.docx",
      ),
    )
    .toBe(true);

  await setState(page, { savePath: "/tmp/out/doc.md" });
  const saveMd = page.getByRole("button", { name: "保存为 Markdown" });
  await expect(saveMd).toBeEnabled();
  await saveMd.click();
  await expect
    .poll(async () =>
      (await calls(page)).some(
        (c) =>
          c.cmd === "write_text_file" &&
          c.payload.path === "/tmp/out/doc.md" &&
          String(c.payload.content).includes("示例文档"),
      ),
    )
    .toBe(true);
});
