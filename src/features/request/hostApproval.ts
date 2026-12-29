import { create } from "zustand";
import { isAppError } from "../../ipc/errors";

interface HostApprovalState {
  /** Hosts a refused send waits for; empty when nothing waits. */
  readonly hosts: readonly string[];
  ask: (hosts: readonly string[]) => void;
  close: () => void;
}

/** What `HostApprovalDialog` asks about. */
export const useHostApprovalStore = create<HostApprovalState>()((set) => ({
  hosts: [],
  ask: (hosts) => {
    if (hosts.length > 0) set({ hosts });
  },
  close: () => set({ hosts: [] }),
}));

/** The hosts of an `unapproved_host` error, else none. */
export const hostsOf = (err: unknown): readonly string[] =>
  isAppError(err) && err.code === "unapproved_host" ? (err.detail ?? "").split("\n").filter(Boolean) : [];

/** Asks the user to approve the hosts that `call` was refused for. The result is passed on. */
export async function askingForHosts<T>(
  call: Promise<T>,
  hostsIn: (result: T) => readonly string[] = () => [],
): Promise<T> {
  const { ask } = useHostApprovalStore.getState();
  try {
    const result = await call;
    ask(hostsIn(result));
    return result;
  } catch (err) {
    ask(hostsOf(err));
    throw err;
  }
}
