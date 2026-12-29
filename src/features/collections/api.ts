import { commands, events } from "../../ipc/bindings";
import type {
  CollectionTree,
  RequestContent,
  RequestDoc,
  RequestKind,
  RequestLocation,
  ScriptOwner,
  ScriptPhase,
  ScriptTarget,
  Scripts,
  TreeChange,
  UnapprovedScripts,
} from "../../ipc/bindings";

// Thin wrappers over the generated bindings; unit tests `vi.mock` this module.
export const listCollections = (): Promise<CollectionTree[]> => commands.listCollections();
export const createCollection = (name: string): Promise<CollectionTree | null> =>
  commands.createCollection(name);
export const openCollection = (): Promise<CollectionTree | null> => commands.openCollection();
export const closeCollection = (collectionId: string): Promise<null> =>
  commands.closeCollection(collectionId);
export const readTree = (collectionId: string): Promise<CollectionTree> =>
  commands.readTree(collectionId);
export const createFolder = (collectionId: string, parent: string, name: string): Promise<TreeChange> =>
  commands.createFolder(collectionId, parent, name);
export const createRequest = (
  collectionId: string,
  parent: string,
  name: string,
  kind: RequestKind = "http",
): Promise<TreeChange> => commands.createRequest(collectionId, parent, name, kind);
export const renameNode = (collectionId: string, path: string, name: string): Promise<TreeChange> =>
  commands.renameNode(collectionId, path, name);
export const deleteNode = (collectionId: string, path: string): Promise<TreeChange> =>
  commands.deleteNode(collectionId, path);
export const moveNode = (
  collectionId: string,
  path: string,
  targetFolder: string,
  index: number,
): Promise<TreeChange> => commands.moveNode(collectionId, path, targetFolder, index);
export const readRequest = (location: RequestLocation): Promise<RequestDoc> =>
  commands.readRequest(location);
/** `expected` is the copy the editor loaded; `null` overwrites whatever is on disk. */
export const writeRequest = (
  location: RequestLocation,
  content: RequestContent,
  expected: RequestContent | null = null,
): Promise<null> => commands.writeRequest(location, content, expected);

/** Calls `onChange` with the collection id whenever files change on disk. */
export async function subscribeCollectionChanged(
  onChange: (collectionId: string) => void,
): Promise<() => void> {
  return events.collectionChanged.listen((event) => onChange(event.payload.collection_id));
}
export const setScriptsTrusted = (collectionId: string, trusted: boolean): Promise<null> =>
  commands.setScriptsTrusted(collectionId, trusted);
export const setAddOnly = (collectionId: string, addOnly: boolean): Promise<null> =>
  commands.setAddOnly(collectionId, addOnly);
export const readScripts = (target: ScriptTarget): Promise<Scripts> => commands.readScripts(target);
export const writeScripts = (
  target: ScriptTarget,
  scripts: Scripts,
  expected: Scripts | null = null,
): Promise<null> => commands.writeScripts(target, scripts, expected);

/** Which saved scripts an AI assistant wrote and the user has not approved. */
export const unapprovedScripts = (owner: ScriptOwner): Promise<UnapprovedScripts> => commands.unapprovedScripts(owner);
/** `reviewed` is the text the user looked at; the backend refuses it if the file differs. */
export const approveScript = (owner: ScriptOwner, phase: ScriptPhase, reviewed: string): Promise<null> =>
  commands.approveScript(owner, phase, reviewed);
/** Lets requests with secrets go to `hosts`, as listed in an `unapproved_host` error. */
export const approveHosts = (hosts: string[]): Promise<null> => commands.approveHosts(hosts);

/** Calls `onChange` when another process adds or removes an open collection. */
export async function subscribeCollectionsChanged(onChange: () => void): Promise<() => void> {
  return events.collectionsChanged.listen(() => onChange());
}
