import type { Page } from "@playwright/test";

export interface Control {
  readonly index: number;
  readonly tag: string;
  readonly role: string;
  readonly name: string;
  readonly disabled: boolean;
  /** Already the selected one, so pressing it changes nothing by design. */
  readonly current: boolean;
  readonly cursor: string;
}

export interface Finding {
  readonly check: string;
  readonly detail: string;
}

/** Lists the controls in the open menu or dialog, else on the page, and marks each with `data-qa`. */
export const listControls = (page: Page): Promise<Control[]> =>
  page.evaluate(() => {
    const selector =
      'button, a[href], summary, select, input, textarea, [contenteditable="true"], [role="button"], [role="tab"], [role="switch"], [role="menuitem"], [role="menuitemradio"], [role="treeitem"], [role="separator"][tabindex]';
    const shown = (el: Element) => {
      const box = el.getBoundingClientRect();
      return box.width > 0 && box.height > 0 && getComputedStyle(el).visibility !== "hidden";
    };
    const layers = [...document.querySelectorAll('[role="menu"], dialog[open], [role="dialog"]')].filter(shown);
    const scope: ParentNode = layers.at(-1) ?? document;
    const text = (el: Element | null | undefined) => {
      if (!el) return "";
      const copy = el.cloneNode(true) as Element;
      copy.querySelectorAll('[aria-hidden="true"]').forEach((hidden) => hidden.remove());
      return (copy.textContent ?? "").replace(/\s+/g, " ").trim();
    };
    const nameOf = (el: Element) => {
      const labelled = el.getAttribute("aria-labelledby")?.split(" ").map((id) => text(document.getElementById(id))).join(" ").trim();
      const labels = (el as HTMLInputElement).labels;
      const own = /^(INPUT|SELECT|TEXTAREA)$/.test(el.tagName) ? "" : text(el);
      return (
        el.getAttribute("aria-label") || labelled || (labels?.length ? text(labels[0]) : "") || own ||
        el.getAttribute("title") || el.getAttribute("placeholder") || ""
      ).slice(0, 70);
    };
    document.querySelectorAll("[data-qa]").forEach((el) => el.removeAttribute("data-qa"));
    return [...scope.querySelectorAll(selector)].filter(shown).map((el, index) => {
      el.setAttribute("data-qa", String(index));
      const attr = (name: string) => el.getAttribute(name);
      return {
        index,
        tag: el.tagName.toLowerCase(),
        role: attr("role") ?? "",
        name: nameOf(el),
        disabled: (el as HTMLButtonElement).disabled === true || attr("aria-disabled") === "true",
        current:
          attr("aria-selected") === "true" && attr("role") === "tab" ? true
          : attr("aria-pressed") === "true" || (el as HTMLInputElement).type === "radio" && (el as HTMLInputElement).checked ? true
          : attr("aria-current") === "true" || attr("aria-current") === "page" || (attr("role") === "menuitemradio" && attr("aria-checked") === "true"),
        cursor: getComputedStyle(el).cursor,
      };
    });
  });

/** Everything a press could visibly change, plus the commands sent to the backend. */
export const snapshot = (page: Page) =>
  page.evaluate(() => ({
    dom: document.body.innerHTML.replace(/ data-qa="\d+"/g, ""),
    fields: [...document.querySelectorAll<HTMLInputElement>("input, textarea, select")].map((f) => `${f.value}|${f.checked}`).join("\n"),
    theme: document.documentElement.dataset.theme ?? "",
    calls: [...window.__calls],
  }));

