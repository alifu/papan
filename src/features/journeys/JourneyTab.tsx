import { useEffect } from "react";
import { useTabsStore } from "../../shell/tabsStore";
import { PendingState } from "../../ui/PendingState";
import { Button } from "../../ui/Button";
import { Menu } from "../../ui/Menu";
import { reportError, showToast } from "../../ui/toastStore";
import { useCollectionsStore } from "../collections/collectionsStore";
import { useEnvStore } from "../environments/envStore";
import * as api from "./api";
import { EdgeInspector } from "./EdgeInspector";
import { flattenRequests } from "./flowMap";
import { JourneyCanvas } from "./JourneyCanvas";
import { isDirty, useJourneyDraftStore, type JourneyDraft } from "./journeyDraftStore";
import { JourneyHeader } from "./JourneyHeader";
import { draftProblems, autoLayout, connect, patchEdge, patchNode, removeEdge, removeNode } from "./journeyModel";
import { UnreadableJourney } from "./JourneyStates";
import { journeyKey, useJourneyStore } from "./journeyStore";
import { doneSteps, nodeTitle, stepNodes } from "./journeyView";
import { NodeInspector } from "./NodeInspector";
import { EMPTY_RUN } from "./runState";
import { RunTimeline } from "./RunTimeline";
import "./journeys.css";

export interface JourneyTabProps {
  readonly collectionId: string;
  readonly file: string;
  readonly tabId: string;
}

/** Saves, runs and stops the open journey. */
function useJourneyCommands({ collectionId, file, tabId }: JourneyTabProps, entry: JourneyDraft | undefined) {
  const key = journeyKey(collectionId, file);

  const save = async (): Promise<boolean> => {
    if (!entry) return false;
    try {
      await api.saveJourney(collectionId, file, entry.draft);
      useJourneyDraftStore.getState().markSaved(key, entry.draft);
      useTabsStore.getState().retitleTab(tabId, entry.draft.name);
      await useJourneyStore.getState().load(collectionId);
      return true;
    } catch (err) {
      reportError(err);
      return false;
    }
  };

  const toggle = async (running: boolean) => {
    const store = useJourneyStore.getState();
    if (running) return store.cancel(collectionId, file);
    if (!entry || (isDirty(entry) && !(await save()))) return;
    const problems = draftProblems(entry.draft);
    if (problems.length > 0) showToast({ kind: "info", message: problems.join(" ") });
    useJourneyDraftStore.getState().show(key, "run");
    await store.run(collectionId, file);
    const run = useJourneyStore.getState().runs[key];
    const failed = run?.order.find((id) => run.status[id] === "failed");
    if (failed) useJourneyDraftStore.getState().select(key, { kind: "node", id: failed });
  };

  return { save, toggle };
}

function useEnvironmentName(collectionId: string): string | null {
  const list = useEnvStore((s) => s.byCollection[collectionId]);
  return list?.environments.find((e) => e.env === list.selected)?.name ?? null;
}

