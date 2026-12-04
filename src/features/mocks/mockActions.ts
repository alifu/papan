import { useEffect } from "react";
import type { MockImportFormat, MockSummary } from "../../ipc/bindings";
import { useTabsStore } from "../../shell/tabsStore";
import { reportError, showToast } from "../../ui/toastStore";
import { useCollectionsStore } from "../collections/collectionsStore";
import * as api from "./api";
import { useMockDraftStore } from "./mockDraftStore";
import { newMock } from "./mockModel";
import { mockKey, useMockStore } from "./mockStore";

/** The open collections whose files can be read, with their mocks loaded. */
export function useMockCollections() {
  const trees = useCollectionsStore((s) => s.trees);
  const available = trees.filter((t) => t.collection.available).map((t) => t.collection);
  const ids = available.map((c) => c.id).join(",");
  useEffect(() => {
    ids
      .split(",")
      .filter(Boolean)
      .forEach((id) => void useMockStore.getState().load(id));
  }, [ids]);
  return available;
}

async function openMade(collectionId: string, made: MockSummary) {
  await useMockStore.getState().load(collectionId);
  useTabsStore.getState().openMock(collectionId, made.file, made.name);
}

export async function createMock(collectionId: string) {
  try {
    await openMade(collectionId, await api.saveMock(collectionId, null, newMock("New mock")));
  } catch (err) {
    reportError(err);
  }
}

export async function mockFromRequests(collectionId: string) {
  try {
    await openMade(collectionId, await api.mockFromCollection(collectionId));
  } catch (err) {
    reportError(err);
  }
}

export async function importMockFile(collectionId: string, format: MockImportFormat) {
  try {
    const done = await api.importMock(collectionId, format);
    if (!done) return; // the file dialog was cancelled
    await openMade(collectionId, done.summary);
    if (done.notes.length > 0) showToast({ kind: "info", message: `Imported with changes: ${done.notes.join(" ")}` });
  } catch (err) {
    reportError(err);
  }
}

export async function exportMockFile(collectionId: string, file: string) {
  try {
    const saved = await api.exportMock(collectionId, file);
    if (!saved) return;
    const left = saved.notes.length > 0 ? ` ${saved.notes.join(" ")}` : "";
    showToast({ kind: "info", message: `Saved ${saved.file}.${left}` });
  } catch (err) {
    reportError(err);
  }
}

export async function deleteMockFile(collectionId: string, file: string) {
  if (!(await useMockStore.getState().remove(collectionId, file))) return;
  useTabsStore.getState().closeMock(collectionId, file);
  useMockDraftStore.getState().drop(mockKey(collectionId, file));
}
