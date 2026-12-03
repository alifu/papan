import "./gallery.css";
import { useState, type ReactNode } from "react";
import { useThemeStore } from "../theme/themeStore";
import { useApplyTheme } from "../theme/useApplyTheme";
import { Button } from "../ui/Button";
import { CodeEditor } from "../ui/code/CodeEditor";
import { Dialog } from "../ui/Dialog";
import { Icon, ICON_NAMES } from "../ui/icons";
import { KeyValueTable, type KeyValueRow } from "../ui/KeyValueTable";
import { LiveDot } from "../ui/LiveDot";
import { Menu } from "../ui/Menu";
import { MethodBadge } from "../ui/MethodBadge";
import { Splitter } from "../ui/Splitter";
import { StatusPill } from "../ui/StatusPill";
import { statusTone } from "../ui/statusTone";
import { Tabs } from "../ui/Tabs";
import { ToastHost } from "../ui/Toast";
import { showToast } from "../ui/toastStore";
import { Toggle } from "../ui/Toggle";
import { TreeGroup } from "../ui/TreeGroup";

const THEMES = [
  { mode: "light", label: "Light" },
  { mode: "dark", label: "Dark" },
] as const;
const METHODS = ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS", "GQL", "gRPC", "SOAP", "WS"];
const STATUSES = ["101 Switching", "200 OK", "304 Not Modified", "404 Not Found"];
const SAMPLE_JSON = '{\n  "name": "example",\n  "count": 2,\n  "active": true,\n  "url": "{{base_url}}/items"\n}';
const SAMPLE_VARIABLES = [{ name: "base_url", value: "http://localhost", source: "global", secret: false, resolved: true }] as const;
const SPLIT = { min: 80, max: 320, step: 10 } as const;

function Section({ title, children }: { readonly title: string; readonly children: ReactNode }) {
  return (
    <section className="gallery-section">
      <h2>{title}</h2>
      <div className="gallery-row">{children}</div>
    </section>
  );
}

function Stateful() {
  const [tab, setTab] = useState("params");
  const [dialog, setDialog] = useState(false);
  const [width, setWidth] = useState(160);
  const [on, setOn] = useState(true);
  const [open, setOpen] = useState(true);
  const [rows, setRows] = useState<readonly KeyValueRow[]>([{ id: "1", name: "page", value: "1", enabled: true }]);
  return (
    <>
      <Section title="Tabs">
        <Tabs
          label="Example"
          selectedId={tab}
          onSelect={setTab}
          tabs={[{ id: "params", label: "Params", count: 2 }, { id: "headers", label: "Headers" }, { id: "body", label: "Body" }]}
        >
          <p className="gallery-note">Panel: {tab}</p>
        </Tabs>
      </Section>
      <Section title="Menu">
        <Menu
          label="More"
          icon="more"
          items={[
            { label: "New Tab", shortcut: "⌘N", onSelect: () => {} },
            { label: "Save", disabled: true, onSelect: () => {} },
            { label: "Chosen", checked: true, separatorBefore: true, onSelect: () => {} },
          ]}
        />
      </Section>
      <Section title="Dialog">
        <Button label="Open dialog" onClick={() => setDialog(true)} />
        <Dialog
          open={dialog}
          title="Example dialog"
          onClose={() => setDialog(false)}
          actions={<Button variant="primary" label="Confirm" onClick={() => setDialog(false)} />}
        >
          Escape closes it.
        </Dialog>
      </Section>
      <Section title="Splitter">
        <div className="gallery-split">
          <div style={{ width }}>{width}px</div>
          <Splitter
            label="Example width"
            value={width}
            {...SPLIT}
            onResize={(next) => setWidth(Math.min(SPLIT.max, Math.max(SPLIT.min, next)))}
            onToggle={() => setWidth(SPLIT.min)}
          />
          <div>Rest</div>
        </div>
      </Section>
      <Section title="Toggle">
        <Toggle label="Example switch" checked={on} onChange={setOn} />
        <Toggle label="Off switch" checked={false} onChange={() => {}} />
        <Toggle label="Disabled switch" checked={false} onChange={() => {}} disabled />
      </Section>
      <Section title="TreeGroup">
        <div className="gallery-narrow">
          <TreeGroup label="Collection" icon="folder" count={2} open={open} onToggle={() => setOpen(!open)}>
            <div className="gallery-line"><MethodBadge method="GET" /> List items</div>
            <div className="gallery-line"><MethodBadge method="POST" /> Create item</div>
          </TreeGroup>
        </div>
      </Section>
      <Section title="KeyValueTable">
        <KeyValueTable label="Example parameters" rows={rows} onChange={setRows} />
      </Section>
    </>
  );
}

/** Development only, at /dev/components: every shared primitive, in either theme. */
export function ComponentGallery() {
  useApplyTheme();
  const mode = useThemeStore((s) => s.mode);
  const setMode = useThemeStore((s) => s.setMode);
  return (
    <main className="gallery">
      <header className="gallery-header">
        <h1>Components</h1>
        {THEMES.map((theme) => (
          <Button key={theme.mode} label={theme.label} pressed={mode === theme.mode} onClick={() => setMode(theme.mode)} />
        ))}
      </header>
      <Section title="Button">
        <Button label="Default" />
        <Button variant="primary" icon="send" label="Send" />
        <Button label="Pressed" pressed />
        <Button label="Disabled" disabled />
        <Button variant="primary" label="Disabled primary" disabled />
        <Button icon="copy" aria-label="Copy" />
      </Section>
      <Section title="MethodBadge">
        {METHODS.map((method) => <MethodBadge key={method} method={method} />)}
      </Section>
      <Section title="StatusPill">
        {STATUSES.map((status) => <StatusPill key={status} tone={statusTone(parseInt(status, 10))}>{status}</StatusPill>)}
      </Section>
      <Section title="LiveDot">
        <LiveDot label="Running" /> Running
        <LiveDot label="Stopped" live={false} /> Stopped
      </Section>
      <Section title="Toast">
        <Button label="Show message" onClick={() => showToast({ kind: "info", message: "Saved" })} />
        <Button label="Show error" onClick={() => showToast({ kind: "error", message: "Could not save the file" })} />
      </Section>
      <Stateful />
      <Section title="Code editor">
        <div className="gallery-code">
          <CodeEditor ariaLabel="Example JSON" language="json" value={SAMPLE_JSON} variables={SAMPLE_VARIABLES} readOnly />
        </div>
      </Section>
      <Section title="Icons">
        {ICON_NAMES.map((name) => (
          <figure key={name} className="gallery-icon">
            <Icon name={name} />
            <figcaption>{name}</figcaption>
          </figure>
        ))}
      </Section>
      <ToastHost />
    </main>
  );
}
