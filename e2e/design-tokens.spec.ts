import { test, expect } from "@playwright/test";
import { setup, setState, gotoCompose, loadDocInto } from "./helpers";

test.beforeEach(async ({ page }) => {
  await setup(page);
});

test("根圆角、间距和控件尺寸符合规范", async ({ page }) => {
  await page.goto("/#/");
  const tokens = await page.evaluate(() => {
    const style = getComputedStyle(document.documentElement);
    return Object.fromEntries(
      [
        "--radius-xs",
        "--radius-sm",
        "--radius-md",
        "--radius-lg",
        "--radius-xl",
        "--radius-pill",
        "--space-10",
        "--space-12",
        "--layout-bottom-safe",
        "--el-component-size",
        "--el-component-size-small",
        "--el-component-size-large",
      ].map((name) => [name, style.getPropertyValue(name).trim()]),
    );
  });
  expect(tokens).toEqual({
    "--radius-xs": "4px",
    "--radius-sm": "8px",
    "--radius-md": "12px",
    "--radius-lg": "16px",
    "--radius-xl": "24px",
    "--radius-pill": "999px",
    "--space-10": "40px",
    "--space-12": "48px",
    "--layout-bottom-safe": "88px",
    "--el-component-size": "32px",
    "--el-component-size-small": "24px",
    "--el-component-size-large": "40px",
  });
  await expect(page.locator(".app-titlebar")).toHaveCSS("height", "40px");
  await expect(page.locator(".main-area")).toHaveCSS(
    "padding",
    "24px 24px 88px",
  );
  await expect(page.locator(".page-head")).toHaveCSS("margin-bottom", "16px");
});

test("共享组件使用统一圆角、间距和导航尺寸", async ({ page }) => {
  await page.addInitScript(() => {
    localStorage.setItem("dhlr:favorites", JSON.stringify(["/pdf/merge"]));
  });
  await page.goto("/#/");
  await expect(page.locator(".home-hero")).toHaveCSS("border-radius", "24px");
  await expect(page.locator(".home-hero")).toHaveCSS("padding", "48px 24px");
  await expect(page.locator(".home-card").first()).toHaveCSS(
    "border-radius",
    "16px",
  );
  await expect(page.locator(".nav-item").first()).toHaveCSS("height", "28px");
  await expect(page.locator(".sidebar-search")).toHaveCSS(
    "border-radius",
    "8px",
  );
  await expect(page.locator(".activity-bar")).toHaveCSS(
    "border-radius",
    "12px",
  );

  await page.goto("/#/pdf/merge");
  const card = page.locator(".form-card").first();
  await expect(card).toHaveCSS("border-radius", "16px");
  await expect(card.locator(".el-card__body")).toHaveCSS("padding", "16px");
  await expect(card.locator(".el-card__header")).toHaveCSS(
    "padding",
    "12px 16px",
  );
  await expect(card).toHaveCSS("isolation", "isolate");
  const optical = await card.evaluate((element) => {
    const before = getComputedStyle(element, "::before");
    const header = getComputedStyle(
      element.querySelector(".el-card__header") as Element,
    );
    return {
      blend: before.mixBlendMode,
      pointer: before.pointerEvents,
      headerZIndex: header.zIndex,
    };
  });
  expect(optical).toEqual({
    blend: "soft-light",
    pointer: "none",
    headerZIndex: "1",
  });

  await page.keyboard.press("Control+k");
  await expect(page.locator(".palette")).toHaveCSS("border-radius", "24px");
});

test("文档卡与缩略图满足同心圆角且页码为 24px", async ({ page }) => {
  await gotoCompose(page);
  await setState(page, { selectFiles: ["/tmp/doc.pdf"] });
  await loadDocInto(page, 0);
  const panel = page.locator(".doc-panel").first();
  await expect(panel).toHaveCSS("border-radius", "16px");
  const thumb = panel.locator(".thumb").first();
  await expect(thumb).toHaveCSS("border-radius", "12px");
  await expect(thumb).toHaveCSS("padding", "4px");
  await expect(panel.locator(".page-no").first()).toHaveCSS("width", "24px");
  await expect(panel.locator(".page-no").first()).toHaveCSS("height", "24px");
});

test("窄窗口保持一致留白、无横向溢出且 PDF 比例不变", async ({ page }) => {
  await page.setViewportSize({ width: 800, height: 900 });
  await gotoCompose(page);
  await expect(page.locator(".main-area")).toHaveCSS(
    "padding",
    "16px 16px 88px",
  );
  await setState(page, { selectFiles: ["/tmp/doc.pdf"] });
  await loadDocInto(page, 0);
  const panel = page.locator(".doc-panel").first();
  const row = panel.locator(".virtual-row").first();
  await row.click({ position: { x: 24, y: 12 } });
  await expect(panel.locator(".page-check")).toHaveCSS("width", "24px");
  await expect(panel.locator(".page-check")).toHaveCSS("height", "24px");
  const aspect = await panel
    .locator(".thumb-canvas")
    .first()
    .evaluate((element) => parseFloat(getComputedStyle(element).aspectRatio));
  expect(aspect).toBeCloseTo(595 / 842, 3);
  const hasOverflow = await page.evaluate(
    () => document.documentElement.scrollWidth > window.innerWidth,
  );
  expect(hasOverflow).toBe(false);
});
