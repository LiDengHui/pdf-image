import { test, expect } from "@playwright/test";
import { setup, setState, gotoCompose, loadDocInto } from "./helpers";

test.beforeEach(async ({ page }) => {
  await setup(page);
});

test("开屏聚光不阻挡操作且时长不超过 1 秒", async ({ page }) => {
  await page.goto("/#/");
  const light = page.locator(".app-boot-light");
  await expect(light).toHaveAttribute("aria-hidden", "true");

  const style = await light.evaluate((element) => {
    const computed = getComputedStyle(element);
    return {
      pointerEvents: computed.pointerEvents,
      duration: computed.animationDuration,
    };
  });
  expect(style.pointerEvents).toBe("none");
  const durations = style.duration.split(",").map((value) => parseFloat(value));
  expect(Math.max(...durations)).toBeLessThanOrEqual(1);
});

test("虚拟滚动表面不创建逐行磨砂层", async ({ page }) => {
  await page.goto("/#/pdf/compose");
  const viewport = page.locator(".virtual-viewport").first();
  await expect(viewport).toBeVisible();
  const backdropFilter = await viewport.evaluate(
    (element) => getComputedStyle(element).backdropFilter,
  );
  expect(backdropFilter).toBe("none");
});

test("减少动态效果时开屏无动画且工作区立即可见", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/#/");
  const light = page.locator(".app-boot-light");
  await expect(light).toHaveCSS("animation-name", "none");
  await expect(light).toHaveCSS("opacity", "0");
  await expect(page.locator(".app")).toBeVisible();
  await expect(page.locator(".main-area")).toBeVisible();
});

async function openFirstPagePreview(page: import("@playwright/test").Page) {
  await gotoCompose(page);
  await setState(page, { selectFiles: ["/tmp/liquid.pdf"] });
  await loadDocInto(page, 0);
  const panel = page.locator(".doc-panel[data-panel='0']");
  const firstRow = panel.locator(".virtual-row[data-index='0']");
  await firstRow.click({ position: { x: 24, y: 12 } });
  await panel.getByRole("button", { name: "预览选中页" }).click();
}

test("详情以 200ms 原位缩放进入并提供键盘缩放滑块", async ({ page }) => {
  await openFirstPagePreview(page);
  const dialog = page.locator(".liquid-preview-host .gu-dialog");
  await expect(dialog).toBeVisible();
  await expect(dialog).toHaveCSS("transition-duration", "0.2s, 0.2s");

  const slider = page.getByRole("slider", { name: "预览缩放比例" });
  await slider.focus();
  await slider.press("End");
  await expect(page.locator(".preview-zoom-value")).toHaveText("300%");
  await slider.press("Home");
  await expect(page.locator(".preview-zoom-value")).toHaveText("100%");
});

test("减少动态效果时详情没有空间动画且保持可见", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await openFirstPagePreview(page);
  const dialog = page.locator(".liquid-preview-host .gu-dialog");
  await expect(dialog).toBeVisible();
  await expect(dialog).toHaveCSS("transition-duration", "0s");
  await expect(dialog).toHaveCSS("transform", "none");
  await expect(page.locator(".preview-canvas")).toBeVisible();
});

async function dragFirstPageAcross(page: import("@playwright/test").Page) {
  await gotoCompose(page);
  await setState(page, { selectFiles: ["/tmp/left.pdf", "/tmp/right.pdf"] });
  await loadDocInto(page, 0);
  await loadDocInto(page, 1);
  const source = page
    .locator(".doc-panel[data-panel='0'] .virtual-row[data-index='0']")
    .first();
  const target = page
    .locator(".doc-panel[data-panel='1'] .virtual-row[data-index='0']")
    .first();
  const sourceBox = await source.boundingBox();
  const targetBox = await target.boundingBox();
  if (!sourceBox || !targetBox) throw new Error("row not visible");
  await page.mouse.move(
    sourceBox.x + sourceBox.width / 2,
    sourceBox.y + sourceBox.height / 2,
  );
  await page.mouse.down();
  await page.mouse.move(
    targetBox.x + targetBox.width / 2,
    targetBox.y + targetBox.height * 0.8,
    { steps: 10 },
  );
  await page.mouse.up();
}

test("减少动态效果时跨面板复制不创建飞行节点", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await dragFirstPageAcross(page);
  await expect(page.locator(".page-flight")).toHaveCount(0);
  await expect(
    page.locator(".doc-panel[data-panel='1'] .virtual-row"),
  ).toHaveCount(3);
});

