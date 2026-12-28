import { useEffect, useState } from "react";
import type { RequestLocation } from "../../ipc/bindings";
import { ConflictDialog } from "../../ui/ConflictDialog";
import { Icon } from "../../ui/icons";
import { useTabsStore } from "../../shell/tabsStore";
import { Tabs } from "../../ui/Tabs";
import { subscribeCollectionChanged } from "../collections/api";
import "../collections/collections.css";
import { reportError, showToast } from "../../ui/toastStore";
import { importCurl } from "../curl/api";
import { GraphqlEditor, graphqlBodyOf } from "../graphql/GraphqlEditor";
import { runsSubscription } from "../graphql/operations";
import { SubscriptionBar } from "../graphql/SubscriptionBar";
import { SubscriptionPanel } from "../graphql/SubscriptionPanel";
import { subscriptionOf } from "../graphql/subscriptionModel";
import { SubscriptionSettings } from "../graphql/SubscriptionSettings";
import { VariablesEditor } from "../graphql/VariablesEditor";
import SoapPanel from "../soap/SoapPanel";
import { useNetworkStore } from "../network/networkStore";
import { useEffectiveVariables } from "../environments/useEffectiveVariables";
import { ResponseViewer } from "../response/ResponseViewer";
import { AuthEditor } from "./AuthEditor";
import { BodyEditor } from "./BodyEditor";
import { countEnabled, fromRows, toRows } from "./content";
import { KeyValueTable } from "./KeyValueTable";
import { OAuthTokenPanel } from "./OAuthTokenPanel";
import { ParamsEditor } from "./ParamsEditor";
import { RequestHeader } from "./RequestHeader";
import { RequestSplit } from "./RequestSplit";
import { variablesSetBy } from "./scriptVariables";
import { sectionsFor } from "./sections";
import { currentContent, useRequestStore } from "./requestStore";
import { ScriptsEditor, type ScriptPhase } from "./ScriptsEditor";
import { appendSnippet } from "./snippets";
import { SettingsEditor } from "./SettingsEditor";
import { UrlBar } from "./UrlBar";
import { ConnectBar } from "../ws/ConnectBar";
import { SubprotocolsEditor } from "../ws/SubprotocolsEditor";
import { TemplatesEditor } from "../ws/TemplatesEditor";
import { WsPanel } from "../ws/WsPanel";
import { wsSettingsOf } from "../ws/wsModel";
import { useWsStore } from "../ws/wsStore";
import { CallPanel } from "../grpc/CallPanel";
import { DeadlineField } from "../grpc/DeadlineField";
import { GrpcBar } from "../grpc/GrpcBar";
import { findMethod, grpcSettingsOf } from "../grpc/grpcModel";
import { useGrpcStore } from "../grpc/grpcStore";
import { MessageEditor } from "../grpc/MessageEditor";
import { ProtoSourcesEditor } from "../grpc/ProtoSourcesEditor";
import "./request.css";

export interface RequestEditorProps {
  readonly tabId: string;
  readonly location: RequestLocation;
}

const NOT_FOUND_TEXT = "This request no longer exists on disk.";
const locationKey = (loc: RequestLocation): string =>
  loc.scope === "scratch" ? `scratch:${loc.id}` : `collection:${loc.collection_id}:${loc.path}`;

