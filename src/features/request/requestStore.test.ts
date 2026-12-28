import { beforeEach, describe, expect, it, vi } from "vitest";
import { useToastStore } from "../../ui/toastStore";
import * as collections from "../collections/api";
import { scratchLocation } from "../locations";
import * as api from "./api";
import { emptyContent } from "./content";
import { isDirty, useRequestStore } from "./requestStore";

vi.mock("../collections/api");
vi.mock("./api");

const loc = scratchLocation("s1");
const state = () => useRequestStore.getState();
const doc = { name: "R", content: { ...emptyContent(), url: "http://x?a=1" } };
const meta = { request_id: "r" } as never;

describe("requestStore", () => {
  beforeEach(() => {
    vi.resetAllMocks();
    useRequestStore.setState({ byTab: {} });
    useToastStore.setState({ toasts: [] });
    vi.mocked(collections.readRequest).mockResolvedValue(doc);
  });

  it("is clean after load and dirty after an edit; reverting clears it", async () => {
    await state().load("t", loc);
    expect(isDirty("t")).toBe(false);
    expect(state().byTab.t.paramRows).toHaveLength(1);

    state().editUrl("t", "http://x?a=2");
    expect(isDirty("t")).toBe(true);
    state().editUrl("t", "http://x?a=1");
    expect(isDirty("t")).toBe(false);
    expect(doc.content.url).toBe("http://x?a=1");
  });

  it("table edits rewrite the URL and move disabled rows to disabled_params", async () => {
    await state().load("t", loc);
    state().editParams("t", [{ name: "a", value: "1", enabled: false }]);

    expect(state().byTab.t.draft).toMatchObject({ url: "http://x", disabled_params: [{ name: "a", value: "1" }] });
  });

  it("saves the draft and clears dirty; a failure keeps it and toasts", async () => {
    vi.mocked(collections.writeRequest).mockResolvedValueOnce(null);
    await state().load("t", loc);
    state().editUrl("t", "http://y");
    await state().save("t", loc);
    expect(collections.writeRequest).toHaveBeenCalledWith(loc, expect.objectContaining({ url: "http://y" }), doc.content);
    expect(isDirty("t")).toBe(false);

    vi.mocked(collections.writeRequest).mockRejectedValueOnce({ code: "io", message: "disk" });
    state().editUrl("t", "http://z");
    await state().save("t", loc);
    expect(isDirty("t")).toBe(true);
    expect(useToastStore.getState().toasts).toHaveLength(1);
  });

  it("keeps the response when only a request of a script was refused", async () => {
    const error = { code: "unapproved_host", message: "Not sent.", detail: "https://a.test" } as const;
    vi.mocked(api.sendRequestOutcome).mockResolvedValue({ meta, scripts: [], error, notices: ["skipped"] });
    await state().load("t", loc);
    await state().send("t", loc);
    expect(state().byTab.t).toMatchObject({ response: meta, error: null, notices: ["skipped", "Not sent."] });
  });

  it("keeps the notices of skipped scripts", async () => {
    vi.mocked(api.sendRequestOutcome).mockResolvedValue({ meta, scripts: [], error: null, notices: ["skipped"] });
    await state().load("t", loc);
    await state().send("t", loc);
    expect(state().byTab.t.notices).toEqual(["skipped"]);
  });

  it("reloads the request when the backend refuses a dropped secret", async () => {
    vi.mocked(api.sendRequestOutcome).mockRejectedValue({ code: "conflict", message: "changed", detail: null });
    await state().load("t", loc);
    await state().send("t", loc);
    expect(collections.readRequest).toHaveBeenCalledTimes(2);
    expect(state().byTab.t.error?.code).toBe("conflict");
  });

  it("remembers when a send started, so the elapsed time is real", async () => {
    vi.mocked(api.sendRequestOutcome).mockReturnValue(new Promise(() => {}));
    await state().load("t", loc);
    const before = Date.now();
    void state().send("t", loc);
    expect(state().byTab.t.sentAt).toBeGreaterThanOrEqual(before);
  });

  it("sends the draft with a request id, then stores the meta", async () => {
    vi.mocked(api.sendRequestOutcome).mockResolvedValue({ meta, scripts: [], error: null, notices: [] });
    await state().load("t", loc);
    state().editUrl("t", "http://y");
    await state().send("t", loc);

    const [id, l, content] = vi.mocked(api.sendRequestOutcome).mock.calls[0];
    expect(id).toMatch(/^[0-9a-f-]{36}$/);
    expect(l).toBe(loc);
    expect(content.url).toBe("http://y");
    expect(state().byTab.t).toMatchObject({ sending: false, response: meta });
  });

  it("keeps script reports, and a null meta leaves no response", async () => {
    const report = { phase: "pre_request", console: [], console_truncated: false, tests: [], changes: [], error: { kind: "exception", message: "boom", script: "request", line: 2 } };
    vi.mocked(api.sendRequestOutcome).mockResolvedValue({ meta: null, scripts: [report], error: null } as never);
    await state().load("t", loc);
    await state().send("t", loc);
    expect(state().byTab.t).toMatchObject({ response: null, error: null, scripts: [report] });

    vi.mocked(api.sendRequestOutcome).mockRejectedValue({ code: "network", message: "x" });
    await state().send("t", loc);
    expect(state().byTab.t.scripts).toEqual([]);
  });

  it("keeps the pre-request report next to a transport failure", async () => {
    const report = { phase: "pre_request", console: [{ level: "log", text: "hi" }], console_truncated: false, tests: [], changes: [], error: null };
    const error = { code: "network", message: "connection refused" };
    vi.mocked(api.sendRequestOutcome).mockResolvedValue({ meta: null, scripts: [report], error } as never);
    await state().load("t", loc);
    await state().send("t", loc);
    expect(state().byTab.t).toMatchObject({ response: null, error, scripts: [report], sending: false });
  });

  it("cancel aborts the in-flight id and a rejection becomes the error", async () => {
    let reject: (e: unknown) => void = () => {};
    vi.mocked(api.sendRequestOutcome).mockReturnValue(new Promise((_, r) => (reject = r)));
    vi.mocked(api.cancelRequest).mockResolvedValue(null);
    await state().load("t", loc);
    const pending = state().send("t", loc);
    state().cancel("t");
    const id = vi.mocked(api.cancelRequest).mock.calls[0][0];
    expect(id).toBe(vi.mocked(api.sendRequestOutcome).mock.calls[0][0]);
    reject({ code: "cancelled", message: "Cancelled" });
    await pending;

    expect(state().byTab.t.error?.code).toBe("cancelled");
    expect(state().byTab.t.sending).toBe(false);
  });

  it("ignores a late result after the tab was dropped", async () => {
    let resolve: (m: never) => void = () => {};
    vi.mocked(api.sendRequestOutcome).mockReturnValue(new Promise((r) => (resolve = r)));
    vi.mocked(api.cancelRequest).mockResolvedValue(null);
    await state().load("t", loc);
    const pending = state().send("t", loc);
    state().drop("t");
    resolve({ meta, scripts: [], error: null } as never);
    await pending;

    expect(state().byTab.t).toBeUndefined();
  });

  describe("a change on disk under unsaved edits", () => {
    const theirs = { name: "R", content: { ...doc.content, url: "http://theirs" } };
    const conflict = { code: "conflict", message: "changed", detail: null };

    const editThenOutsideChange = async () => {
      await state().load("t", loc);
      state().editUrl("t", "http://mine");
      vi.mocked(collections.readRequest).mockResolvedValue(theirs);
      await state().load("t", loc);
    };

    it("keeps the draft and the copy it was based on across a reload", async () => {
      await editThenOutsideChange();

      expect(state().byTab.t.draft?.url).toBe("http://mine");
      expect(state().byTab.t.doc?.content).toEqual(doc.content);
    });

    it("shows the newer copy once the edit is reverted", async () => {
      await editThenOutsideChange();
      state().editUrl("t", "http://x?a=1");

      expect(isDirty("t")).toBe(false);
      expect(state().byTab.t.doc?.content.url).toBe("http://theirs");
      expect(state().byTab.t.paramRows).toHaveLength(0);
    });

    it("asks instead of toasting when the save conflicts", async () => {
      vi.mocked(collections.writeRequest).mockRejectedValue(conflict);
      await editThenOutsideChange();
      await state().save("t", loc);

      expect(state().byTab.t.conflict).toBe(true);
      expect(isDirty("t")).toBe(true);
      expect(useToastStore.getState().toasts).toHaveLength(0);
      state().dismissConflict("t");
      expect(state().byTab.t.conflict).toBe(false);
      expect(isDirty("t")).toBe(true);
    });

    it("removes a typed secret the disk copy lost, from the draft too", async () => {
      const withToken = (token: string) => ({ ...doc, content: { ...doc.content, auth: { type: "bearer", token } as const } });
      vi.mocked(collections.readRequest).mockResolvedValueOnce(withToken("typed"));
      await state().load("t", loc);
      state().editUrl("t", "http://mine");
      vi.mocked(collections.readRequest).mockResolvedValueOnce(withToken(""));
      await state().load("t", loc);

      expect(state().byTab.t.draft).toMatchObject({ url: "http://mine", auth: { token: "" } });
      expect(useToastStore.getState().toasts).toHaveLength(1);
    });

    it("Keep mine writes the draft without an expected copy", async () => {
      vi.mocked(collections.writeRequest).mockRejectedValueOnce(conflict).mockResolvedValueOnce(null);
      await editThenOutsideChange();
      await state().save("t", loc);
      await state().keepMine("t", loc);

      expect(collections.writeRequest).toHaveBeenLastCalledWith(loc, expect.objectContaining({ url: "http://mine" }), null);
      expect(state().byTab.t).toMatchObject({ conflict: false, draft: null });
      expect(state().byTab.t.doc?.content.url).toBe("http://mine");
    });

    it("Load theirs drops the draft and shows the disk copy", async () => {
      vi.mocked(collections.writeRequest).mockRejectedValueOnce(conflict);
      await editThenOutsideChange();
      await state().save("t", loc);
      await state().loadTheirs("t", loc);

      expect(state().byTab.t).toMatchObject({ conflict: false, draft: null });
      expect(state().byTab.t.doc?.content.url).toBe("http://theirs");
      expect(collections.writeRequest).toHaveBeenCalledTimes(1);
    });
  });
});