test("没有 Web Animations API 时跨面板复制仍完成", async ({ page }) => {
  await page.addInitScript(() => {
    Object.defineProperty(Element.prototype, "animate", {
      configurable: true,
      value: undefined,
    });
  });
  await dragFirstPageAcross(page);
  await expect(page.locator(".page-flight")).toHaveCount(0);
  await expect(
    page.locator(".doc-panel[data-panel='0'] .virtual-row"),
  ).toHaveCount(2);
  await expect(
    page.locator(".doc-panel[data-panel='1'] .virtual-row"),
  ).toHaveCount(3);
});

test("减少动态效果时首页卡片没有按压缩放", async ({ page }) => {
  await page.addInitScript(() => {
    localStorage.setItem("dhlr:favorites", JSON.stringify(["/pdf/merge"]));
  });
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/#/");
  const card = page.locator(".home-card").first();
  await expect(card).toBeVisible();
  const transitionProperties = await card.evaluate(
    (element) => getComputedStyle(element).transitionProperty,
  );
  expect(
    transitionProperties.split(",").map((value) => value.trim()),
  ).not.toContain("transform");

  const box = await card.boundingBox();
  if (!box) throw new Error("首页卡片不可见");
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await expect(card).toHaveCSS("transform", "none");
  await page.mouse.up();
});

test("鲸鱼娘背景完整加载且仅为装饰层", async ({ page }) => {
  await page.goto("/#/");
  const image = page.locator(".app-background-character");
  await expect(image).toHaveAttribute("alt", "");
  await expect(image).toHaveAttribute("aria-hidden", "true");
  await expect(image).toHaveCSS("pointer-events", "none");
  await expect
    .poll(() => image.evaluate((element: HTMLImageElement) => element.complete))
    .toBe(true);
  const dimensions = await image.evaluate((element: HTMLImageElement) => ({
    width: element.naturalWidth,
    height: element.naturalHeight,
  }));
  expect(dimensions).toEqual({ width: 1077, height: 2048 });
});

test("核心面板使用局部背光、隔离折射和渐变棱线", async ({ page }) => {
  await page.goto("/#/pdf/compose");
  const row = page.locator(".doc-row");
  const panel = page.locator(".doc-panel").first();
  const backlight = await row.evaluate((element) => {
    const style = getComputedStyle(element, "::before");
    return {
      background: style.backgroundImage,
      filter: style.filter,
      pointerEvents: style.pointerEvents,
    };
  });
  expect(backlight.background).not.toBe("none");
  expect(backlight.filter).toContain("blur");
  expect(backlight.pointerEvents).toBe("none");
  await expect(panel).toHaveCSS("isolation", "isolate");
  const refraction = await panel.evaluate((element) => {
    const style = getComputedStyle(element, "::after");
    return {
      blendMode: style.mixBlendMode,
      pointerEvents: style.pointerEvents,
    };
  });
  expect(refraction).toEqual({
    blendMode: "soft-light",
    pointerEvents: "none",
  });

  await openFirstPagePreview(page);
  const dialog = page.locator(".liquid-preview-host .gu-dialog");
  await expect(dialog).toBeVisible();
  const dialogStyle = await dialog.evaluate((element) => {
    const style = getComputedStyle(element);
    return { image: style.backgroundImage, clip: style.backgroundClip };
  });
  expect(dialogStyle.image).toContain("linear-gradient");
  expect(dialogStyle.clip).toContain("border-box");
});

test("降低透明度时人物保留但减弱，折射和核心磨砂移除", async ({ page }) => {
  const session = await page.context().newCDPSession(page);
  await session.send("Emulation.setEmulatedMedia", {
    features: [{ name: "prefers-reduced-transparency", value: "reduce" }],
  });
  await page.goto("/#/pdf/compose");
  const character = page.locator(".app-background-character");
  await expect(character).toBeVisible();
  await expect(character).toHaveCSS("opacity", "0.4");
  await expect(character).toHaveCSS("filter", "none");
  const panel = page.locator(".doc-panel").first();
  await expect(panel).toHaveCSS("backdrop-filter", "none");
  const pseudo = await panel.evaluate((element) => ({
    after: getComputedStyle(element, "::after").display,
    before: getComputedStyle(
      document.querySelector(".doc-row") as Element,
      "::before",
    ).display,
  }));
  expect(pseudo).toEqual({ after: "none", before: "none" });
});

