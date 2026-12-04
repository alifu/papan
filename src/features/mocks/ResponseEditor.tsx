import { useState } from "react";
import { Button } from "../../ui/Button";
import { CodeEditor } from "../../ui/code/CodeEditor";
import { Tabs } from "../../ui/Tabs";
import { CallbacksEditor } from "./CallbacksEditor";
import { HeadersEditor } from "./HeadersEditor";
import type { MResponse } from "./mockModel";
import { contentTypeOf, withContentType } from "./mockState";
import { RulesEditor } from "./RulesEditor";

export interface ResponseEditorProps {
  readonly response: MResponse;
  readonly index: number;
  readonly routeId: string;
  readonly removable: boolean;
  readonly onChange: (response: MResponse) => void;
  readonly onMakeDefault: () => void;
  readonly onRemove: () => void;
}

export function ResponseEditor({ response, index, routeId, removable, onChange, onMakeDefault, onRemove }: ResponseEditorProps) {
  const [tab, setTab] = useState("body");
  const n = index + 1;
  const type = contentTypeOf(response.headers);
  const field = (label: string, name: string, value: string | number, change: (text: string) => void, numeric = false) => (
    <label className={`mock-field mock-field-${name}`}>
      <span>{label}</span>
      <input
        aria-label={`Response ${n} ${name}`}
        inputMode={numeric ? "numeric" : undefined}
        value={value}
        onChange={(e) => change(e.target.value)}
      />
    </label>
  );
  return (
    <div className="mock-editor">
      <div className="mock-fields">
        {field("Status", "status", response.status, (v) => onChange({ ...response, status: Number(v) || 0 }), true)}
        {field("Label", "label", response.label, (v) => onChange({ ...response, label: v }))}
        <label className="mock-field mock-field-type">
          <span>Content-Type</span>
          <input
            aria-label={`Response ${n} content type`}
            value={type}
            placeholder="application/json"
            onChange={(e) => onChange({ ...response, headers: withContentType(response.headers, e.target.value) })}
          />
        </label>
        {field("Delay (ms)", "latency", response.latency_ms, (v) => onChange({ ...response, latency_ms: Math.max(0, Number(v) || 0) }), true)}
        <label className="mock-check">
          <input type="radio" name={`default-${routeId}`} aria-label={`Response ${n} is the default`} checked={response.default} onChange={onMakeDefault} />
          Default
        </label>
        <Button icon="close" aria-label={`Remove response ${n}`} disabled={!removable} onClick={onRemove} />
      </div>
      <Tabs
        label="Response sections"
        tabs={[
          { id: "body", label: "Body" },
          { id: "headers", label: "Headers", count: response.headers.length },
          { id: "rules", label: "Rules", count: response.rules.length },
          { id: "callbacks", label: "Callbacks", count: response.callbacks.length },
        ]}
        selectedId={tab}
        onSelect={setTab}
      >
        {tab === "headers" ? (
          <HeadersEditor label={`Response ${n} header`} headers={response.headers} onChange={(headers) => onChange({ ...response, headers })} />
        ) : tab === "rules" ? (
          <RulesEditor response={response} onChange={onChange} />
        ) : tab === "callbacks" ? (
          <CallbacksEditor label={`Response ${n}`} callbacks={response.callbacks} onChange={(callbacks) => onChange({ ...response, callbacks })} />
        ) : (
          <div className="mock-body">
            <label className="mock-field">
              <span>File (path inside the collection; sent instead of the body)</span>
              <input
                aria-label={`Response ${n} file`}
                value={response.file}
                placeholder="files/users.json"
                onChange={(e) => onChange({ ...response, file: e.target.value })}
              />
            </label>
            <div className="mock-code">
              <CodeEditor
                key={response.id}
                ariaLabel={`Response ${n} body`}
                language={type.includes("xml") ? "xml" : "json"}
                lineNumbers
                value={response.body}
                onChange={(body) => onChange({ ...response, body })}
              />
            </div>
            <p className="mock-hint">
              Templating: {"{{urlParam 'id'}}"}, {"{{body 'a.b'}}"}, {"{{uuid}}"} and more.
            </p>
          </div>
        )}
      </Tabs>
    </div>
  );
}
