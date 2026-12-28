import { useState } from "react";
import type { AppError, ResponseMeta, ScriptReport } from "../../ipc/bindings";
import { useDialogsStore } from "../../shell/dialogsStore";
import { Button } from "../../ui/Button";
import { Icon } from "../../ui/icons";
import { StatusPill } from "../../ui/StatusPill";
import { statusTone } from "../../ui/statusTone";
import { Tabs } from "../../ui/Tabs";
import { BodyView } from "./BodyView";
import { errorText, ResponseEmpty, ResponseError, ResponseSending } from "./ResponseStates";
import { ConsolePane, firstScriptError, ScriptErrorBanner, testCounts, TestsPane } from "./scriptReports";
import { formatSize } from "./size";
import { TimingBar } from "./TimingBar";
import "./viewer.css";

export interface ResponseViewerProps {
  readonly response: ResponseMeta | null;
  readonly error: AppError | null;
  readonly sending: boolean;
  /** When the send in flight started. */
  readonly sentAt?: number | null;
  /** Script reports of the last send, pre-request first; empty when no script ran. */
  readonly scripts?: readonly ScriptReport[];
  /** Scripts the last send skipped because they are not approved. */
  readonly notices?: readonly string[];
  /** Receives a post-response script line ("Save to variable…"); omit to hide the action. */
  readonly onInsertScriptLine?: (line: string) => void;
  /** Sends the request again after a failure. */
  readonly onRetry?: () => void;
}

type PaneId = "body" | "headers" | "cookies" | "console" | "tests" | "timeline";

export { errorText };

function PairTable({ label, rows }: { readonly label: string; readonly rows: readonly (readonly [string, string])[] }) {
  if (rows.length === 0) return <p className="response-notice">None.</p>;
  return (
    <table className="response-table" aria-label={label}>
      <tbody>
        {rows.map(([name, value], i) => (
          <tr key={`${name}-${i}`}>
            <th scope="row">{name}</th>
            <td>{value}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

const scriptTabs = (scripts: readonly ScriptReport[]) => {
  if (scripts.length === 0) return [];
  const { passed, total } = testCounts(scripts);
  return [
    { id: "console", label: "Console" },
    { id: "tests", label: total > 0 ? `Tests (${passed}/${total})` : "Tests" },
  ];
};

function ScriptPane({ pane, scripts }: { readonly pane: PaneId; readonly scripts: readonly ScriptReport[] }) {
  if (pane === "console") return <ConsolePane scripts={scripts} />;
  if (pane === "tests") return <TestsPane scripts={scripts} />;
  return null;
}

function ScriptsOnly({ scripts }: { readonly scripts: readonly ScriptReport[] }) {
  const [pane, setPane] = useState<PaneId>("console");
  return (
    <Tabs label="Script output" selectedId={pane} onSelect={(id) => setPane(id as PaneId)} tabs={scriptTabs(scripts)}>
      <ScriptPane pane={pane} scripts={scripts} />
    </Tabs>
  );
}

function Loaded({
  response,
  scripts,
  onInsertScriptLine,
}: {
  readonly response: ResponseMeta;
  readonly scripts: readonly ScriptReport[];
  readonly onInsertScriptLine?: (line: string) => void;
}) {
  const [pane, setPane] = useState<PaneId>("body");
  const manageCookies = () => useDialogsStore.getState().show("cookies");
  const redirected = response.url !== "";
  return (
    <>
      <div className="response-status" role="status">
        <StatusPill tone={statusTone(response.status)}>
          {response.status} {response.status_text}
        </StatusPill>
        <button
          type="button"
          className="response-stat"
          title={`Time to first byte: ${response.ttfb_ms} ms`}
          onClick={() => setPane("timeline")}
        >
          <Icon name="clock" />
          {response.total_ms} ms
        </button>
        <span className="response-stat">
          <Icon name="database" />
          {formatSize(response.size_bytes)}
        </span>
        <span className="response-stat">{response.http_version}</span>
        {redirected ? <span className="response-url" title="Final URL">{response.url}</span> : null}
        {response.truncated ? <span className="response-badge">Truncated</span> : null}
        {response.url.startsWith("https:") && !response.tls_verified ? (
          <span className="response-badge">TLS not verified</span>
        ) : null}
      </div>
      {response.unresolved.length > 0 ? (
        <p className="response-notice" role="status">
          Sent with unresolved variables: {response.unresolved.join(", ")}
        </p>
      ) : null}
      <Tabs
        label="Response sections"
        selectedId={pane}
        onSelect={(id) => setPane(id as PaneId)}
        tabs={[
          { id: "body", label: "Body" },
          { id: "headers", label: "Headers", count: response.headers.length },
          { id: "cookies", label: "Cookies", count: response.cookies.length },
          ...scriptTabs(scripts),
          { id: "timeline", label: "Timeline" },
        ]}
      >
        {pane === "body" ? <BodyView response={response} onInsertScriptLine={onInsertScriptLine} /> : null}
        {pane === "headers" ? (
          <PairTable label="Response headers" rows={response.headers.map((h) => [h.name, h.value] as const)} />
        ) : null}
        <ScriptPane pane={pane} scripts={scripts} />
        {pane === "timeline" ? <div className="response-timeline"><TimingBar timing={response.timing} /></div> : null}
        {pane === "cookies" ? (
          <>
            <Button label="Manage cookies…" onClick={manageCookies} />
            <PairTable
              label="Response cookies"
              rows={response.cookies.map((c) => [c.name, cookieDetail(c)] as const)}
            />
          </>
        ) : null}
      </Tabs>
    </>
  );
}

function cookieDetail(c: ResponseMeta["cookies"][number]): string {
  const attrs = [
    c.domain && `Domain=${c.domain}`,
    c.path && `Path=${c.path}`,
    c.expires && `Expires=${c.expires}`,
    c.secure && "Secure",
    c.http_only && "HttpOnly",
  ].filter(Boolean);
  return [c.value, ...attrs].join("; ");
}

export function ResponseViewer({ response, error, sending, sentAt, scripts = [], notices = [], onInsertScriptLine, onRetry }: ResponseViewerProps) {
  // True once a send seen here has been answered, so only that answer fades in.
  const [wasSending, setWasSending] = useState(sending);
  const [arrived, setArrived] = useState(false);
  if (wasSending !== sending) {
    setWasSending(sending);
    setArrived(!sending);
  }
  let content;
  const scriptError = firstScriptError(scripts);
  const banner = scriptError ? <ScriptErrorBanner error={scriptError} /> : null;
  if (sending) content = <ResponseSending since={sentAt} />;
  else if (error) {
    const failure = <ResponseError error={error} onRetry={onRetry} />;
    // A failed send keeps the report of the pre-request chain that ran before it.
    content = scripts.length > 0 ? <>{failure}{banner}<ScriptsOnly scripts={scripts} /></> : failure;
  } else if (response) {
    content = (
      <>
        {banner}
        <Loaded key={response.request_id} response={response} scripts={scripts} onInsertScriptLine={onInsertScriptLine} />
      </>
    );
  } else if (scripts.length > 0) {
    content = (
      <>
        {banner}
        <ScriptsOnly scripts={scripts} />
      </>
    );
  } else content = <ResponseEmpty />;
  return (
    <section className={arrived ? "response-viewer response-arrived" : "response-viewer"} aria-label="Response">
      {notices.map((notice) => (
        <p key={notice} className="response-notice" role="status">
          {notice}
        </p>
      ))}
      {content}
    </section>
  );
}
