import { readdirSync, readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const MOTION_FILE = "src/theme/motion.css";
const MOVES = /(?:^|[\s;{])(?:transition|animation)(?:-[a-z-]+)?\s*:|@keyframes/;

const cssFiles = (dir: string): string[] =>
  readdirSync(dir).flatMap((name) => {
    const path = `${dir}/${name}`;
    if (!name.includes(".")) return cssFiles(path);
    return name.endsWith(".css") ? [path] : [];
  });

const withoutComments = (css: string): string => css.replace(/\/\*[\s\S]*?\*\//g, "").trim();
const motion = () => withoutComments(readFileSync(MOTION_FILE, "utf8"));

describe("motion", () => {
  it("lives in one stylesheet", () => {
    const elsewhere = cssFiles("src").filter((file) => file !== MOTION_FILE && MOVES.test(withoutComments(readFileSync(file, "utf8"))));
    expect(elsewhere).toEqual([]);
  });

  it("is all inside the no-preference media query", () => {
    const css = motion();
    expect(css.startsWith("@media (prefers-reduced-motion: no-preference) {")).toBe(true);
    let depth = 0;
    const closes: number[] = [];
    for (let i = 0; i < css.length; i += 1) {
      if (css[i] === "{") depth += 1;
      if (css[i] === "}" && (depth -= 1) === 0) closes.push(i);
    }
    expect(closes).toEqual([css.length - 1]);
  });

  it("pulses the live dot three times and stops", () => {
    expect(motion()).toMatch(/animation: live-pulse [^;,]* 3;/);
  });

  it("repeats forever only while something is in flight", () => {
    const endless = [...motion().matchAll(/([^{}]+)\{[^{}]*\binfinite\b[^{}]*\}/g)].map((m) => m[1]!.trim());
    expect(endless).toEqual([".request-progress-on .request-progress-bar", ".btn .spinner", ".journey-canvas .journey-edge-active .react-flow__edge-path"]);
  });
});