test("所有工具页共享渐变棱线且表单卡没有实时滤镜", async ({ page }) => {
  const routes = [
    "/pdf/to-image",
    "/pdf/merge",
    "/pdf/split",
    "/pdf/print",
    "/image/to-pdf",
    "/image/merge",
    "/image/crop",
    "/image/crop2",
    "/word/to-pdf",
    "/md/to-docx",
    "/md/to-pdf",
    "/system",
    "/system/process",
    "/system/schedule",
    "/system/network-split",
    "/leave",
  ];
  const titles: Record<string, string> = {
    "/pdf/to-image": "PDF 转图片",
    "/pdf/merge": "PDF 合并",
    "/pdf/split": "PDF 拆分",
    "/pdf/print": "PDF 打印",
    "/image/to-pdf": "图片转 PDF",
    "/image/merge": "图片合并",
    "/image/crop": "图片裁剪",
    "/image/crop2": "图片剪裁二",
    "/word/to-pdf": "Word 转 PDF",
    "/md/to-docx": "MD 转 Word",
    "/md/to-pdf": "MD 转 PDF",
    "/system": "环境配置",
    "/system/process": "进程管理",
    "/system/schedule": "作息时间表",
    "/system/network-split": "网络分流",
    "/leave": "请假登记",
  };
  for (const route of routes) {
    await page.goto(`/#${route}`);
    await expect(page.locator(".page-title")).toHaveText(titles[route]);
    const card = page.locator(".form-card").first();
    await expect(card).toBeVisible();
    await expect
      .poll(() =>
        card.evaluate((element) => getComputedStyle(element).backgroundImage),
      )
      .toContain("linear-gradient");
    const style = await card.evaluate((element) => {
      const computed = getComputedStyle(element);
      return {
        clip: computed.backgroundClip,
        filter: computed.backdropFilter,
      };
    });
    expect(style.clip, route).toContain("border-box");
    expect(style.filter, route).toBe("none");
  }
});

test("首页、命令面板和任务条共享玻璃材质", async ({ page }) => {
  await page.goto("/#/");
  const hero = page.locator(".home-hero");
  const heroStyle = await hero.evaluate((element) => {
    const style = getComputedStyle(element);
    return { image: style.backgroundImage, filter: style.backdropFilter };
  });
  expect(heroStyle.image).toContain("linear-gradient");
  expect(heroStyle.filter).toContain("blur");

  await page.keyboard.press("Control+k");
  const palette = page.locator(".gu-dialog");
  await expect(palette).toBeVisible();
  const paletteStyle = await palette.evaluate((element) => {
    const style = getComputedStyle(element);
    return { image: style.backgroundImage, filter: style.backdropFilter };
  });
  expect(paletteStyle.image).toContain("linear-gradient");
  expect(paletteStyle.filter).toContain("blur");
  await page.keyboard.press("Escape");

  const activity = page.locator(".activity-bar");
  const activityStyle = await activity.evaluate((element) => {
    const style = getComputedStyle(element);
    return { image: style.backgroundImage, filter: style.backdropFilter };
  });
  expect(activityStyle.image).toContain("linear-gradient");
  expect(activityStyle.filter).toContain("blur");
});

test("图片内容保持白底且降低透明度时全局材质回退", async ({ page }) => {
  await page.goto("/#/pdf/merge");
  await setState(page, { selectFiles: ["/tmp/a.pdf"] });
  await page.getByRole("button", { name: /添加 PDF/ }).click();
  await page.getByRole("button", { name: "预览结果" }).click();
  await expect(page.locator(".preview-thumb").first()).toHaveCSS(
    "background-color",
    "rgb(255, 255, 255)",
  );

  const session = await page.context().newCDPSession(page);
  await session.send("Emulation.setEmulatedMedia", {
    features: [{ name: "prefers-reduced-transparency", value: "reduce" }],
  });
  await page.goto("/#/pdf/merge");
  const card = page.locator(".form-card").first();
  const cardStyle = await card.evaluate((element) => {
    const style = getComputedStyle(element);
    return { image: style.backgroundImage, filter: style.backdropFilter };
  });
  expect(cardStyle).toEqual({ image: "none", filter: "none" });
  await page.keyboard.press("Control+k");
  const palette = page.locator(".gu-dialog");
  await expect(palette).toBeVisible();
  await expect(palette).toHaveCSS("backdrop-filter", "none");
});
