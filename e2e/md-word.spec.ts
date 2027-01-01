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
  await expect(page.locator(".pane-md textarea")).toHaveValue(/示例文档/);
  await expect(page.locator(".pane-word")).toContainText("示例文档");
});

test("编辑 Markdown 后 Word 实时更新", async ({ page }) => {
  await page.goto("/#/md/word-editor");
  await expect(page.locator(".pane-word")).toContainText("示例文档");
  await page.locator(".pane-md textarea").fill("# 新标题\n\n新段落内容");
  await expect(page.locator(".pane-word")).toContainText("新段落内容");
});

test("编辑 Word 后 Markdown 同步更新", async ({ page }) => {
  await page.goto("/#/md/word-editor");
  const word = page.locator(".pane-word");
  await expect(word).toContainText("示例文档");
  await word.click();
  await page.keyboard.press("End");
  await page.keyboard.type("追加内容");
  await expect(page.locator(".pane-md textarea")).toHaveValue(/追加内容/);
});

test("切换 Word → Markdown 方向后左右顺序互换", async ({ page }) => {
  await page.goto("/#/md/word-editor");
  await page
    .locator(".gu-segmented__item", { hasText: "Word → Markdown" })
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

test("复制 Word 时只复制选中部分且带样式", async ({ page }) => {
  await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.goto("/#/md/word-editor");
  const word = page.locator(".pane-word");
  await expect(word).toContainText("示例文档");
  await page.evaluate(() => {
    const store = window as unknown as {
      __clipboardWrites: Record<string, string>[];
    };
    store.__clipboardWrites = [];
    const fake = {
      write: async (items: ClipboardItems) => {
        const data: Record<string, string> = {};
        for (const item of items) {
          for (const type of item.types) {
            data[type] = await (await item.getType(type)).text();
          }
        }
        store.__clipboardWrites.push(data);
      },
      writeText: async (text: string) => {
        store.__clipboardWrites.push({ "text/plain": text });
      },
    };
    Object.defineProperty(navigator, "clipboard", {
      value: fake,
      configurable: true,
    });
  });
  await word.evaluate((el) => {
    el.innerHTML = "<h1>标题一</h1><p>正文二</p>";
    const heading = el.querySelector("h1")!.firstChild as Text;
    const range = document.createRange();
    range.setStart(heading, 0);
    range.setEnd(heading, 2);
    const selection = window.getSelection()!;
    selection.removeAllRanges();
    selection.addRange(range);
  });
  await page.getByRole("button", { name: "复制" }).nth(1).click();
  await expect
    .poll(() =>
      page.evaluate(
        () =>
          (window as unknown as { __clipboardWrites: unknown[] })
            .__clipboardWrites.length,
      ),
    )
    .toBe(1);
  const written = await page.evaluate(() => {
    const store = window as unknown as {
      __clipboardWrites: Record<string, string>[];
    };
    return store.__clipboardWrites[store.__clipboardWrites.length - 1] ?? {};
  });
  expect(written["text/plain"]).toBe("标题");
  expect(written["text/html"]).toContain("font-family: Calibri");
  expect(written["text/html"]).toContain("font-size: 20pt");
  expect(written["text/html"]).not.toContain("标题一");
  expect(written["text/html"]).not.toContain("正文二");
});

test("Word 内直接复制选区会写入带样式的 HTML", async ({ page }) => {
  await page.goto("/#/md/word-editor");
  const word = page.locator(".pane-word");
  await expect(word).toContainText("示例文档");
  const result = await word.evaluate((el) => {
    el.innerHTML = "<p>加粗<strong>文字</strong></p>";
    const node = el.querySelector("strong")!.firstChild as Text;
    const range = document.createRange();
    range.setStart(node, 0);
    range.setEnd(node, 2);
    const selection = window.getSelection()!;
    selection.removeAllRanges();
    selection.addRange(range);
    const event = new ClipboardEvent("copy", {
      bubbles: true,
      cancelable: true,
      clipboardData: new DataTransfer(),
    });
    el.dispatchEvent(event);
    return {
      defaultPrevented: event.defaultPrevented,
      html: event.clipboardData?.getData("text/html") ?? "",
      text: event.clipboardData?.getData("text/plain") ?? "",
    };
  });
  expect(result.defaultPrevented).toBe(true);
  expect(result.text).toBe("文字");
  expect(result.html).toContain("<strong");
  expect(result.html).toContain("font-weight: bold");
  expect(result.html).not.toContain("加粗");
});

test("导入 Word 文档后两侧同步填充", async ({ page }) => {
  await page.goto("/#/md/word-editor");
  await expect(page.locator(".pane-word")).toContainText("示例文档");
  await setState(page, { selectFiles: ["/tmp/mock.docx"] });
  await page.getByRole("button", { name: "导入 Word" }).click();
  await expect(page.locator(".pane-word")).toContainText("导入的 Word");
  await expect(page.locator(".pane-md textarea")).toHaveValue(/# 导入的 Word/);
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
