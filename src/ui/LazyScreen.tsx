import { Component, Suspense, type ReactNode } from "react";
import { Button } from "./Button";
import { PendingState } from "./PendingState";

export interface LazyScreenProps {
  readonly children: ReactNode;
  readonly reload?: () => void;
  /** Shown while loading, for a place smaller than a screen. */
  readonly fallback?: ReactNode;
}

const reloadWindow = () => window.location.reload();

/** `lazy` keeps a failed import for good, so only reloading the window can try again. */
class Unopened extends Component<LazyScreenProps, { readonly failed: boolean }> {
  state = { failed: false };

  static getDerivedStateFromError() {
    return { failed: true };
  }

  render() {
    if (!this.state.failed) return this.props.children;
    return (
      <div className="empty-state" role="alert">
        <h1>This screen could not be opened</h1>
        <p>Reloading Papan reads it again. Unsaved changes will be lost.</p>
        <div className="empty-actions">
          <Button label="Reload Papan" onClick={this.props.reload ?? reloadWindow} />
        </div>
      </div>
    );
  }
}

/** Holds the place of a screen whose code is loaded on demand. */
export function LazyScreen({ children, reload, fallback }: LazyScreenProps) {
  const opening = <PendingState title="Opening" load="loading" what="screen" onRetry={reload ?? reloadWindow} />;
  return (
    <Unopened reload={reload}>
      <Suspense fallback={fallback ?? opening}>
        {children}
      </Suspense>
    </Unopened>
  );
}
