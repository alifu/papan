import { useCallback, useEffect, useState } from "react";
import type { Capture, KeyValue, WebhookListener } from "../../ipc/bindings";
import { Button } from "../../ui/Button";
import { CodeEditor } from "../../ui/code/CodeEditor";
import { MethodBadge } from "../../ui/MethodBadge";
import { Tabs } from "../../ui/Tabs";
import { reportError, showToast } from "../../ui/toastStore";
import { copyText } from "../response/clipboard";
import { captureToCurl } from "./curl";
import { keyHeaders, prettyBody, queryRows, rawRequest } from "./listenerState";
import { useWebhookStore } from "./webhookStore";

const languageOf = (type: string) => (type.includes("json") ? "json" : type.includes("xml") ? "xml" : "text");

function Pairs({ label, rows }: { readonly label: string; readonly rows: readonly (readonly [string, string])[] }) {
  return (
    <table className="capture-pairs" aria-label={label}>
      <tbody>
        {rows.map(([name, value], index) => (
          <tr key={index}>
            <th scope="row">{name}</th>
            <td>{value}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

const pairsOf = (headers: readonly KeyValue[]) => headers.map((h) => [h.name, h.value] as const);

function CaptureSections({ capture }: { readonly capture: Capture }) {
  const [tab, setTab] = useState("body");
  const query = queryRows(capture.query);
  const telling = keyHeaders(capture.headers);
  return (
    <Tabs
      label="Capture sections"
      selectedId={tab}
      onSelect={setTab}
      tabs={[
        { id: "body", label: "Body" },
        { id: "headers", label: "Headers", count: capture.headers.length },
        { id: "query", label: "Query", count: query.length },
        { id: "raw", label: "Raw" },
      ]}
    >
      {tab === "headers" ? (
        <Pairs label="Headers" rows={pairsOf(capture.headers)} />
      ) : tab === "query" ? (
        query.length === 0 ? <p className="empty-text">No query parameters.</p> : <Pairs label="Query parameters" rows={query} />
      ) : tab === "raw" ? (
        <pre className="capture-raw" aria-label="Raw request">{rawRequest(capture)}</pre>
      ) : (
        <div className="capture-body">
          {telling.length > 0 ? <Pairs label="Key headers" rows={pairsOf(telling)} /> : null}
          <div className="capture-code">
            <CodeEditor ariaLabel="Capture body" language={languageOf(capture.summary.content_type)} readOnly lineNumbers value={prettyBody(capture)} />
          </div>
        </div>
      )}
    </Tabs>
  );
}

export interface CaptureDetailProps {
  readonly listener: WebhookListener;
  readonly captureId: string;
}

export function CaptureDetail({ listener, captureId }: CaptureDetailProps) {
  const id = listener.config.id;
  const [capture, setCapture] = useState<Capture | null>(null);
  const [failed, setFailed] = useState(false);

  const read = useCallback(async () => {
    setFailed(false);
    const next = await useWebhookStore.getState().readCapture(id, captureId);
    setCapture(next);
    setFailed(next === null);
  }, [id, captureId]);

  useEffect(() => {
    void read();
  }, [read]);

  if (failed) {
    return (
      <div className="empty-state">
        <h2>This capture could not be read</h2>
        <div className="empty-actions">
          <Button label="Retry" onClick={() => void read()} />
        </div>
      </div>
    );
  }
  if (!capture || capture.summary.id !== captureId) return <div className="capture-detail" aria-busy="true" />;

  const copyCurl = async () => {
    try {
      await copyText(captureToCurl(capture, listener.url ?? `http://127.0.0.1${listener.config.path}`));
      showToast({ kind: "info", message: "Copied as cURL." });
    } catch (err) {
      reportError(err);
    }
  };

  return (
    <section className="capture-detail" aria-label="Capture detail">
      <div className="capture-detail-head">
        <span className="capture-chip">
          <MethodBadge method={capture.summary.method} />
          <span>{capture.summary.path}</span>
        </span>
        <span className="capture-remote">{`from ${capture.remote}`}</span>
        <Button icon="copy" label="Copy as cURL" onClick={() => void copyCurl()} />
        <Button variant="primary" icon="play" label="Replay as new request" onClick={() => void useWebhookStore.getState().replay(id, captureId)} />
      </div>
      <CaptureSections capture={capture} />
    </section>
  );
}