/** Names, cursors, horizontal overflow and text contrast of what is on screen. */
export const staticChecks = (page: Page): Promise<Finding[]> =>
  page.evaluate(() => {
    const findings: { check: string; detail: string }[] = [];
    const overflow = document.documentElement.scrollWidth - window.innerWidth;
    if (overflow > 0) findings.push({ check: "overflow", detail: `page is ${overflow}px wider than the window` });

    const canvas = document.createElement("canvas");
    canvas.width = canvas.height = 1;
    const paint = canvas.getContext("2d", { willReadFrequently: true })!;
    const rgba = (colors: string[]) => {
      paint.clearRect(0, 0, 1, 1);
      for (const color of colors) {
        paint.fillStyle = color;
        paint.fillRect(0, 0, 1, 1);
      }
      return paint.getImageData(0, 0, 1, 1).data;
    };
    const luminance = (c: Uint8ClampedArray) => {
      const [r, g, b] = [c[0]!, c[1]!, c[2]!].map((v) => (v / 255 <= 0.04045 ? v / 255 / 12.92 : ((v / 255 + 0.055) / 1.055) ** 2.4));
      return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!;
    };
    const seen = new Set<string>();
    const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    while (walker.nextNode()) {
      const text = walker.currentNode.textContent!.trim();
      const el = walker.currentNode.parentElement!;
      if (!text || el.closest('[aria-hidden="true"], :disabled, [aria-disabled="true"], option, script, style')) continue;
      const box = el.getBoundingClientRect();
      const style = getComputedStyle(el);
      if (box.width <= 1 || box.height <= 1 || style.visibility === "hidden") continue;
      const backgrounds: string[] = [];
      let faded = 1;
      for (let node: Element | null = el; node; node = node.parentElement) {
        const s = getComputedStyle(node);
        faded *= Number(s.opacity);
        backgrounds.unshift(s.backgroundColor);
      }
      if (faded === 0) continue;
      const back = rgba(["white", ...backgrounds]);
      const front = rgba(["white", ...backgrounds, style.color]);
      const [high, low] = [luminance(front), luminance(back)].sort((a, b) => b - a);
      const ratio = (high! + 0.05) / (low! + 0.05);
      const large = parseFloat(style.fontSize) >= 24 || (parseFloat(style.fontSize) >= 18.66 && Number(style.fontWeight) >= 700);
      const needed = large ? 3 : 4.5;
      const key = `${style.color} on ${backgrounds.filter((b) => b !== "rgba(0, 0, 0, 0)").at(-1)}`;
      if (ratio < needed - 0.01 && !seen.has(key)) {
        seen.add(key);
        findings.push({ check: "contrast", detail: `${ratio.toFixed(2)}:1 "${text.slice(0, 40)}" in .${el.className || el.tagName.toLowerCase()} (${key})` });
      }
    }
    return findings;
  });

/** Tabs through the screen and reports focus stops without a visible indicator. */
export async function keyboardChecks(page: Page, presses = 80): Promise<{ stops: number; findings: Finding[] }> {
  const findings: Finding[] = [];
  const stops = new Set<string>();
  for (let i = 0; i < presses; i += 1) {
    await page.keyboard.press("Tab");
    // CodeMirror marks itself focused a moment after the browser does.
    await page.waitForTimeout(30);
    const stop = await page.evaluate(() => {
      const el = document.activeElement as HTMLElement | null;
      if (!el || el === document.body) return null;
      const ringed = (node: Element | null) => {
        if (!node) return false;
        const s = getComputedStyle(node);
        return (s.outlineStyle !== "none" && parseFloat(s.outlineWidth) > 0) || s.boxShadow !== "none";
      };
      const wrapper = el.closest(".collections-filter, .cm-editor, .url-box, .url-field");
      const edge = el.matches(".react-flow__edge") && parseFloat(getComputedStyle(el.querySelector(".react-flow__edge-path")!).strokeWidth) >= 3;
      const visible = edge || ringed(el) || ringed(wrapper) || (!!el.closest(".collections-filter") && wrapper!.matches(":focus-within"));
      const id = `${el.tagName.toLowerCase()}.${el.className} "${(el.getAttribute("aria-label") ?? el.textContent ?? "").trim().slice(0, 40)}"`;
      return { id, visible };
    });
    if (!stop) continue;
    if (!stop.visible && !stops.has(stop.id)) findings.push({ check: "focus", detail: `no visible indicator on ${stop.id}` });
    stops.add(stop.id);
  }
  return { stops: stops.size, findings };
}
