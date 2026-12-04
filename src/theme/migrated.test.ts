import { readdirSync, readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

/** The old token names are gone; no module may bring them back. */
const MIGRATED = ["collections", "curl", "environments", "graphql", "grpc", "history", "journeys", "mocks", "request", "response", "scratch", "soap", "webhooks", "ws"];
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
