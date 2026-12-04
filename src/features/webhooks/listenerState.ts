import type { Capture, KeyValue, WebhookListener } from "../../ipc/bindings";
import { portInUse } from "../portInUse";

export const KEY_HEADER_LIMIT = 3;
/** Headers worth showing above a body, most telling first. */
const TELLING = [/signature|-sig\b/i, /^content-type$/i, /^user-agent$/i, /event/i];

export type ListenerKind = "listening" | "failed" | "stopped";

export interface ListenerState {
  readonly kind: ListenerKind;
  readonly word: string;
}

export function listenerState(listener: WebhookListener, failure: string | undefined): ListenerState {
  if (listener.running) return { kind: "listening", word: "Listening" };
  if (failure === undefined) return { kind: "stopped", word: "Stopped" };
  return { kind: "failed", word: portInUse(failure) === null ? "Failed" : "Port in use" };
}

export function listenerLine({ url, config }: WebhookListener): string {
  const port = url ? new URL(url).port : config.port === 0 ? null : String(config.port);
  return port === null ? `any port, ${config.path}` : `:${port}${config.path}`;
}

export function keyHeaders(headers: readonly KeyValue[]): KeyValue[] {
  const picked = TELLING.flatMap((pattern) => headers.filter((h) => pattern.test(h.name)));
  return [...new Set(picked)].slice(0, KEY_HEADER_LIMIT);
}

export const queryRows = (query: string): [string, string][] => [...new URLSearchParams(query)];

/** The text of a captured body, or why there is none to show. */
export function bodyText(capture: Capture): string {
  if (capture.truncated) return "Body exceeded the limit and was not stored.";
  return capture.body_text ?? capture.body_base64 ?? "";
}

export function prettyBody(capture: Capture): string {
  if (capture.truncated || capture.body_text === null) return bodyText(capture);
  try {
    return JSON.stringify(JSON.parse(capture.body_text), null, 2);
  } catch {
    return capture.body_text;
  }
}

export function rawRequest(capture: Capture): string {
  const query = capture.query === "" ? "" : `?${capture.query}`;
  const lines = [`${capture.summary.method} ${capture.summary.path}${query}`, ...capture.headers.map((h) => `${h.name}: ${h.value}`)];
  return `${lines.join("\n")}\n\n${bodyText(capture)}`;
}
