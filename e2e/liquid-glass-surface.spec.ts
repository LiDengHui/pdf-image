import { test, expect } from "@playwright/test";
import { setup } from "./helpers";

test.beforeEach(async ({ page }) => {
  await setup(page);
});

test("表格使用蓝色渐变毛玻璃且数据行没有独立滤镜", async ({ page }) => {
  await page.goto("/#/system/schedule");
  await page.getByRole("button", { name: "恢复默认" }).click();
  const table = page.locator(".el-table");
  const row = table.locator(".el-table__row").first();
  await expect(row).toBeVisible();
  const style = await table.evaluate((element) => {
    const computed = getComputedStyle(element);
    return {
      image: computed.backgroundImage,
      filter: computed.backdropFilter,
      radius: computed.borderRadius,
    };
  });
  expect(style.image).toContain("linear-gradient");
  expect(style.filter).toContain("blur");
  expect(style.radius).toBe("16px");
  await expect(row).toHaveCSS("backdrop-filter", "none");
  await expect(row).toHaveCSS("background-color", "rgba(0, 0, 0, 0)");
});

test("侧栏与当前导航项使用蓝色渐变玻璃材质", async ({ page }) => {
  await page.goto("/#/system/schedule");
  const sidebarStyle = await page.locator(".app-nav").evaluate((element) => {
    const style = getComputedStyle(element);
    return { image: style.backgroundImage, filter: style.backdropFilter };
  });
  expect(sidebarStyle.image).toContain("linear-gradient");
  expect(sidebarStyle.filter).toContain("blur");
  const active = page.locator(".nav-item.active");
  await expect(active).toHaveCSS("color", "rgb(0, 113, 227)");
  const activeStyle = await active.evaluate(
    (element) => getComputedStyle(element).backgroundImage,
  );
  expect(activeStyle).toContain("linear-gradient");
});

test("深色模式保留蓝色玻璃材质与浅色正文", async ({ page }) => {
  await page.addInitScript(() => {
    localStorage.setItem("dhlr:appearance", "dark");
  });
  await page.goto("/#/system/schedule");
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await expect(page.locator(".app-nav")).toHaveCSS(
    "background-image",
    /linear-gradient/,
  );
  await expect(page.locator(".el-table")).toHaveCSS(
    "background-image",
    /linear-gradient/,
  );
  await expect(page.locator(".el-table")).toHaveCSS(
    "color",
    "rgb(245, 245, 247)",
  );
});

test("降低透明度时表格和侧栏回退为无渐变实色", async ({ page }) => {
  const session = await page.context().newCDPSession(page);
  await session.send("Emulation.setEmulatedMedia", {
    features: [{ name: "prefers-reduced-transparency", value: "reduce" }],
  });
  await page.goto("/#/system/schedule");
  for (const selector of [".el-table", ".app-nav", ".nav-item.active"]) {
    const surface = page.locator(selector);
    await expect(surface).toHaveCSS("background-image", "none");
    await expect(surface).toHaveCSS("backdrop-filter", "none");
  }
  await expect(page.locator(".el-table")).toHaveCSS(
    "background-color",
    "rgb(247, 247, 249)",
  );
});

test("关于与快捷键的描述内容不再使用遮挡玻璃的白底", async ({ page }) => {
  await page.goto("/#/system");
  const descriptions = page.locator(".el-descriptions").first();
  await expect(descriptions).toBeVisible();
  await expect(descriptions.locator(".el-descriptions__body")).toHaveCSS(
    "background-color",
    "rgba(0, 0, 0, 0)",
  );
  const label = descriptions.locator(".is-bordered-label").first();
  const labelColor = await label.evaluate(
    (element) => getComputedStyle(element).backgroundColor,
  );
  expect(labelColor).not.toBe("rgb(255, 255, 255)");
  expect(labelColor).not.toBe("rgba(255, 255, 255, 0.68)");
});
