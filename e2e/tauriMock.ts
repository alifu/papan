import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import type { Page } from "@playwright/test";
import { installEnvFake } from "./envMock";
import { installPostmanFake } from "./postmanMock";
import { installNetFake } from "./netMock";
import { installGraphqlFake } from "./graphqlMock";
import { installSoapFake } from "./soapMock";
import { installWebhookFake } from "./webhookMock";
import { installJourneyFake } from "./journeyMock";

const FIXTURE_DIR = join(dirname(fileURLToPath(import.meta.url)), "fixtures");
const fixture = (name: string, encoding: "utf8" | "base64"): string => readFileSync(join(FIXTURE_DIR, name), encoding);

declare global {
  interface Window {
    /** Makes the next call to `cmd` reject with an AppError. */
    __failNext: (cmd: string) => void;
  }
}

/**
 * The browser has no Tauri runtime. This installs an in-memory fake of the backend
 * commands (app_info, the 17 storage commands, send/cancel/history; environments are in `envMock.ts`, webhooks in `webhookMock.ts`). `send_request` answers by URL path:
 * `/json`, `/xml`, `/html`, `/image`, `/error` (network error) and `/slow` (pending until cancelled), seeded with one collection and one
 * scratch request, and stubs for the event plugin.
 */
export async function mockTauri(page: Page): Promise<void> {
  const bodies = {
    json: fixture("small.json", "utf8"),
    xml: fixture("feed.xml", "utf8"),
    html: fixture("hostile.html", "utf8"),
    png: fixture("pixel.png", "base64"),
  };
  await page.addInitScript((bodies) => {
    type Args = Record<string, unknown>;
    interface FakeContent { method: string; url: string; [key: string]: unknown }
    interface FakeNode { path: string; kind: "folder" | "request"; name: string; method: string; url: string; content?: FakeContent }
    interface FakeCollection { id: string; name: string; nodes: FakeNode[] }
    interface FakeScratch { id: string; name: string; method: string; url: string; content?: FakeContent }

    const request = (path: string, name: string, method: string, url: string): FakeNode =>
      ({ path, kind: "request", name, method, url });
    const collections: FakeCollection[] = [
      {
        id: "c1",
        name: "Demo API",
        nodes: [
          request("health.http.yaml", "Health", "GET", "https://api.example.com/health"),
          { path: "auth", kind: "folder", name: "Auth", method: "", url: "" },
          request("auth/login.http.yaml", "Login", "POST", "https://api.example.com/login"),
        ],
      },
    ];
    let scratch: FakeScratch[] = [{ id: "s1", name: "Quick check", method: "GET", url: "" }];
    let counter = 1;
    // What an AI assistant marked for removal.
    let removals = [
      {
        id: "r1",
        collection_id: "c1",
        collection_name: "Demo API",
        target: { type: "request", path: "health.http.yaml" },
        name: "Health",
        disk_path: "/work/demo/requests/health.http.yaml",
        requests: 1,
        environments: 0,
        changes: [],
        state: "ready",
        seen: "seen",
        keeps_other_files: false,
      },
    ];
    if (!window.localStorage.getItem("e2e.removals")) removals = [];
    const failing = new Set<string>();

    const appError = (code: string, message: string) => ({ code, message });
    const parentOf = (path: string) => (path.includes("/") ? path.slice(0, path.lastIndexOf("/")) : "");
    const within = (prefix: string, path: string) => path === prefix || path.startsWith(`${prefix}/`);
    const slug = (name: string) =>
      name.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "") || "untitled";
    const find = (id: unknown): FakeCollection => {
      const found = collections.find((c) => c.id === id);
      if (!found) throw appError("not_found", "That collection is not open.");
      return found;
    };
    const node = (c: FakeCollection, path: string): FakeNode => {
      const found = c.nodes.find((n) => n.path === path);
      if (!found) throw appError("not_found", "That item no longer exists.");
      return found;
    };
    const childrenOf = (c: FakeCollection, parent: string): unknown[] =>
      c.nodes
        .filter((n) => parentOf(n.path) === parent)
        .map((n) => ({
          path: n.path,
          name: n.name,
          kind: n.kind,
          method: n.kind === "request" ? n.method : null,
          children: n.kind === "folder" ? childrenOf(c, n.path) : [],
        }));
    const addOnly = new Set<string>();
    const tree = (c: FakeCollection) => ({
      collection: { id: c.id, name: c.name, path: `/demo/${c.id}`, available: true, add_only: addOnly.has(c.id) },
      children: childrenOf(c, ""),
    });
    const change = (c: FakeCollection, path: string | null) => ({ tree: tree(c), path });
    const newPath = (c: FakeCollection, parent: string, name: string, isRequest: boolean): string => {
      const taken = new Set(c.nodes.map((n) => n.path.toLowerCase()));
      const suffix = isRequest ? ".http.yaml" : "";
      for (let i = 1; ; i++) {
        const stem = i === 1 ? slug(name) : `${slug(name)}-${i}`;
        const path = `${parent ? `${parent}/` : ""}${stem}${suffix}`;
        if (!taken.has(path.toLowerCase())) return path;
      }
    };
    const requireName = (name: unknown): string => {
      const trimmed = String(name).trim();
      if (trimmed === "") throw appError("invalid_input", "Name is required.");
      return trimmed;
    };
    const target = (location: { scope: string; id?: string; collection_id?: string; path?: string }) =>
      location.scope === "scratch"
        ? scratch.find((s) => s.id === location.id) ??
          (() => { throw appError("not_found", "That request no longer exists."); })()
        : node(find(location.collection_id), String(location.path));
    const detach = (c: FakeCollection, path: string): FakeNode[] => {
      const moved = c.nodes.filter((n) => within(path, n.path));
      c.nodes = c.nodes.filter((n) => !within(path, n.path));
      return moved;
    };
    const attach = (c: FakeCollection, moved: FakeNode[], from: string, to: string, folder: string, index: number) => {
      const rebased = moved.map((n) => ({ ...n, path: `${to}${n.path.slice(from.length)}` }));
      const siblings = c.nodes.filter((n) => parentOf(n.path) === folder);
      const before = siblings[Math.min(index, siblings.length)];
      const at = before ? c.nodes.indexOf(before) : c.nodes.length;
      c.nodes.splice(at, 0, ...rebased);
    };
    const emptyContent = (method: string, url: string): FakeContent => ({
      method,
      url,
      disabled_params: [],
      headers: [],
      body: { type: "none" },
      auth: { type: "none" },
      settings: { follow_redirects: true, timeout_ms: 30000, verify_tls: true },
      scripts: { enabled: true, pre_request: "", post_response: "" },
    });
    interface Sent { id: string; sent_at_ms: number; name: string; method: string; url: string; status: number | null; error_code: string | null; content: FakeContent }
    let history: Sent[] = [];
    const responseBodies = new Map<string, { encoding: string; data: string }>();
    const pending = new Map<string, (err: unknown) => void>();
    const canned: Record<string, { type: string; encoding: string; data: string }> = {
      "/json": { type: "application/json", encoding: "text", data: bodies.json },
      "/xml": { type: "application/xml", encoding: "text", data: bodies.xml },
      "/html": { type: "text/html", encoding: "text", data: bodies.html },
      "/image": { type: "image/png", encoding: "base64", data: bodies.png },
    };
    const record = (a: Args, status: number | null, errorCode: string | null) => {
      const content = a.content as FakeContent;
      history = [{ id: `h${++counter}`, sent_at_ms: Date.now(), name: "Request", method: content.method, url: content.url, status, error_code: errorCode, content }, ...history];
    };
    const approvedHosts = new Set<string>();
    const sendRequest = (a: Args): Promise<unknown> => {
      const content = a.content as FakeContent;
      const requestId = String(a.requestId);
      const path = new URL(content.url, "http://localhost").pathname;
      if (path === "/slow") {
        return new Promise((_, reject) => pending.set(requestId, reject));
      }
      if (path === "/error") {
        record(a, null, "network");
        return Promise.reject(appError("network", "Could not connect to localhost."));
      }
      const { host } = new URL(content.url, "http://localhost");
      // Only `assistant.test` counts as an address written over MCP.
      if (host === "assistant.test" && !approvedHosts.has(`https://${host}`)) {
        return Promise.reject({ ...appError("unapproved_host", "Not sent."), detail: `https://${host}` });
      }
      const body = canned[path] ?? canned["/json"];
      responseBodies.set(requestId, body);
      record(a, 200, null);
      return Promise.resolve({
        request_id: requestId,
        status: 200,
        status_text: "OK",
        http_version: "HTTP/1.1",
        url: content.url,
        headers: [{ name: "content-type", value: body.type }, { name: "x-demo", value: "1" }],
        cookies: [],
        content_type: body.type,
        size_bytes: body.data.length,
        truncated: false,
        ttfb_ms: 5,
        total_ms: 12,
        tls_verified: true,
        unresolved: [],
      });
    };
    const scratchList = () => scratch.map(({ id, name, method }) => ({ id, name, method }));

    // Scripts mentioning "assistant" count as written over MCP until they are approved.
    const approved = new Set<string>();
    const waits = (text: string) => text.includes("assistant") && !approved.has(text);
    const scratchScripts = (a: Args) => {
      const { location } = a.owner as { location?: { id?: string } };
      const saved = scratch.find((s) => s.id === location?.id)?.content?.scripts as Record<string, string> | undefined;
      return { pre: saved?.pre_request ?? "", post: saved?.post_response ?? "" };
    };
    const handlers: Record<string, (a: Args) => unknown> = {
      unapproved_scripts: (a) => {
        const { pre, post } = scratchScripts(a);
        return { pre_request: waits(pre), post_response: waits(post) };
      },
      approve_script: (a) => {
        approved.add(String(a.reviewed));
        return null;
      },
      // One request waits for removal once the test sets `pendingRemoval`.
      pending_removals: () => removals,
      remove_marked: (a) => {
        const chosen = (a.choices as { id: string }[]).map((c) => c.id);
        const removed = removals.filter((r) => chosen.includes(r.id));
        removed.forEach((r) => detach(find(r.collection_id), r.target.path));
        removals = removals.filter((r) => !chosen.includes(r.id));
        return { removed, failed: [] };
      },
      approve_hosts: (a) => {
        (a.hosts as string[]).forEach((host) => approvedHosts.add(host));
        return null;
      },
      list_mocks: () => [],
      app_info: () => ({ name: "Papan", version: "0.0.0-e2e" }),
      list_collections: () => collections.map(tree),
      create_collection: (a) => {
        const c: FakeCollection = { id: `c${++counter}`, name: requireName(a.name), nodes: [] };
        collections.push(c);
        return tree(c);
      },
      open_collection: () => null,
      close_collection: (a) => {
        collections.splice(collections.indexOf(find(a.collectionId)), 1);
        return null;
      },
      read_tree: (a) => tree(find(a.collectionId)),
      set_add_only: (a) => {
        const id = String(a.collectionId);
        if (a.addOnly) addOnly.add(id);
        else addOnly.delete(id);
        return null;
      },
      create_folder: (a) => {
        const c = find(a.collectionId);
        const name = requireName(a.name);
        const path = newPath(c, String(a.parent), name, false);
        c.nodes.push({ path, kind: "folder", name, method: "", url: "" });
        return change(c, path);
      },
      create_request: (a) => {
        const c = find(a.collectionId);
        const name = requireName(a.name);
        const path = newPath(c, String(a.parent), name, true);
        c.nodes.push(request(path, name, "GET", ""));
        return change(c, path);
      },
      rename_node: (a) => {
        const c = find(a.collectionId);
        const target = node(c, String(a.path));
        target.name = requireName(a.name);
        return change(c, target.path);
      },
      delete_node: (a) => {
        const c = find(a.collectionId);
        node(c, String(a.path));
        detach(c, String(a.path));
        return change(c, null);
      },
      move_node: (a) => {
        const c = find(a.collectionId);
        const path = String(a.path);
        const folder = String(a.targetFolder);
        node(c, path);
        if (within(path, folder)) throw appError("invalid_input", "A folder cannot move into itself.");
        const to = newPath(c, folder, node(c, path).name, node(c, path).kind === "request");
        const moved = detach(c, path);
        attach(c, moved, path, to, folder, Number(a.index));
        return change(c, to);
      },
      read_request: (a) => {
        const t = target(a.location as never);
        return { name: t.name, content: t.content ?? emptyContent(t.method, t.url) };
      },
      write_request: (a) => {
        const t = target(a.location as never);
        const content = a.content as FakeContent;
        t.content = content;
        t.method = content.method;
        t.url = content.url;
        return null;
      },
      list_scratch: scratchList,
      create_scratch: () => {
        const item = { id: `s${++counter}`, name: "Untitled", method: "GET", url: "" };
        scratch.push(item);
        return { id: item.id, name: item.name, method: item.method };
      },
      rename_scratch: (a) => {
        (target({ scope: "scratch", id: String(a.id) }) as FakeScratch).name = requireName(a.name);
        return scratchList();
      },
      delete_scratch: (a) => {
        scratch = scratch.filter((s) => s.id !== a.id);
        return scratchList();
      },
      send_request: sendRequest as never,
      cancel_request: (a) => {
        pending.get(String(a.requestId))?.(appError("cancelled", "Cancelled"));
        pending.delete(String(a.requestId));
        return null;
      },
      read_response_body: (a) => {
        const body = responseBodies.get(String(a.requestId));
        if (!body) throw appError("not_found", "The response is no longer available.");
        return { ...body, truncated: false };
      },
      save_response_body: () => null,
      pick_body_file: () => null,
      clear_cookies: () => null,
      list_history: () => history.map((h) => ({ id: h.id, sent_at_ms: h.sent_at_ms, name: h.name, method: h.method, url: h.url, status: h.status, error_code: h.error_code, total_ms: 12, size_bytes: 0 })),
      clear_history: () => {
        history = [];
        return null;
      },
      restore_history_entry: (a) => {
        const entry = history.find((h) => h.id === a.id);
        if (!entry) throw appError("not_found", "That history entry no longer exists.");
        const item = { id: `s${++counter}`, name: entry.name, method: entry.method, url: entry.url, content: entry.content };
        scratch.push(item);
        return { id: item.id, name: item.name, method: item.method };
      },
      move_scratch_to_collection: (a) => {
        const c = find(a.collectionId);
        const item = target({ scope: "scratch", id: String(a.id) }) as FakeScratch;
        const folder = String(a.targetFolder);
        const path = newPath(c, folder, item.name, true);
        c.nodes.push(request(path, item.name, item.method, item.url));
        scratch = scratch.filter((s) => s.id !== item.id);
        return change(c, path);
      },
    };

    (window as unknown as Record<string, unknown>).__handlers = handlers;
    window.__failNext = (cmd) => void failing.add(cmd);

    // The real command returns a SendOutcome; `/scripted` URLs report one passing post-response test.
    const outcome = (a: Args, meta: unknown) => {
      const path = new URL((a.content as FakeContent).url, "http://localhost").pathname;
      const scripts =
        path === "/scripted"
          ? [{
              phase: "post_response",
              console: [{ level: "log", text: "checked status" }],
              console_truncated: false,
              tests: [{ name: "status is 200", passed: true, error: null }],
              changes: [],
              error: null,
            }]
          : [];
      const pre = ((a.content as FakeContent).scripts as Record<string, string> | undefined)?.pre_request ?? "";
      const notices = waits(pre) ? ["The pre-request script of the request did not run: an AI assistant wrote it."] : [];
      return { meta, scripts, error: null, notices };
    };

    // Event plugin: listeners are remembered so tests can push events with `window.__emit`.
    const callbacks = new Map<number, (event: unknown) => void>();
    const listeners = new Map<string, number[]>();
    (window as unknown as Record<string, unknown>).__emit = (event: string, payload: unknown) => {
      for (const id of listeners.get(event) ?? []) callbacks.get(id)?.({ event, id, payload });
    };

    let callbackId = 0;
    const internals = {
      transformCallback: (callback?: (event: unknown) => void) => {
        const id = ++callbackId;
        if (callback) callbacks.set(id, callback);
        return id;
      },
      unregisterCallback: () => {},
      invoke: (cmd: string, args: Args = {}) => {
        if (cmd === "plugin:event|listen") {
          const name = String(args.event);
          listeners.set(name, [...(listeners.get(name) ?? []), Number(args.handler)]);
          return Promise.resolve(Number(args.handler));
        }
        if (cmd === "plugin:event|unlisten") {
          const name = String(args.event);
          listeners.set(name, (listeners.get(name) ?? []).filter((id) => id !== Number(args.eventId)));
          return Promise.resolve(null);
        }
        if (cmd.startsWith("plugin:event|")) return Promise.resolve(++callbackId);
        if (failing.delete(cmd)) return Promise.reject(appError("io", "Backend says no."));
        const handler = handlers[cmd];
        if (!handler) return Promise.reject(new Error(`unmocked command: ${cmd}`));
        try {
          const result = Promise.resolve(handler(args));
          return cmd === "send_request" ? result.then((meta) => outcome(args, meta)) : result;
        } catch (err) {
          return Promise.reject(err);
        }
      },
    };
    (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = internals;
    (window as unknown as Record<string, unknown>).__TAURI_EVENT_PLUGIN_INTERNALS__ = {
      unregisterListener: () => {},
    };
  }, bodies);
  await installEnvFake(page);
  await installNetFake(page);
  await installSoapFake(page);
  await installPostmanFake(page);
  await installGraphqlFake(page);
  await installWebhookFake(page);
  await installJourneyFake(page);
}
