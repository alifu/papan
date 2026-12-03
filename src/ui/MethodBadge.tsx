const METHOD_COLOURS = new Set(["GET", "POST", "PUT", "PATCH", "DELETE"]);
const SHORT: Readonly<Record<string, string>> = { DELETE: "DEL", OPTIONS: "OPT" };

export interface MethodBadgeProps {
  /** An HTTP method, or a protocol name (GQL, SOAP, WS, gRPC). */
  readonly method: string;
}

/** Fixed-width method label, so names beside it line up. */
export function MethodBadge({ method }: MethodBadgeProps) {
  const tone = METHOD_COLOURS.has(method) ? method.toLowerCase() : "other";
  const short = SHORT[method];
  return (
    <span className={`method-badge method-${tone}`} title={short ? method : undefined}>
      {short ?? method}
    </span>
  );
}
