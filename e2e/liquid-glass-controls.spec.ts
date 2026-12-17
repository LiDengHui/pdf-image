import { test, expect } from "@playwright/test";
import { setup } from "./helpers";

test.beforeEach(async ({ page }) => {
  await setup(page);
});

test("输入框、选择器使用清透渐变且下拉层使用单层磨砂", async ({ page }) => {
  await page.goto("/#/pdf/split");
  const input = page.locator(".el-input__wrapper").first();
  await expect(input).toHaveCSS("background-image", /linear-gradient/);
  await expect(input).toHaveCSS("backdrop-filter", "none");
  await expect(input).toHaveCSS("border-radius", "12px");

  await page.goto("/#/system/network-split");
  const select = page.locator(".el-select__wrapper").first();
  await expect(select).toHaveCSS("background-image", /linear-gradient/);
  await expect(select).toHaveCSS("backdrop-filter", "none");

  await page.goto("/#/leave");
  await expect(page.getByRole("heading", { name: "请假登记" })).toBeVisible();
  const selectWithOptions = page
    .locator(".result-actions .el-select__wrapper")
    .first();
  await selectWithOptions.click();
  const dropdown = page.locator(".el-select-dropdown:visible");
  await expect(dropdown).toBeVisible();
  const dropdownStyle = await dropdown.evaluate((element) => {
    const style = getComputedStyle(element);
    return { image: style.backgroundImage, filter: style.backdropFilter };
  });
  expect(dropdownStyle.image).toContain("linear-gradient");
  expect(dropdownStyle.filter).toContain("blur");
  await expect(dropdown.locator(".el-select-dropdown__item").first()).toHaveCSS(
    "backdrop-filter",
    "none",
  );
});

test("深色输入框与选择器保留清透材质和文字对比度", async ({ page }) => {
  await page.addInitScript(() => {
    localStorage.setItem("dhlr:appearance", "dark");
  });
  await page.goto("/#/system/network-split");
  const select = page.locator(".el-select__wrapper").first();
  await expect(select).toHaveCSS("background-image", /linear-gradient/);
  await expect(select).toHaveCSS("color", "rgb(245, 245, 247)");
});

test("降低透明度时输入框、选择器和下拉层回退为实色", async ({ page }) => {
  const session = await page.context().newCDPSession(page);
  await session.send("Emulation.setEmulatedMedia", {
    features: [{ name: "prefers-reduced-transparency", value: "reduce" }],
  });
  await page.goto("/#/system/network-split");
  const select = page.locator(".el-select__wrapper").first();
  await expect(select).toHaveCSS("background-image", "none");
  await expect(select).toHaveCSS("background-color", "rgb(247, 247, 249)");
  await select.click();
  const dropdown = page.locator(".el-select-dropdown:visible");
  await expect(dropdown).toHaveCSS("background-image", "none");
  await expect(dropdown).toHaveCSS("background-color", "rgb(247, 247, 249)");
  await expect(dropdown).toHaveCSS("backdrop-filter", "none");

  await page.goto("/#/pdf/split");
  const input = page.locator(".el-input__wrapper").first();
  await expect(input).toHaveCSS("background-image", "none");
  await expect(input).toHaveCSS("background-color", "rgb(247, 247, 249)");
});

test("提示条使用带语义色的毛玻璃并适配深色模式", async ({ page }) => {
  await page.goto("/#/system/schedule");
  const alert = page.locator(".el-alert--warning");
  const style = await alert.evaluate((element) => {
    const computed = getComputedStyle(element);
    return {
      image: computed.backgroundImage,
      filter: computed.backdropFilter,
      radius: computed.borderRadius,
    };
  });
  expect(style.image).toContain("linear-gradient");
  expect(style.filter).toContain("blur");
  expect(style.radius).toBe("12px");
  await expect(alert.locator(".el-alert__description")).toHaveCSS(
    "color",
    "rgb(131, 81, 13)",
  );

  await page.evaluate(() => localStorage.setItem("dhlr:appearance", "dark"));
  await page.reload();
  await expect(alert).toHaveCSS("background-image", /linear-gradient/);
  await expect(alert.locator(".el-alert__description")).toHaveCSS(
    "color",
    "rgb(255, 224, 163)",
  );
});

test("工具栏按钮、分段选择、字数标记与开关使用清透玻璃", async ({ page }) => {
  await page.goto("/#/system/schedule");
  const toggle = page.locator(".schedule-toolbar .el-switch").first();
  await toggle.click();
  await page.getByRole("button", { name: "恢复默认" }).click();
  const radio = page.locator(".el-radio-button__inner").first();
  await expect(radio).toHaveCSS("background-image", /linear-gradient/);
  const button = page.getByRole("button", { name: "新增提醒" });
  await expect(button).toHaveCSS("background-image", /linear-gradient/);
  await expect(button).toHaveCSS("backdrop-filter", "none");

  const wordLimit = page.locator(".el-input__count").first();
  await expect(wordLimit).toHaveCSS("border-radius", "999px");
  const limitColor = await wordLimit.evaluate(
    (element) => getComputedStyle(element).backgroundColor,
  );
  expect(limitColor).not.toBe("rgba(0, 0, 0, 0)");

  await expect(toggle).toHaveClass(/is-checked/);
  const core = toggle.locator(".el-switch__core");
  await expect(core).toHaveCSS("background-image", /linear-gradient/);
  await expect(core).toHaveCSS("backdrop-filter", "none");
  await expect(toggle.locator(".el-switch__action")).toHaveCSS(
    "background-image",
    /radial-gradient/,
  );
});

test("降低透明度时提示条、按钮和开关回退为实色", async ({ page }) => {
  const session = await page.context().newCDPSession(page);
  await session.send("Emulation.setEmulatedMedia", {
    features: [{ name: "prefers-reduced-transparency", value: "reduce" }],
  });
  await page.goto("/#/system/schedule");
  for (const selector of [
    ".el-alert--warning",
    ".el-radio-button__inner",
    ".schedule-toolbar .el-switch__core",
  ]) {
    const control = page.locator(selector).first();
    await expect(control).toHaveCSS("background-image", "none");
    await expect(control).toHaveCSS("background-color", "rgb(247, 247, 249)");
    await expect(control).toHaveCSS("backdrop-filter", "none");
  }
  await expect(page.getByRole("button", { name: "新增提醒" })).toHaveCSS(
    "background-image",
    "none",
  );
});