export function RequestEditor({ tabId, location }: RequestEditorProps) {
  const key = locationKey(location);
  const tab = useRequestStore((s) => s.byTab[tabId]);
  const { load, edit, editUrl, editParams, save, send, cancel, keepMine, loadTheirs, dismissConflict } =
    useRequestStore.getState();
  const variables = useEffectiveVariables(location);
  const grpcSchema = useGrpcStore((s) => s.byTab[tabId]?.schema ?? null);
  const proxyActive = useNetworkStore((s) => s.proxyMode === "custom");

  const applyCurl = async (text: string) => {
    try {
      const imported = await importCurl(text);
      edit(tabId, (c) => ({ ...c, ...imported.content }));
      editUrl(tabId, imported.content.url);
      if (imported.warnings.length > 0) showToast({ kind: "info", message: imported.warnings.join(" ") });
    } catch (err) {
      reportError(err);
    }
  };
  const [section, setSection] = useState("params");
  const [phase, setPhase] = useState<ScriptPhase>("pre_request");
  const title = useTabsStore((s) => s.tabs.find((t) => t.id === tabId)?.title ?? "Request");
  const insertPostResponseLine = (line: string) => {
    edit(tabId, (c) => ({ ...c, scripts: { ...c.scripts, post_response: appendSnippet(c.scripts.post_response, line) } }));
    setPhase("post_response");
    setSection("scripts");
  };

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;
    void load(tabId, location);
    if (location.scope === "collection") {
      const collectionId = location.collection_id;
      void subscribeCollectionChanged((changed) => {
        if (changed === collectionId) void load(tabId, location);
      }).then((fn) => {
        if (active) unlisten = fn;
        else fn();
      });
    }
    return () => {
      active = false;
      unlisten?.();
    };
    // `key` identifies `location`; depending on the object would resubscribe on every render.
  }, [tabId, key]);

  if (tab?.missing) return <p className="empty-text">{NOT_FOUND_TEXT}</p>;
  const content = currentContent(tab);
  if (!tab || !content) return null;

  const kind = content.kind;
  const isWs = kind === "ws";
  const isGrpc = kind === "grpc";
  const isSubscription = runsSubscription(content);
  const wsSettings = wsSettingsOf(content);
  const sections = sectionsFor(kind, {
    params: tab.paramRows.filter((r) => r.enabled && r.name !== "").length,
    headers: countEnabled(content.headers),
  });
  const shown = sections.some((s) => s.id === section) ? section : (sections[0]?.id ?? "params");
  const setVariables = sections.some((s) => s.id === "scripts") ? variablesSetBy(content.scripts.post_response) : [];
  const showPostResponse = () => {
    setPhase("post_response");
    setSection("scripts");
  };
  const sendRequest = () => void send(tabId, location);

  return (
    <div className="request-editor">
      <RequestHeader
        location={location}
        title={title}
        dirty={tab.draft !== null}
        canCopy={!isWs && !isGrpc}
        onSave={() => void save(tabId, location)}
      />
      {tab.conflict ? (
        <ConflictDialog
          subject="This request"
          onKeepMine={() => void keepMine(tabId, location)}
          onLoadTheirs={() => void loadTheirs(tabId, location)}
          onClose={() => dismissConflict(tabId)}
        />
      ) : null}
      {isSubscription ? (
        <SubscriptionBar
          tabId={tabId}
          location={location}
          content={content}
          variables={variables}
          onUrl={(url) => editUrl(tabId, url)}
        />
      ) : isGrpc ? (
        <GrpcBar
          tabId={tabId}
          location={location}
          content={content}
          variables={variables}
          onUrl={(url) => editUrl(tabId, url)}
          onChange={(update) => edit(tabId, update)}
        />
      ) : isWs ? (
        <ConnectBar
          tabId={tabId}
          location={location}
          content={content}
          variables={variables}
          onUrl={(url) => editUrl(tabId, url)}
        />
      ) : (
        <UrlBar
          method={content.method}
          url={content.url}
          location={location}
          variables={variables}
          sending={tab.sending}
          hideMethod={kind === "graphql"}
          tlsVerified={content.settings.verify_tls}
          proxyActive={proxyActive}
          onImportCurl={(text) => void applyCurl(text)}
          onMethod={(method) => edit(tabId, (c) => ({ ...c, method }))}
          onUrl={(url) => editUrl(tabId, url)}
          onSend={sendRequest}
          onCancel={() => cancel(tabId)}
        />
      )}
      <RequestSplit
        request={
          <Tabs tabs={sections} selectedId={shown} onSelect={setSection} label="Request sections">
            {shown === "params" ? (
              <>
                <h2 className="request-subhead">Query params</h2>
                <ParamsEditor variables={variables} rows={tab.paramRows} onChange={(rows) => editParams(tabId, rows)} />
                {setVariables.length > 0 ? (
                  <button type="button" className="script-hint" onClick={showPostResponse}>
                    <Icon name="play" />
                    <span>Post-response script sets {setVariables.map((n) => `{{${n}}}`).join(", ")}</span>
                  </button>
                ) : null}
              </>
            ) : null}
            {shown === "headers" ? (
              <KeyValueTable
                label="Headers"
                variables={variables}
                rows={toRows(content.headers)}
                onChange={(rows) => edit(tabId, (c) => ({ ...c, headers: fromRows(rows) }))}
              />
            ) : null}
            {shown === "metadata" ? (
              <>
                <p className="grpc-hint">Metadata keys ending in -bin take base64 values.</p>
                <KeyValueTable
                  label="Metadata"
                  variables={variables}
                  rows={toRows(content.headers)}
                  onChange={(rows) => edit(tabId, (c) => ({ ...c, headers: fromRows(rows) }))}
                />
              </>
            ) : null}
            {shown === "grpc-message" ? (
              <MessageEditor
                message={grpcSettingsOf(content).message}
                method={findMethod(grpcSchema, grpcSettingsOf(content).service, grpcSettingsOf(content).method)}
                variables={variables}
                onChange={(message) => edit(tabId, (c) => ({ ...c, grpc: { ...grpcSettingsOf(c), message } }))}
              />
            ) : null}
            {shown === "protos" ? (
              <ProtoSourcesEditor tabId={tabId} location={location} content={content} onChange={(update) => edit(tabId, update)} />
            ) : null}
            {shown === "body" ? (
              <BodyEditor
                location={location}
                variables={variables}
                body={kind === "soap" && content.body.type !== "xml" ? { type: "xml", text: "" } : content.body}
                allowedTypes={kind === "soap" ? ["xml"] : undefined}
                onChange={(body) => edit(tabId, (c) => ({ ...c, body }))}
              />
            ) : null}
            {shown === "query" ? (
              <GraphqlEditor tabId={tabId} location={location} content={content} variables={variables} onChange={(body) => edit(tabId, (c) => ({ ...c, body }))} />
            ) : null}
            {shown === "variables" ? (
              <VariablesEditor
                value={content.body.type === "graphql" ? content.body.variables : ""}
                variables={variables}
                onChange={(text) => edit(tabId, (c) => ({ ...c, body: { ...graphqlBodyOf(c), variables: text } }))}
              />
            ) : null}
            {shown === "subscription" ? (
              <SubscriptionSettings
                settings={subscriptionOf(content)}
                variables={variables}
                onChange={(subscription) => edit(tabId, (c) => ({ ...c, subscription }))}
              />
            ) : null}
            {shown === "soap" ? <SoapPanel location={location} content={content} variables={variables} onChange={(update) => edit(tabId, update)} /> : null}
            {shown === "messages" ? (
              <TemplatesEditor
                templates={wsSettings.messages}
                onChange={(messages) => edit(tabId, (c) => ({ ...c, ws: { ...wsSettingsOf(c), messages: [...messages] } }))}
                onLoad={(t) => useWsStore.getState().setComposer(tabId, { format: t.format, text: t.text })}
              />
            ) : null}
            {shown === "subprotocols" ? (
              <SubprotocolsEditor
                value={wsSettings.subprotocols}
                onChange={(subprotocols) => edit(tabId, (c) => ({ ...c, ws: { ...wsSettingsOf(c), subprotocols: [...subprotocols] } }))}
              />
            ) : null}
            {shown === "auth" ? (
              <>
                <AuthEditor grpc={isGrpc} location={location} variables={variables} auth={content.auth} onChange={(auth) => edit(tabId, (c) => ({ ...c, auth }))} />
                {content.auth.type === "oauth2" ? <OAuthTokenPanel tabId={tabId} location={location} content={content} /> : null}
              </>
            ) : null}
            {shown === "scripts" ? (
              <ScriptsEditor
                owner={{ type: "request", location }}
                saved={tab.doc?.content.scripts ?? content.scripts}
                scripts={content.scripts}
                phase={phase}
                onPhase={setPhase}
                onChange={(scripts) => edit(tabId, (c) => ({ ...c, scripts }))}
              />
            ) : null}
            {shown === "settings" ? (
              <>
                <SettingsEditor connectionOnly={isWs || isGrpc} settings={content.settings} onChange={(settings) => edit(tabId, (c) => ({ ...c, settings }))} />
                {isGrpc ? <DeadlineField content={content} onChange={(update) => edit(tabId, update)} /> : null}
              </>
            ) : null}
          </Tabs>
        }
        response={
          isSubscription ? (
        <SubscriptionPanel tabId={tabId} location={location} />
      ) : isGrpc ? (
        <CallPanel tabId={tabId} location={location} />
      ) : isWs ? (
        <WsPanel tabId={tabId} location={location} content={content} variables={variables} onChange={(update) => edit(tabId, update)} />
      ) : (
        <ResponseViewer response={tab.response} error={tab.error} sending={tab.sending} sentAt={tab.sentAt} scripts={tab.scripts} notices={tab.notices} onInsertScriptLine={insertPostResponseLine} onRetry={sendRequest} />
      )
        }
      />
    </div>
  );
}