function JourneySide({ journeyId, collectionId, entry }: { readonly journeyId: string; readonly collectionId: string; readonly entry: JourneyDraft }) {
  const run = useJourneyStore((s) => s.runs[journeyId]) ?? EMPTY_RUN;
  const tree = useCollectionsStore((s) => s.trees.find((t) => t.collection.id === collectionId));
  const environment = useEnvironmentName(collectionId);
  const store = useJourneyDraftStore.getState();
  const { draft, selection, view } = entry;
  const node = selection?.kind === "node" ? (draft.nodes?.find((n) => n.id === selection.id) ?? null) : null;
  const edge = selection?.kind === "edge" ? (draft.edges?.find((e) => e.id === selection.id) ?? null) : null;
  const titleOf = (id: string) => {
    const found = draft.nodes?.find((n) => n.id === id);
    return found ? nodeTitle(found) : id;
  };

  if (view === "run") {
    return (
      <aside className="journey-side">
        <RunTimeline journey={draft} run={run} node={node} environment={environment} onSelect={(id) => store.select(journeyId, { kind: "node", id })} />
      </aside>
    );
  }
  // The keyboard way to do what dragging from one node to another does.
  const targets = node ? (draft.nodes ?? []).filter((n) => connect(draft, node.id, n.id) !== draft) : [];
  const targetLabel = (id: string) => (targets.filter((t) => titleOf(t.id) === titleOf(id)).length > 1 ? `${titleOf(id)} (${id})` : titleOf(id));
  const remove = () => {
    if (!selection) return;
    store.edit(journeyId, selection.kind === "node" ? removeNode(draft, selection.id) : removeEdge(draft, selection.id));
    store.select(journeyId, null);
  };
  return (
    <aside className="journey-side">
      {edge ? (
        <EdgeInspector edge={edge} fromLabel={titleOf(edge.from)} toLabel={titleOf(edge.to)} onChange={(patch) => store.edit(journeyId, patchEdge(draft, edge.id, patch))} />
      ) : node ? (
        <NodeInspector node={node} requests={flattenRequests(tree?.children ?? [])} onChange={(patch) => store.edit(journeyId, patchNode(draft, node.id, patch))} />
      ) : (
        <p className="empty-text">Select a node to edit it.</p>
      )}
      {node && targets.length > 0 ? (
        <Menu label="Connect to" items={targets.map((t) => ({ label: targetLabel(t.id), onSelect: () => store.edit(journeyId, connect(draft, node.id, t.id)) }))} />
      ) : null}
      {edge || (node && node.type !== "start") ? <Button icon="close" label={edge ? "Delete edge" : "Delete node"} onClick={remove} /> : null}
    </aside>
  );
}

export function JourneyTab(props: JourneyTabProps) {
  const { collectionId, file } = props;
  const key = journeyKey(collectionId, file);
  const entry = useJourneyDraftStore((s) => s.entries[key]);
  const failure = useJourneyDraftStore((s) => s.failures[key]);
  const run = useJourneyStore((s) => s.runs[key]) ?? EMPTY_RUN;
  const tree = useCollectionsStore((s) => s.trees.find((t) => t.collection.id === collectionId));
  const commands = useJourneyCommands(props, entry);

  useEffect(() => {
    void useJourneyDraftStore.getState().load(collectionId, file);
    void useEnvStore.getState().loadEnvironments(collectionId);
  }, [collectionId, file]);

  if (!entry) {
    const reload = () => void useJourneyDraftStore.getState().load(collectionId, file);
    if (failure) return <UnreadableJourney message={failure} onRetry={reload} />;
    return <PendingState title="Journey" load="loading" what="journey" onRetry={reload} />;
  }

  const store = useJourneyDraftStore.getState();
  const { draft, selection, view } = entry;
  const problems = draftProblems(draft);

  return (
    <div className="journey-tab">
      <JourneyHeader
        name={draft.name}
        file={file}
        onFailure={draft.settings?.on_failure === "continue" ? "continue" : "stop"}
        dirty={isDirty(entry)}
        running={run.running}
        done={doneSteps(draft, run)}
        total={stepNodes(draft).length}
        view={view}
        onName={(name) => store.edit(key, { ...draft, name })}
        onPolicy={(on_failure) => store.edit(key, { ...draft, settings: { ...draft.settings, on_failure } })}
        onTidy={() => store.edit(key, autoLayout(draft))}
        onSave={() => void commands.save()}
        onAdd={(type) => store.add(key, type)}
        onView={(next) => store.show(key, next)}
        onToggle={() => void commands.toggle(run.running)}
      />
      {problems.length > 0 ? (
        <p className="journey-problems" role="status">
          {problems.join(" ")}
        </p>
      ) : null}
      <div className="journey-body-row">
        <JourneyCanvas
          journey={draft}
          run={run}
          picked={selection}
          requests={flattenRequests(tree?.children ?? [])}
          onChange={(next) => store.edit(key, next)}
          onSelect={(id) => store.select(key, id ? { kind: "node", id } : null)}
          onSelectEdge={(id) => {
            store.select(key, { kind: "edge", id });
            store.show(key, "edit");
          }}
        />
        <JourneySide journeyId={key} collectionId={collectionId} entry={entry} />
      </div>
    </div>
  );
}
