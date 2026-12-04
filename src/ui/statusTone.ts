export type StatusTone = "success" | "info" | "error" | "neutral";

export function statusTone(code: number): StatusTone {
  if (code >= 200 && code < 300) return "success";
  if (code >= 300 && code < 400) return "info";
  if (code >= 400 && code < 600) return "error";
  return "neutral";
}
