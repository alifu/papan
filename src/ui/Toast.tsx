import { Button } from "./Button";
import { dismissToast, useToastStore } from "./toastStore";

/** Bottom-right toast stack. Mount once in the app shell. */
export function ToastHost() {
  const toasts = useToastStore((state) => state.toasts);
  return (
    <div className="toast-host">
      {toasts.map((toast) => (
        <div
          key={toast.id}
          className={`toast toast-${toast.kind}`}
          role={toast.kind === "error" ? "alert" : "status"}
        >
          <span className="toast-message">{toast.message}</span>
          <Button icon="close" aria-label="Dismiss" className="toast-close" onClick={() => dismissToast(toast.id)} />
        </div>
      ))}
    </div>
  );
}
