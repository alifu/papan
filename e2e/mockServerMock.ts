import type { Page } from "@playwright/test";

/**
 * Fake mock servers for the base fake's seeded collection: "Shop" starts, "Taken" finds its port in
 * use and "Slow" never finishes starting. Must run after the base fake has published `window.__handlers`.
 */
export async function installMockServerFake(page: Page, { empty = false } = {}): Promise<void> {
  await page.addInitScript((empty) => {
    type Args = Record<string, any>; // eslint-disable-line @typescript-eslint/no-explicit-any
    const w = window as unknown as { __handlers: Record<string, (a: Args) => unknown> };
    const response = (id: string, status: number, label: string, extra: Args = {}) => ({
      id, status, label, headers: [{ name: "Content-Type", value: "application/json", enabled: true }],
      body: '{\n  "id": "{{urlParam \'id\'}}",\n  "name": "Teak chair"\n}', ...extra,
    });
    const mock = (name: string, port: number) => ({
      name, port,
      data: [{ id: "b1", name: "products", value: "[{},{}]" }],
      routes: [
        { id: "r1", method: "get", endpoint: "products/:id", responses: [
          response("a", 200, "Product found", { default: true }),
          response("b", 404, "Not found", { rules: [{ target: "params", modifier: "id", operator: "equals", value: "missing" }] }),
        ] },
        { id: "r2", method: "delete", endpoint: "carts/:id", responses: [response("c", 204, "Removed", { default: true })] },
        { id: "r3", method: "get", endpoint: "products", kind: "crud", bucket: "b1", responses: [] },
      ],
    });
    const files: Record<string, ReturnType<typeof mock>> = empty ? {} : { shop: mock("Shop", 3000), taken: mock("Taken", 3001), slow: mock("Slow", 3002) };
    const running = new Set<string>();
    const summary = (file: string) => ({
      file, name: files[file].name, port: files[file].port, routes: files[file].routes.length,
      running: running.has(file), url: running.has(file) ? `http://127.0.0.1:${files[file].port}` : null, error: null,
    });
    const hit = (id: number, method: string, path: string, status: number) => ({
      id, at_ms: Date.now() - (5 - id) * 20000, method, path, query: "", headers: [], body_text: "", body_truncated: false, remote: "127.0.0.1", route_id: "r1", response_id: "a", status, duration_ms: 120 + id,
    });
    Object.assign(w.__handlers, {
      list_mocks: () => Object.keys(files).map(summary),
      read_mock: (a: Args) => files[a.file],
      save_mock: (a: Args) => {
        const file = (a.file as string | null) ?? "new";
        files[file] = { data: [], routes: [], ...(a.mock as object) } as unknown as ReturnType<typeof mock>;
        return summary(file);
      },
      mock_log: (a: Args) => (a.file === "shop" ? [hit(1, "GET", "/products/missing", 404), hit(2, "POST", "/orders", 201), hit(3, "GET", "/products/prd_8f2k1", 200)] : []),
      clear_mock_log: () => null,
      start_mock: (a: Args) => {
        if (a.file === "slow") return new Promise(() => {});
        if (a.file === "taken") return Promise.reject({ code: "invalid_input", message: "Port 3001 is already in use. Choose another port, or 0 for any free port." });
        running.add(a.file);
        return summary(a.file).url;
      },
      stop_mock: (a: Args) => {
        running.delete(a.file);
        return null;
      },
    });
  }, empty);
}
