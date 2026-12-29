import { useCallback, useEffect, useRef, useState } from "react";
import type { Variable, VarScope } from "../../ipc/bindings";
import { isConflict } from "../../ipc/errors";
import { reportError, showToast } from "../../ui/toastStore";
import { subscribeCollectionChanged } from "../collections/api";
import * as api from "./api";
import { useEnvStore } from "./envStore";
import { isDirty, rowFromVariable, toInputs, validateRows, withTrailing, type VariableRow } from "./variableRows";

const toRows = (variables: Parameters<typeof rowFromVariable>[0][]): readonly VariableRow[] =>
  withTrailing(variables.map(rowFromVariable));

export interface ScopeRows {
  readonly rows: readonly VariableRow[];
  readonly errors: Readonly<Record<string, string>>;
  readonly loading: boolean;
  /** The scope could not be read; `retry` reads it again. */
  readonly failed: boolean;
  retry: () => void;
  readonly dirty: boolean;
  setRows: (rows: readonly VariableRow[]) => void;
  save: () => Promise<boolean>;
  /** The last save found the scope changed on disk; the user has to choose. */
  readonly conflict: boolean;
  keepMine: () => Promise<boolean>;
  loadTheirs: () => void;
  dismissConflict: () => void;
}

/** Loads one scope's variables, tracks edits against the saved copy, and writes the whole scope. */
export function useScopeRows(scope: VarScope | null): ScopeRows {
  const [rows, setRows] = useState<readonly VariableRow[]>([]);
  const [saved, setSaved] = useState<readonly VariableRow[]>([]);
  const [loading, setLoading] = useState(false);
  const [failed, setFailed] = useState(false);
  const [attempt, setAttempt] = useState(0);
  const [errors, setErrors] = useState<Readonly<Record<string, string>>>({});
  const [conflict, setConflict] = useState(false);
  const scopeKey = scope ? JSON.stringify(scope) : "";
  /** The list the edits are based on. */
  const loadedRef = useRef<Variable[]>([]);
  const dirtyRef = useRef(false);
  dirtyRef.current = isDirty(rows, saved);

  const adopt = (variables: Variable[]) => {
    loadedRef.current = variables;
    const next = toRows(variables);
    setRows(next);
    setSaved(next);
  };

  useEffect(() => {
    setErrors({});
    setFailed(false);
    setConflict(false);
    if (!scope) {
      setRows([]);
      setSaved([]);
      return;
    }
    let live = true;
    setLoading(true);
    api.readVariables(scope).then(
      (variables) => {
        if (!live) return;
        adopt(variables);
        setLoading(false);
      },
      (err: unknown) => {
        if (!live) return;
        setRows([]);
        setSaved([]);
        setLoading(false);
        setFailed(true);
        reportError(err);
      },
    );
    return () => {
      live = false;
    };
    // `scopeKey` identifies `scope`.
  }, [scopeKey, attempt]);

  // Clean rows follow outside changes; edited ones are kept and checked on save.
  useEffect(() => {
    if (!scope || scope.scope === "global") return;
    let live = true;
    let unlisten: (() => void) | undefined;
    void subscribeCollectionChanged((collectionId) => {
      if (collectionId !== scope.collection_id || dirtyRef.current) return;
      api.readVariables(scope).then((variables) => {
        if (live && !dirtyRef.current) adopt(variables);
      }, reportError);
    }).then((fn) => {
      if (live) unlisten = fn;
      else fn?.();
    });
    return () => {
      live = false;
      unlisten?.();
    };
  }, [scopeKey]);

  const write = useCallback(
    async (overwrite: boolean): Promise<boolean> => {
      if (!scope) return false;
      setConflict(false);
      const found = validateRows(rows);
      setErrors(found);
      if (Object.keys(found).length > 0) return false;
      try {
        adopt(await api.writeVariables(scope, toInputs(rows), overwrite ? null : loadedRef.current));
        await useEnvStore.getState().refreshEffective();
        showToast({ kind: "info", message: "Variables saved." });
        return true;
      } catch (err) {
        if (isConflict(err)) setConflict(true);
        else reportError(err);
        return false;
      }
    },
    [rows, scopeKey],
  );

  const save = () => write(false);
  const keepMine = () => write(true);
  const loadTheirs = () => {
    setConflict(false);
    setAttempt((n) => n + 1);
  };
  const dismissConflict = () => setConflict(false);

  const retry = () => setAttempt((n) => n + 1);

  return {
    rows,
    errors,
    loading,
    failed,
    retry,
    dirty: dirtyRef.current,
    setRows,
    save,
    conflict,
    keepMine,
    loadTheirs,
    dismissConflict,
  };
}
