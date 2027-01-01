import { test, expect } from "@playwright/test";
import { setup, calls, setState } from "./helpers";

test.beforeEach(async ({ page }) => {
  await setup(page);
});

test("PDF 打印：横竖版规则随打印请求发送", async ({ page }) => {
  await page.goto("/#/pdf/print");
  await setState(page, {
    selectFiles: ["/tmp/print.pdf"],
    pageSizes: Array.from({ length: 6 }, () => ({
      width: 595,
      height: 842,
      rotation: 0,
    })),
  });

  await page
    .getByRole("button", { name: /选择 PDF/ })
    .first()
    .click();
  await expect(page.getByText(/共 6 页/)).toBeVisible();

  const pageInput = page.getByPlaceholder("例如 1-3,5");
  await pageInput.fill("1-3");
  await pageInput.press("Enter");
  await page.getByRole("button", { name: "选中页横版" }).click();
  await expect(page.locator(".rule-chips")).toContainText("1-3");
  await expect(page.locator(".thumb-badge").first()).toHaveText("横");

  await pageInput.fill("2");
  await pageInput.press("Enter");
  await page.getByRole("button", { name: "选中页竖版" }).click();
  await expect(page.locator(".rule-chips")).toContainText("2 · 竖版");

  await pageInput.fill("1-3");
  await pageInput.press("Enter");
  await page.getByRole("button", { name: "打印 3 页" }).click();

  const list = await calls(page);
  const printed = [...list].reverse().find((call) => call.cmd === "pdf_print");
  expect(printed).toBeDefined();
  expect(printed.payload.pages).toBe("1-3");
  expect(printed.payload.default_rule).toMatchObject({
    orientation: "auto",
    paper: "auto",
    scale: "fit",
    margin_mm: 0,
  });
  expect(printed.payload.rules).toMatchObject([
    { pages: "1-3", orientation: "landscape" },
    { pages: "2", orientation: "portrait" },
  ]);
});
