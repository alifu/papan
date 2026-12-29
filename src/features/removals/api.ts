import { commands, events } from "../../ipc/bindings";
import type { PendingRemoval, RemovalChoice, RemovalOutcome } from "../../ipc/bindings";

// Thin wrappers over the generated bindings; unit tests `vi.mock` this module.
export const pendingRemovals = (): Promise<PendingRemoval[]> => commands.pendingRemovals();
export const removeMarked = (choices: RemovalChoice[]): Promise<RemovalOutcome> =>
  commands.removeMarked(choices);
export const reconfirmRemoval = (choice: RemovalChoice): Promise<null> => commands.reconfirmRemoval(choice);
export const dismissRemovals = (ids: string[]): Promise<null> => commands.dismissRemovals(ids);

/** Calls `onChange` when the list of pending removals was written. */
export async function subscribeRemovalsChanged(onChange: () => void): Promise<() => void> {
  return events.removalsChanged.listen(() => onChange());
}
