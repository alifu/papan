import type { DataBucket, ResponseMode } from "../../ipc/bindings";
import { Button } from "../../ui/Button";
import { METHODS, MODES, newResponse, replaceAt, withDefault, withoutResponse, type MRoute } from "./mockModel";
import { ResponseEditor } from "./ResponseEditor";
import { ResponseList } from "./ResponseList";
import { WsRouteEditor } from "./WsRouteEditor";

export interface RouteEditorProps {
  readonly route: MRoute;
  /** The mock's data buckets, for data routes. */
  readonly buckets: readonly DataBucket[];
  /** Index of the response shown. */
  readonly response: number;
  readonly onSelectResponse: (index: number) => void;
  readonly onChange: (route: MRoute) => void;
  readonly onDelete: () => void;
}

function HttpRouteEditor({ route, response, onSelectResponse, onChange, onDelete }: RouteEditorProps) {
  const index = Math.min(response, route.responses.length - 1);
  const current = route.responses[index];
  const add = () => {
    onChange({ ...route, responses: [...route.responses, newResponse(false)] });
    onSelectResponse(route.responses.length);
  };
  return (
    <div className="mock-http">
      <div className="mock-route-bar">
        <select
          aria-label="Method"
          className={`mock-method method-${route.method}`}
          value={route.method}
          onChange={(e) => onChange({ ...route, method: e.target.value })}
        >
          {METHODS.map((m) => (
            <option key={m} value={m}>
              {m.toUpperCase()}
            </option>
          ))}
        </select>
        <input aria-label="Endpoint" value={route.endpoint} placeholder="users/:id" onChange={(e) => onChange({ ...route, endpoint: e.target.value })} />
        <select aria-label="Response mode" value={route.mode} onChange={(e) => onChange({ ...route, mode: e.target.value as ResponseMode })}>
          {MODES.map((m) => (
            <option key={m.value} value={m.value}>
              {m.label}
            </option>
          ))}
        </select>
        <label className="mock-check">
          <input type="checkbox" aria-label="Route enabled" checked={route.enabled} onChange={(e) => onChange({ ...route, enabled: e.target.checked })} />
          Enabled
        </label>
        <Button label="Delete route" onClick={onDelete} />
      </div>
      <div className="mock-columns">
        <ResponseList route={route} selected={index} onSelect={onSelectResponse} onAdd={add} />
        {current ? (
          <ResponseEditor
            response={current}
            index={index}
            routeId={route.id}
            removable={route.responses.length > 1}
            onChange={(next) => onChange({ ...route, responses: replaceAt(route.responses, index, next) })}
            onMakeDefault={() => onChange(withDefault(route, index))}
            onRemove={() => {
              onChange(withoutResponse(route, index));
              onSelectResponse(Math.max(0, index - 1));
            }}
          />
        ) : null}
      </div>
    </div>
  );
}

export function RouteEditor(props: RouteEditorProps) {
  const { route, buckets, onChange, onDelete } = props;
  if (route.kind === "http") return <HttpRouteEditor {...props} />;
  return (
    <div className="mock-plain-route">
      {route.kind === "crud" ? (
        <DataRouteEditor route={route} buckets={buckets} onChange={onChange} />
      ) : (
        <WsRouteEditor route={route} onChange={onChange} />
      )}
      <Button label="Delete route" onClick={onDelete} />
    </div>
  );
}

function DataRouteEditor({ route, buckets, onChange }: Pick<RouteEditorProps, "route" | "buckets" | "onChange">) {
  return (
    <div className="mock-route">
      <p className="empty-text">
        A data route serves a bucket as a REST resource: GET, POST at the
        endpoint, and GET, PUT, PATCH, DELETE at the endpoint followed by an
        item id.
      </p>
      <div className="mock-row">
        <input
          aria-label="Endpoint"
          value={route.endpoint}
          placeholder="users"
          onChange={(e) => onChange({ ...route, endpoint: e.target.value })}
        />
        <label>
          Data bucket
          <select
            aria-label="Data bucket"
            value={route.bucket}
            onChange={(e) => onChange({ ...route, bucket: e.target.value })}
          >
            <option value="">Choose…</option>
            {buckets.map((bucket) => (
              <option key={bucket.id} value={bucket.id}>
                {bucket.name}
              </option>
            ))}
          </select>
        </label>
        <label>
          Id field
          <input
            aria-label="Id field"
            value={route.id_key}
            onChange={(e) => onChange({ ...route, id_key: e.target.value })}
          />
        </label>
        <label>
          <input
            type="checkbox"
            aria-label="Route enabled"
            checked={route.enabled}
            onChange={(e) => onChange({ ...route, enabled: e.target.checked })}
          />
          Enabled
        </label>
      </div>
    </div>
  );
}
