import { readdirSync, readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

/** The old token names are gone; no module may bring them back. */
const MIGRATED = ["collections", "curl", "environments", "git", "graphql", "grpc", "history", "journeys", "mocks", "request", "response", "scratch", "soap", "webhooks", "ws"];
const LEGACY = /var\(--(color|syntax|timing|button|header|toolbar)-[\w-]+|var\(--font-family/g;

const filesOf = (feature: string) =>
  readdirSync(`src/features/${feature}`)
    .filter((name) => /\.(css|tsx?)$/.test(name) && !name.includes(".test."))
    .map((name) => `src/features/${feature}/${name}`);

describe("migrated modules", () => {
  it.each(MIGRATED)("%s uses no legacy token names", (feature) => {
    const found = filesOf(feature).flatMap((file) => (readFileSync(file, "utf8").match(LEGACY) ?? []).map((m) => `${file}: ${m}`));
    expect(found).toEqual([]);
  });
});

describe("interface copy", () => {
  const sources = (dir: string): string[] =>
    readdirSync(dir).flatMap((name) => {
      const path = `${dir}/${name}`;
      if (!name.includes(".")) return sources(path);
      return /\.(tsx?|css)$/.test(name) && !name.includes(".test.") ? [path] : [];
    });

  it("has no em dash", () => {
    expect(sources("src").filter((file) => readFileSync(file, "utf8").includes("\u2014"))).toEqual([]);
  });
});

describe("journey styles", () => {
  it("take every colour from the tokens", () => {
    const css = readFileSync("src/features/journeys/journeys.css", "utf8");
    expect(css.match(/#[0-9a-f]{3,8}\b|var\(--(border|surface|text|accent)[,)]/gi) ?? []).toEqual([]);
  });
});
