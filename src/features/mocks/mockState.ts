import type { KeyValue, MockSummary } from "../../ipc/bindings";
import { OPERATORS, NO_VALUE_OPERATORS, type MResponse, type MRule } from "./mockModel";

/** The backend's wording for a taken port (`mock/server.rs`). */
const PORT_IN_USE = /^Port (\d+) is already in use/;
const CONTENT_TYPE = "content-type";

export type ServerKind = "running" | "starting" | "failed" | "stopped" | "unreadable";

export interface ServerState {
  readonly kind: ServerKind;
  readonly word: string;
}

export const portInUse = (message: string): number | null => {
  const found = PORT_IN_USE.exec(message);
  return found ? Number(found[1]) : null;
};

export function serverState(summary: MockSummary, starting: boolean, failure: string | undefined): ServerState {
  if (summary.error) return { kind: "unreadable", word: "cannot be read" };
  if (summary.running) return { kind: "running", word: "running" };
  if (starting) return { kind: "starting", word: "starting" };
  if (failure !== undefined) return { kind: "failed", word: portInUse(failure) === null ? "failed" : "port in use" };
  return { kind: "stopped", word: "stopped" };
}

export function addressText(summary: MockSummary): string {
  if (summary.url) return new URL(summary.url).host;
  return summary.port === 0 ? "any free port" : `localhost:${summary.port}`;
}

/** How many items a data bucket holds, or `null` when it is not a JSON list. */
export function bucketItems(value: string): number | null {
  try {
    const parsed: unknown = JSON.parse(value);
    return Array.isArray(parsed) ? parsed.length : null;
  } catch {
    return null;
  }
}

function ruleText(rule: MRule): string {
  const target = rule.target.replace("_", " ");
  const subject = rule.modifier ? `${target}.${rule.modifier}` : target;
  const operator = OPERATORS.find((o) => o.value === rule.operator)?.label ?? rule.operator;
  const value = NO_VALUE_OPERATORS.has(rule.operator) ? "" : ` ${rule.value}`;
  return `${rule.invert ? "not " : ""}${subject} ${operator}${value}`;
}

export function ruleSummary(response: MResponse): string {
  if (response.rules.length === 0) return response.default ? "Used when no rules match" : "No rules";
  return response.rules.map(ruleText).join(response.rules_operator === "or" ? " or " : " and ");
}

const isContentType = (header: KeyValue): boolean => header.name.toLowerCase() === CONTENT_TYPE;

export const contentTypeOf = (headers: readonly KeyValue[]): string => headers.find(isContentType)?.value ?? "";

/** Replaces the Content-Type header, adds one, or removes it when `value` is empty. */
export function withContentType(headers: readonly KeyValue[], value: string): KeyValue[] {
  if (value === "") return headers.filter((h) => !isContentType(h));
  if (!headers.some(isContentType)) return [...headers, { name: "Content-Type", value, enabled: true }];
  return headers.map((h) => (isContentType(h) ? { ...h, value } : h));
}
