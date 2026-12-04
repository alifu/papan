import type { RequestKind } from "../../ipc/bindings";

export const REQUEST_KIND_OPTIONS: readonly { readonly kind: RequestKind; readonly label: string }[] = [
  { kind: "http", label: "HTTP" },
  { kind: "graphql", label: "GraphQL" },
  { kind: "soap", label: "SOAP" },
  { kind: "ws", label: "WebSocket" },
  { kind: "grpc", label: "gRPC" },
];

/** What the list badge shows: GraphQL, SOAP and gRPC are always POST and WebSocket is always GET, so they show the protocol. */
export function kindBadge(kind: RequestKind | null, method: string | null): string | null {
  if (kind === "graphql") return "GQL";
  if (kind === "soap") return "SOAP";
  if (kind === "ws") return "WS";
  if (kind === "grpc") return "gRPC";
  return method;
}
