import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Capture, WebhookListener } from "../../ipc/bindings";
import { useTabsStore } from "../../shell/tabsStore";
import { copyText } from "../response/clipboard";
import { CaptureDetail } from "./CaptureDetail";
import { ListenerEditor } from "./ListenerEditor";
import { DEFAULT_CONFIG } from "./schema";
import { WebhookTab } from "./WebhookTab";
import { WebhooksPanel } from "./WebhooksPanel";
import * as api from "./api";
import { NoListener } from "./WebhookStates";
import { useWebhookStore } from "./webhookStore";

vi.mock("./api");
vi.mock("../scratch/api", () => ({ listScratch: vi.fn().mockResolvedValue([]) }));
vi.mock("../response/clipboard", () => ({ copyText: vi.fn().mockResolvedValue(undefined) }));

const listener = (patch: Partial<WebhookListener> = {}): WebhookListener => ({
  config: { ...DEFAULT_CONFIG, id: "a", name: "Stripe" },
  running: false,
  url: null,
  captured: 0,
  unmatched: 0,
  ...patch,
});
const capture: Capture = {
  summary: { id: "c1", at_ms: 0, method: "POST", path: "/hooks", size: 9, content_type: "application/json" },
  query: "x=1",
  headers: [{ name: "X-Sig", value: "abc", enabled: true }],
  remote: "127.0.0.1:5",
  body_text: '{"ok":true}',
  body_base64: null,
  truncated: false,
};

beforeEach(() => {
  vi.clearAllMocks();
  useWebhookStore.setState({ listeners: [], loadState: "ready", captures: {}, captureFailed: {}, startErrors: {}, fresh: {} });
  useTabsStore.setState(useTabsStore.getInitialState(), true);
  vi.mocked(api.listCaptures).mockResolvedValue([]);
  vi.mocked(api.readCapture).mockResolvedValue(capture);
});

describe("WebhooksPanel", () => {
  it("shows the empty text and creates a listener, opening its tab", async () => {
    vi.mocked(api.saveWebhook).mockResolvedValue(listener());
    render(<WebhooksPanel />);
    expect(screen.getByText("No webhook listeners yet.")).toBeVisible();

    await userEvent.click(screen.getByRole("button", { name: "New listener" }));
    await waitFor(() => expect(useTabsStore.getState().tabs[1]).toMatchObject({ kind: "webhook", webhookId: "a" }));
  });

  it("shows address and count, starts and stops from the menu, and opens the tab on click", async () => {
    useWebhookStore.setState({ listeners: [listener({ captured: 3 })] });
    vi.mocked(api.startWebhook).mockResolvedValue(listener({ running: true, url: "http://127.0.0.1:9/hooks" }));
    render(<WebhooksPanel />);
    expect(screen.getByRole("img", { name: "Stopped" })).toBeVisible();
    expect(screen.getByText("any port, /hooks")).toBeVisible();
    expect(screen.getByText("3")).toBeVisible();
    expect(screen.getByText(/Captures stay in memory/)).toBeVisible();

    await userEvent.click(screen.getByRole("menuitem", { name: "Actions for Stripe" }));
    await userEvent.click(screen.getByRole("menuitem", { name: "Start" }));
    expect(await screen.findByRole("img", { name: "Running" })).toBeVisible();
    expect(screen.getByText(":9/hooks")).toBeVisible();

    await userEvent.click(screen.getByRole("button", { name: /^Stripe, / }));
    expect(useTabsStore.getState().tabs.some((t) => t.webhookId === "a")).toBe(true);
  });
});

describe("ListenerEditor", () => {
  it("shows validation errors and does not save", async () => {
    render(<ListenerEditor listener={listener()} />);
    await userEvent.clear(screen.getByLabelText("Path"));
    await userEvent.type(screen.getByLabelText("Path"), "nope");
    await userEvent.click(screen.getByRole("button", { name: "Save" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("Path must start with /.");
    expect(api.saveWebhook).not.toHaveBeenCalled();
  });

  it("saves a valid config", async () => {
    vi.mocked(api.saveWebhook).mockResolvedValue(listener());
    render(<ListenerEditor listener={listener()} />);
    await userEvent.clear(screen.getByLabelText("Port (0 for any free port)"));
    await userEvent.type(screen.getByLabelText("Port (0 for any free port)"), "8080");
    await userEvent.click(screen.getByRole("button", { name: "Save" }));

    await waitFor(() => expect(api.saveWebhook).toHaveBeenCalled());
    expect(vi.mocked(api.saveWebhook).mock.calls[0][0]).toMatchObject({ id: "a", port: 8080 });
  });

  it("warns when binding to all interfaces and edits response headers", async () => {
    render(<ListenerEditor listener={listener()} />);
    await userEvent.selectOptions(screen.getByLabelText("Bind"), "all_interfaces");
    expect(screen.getByRole("note")).toHaveTextContent("anyone on your network");

    await userEvent.click(screen.getByRole("button", { name: "Add header" }));
    expect(screen.getByLabelText("Header name 2")).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "Remove header 2" }));
    expect(screen.queryByLabelText("Header name 2")).toBeNull();
  });
});

