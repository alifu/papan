import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";
import { THEME_MODES } from "./themeStore";

// Vitest blanks CSS module imports (even ?raw), so read the files directly (vitest runs from the repo root).
const tokensCss = readFileSync("src/theme/tokens.css", "utf8");
const legacyCss = readFileSync("src/theme/legacy.css", "utf8");

const MIN_TEXT_CONTRAST = 4.5;
const MIN_NON_TEXT_CONTRAST = 3;

type TokenMap = Readonly<Record<string, string>>;

function parseTokens(css: string, selector: string): TokenMap {
  const start = css.indexOf(selector);
  if (start < 0) throw new Error(`missing ${selector}`);
  const block = css.slice(start, css.indexOf("}", start));
  return Object.fromEntries(
    [...block.matchAll(/(--[\w-]+):\s*([^;]+);/g)].map(([, name, value]) => [name, value.trim()]),
  );
}

function resolveColor(tokens: TokenMap, name: string): string {
  const value = tokens[name];
  if (value === undefined) throw new Error(`undefined token ${name}`);
  const alias = /^var\((--[\w-]+)\)$/.exec(value);
  if (alias) return resolveColor(tokens, alias[1]);
  if (!/^#[0-9A-Fa-f]{6}$/.test(value)) throw new Error(`${name} is not a colour: ${value}`);
  return value;
}

function luminance(hex: string): number {
  const channels = [1, 3, 5].map((i) => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * channels[0] + 0.7152 * channels[1] + 0.0722 * channels[2];
}

function contrast(a: string, b: string): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

const SURFACES = [
  "--bg-app",
  "--bg-sidebar",
  "--bg-panel",
  "--bg-elevated",
  "--bg-input",
  "--bg-hover",
  "--bg-selected",
  "--accent-subtle",
] as const;

const FOREGROUNDS = [
  "--text-primary",
  "--text-secondary",
  "--text-muted",
  "--accent-default",
  "--method-get",
  "--method-post",
  "--method-put",
  "--method-patch",
  "--method-delete",
  "--status-success",
  "--status-error",
  "--status-info",
  "--code-key",
  "--code-string",
  "--code-number",
  "--code-punct",
] as const;

/** Knob against its track, in both switch states. */
const TOGGLE_PAIRS = [
  ["--toggle-knob-on", "--accent-default"],
  ["--toggle-knob-off", "--toggle-off"],
] as const;

const SYNTAX = ["key", "string", "number", "keyword", "tag", "comment", "var-ok", "var-secret", "var-dynamic"];
const TIMING = ["dns", "connect", "wait", "download"];

/** Names the not-yet-migrated modules still use; removed together with legacy.css. */
const LEGACY_PAIRS: ReadonlyArray<readonly [string, readonly string[]]> = [
  ["--color-text", ["--color-panel-bg", "--color-content-bg", "--color-status-bg", "--toolbar-bg", "--button-bg", "--button-hover-bg", "--button-active-bg"]],
  ["--color-text-muted", ["--color-panel-bg", "--color-content-bg", "--button-hover-bg", "--color-selected-bg"]],
  ["--color-header-text", ["--header-bg", "--color-tab-active-bg"]],
  ["--color-header-strong-text", ["--header-strong-bg"]],
  ["--color-selected-text", ["--color-selected-bg"]],
  ["--color-error-text", ["--color-status-bg", "--color-content-bg"]],
  ...SYNTAX.map((n) => [`--syntax-${n}`, ["--color-content-bg"]] as const),
  ...TIMING.map((n) => [`--timing-${n}`, ["--color-content-bg", "--color-panel-bg"]] as const),
];

const cross = (pairs: ReadonlyArray<readonly [string, readonly string[]]>) =>
  pairs.flatMap(([fg, bgs]) => bgs.map((bg) => [fg, bg] as const));

const TEXT_PAIRS = [
  ...cross(FOREGROUNDS.map((fg) => [fg, SURFACES] as const)),
  ...cross([["--accent-on", ["--accent-default", "--accent-hover"]]]),
  ...cross(LEGACY_PAIRS),
];

const SHIPPED_THEMES = THEME_MODES.filter((mode) => mode !== "system");
const SELECTORS: Readonly<Record<string, string>> = {
  light: ':root,\n:root[data-theme="light"] {',
  dark: ':root[data-theme="dark"] {',
};

const themes = SHIPPED_THEMES.map((name) => [name, parseTokens(tokensCss, SELECTORS[name])] as const);
const legacy = parseTokens(legacyCss, ":root {");

describe("theme tokens", () => {
  it("define the same token names in every shipped theme", () => {
    const [first, ...rest] = themes.map(([, tokens]) => Object.keys(tokens).sort());
    expect(first.length).toBeGreaterThan(20);
    for (const names of rest) expect(names).toEqual(first);
  });

  it("ship no theme blocks beyond the shipped themes", () => {
    const declared = [...tokensCss.matchAll(/\[data-theme="([\w-]+)"\]/g)].map(([, name]) => name);
    expect(declared.sort()).toEqual([...SHIPPED_THEMES].sort());
  });

  describe.each(themes)("%s contrast", (_name, themeTokens) => {
    const tokens = { ...themeTokens, ...legacy };

    it.each(TEXT_PAIRS)("%s on %s meets AA", (fg, bg) => {
      expect(contrast(resolveColor(tokens, fg), resolveColor(tokens, bg))).toBeGreaterThanOrEqual(MIN_TEXT_CONTRAST);
    });

    it.each(TOGGLE_PAIRS)("switch %s on %s is visible", (knob, track) => {
      expect(contrast(resolveColor(tokens, knob), resolveColor(tokens, track))).toBeGreaterThanOrEqual(MIN_NON_TEXT_CONTRAST);
    });

    it.each(SURFACES)("focus ring is visible on %s", (bg) => {
      expect(contrast(resolveColor(tokens, "--focus-ring"), resolveColor(tokens, bg))).toBeGreaterThanOrEqual(
        MIN_NON_TEXT_CONTRAST,
      );
    });
  });
});
