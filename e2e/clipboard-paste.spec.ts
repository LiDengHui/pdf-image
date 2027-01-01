import { test, expect } from "@playwright/test";
import { setup, calls, setState } from "./helpers";

test.beforeEach(async ({ page }) => {
  await setup(page);
});

test("PDF 合并：Ctrl+V 直接粘贴文件到列表", async ({ page }) => {
  await page.goto("/#/pdf/merge");
  await setState(page, { clipboardPaths: ["/tmp/pasted.pdf"] });
  await expect(
    page.getByRole("button", { name: "粘贴", exact: true }),
  ).toBeVisible();

  await page.keyboard.press("Control+v");

  await expect(
    page.locator(".file-name", { hasText: "pasted.pdf" }),
  ).toBeVisible();
  const list = await calls(page);
  expect(list.some((c) => c.cmd === "paste_clipboard")).toBe(true);
});

test("粘贴按钮可一次加入多个文件", async ({ page }) => {
  await page.goto("/#/pdf/merge");
  await setState(page, {
    clipboardPaths: ["/tmp/a.pdf", "/tmp/b.pdf"],
  });

  await page.getByRole("button", { name: "粘贴", exact: true }).click();

  await expect(page.locator(".file-name")).toHaveText(["a.pdf", "b.pdf"]);
});

test("输入框聚焦时 Ctrl+V 不触发文件粘贴", async ({ page }) => {
  await page.goto("/#/pdf/merge");
  await setState(page, { clipboardPaths: ["/tmp/pasted.pdf"] });

  const output = page.getByPlaceholder("选择保存位置");
  await output.click();
  await page.keyboard.press("Control+v");

  const list = await calls(page);
  expect(list.some((c) => c.cmd === "paste_clipboard")).toBe(false);
  await expect(page.locator(".file-name")).toHaveCount(0);
});

test("图片剪裁二：默认正方形，粘贴图片后自动填入输出路径", async ({ page }) => {
  await page.goto("/#/image/crop2");
  await setState(page, { clipboardPaths: ["/tmp/shot.png"] });

  await expect(
    page.locator(".gu-segmented__item.is-active", { hasText: "正方形" }),
  ).toBeVisible();

  await page.keyboard.press("Control+v");

  await expect(page.getByPlaceholder("粘贴或选择一个图片文件")).toHaveValue(
    "/tmp/shot.png",
  );
  await expect(
    page.getByPlaceholder("默认生成 <原名>_cropped.png，可修改保存位置"),
  ).toHaveValue("/tmp/shot_cropped.png");
});

test("图片剪裁二：粘贴截图默认输出到下载目录", async ({ page }) => {
  await page.goto("/#/image/crop2");
  await setState(page, {
    clipboardPaths: ["/tmp/dhlr-paste/dhlr-paste-1.png"],
    cropOutput: "/Users/demo/Downloads/dhlr-paste-1_cropped.png",
  });
  await expect(
    page.getByRole("button", { name: "粘贴", exact: true }),
  ).toBeVisible();

  await page.keyboard.press("Control+v");

  await expect(
    page.getByPlaceholder("默认生成 <原名>_cropped.png，可修改保存位置"),
  ).toHaveValue("/Users/demo/Downloads/dhlr-paste-1_cropped.png");
});

test("图片裁剪：开启正方形开关后宽高联动", async ({ page }) => {
  await page.goto("/#/image/crop");

  const w = page.getByRole("textbox", { name: "w", exact: true });
  const h = page.getByRole("textbox", { name: "h", exact: true });
  await w.fill("320");
  await page.locator(".gu-switch").click();

  await expect(h).toHaveValue("320");
  await h.fill("200");
  await expect(w).toHaveValue("200");
});