describe("CaptureDetail", () => {
  it("shows query, headers and pretty JSON, and replays", async () => {
    vi.mocked(api.replayCapture).mockResolvedValue({
      item: { id: "s1", name: "POST /hooks", method: "POST", kind: "http" },
      warnings: [],
    });
    render(<CaptureDetail listener={listener({ running: true, url: "http://127.0.0.1:9/hooks" })} captureId="c1" />);

    expect(await screen.findByText("from 127.0.0.1:5")).toBeVisible();
    expect(screen.getByLabelText("Capture body")).toHaveTextContent('"ok": true');
    await userEvent.click(screen.getByRole("tab", { name: "Headers 1" }));
    expect(screen.getByText("X-Sig")).toBeVisible();
    await userEvent.click(screen.getByRole("tab", { name: "Query 1" }));
    expect(screen.getByRole("rowheader", { name: "x" })).toBeVisible();
    await userEvent.click(screen.getByRole("tab", { name: "Raw" }));
    expect(screen.getByLabelText("Raw request")).toHaveTextContent("POST /hooks?x=1");

    await userEvent.click(screen.getByRole("button", { name: "Replay as new request" }));
    await waitFor(() => expect(api.replayCapture).toHaveBeenCalledWith("a", "c1"));
    await waitFor(() => expect(useTabsStore.getState().tabs[1].title).toBe("POST /hooks"));
  });

  it("shows base64 for binary bodies and a note for truncated ones", async () => {
    vi.mocked(api.readCapture).mockResolvedValueOnce({ ...capture, body_text: null, body_base64: "AQID" });
    const { unmount } = render(<CaptureDetail listener={listener()} captureId="c1" />);
    expect(await screen.findByLabelText("Capture body")).toHaveTextContent("AQID");
    unmount();

    vi.mocked(api.readCapture).mockResolvedValueOnce({ ...capture, body_text: null, truncated: true });
    render(<CaptureDetail listener={listener()} captureId="c1" />);
    expect(await screen.findByLabelText("Capture body")).toHaveTextContent("exceeded the limit");
  });
});

