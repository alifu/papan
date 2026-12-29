import { describe, expect, it } from "vitest";
import type { RequestContent } from "../../ipc/bindings";
import { emptyContent } from "./content";
import { withoutDroppedSecrets } from "./typedSecrets";

const header = (name: string, value: string) => ({ name, value, enabled: true });
const content = (token: string, key: string): RequestContent => ({
  ...emptyContent(),
  auth: { type: "bearer", token },
  headers: [header("Accept", "json"), header("X-Api-Key", key)],
});

describe("withoutDroppedSecrets", () => {
  it("blanks the secrets the disk copy no longer has, and nothing else", () => {
    const draft = { ...content("typed", "key"), url: "http://mine" };

    expect(withoutDroppedSecrets(draft, content("typed", "key"), content("", ""))).toEqual({
      ...content("", ""),
      url: "http://mine",
    });
  });

  it("returns the same draft when every secret is still there", () => {
    const draft = content("typed", "key");
    expect(withoutDroppedSecrets(draft, draft, content("typed", "key"))).toBe(draft);
  });

  it("blanks a header whose row was removed", () => {
    const fresh = { ...content("typed", ""), headers: [] };
    const cleaned = withoutDroppedSecrets(content("typed", "key"), content("typed", "key"), fresh);
    expect(cleaned.headers[1].value).toBe("");
    expect(cleaned.headers[0].value).toBe("json");
  });

  it("keeps a variable and a secret typed since", () => {
    const draft = content("new", "{{key}}");
    expect(withoutDroppedSecrets(draft, content("old", "{{key}}"), content("", ""))).toBe(draft);
  });
});
