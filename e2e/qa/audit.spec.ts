import { mkdirSync, writeFileSync } from "node:fs";
import { test, type Browser, type Page } from "@playwright/test";
import { keyboardChecks, listControls, snapshot, staticChecks, type Control, type Finding } from "./inspect";
import { openScenario, SCENARIOS, THEMES, type Theme } from "./scenarios";

const OUT = "test-results-qa/results";
const NORMAL = { width: 1280, height: 800 };
/** The smallest window; the sidebar collapses on the way down and can be opened again. */
const SMALLEST = { width: 960, height: 600 };

async function fresh<T>(browser: Browser, theme: Theme, scenario: string, use: (page: Page, errors: string[]) => Promise<T>): Promise<T> {
  const context = await browser.newContext({ viewport: NORMAL, baseURL: "http://localhost:1420" });
  try {
    const page = await context.newPage();
    page.setDefaultTimeout(5_000);
    return await use(page, await openScenario(page, theme, scenario));
  } finally {
    await context.close();
  }
}

async function press(page: Page, control: Control): Promise<void> {
  const target = page.locator(`[data-qa="${control.index}"]`);
  if (control.role === "separator") {
    await target.focus();
    await page.keyboard.press("ArrowRight");
    await page.keyboard.press("ArrowDown");
  } else if (control.tag === "select") {
    const other = await target.evaluate((el: HTMLSelectElement) => [...el.options].find((o) => !o.disabled && o.value !== el.value)?.value);
    if (other === undefined) throw new Error("only one option");
    await target.selectOption(other);
  } else if (control.tag === "textarea" || (control.tag === "input" && !["checkbox", "radio", "button", "submit", "file"].includes((await target.getAttribute("type")) ?? "text"))) {
    const type = await target.getAttribute("type");
    const numeric = type === "number" || (await target.getAttribute("inputmode")) === "numeric";
    await target.fill(numeric ? "7" : "qa");
  } else if (control.tag === "div" && (await target.getAttribute("contenteditable")) === "true") {
    await target.click();
    await page.keyboard.type("q");
  } else {
    // Row menus only appear while their row is hovered.
    const row = target.locator('xpath=ancestor::*[@role="treeitem" or self::li][1]');
    if ((await target.getAttribute("role")) === "menuitem" && (await row.count())) await row.hover({ position: { x: 4, y: 4 } });
    await target.click({ timeout: 2_000 });
  }
}

async function outcome(browser: Browser, theme: Theme, scenario: string, control: Control) {
  return fresh(browser, theme, scenario, async (page, errors) => {
    const now = (await listControls(page))[control.index];
    // Capture rows carry the time they arrived, which differs from one load to the next.
    const steady = (name: string) => name.replace(/\d\d:\d\d:\d\d/, "");
    if (!now || steady(now.name) !== steady(control.name)) return { result: "UNSTABLE", errors };
    if (control.disabled) return { result: "disabled", errors };
    const before = await snapshot(page);
    try {
      await press(page, now);
    } catch (error) {
      return { result: `BLOCKED: ${(error as Error).message.split("\n")[0]!.slice(0, 120)}`, errors };
    }
    let after = before;
    const parts: string[] = [];
    for (const wait of [250, 700]) {
      await page.waitForTimeout(wait);
      after = await snapshot(page);
      const calls = after.calls.slice(before.calls.length);
      if (calls.length) parts.push(`calls ${[...new Set(calls)].join(", ")}`);
      if (after.theme !== before.theme) parts.push(`theme ${after.theme}`);
      if (after.fields !== before.fields) parts.push("field value changed");
      if (after.dom !== before.dom) parts.push("screen changed");
      if (parts.length) break;
    }
    const result = parts.length ? parts.join("; ") : control.current ? "already selected" : "NO EFFECT";
    return { result, errors };
  });
}

for (const theme of THEMES) {
  for (const scenario of Object.keys(SCENARIOS)) {
    test(`${theme} ${scenario}`, async ({ browser }) => {
      test.setTimeout(600_000);
      const findings: Finding[] = [];
      const controls = await fresh(browser, theme, scenario, async (page, errors) => {
        const list = await listControls(page);
        findings.push(...(await staticChecks(page)));
        const keyboard = await keyboardChecks(page);
        findings.push(...keyboard.findings, ...errors.map((detail) => ({ check: "console", detail })));
        return list;
      });
      await fresh(browser, theme, scenario, async (page, errors) => {
        await page.setViewportSize(SMALLEST);
        await page.waitForTimeout(300);
        const check = async (label: string) => {
          const small = (await staticChecks(page)).filter((f) => f.check === "overflow");
          findings.push(...small.map((f) => ({ ...f, detail: `${label}: ${f.detail}` })));
          await page.screenshot({ path: `test-results-qa/shots/${theme.toLowerCase()}-${scenario}-${label}.png` });
        };
        await check("960");
        const expand = page.getByRole("button", { name: "Expand sidebar" });
        if (await expand.isVisible()) {
          await expand.click({ timeout: 1_000 }).then(() => check("960-sidebar"), () => {});
        }
        findings.push(...errors.map((detail) => ({ check: "console", detail: `at 960x600: ${detail}` })));
      });
      for (const control of controls) {
        if (!control.name) findings.push({ check: "name", detail: `${control.tag} #${control.index} has no accessible name` });
        const wanted = control.disabled ? "not-allowed" : "pointer";
        const typing = ["input", "textarea"].includes(control.tag) || control.role === "textbox";
        if (!typing && control.role !== "separator" && control.cursor !== wanted) findings.push({ check: "cursor", detail: `"${control.name}" shows ${control.cursor}, expected ${wanted}` });
      }
      const rows = [];
      for (const control of controls) {
        const { result, errors } = await outcome(browser, theme, scenario, control);
        findings.push(...errors.map((detail) => ({ check: "console", detail: `after "${control.name}": ${detail}` })));
        rows.push({ control: `${control.role || control.tag} "${control.name}"`, result });
      }
      mkdirSync(OUT, { recursive: true });
      writeFileSync(`${OUT}/${theme.toLowerCase()}-${scenario}.json`, JSON.stringify({ theme, scenario, findings, rows }, null, 1));
    });
  }
}