describe("WebhookTab", () => {
  const running = () => listener({ running: true, url: "http://127.0.0.1:9123/hooks" });

  it("shows url, tunnel hint, captures with the newest open, and settings", async () => {
    vi.mocked(api.listCaptures).mockResolvedValue([capture.summary]);
    useWebhookStore.setState({ listeners: [running()] });
    render(<WebhookTab webhookId="a" />);

    expect(screen.getByText("Listening")).toBeVisible();
    expect(screen.getByText("http://127.0.0.1:9123/hooks")).toBeVisible();
    expect(screen.getByText(/ngrok http 9123/)).toBeVisible();
    await screen.findByRole("list", { name: "Captured requests" });
    expect(await screen.findByRole("region", { name: "Capture detail" })).toBeVisible();

    await userEvent.click(screen.getByRole("button", { name: "Settings" }));
    expect(screen.getByRole("form", { name: "Listener settings" })).toBeVisible();
  });

  it("filters the captures", async () => {
    vi.mocked(api.listCaptures).mockResolvedValue([capture.summary, { ...capture.summary, id: "c2", path: "/hooks/refund" }]);
    useWebhookStore.setState({ listeners: [running()] });
    render(<WebhookTab webhookId="a" />);
    await screen.findByRole("list", { name: "Captured requests" });
    await userEvent.click(screen.getByRole("button", { name: "Filter captures" }));
    await userEvent.type(screen.getByRole("searchbox", { name: "Filter captures" }), "refund");
    expect(within(screen.getByRole("list", { name: "Captured requests" })).getAllByRole("button")).toHaveLength(1);
  });

  it("flags a capture that arrives while another is open", async () => {
    vi.mocked(api.listCaptures).mockResolvedValue([capture.summary]);
    useWebhookStore.setState({ listeners: [running()] });
    render(<WebhookTab webhookId="a" />);
    await screen.findByRole("region", { name: "Capture detail" });
    act(() => useWebhookStore.getState().handleCaptured({ listener_id: "a", capture: { ...capture.summary, id: "c9", path: "/late" } }));
    const row = screen.getByRole("button", { name: /\/late/ });
    expect(row).toHaveTextContent("new");
    await userEvent.click(row);
    expect(row).not.toHaveTextContent("new");
  });

  it("waits for the first request, offering the URL", async () => {
    useWebhookStore.setState({ listeners: [running()] });
    render(<WebhookTab webhookId="a" />);
    expect(await screen.findByRole("heading", { name: "Waiting for the first request" })).toBeVisible();
    expect(screen.getByText("Nothing captured yet")).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "Copy URL" }));
    expect(copyText).toHaveBeenCalledWith("http://127.0.0.1:9123/hooks");
  });

  it("changes who can reach it from the header, with a warning", async () => {
    useWebhookStore.setState({ listeners: [listener()] });
    vi.mocked(api.saveWebhook).mockImplementation(async (config) => ({ ...listener(), config }));
    render(<WebhookTab webhookId="a" />);
    await userEvent.click(screen.getByRole("switch", { name: "All interfaces" }));
    const dialog = screen.getByRole("dialog", { name: "Open to your network?" });
    expect(dialog).toHaveTextContent("anyone on your network");
    expect(api.saveWebhook).not.toHaveBeenCalled();
    await userEvent.click(within(dialog).getByRole("button", { name: "Open to network" }));
    expect(vi.mocked(api.saveWebhook).mock.calls[0][0].bind).toBe("all_interfaces");
    expect(await screen.findByRole("note")).toHaveTextContent("anyone on your network");
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("stays on this computer when the network question is cancelled", async () => {
    useWebhookStore.setState({ listeners: [listener()] });
    render(<WebhookTab webhookId="a" />);
    await userEvent.click(screen.getByRole("switch", { name: "All interfaces" }));
    await userEvent.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Cancel" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(api.saveWebhook).not.toHaveBeenCalled();
    expect(screen.getByRole("switch", { name: "All interfaces" })).not.toBeChecked();
  });

  it("goes back to this computer without asking", async () => {
    const open = listener();
    useWebhookStore.setState({ listeners: [{ ...open, config: { ...open.config, bind: "all_interfaces" } }] });
    vi.mocked(api.saveWebhook).mockImplementation(async (config) => ({ ...listener(), config }));
    render(<WebhookTab webhookId="a" />);
    await userEvent.click(screen.getByRole("switch", { name: "All interfaces" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(vi.mocked(api.saveWebhook).mock.calls[0][0].bind).toBe("loopback");
  });

  it("explains a taken port, with retry and a way to the port field", async () => {
    useWebhookStore.setState({ listeners: [listener()] });
    vi.mocked(api.startWebhook).mockRejectedValue({ code: "invalid_input", message: "Port 4040 is already in use. Choose another port." });
    render(<WebhookTab webhookId="a" />);
    await userEvent.click(screen.getByRole("button", { name: "Start listener" }));
    const banner = await screen.findByRole("alert");
    expect(banner).toHaveTextContent("Port 4040 is already in use");
    expect(screen.getByText("The listener is not running")).toBeVisible();
    await userEvent.click(within(banner).getByRole("button", { name: "Retry" }));
    expect(api.startWebhook).toHaveBeenCalledTimes(2);
    await userEvent.click(await screen.findByRole("button", { name: "Change port" }));
    expect(screen.getByLabelText("Port (0 for any free port)")).toHaveFocus();
  });

  it("offers to read an unreadable capture again", async () => {
    vi.mocked(api.readCapture).mockRejectedValueOnce({ code: "not_found", message: "That capture is gone." });
    render(<CaptureDetail listener={listener()} captureId="c1" />);
    await userEvent.click(await screen.findByRole("button", { name: "Retry" }));
    expect(await screen.findByRole("region", { name: "Capture detail" })).toBeVisible();
  });

  it("can clear when only unmatched requests were counted", () => {
    useWebhookStore.setState({ listeners: [listener({ unmatched: 2 })] });
    render(<WebhookTab webhookId="a" />);
    expect(screen.getByRole("button", { name: "Clear captures" })).toBeEnabled();
  });

  it("leaves binding to the form while settings are open, so edits are not thrown away", async () => {
    useWebhookStore.setState({ listeners: [listener()] });
    render(<WebhookTab webhookId="a" />);
    await userEvent.click(screen.getByRole("button", { name: "Settings" }));
    expect(screen.queryByRole("switch", { name: "All interfaces" })).toBeNull();
  });

  it("explains when the listener is gone", () => {
    render(<WebhookTab webhookId="zzz" />);
    expect(screen.getByText("This listener no longer exists.")).toBeVisible();
  });
});

describe("NoListener", () => {
  it("explains listeners and makes the first one", async () => {
    vi.mocked(api.saveWebhook).mockResolvedValue(listener());
    render(<NoListener />);
    expect(screen.getByRole("heading", { name: "No listeners yet" })).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "New listener" }));
    await waitFor(() => expect(api.saveWebhook).toHaveBeenCalled());
  });
});
