import { readdirSync, readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const sources = (dir: string): string[] =>
  readdirSync(dir).flatMap((name) => {
    const path = `${dir}/${name}`;
    if (!name.includes(".")) return sources(path);
    return /\.tsx?$/.test(name) && !name.includes(".test.") ? [path] : [];
  });

const cssImports = (file: string) => [...readFileSync(file, "utf8").matchAll(/^import "([^"]+\.css|@fontsource[^"]+)";/gm)].map((m) => m[1]!);
const fileName = (specifier: string) => (specifier.startsWith(".") ? specifier.split("/").pop()! : specifier);

describe("stylesheet order", () => {
  it("lists every stylesheet up front, so loading a screen later cannot reorder the cascade", () => {
    const listed = cssImports("src/styles.ts").map(fileName);
    const used = sources("src")
      .filter((file) => file !== "src/styles.ts" && !file.startsWith("src/dev/"))
      .flatMap(cssImports)
      .map(fileName);
    expect(used.filter((name) => !listed.includes(name))).toEqual([]);
  });

  it("is loaded before anything that imports a screen's own styles", () => {
    const main = readFileSync("src/main.tsx", "utf8");
    expect(main.indexOf('import "./styles";')).toBeGreaterThan(-1);
    expect(main.indexOf('import "./styles";')).toBeLessThan(main.indexOf('from "./App"'));
  });
});
