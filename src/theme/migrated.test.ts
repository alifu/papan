import { readdirSync, readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

/** Modules already moved to the new token names; each screen of phase 4 adds its own. */
const MIGRATED = ["collections", "curl", "environments", "graphql", "grpc", "history", "mocks", "request", "response", "scratch", "soap", "ws"];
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
