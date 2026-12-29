import type { Auth, RequestContent } from "../../ipc/bindings";

/** The same names as in `logging/redact.rs`. */
const SENSITIVE_HEADERS: ReadonlySet<string> = new Set([
  "authorization",
  "proxy-authorization",
  "cookie",
  "set-cookie",
  "x-api-key",
  "x-auth-token",
  "x-csrf-token",
]);

const isSensitive = (name: string): boolean => SENSITIVE_HEADERS.has(name.trim().toLowerCase());
const isVariable = (value: string): boolean => /^\s*\{\{[^{}\r\n]+\}\}\s*$/.test(value);

function authSecret(auth: Auth): string {
  switch (auth.type) {
    case "basic":
    case "digest":
      return auth.password;
    case "bearer":
      return auth.token;
    case "api_key":
      return auth.value;
    case "oauth2":
      return auth.client_secret;
    default:
      return "";
  }
}

function blankAuth(auth: Auth): Auth {
  switch (auth.type) {
    case "basic":
    case "digest":
      return { ...auth, password: "" };
    case "bearer":
      return { ...auth, token: "" };
    case "api_key":
      return { ...auth, value: "" };
    case "oauth2":
      return { ...auth, client_secret: "" };
    default:
      return auth;
  }
}

const secretsOf = (content: RequestContent): ReadonlySet<string> =>
  new Set(
    [authSecret(content.auth), ...content.headers.filter((h) => isSensitive(h.name)).map((h) => h.value)].filter(
      (value) => value !== "" && !isVariable(value),
    ),
  );

/**
 * `draft` without the typed secrets that `base` had and `fresh` has not. The backend drops
 * them when the host, a script or the TLS check changed outside the app; an open draft must
 * not send them either. Returns `draft` itself when it holds none.
 */
export function withoutDroppedSecrets(draft: RequestContent, base: RequestContent, fresh: RequestContent): RequestContent {
  const kept = secretsOf(fresh);
  const dropped = new Set([...secretsOf(base)].filter((secret) => !kept.has(secret)));
  if (![...secretsOf(draft)].some((secret) => dropped.has(secret))) return draft;
  return {
    ...draft,
    auth: dropped.has(authSecret(draft.auth)) ? blankAuth(draft.auth) : draft.auth,
    headers: draft.headers.map((h) => (isSensitive(h.name) && dropped.has(h.value) ? { ...h, value: "" } : h)),
  };
}
