import { describe, expect, it } from "vitest";
import type { Capture, WebhookListener } from "../../ipc/bindings";
import { keyHeaders, listenerLine, listenerState, queryRows, rawRequest } from "./listenerState";
import { DEFAULT_CONFIG } from "./schema";

const IN_USE = "Port 4040 is already in use. Choose another port, or 0 for any free port.";
const listener = (over: Partial<WebhookListener> = {}, port = 4040): WebhookListener => ({
  config: { ...DEFAULT_CONFIG, id: "a", name: "A", port, path: "/hooks" }, running: false, url: null, captured: 0, unmatched: 0, ...over,
});
const header = (name: string, value = "v") => ({ name, value, enabled: true });
const capture: Capture = {
  summary: { id: "c", at_ms: 0, method: "POST", path: "/hooks", size: 2, content_type: "text/plain" },
  query: "a=1&b=two%20words", headers: [header("Host", "x")], remote: "r", body_text: "hi", body_base64: null, truncated: false,
};

describe("listener state", () => {
  it("names the state in words", () => {
    expect(listenerState(listener(), undefined)).toEqual({ kind: "stopped", word: "Stopped" });
    expect(listenerState(listener({ running: true }), IN_USE)).toEqual({ kind: "listening", word: "Listening" });
    expect(listenerState(listener(), IN_USE)).toEqual({ kind: "failed", word: "Port in use" });
    expect(listenerState(listener(), "Boom.")).toEqual({ kind: "failed", word: "Failed" });
  });

  it("shows the port and path, using the bound port while running", () => {
    expect(listenerLine(listener())).toBe(":4040/hooks");
    expect(listenerLine(listener({}, 0))).toBe("any port, /hooks");
    expect(listenerLine(listener({ running: true, url: "http://127.0.0.1:9123/hooks" }, 0))).toBe(":9123/hooks");
  });

  it("picks signature, content type and user agent first", () => {
    const picked = keyHeaders([header("Host"), header("User-Agent"), header("Accept"), header("Content-Type"), header("Stripe-Signature")]);
    expect(picked.map((h) => h.name)).toEqual(["Stripe-Signature", "Content-Type", "User-Agent"]);
  });

  it("splits the query and writes the raw request", () => {
    expect(queryRows(capture.query)).toEqual([["a", "1"], ["b", "two words"]]);
    expect(queryRows("")).toEqual([]);
    expect(rawRequest(capture)).toBe("POST /hooks?a=1&b=two%20words\nHost: x\n\nhi");
  });
});
