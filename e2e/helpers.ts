import { expect, type Page } from "@playwright/test";
import { TAURI_MOCK } from "./tauri-mock";

export async function setup(page: Page) {
  await page.addInitScript(TAURI_MOCK);
}

export function calls(page: Page) {
  return page.evaluate(() => window.__E2E_CALLS__);
}

export function setState(page: Page, patch: Record<string, unknown>) {
  return page.evaluate((p) => Object.assign(window.__E2E_STATE__, p), patch);
}

export function release(page: Page) {
  return page.evaluate(() => {
    if (window.__E2E_STATE__._release) {
      window.__E2E_STATE__._release();
      window.__E2E_STATE__._release = null;
    }
  });
}

/** 点击指定面板的选择/更换按钮（Compose 用） */
export async function loadDocInto(page: Page, panel: 0 | 1) {
  const head = page.locator(".doc-panel").nth(panel).locator(".doc-head");
  await head.getByRole("button", { name: /选择|更换/ }).click();
}

export async function gotoCompose(page: Page) {
  await page.goto("/#/pdf/compose");
  await expect(page.locator(".doc-panel")).toHaveCount(2);
}
