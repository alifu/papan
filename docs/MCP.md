# MCP: Papan for AI assistants

`papan mcp` lets an AI assistant that supports the Model Context Protocol (MCP) read the collections open in Papan and write to them. It talks over stdio, opens no window or port, and works whether or not the app is running.

**Status:** MCP is not in any released version yet. It exists only on the `feat/mcp-server` branch; the `v0.1.0` tag does not include it.

## Setup

### Claude Code (macOS)

```sh
claude mcp add papan -- /Applications/Papan.app/Contents/MacOS/Papan mcp
```

### Claude Desktop (macOS)

Add an entry to `claude_desktop_config.json` under `mcpServers`, with the same command and the argument `mcp`:

```json
{
  "mcpServers": {
    "papan": {
      "command": "/Applications/Papan.app/Contents/MacOS/Papan",
      "args": ["mcp"]
    }
  }
}
```

Restart Claude Desktop after editing the file.

### Windows and Linux

The same executable serves MCP when it is started with `mcp` as its first argument, so use the same command and args with the path to the installed Papan executable. The installed path on these systems is not documented in this repo, so find it in your installation before you add the entry.

The server reads Papan's app data folder to find the open collections. By default that is `com.papan-lifux.app` inside the platform's data directory (`dirs::data_dir()`). Set `PAPAN_APP_DATA` to use another folder.

## Suggested prompt for scanning an API project

> Scan this project for the HTTP, GraphQL, SOAP, WebSocket and gRPC endpoints it calls. Then use Papan's `list_collections` and `compare_endpoints` on the collection for this API. Show me the requests that matched, the endpoints with no request, and the requests Papan did not find in the code. Do not create or remove anything yet. Ask me which of the missing requests to mark for removal. If `list_collections` shows `add_only` for the collection (my branch may be behind main), only propose new items: do not propose updating or removing existing requests.

## Tools

The server exposes 17 tools.

Reading:

- `list_collections`: the collections open in Papan, with their folders and requests.
- `get_request`: one request and its revision.
- `list_environments`: a collection's environments and its collection variables.
- `get_environment`: one environment.
- `get_scripts`: the pre-request and post-response scripts of a collection or folder, and their revision.

Checking the code against Papan:

- `compare_endpoints`: compares the endpoints found in the code with a collection's requests. Read-only.

Writing:

- `create_collection`, `update_collection`: create a collection in a new folder, rename it or change its scripts.
- `create_folder`, `update_folder`: create a folder, optionally with its scripts, or rename it or change its scripts.
- `create_request`: create an http, graphql, soap, ws (WebSocket) or grpc request.
- `update_request`: update one of those requests. Its kind cannot change.
- `write_protos`: write `.proto` files into the collection's protos folder, for grpc requests.
- `create_environment`, `update_environment`: create an environment, or rename it. Its `env` stays the same.
- `set_variables`: add or update variables in an environment, or in the collection.

Removal:

- `mark_for_removal`: asks Papan to remove requests, folders, environments or a whole collection. It deletes nothing.

## Add-only collections

Turn this on before you sync a branch that may be behind main, so that existing requests are never changed or removed. It is off by default. In Papan, open the collection's menu and pick **Turn On Add-Only**; the row then shows **Add-only**. **Turn Off Add-Only** switches it back. The assistant cannot switch it.

While it is on, the assistant may create folders, requests, environments, variables and new `.proto` files. These are refused:

- `update_collection` (name and scripts), `update_folder`, `update_request` and `update_environment`.
- `set_variables` for a name that already exists where it is set, or that would shadow or be shadowed: a globals or collection variable, and for a collection variable also any environment's. A name that only another environment has is allowed.
- `write_protos` that replaces a file with other content, or changes what a saved request compiles to.
- `mark_for_removal`. Items listed before stay in Pending removals.
- A new script with the same text as a running one (also a journey's) in an add-only collection, because approval goes by text and would stop the existing one.
- A new environment whose file would take the name of one that Papan still has selected although its file is gone.

`list_collections` and `compare_endpoints` report `add_only`. A new request or environment can still make Papan ask you to approve a host before an existing request sends a secret to it (see below). The request itself does not change.

A new environment may define names that the collection also has. It only applies when you select it.

The setting is `add-only.json` in Papan's app data, not in the collection, so it is not shared through Git. While it cannot be read, every collection is add-only; delete the file to reset it.

## What you approve in Papan

The assistant cannot send requests, trust collections or approve anything. These need your action in Papan:

**Scripts.** Every script the assistant writes or changes stays off until you open it under **Scripts** and press **Approve script**. Until then, Send and journeys skip it and say so. Moving, renaming or copying the script does not turn it on, and any later change by the assistant needs your approval again. An approval is for the exact text, so a change of only spaces or line breaks needs a new one too. The list of unapproved scripts is `unapproved-scripts.json` in Papan's app data, not in the collection; while it cannot be read, no script runs. Scripts in an untrusted (cloned) collection do not run until you trust the collection. The assistant cannot turn disabled scripts on.

**New hosts.** When the assistant sets or changes where a request goes, Papan asks you to approve the host before anything that can carry a secret is sent there. That covers a secret variable, a plain variable the assistant cannot see (hidden by its name or value, a local value, or a global), a secret typed into the request itself (in its auth, headers, URL, body or pre-request script; anything the tools show as `<hidden>`), a file you picked for a binary body or a multipart part, an OAuth token, or anything a script or journey adds. A WebSocket or gRPC request always waits. It covers the request, subscription and OAuth addresses, the variables in them, turning the TLS check off (an address the assistant wrote waits with the check on or off), and an address a script builds while something the assistant wrote is in scope. Send, `pm.sendRequest`, journeys, subscriptions, WebSocket, gRPC, OAuth, and schema and WSDL downloads all wait. The dialog shows the resolved scheme, host and port; press **Approve host**, then send again.

- An approval is for that host, for every request and every secret, so approve only addresses you know.
- A host the assistant uses for the first time asks once, even if you already use it yourself.
- Your own changes in the app need no approval, unless the address still leads through something the assistant wrote.
- A host with a random part (such as `{{$guid}}`) asks every time. Type the address again in Papan to stop that.
- The list is `unapproved-hosts.json` in Papan's app data. While it cannot be read, nothing that uses a secret is sent.

**Removals.** `mark_for_removal` adds items to **Pending removals** above the collections. Each shows its path on disk and how many requests and environments it holds. An item that changed since it was marked shows what changed; press **Confirm change** before you can select it. Nothing is selected for you. What you select and confirm with **Move to Trash** goes to the system Trash (on macOS, restore it by dragging it back; Finder's "Put Back" may not be offered). **Keep** takes an item off the list. The assistant can only add to the list.

- Only Papan's files are moved: the collection file, requests, folder settings, environments, journeys and mocks. A folder or collection that holds other files stays, with those files in it. Symlinks are never followed or moved. `.proto` files count as other files, because Papan cannot tell which ones it wrote: they are never moved.
- Only collections open in Papan are touched; a removed collection is also closed.

## How secrets are handled

Secret values are masked as `<hidden>`, while `{{variable}}` references stay readable:

- Auth passwords, tokens, API key values and client secrets.
- Headers, gRPC metadata, form fields, query parameters, variables and JSON keys whose name contains token, key, secret, password (or passwd), auth, cookie, session, credential or signature. Variables marked secret have no value at all.
- User names and passwords inside URLs, bearer tokens and JWTs.
- Scripts, GraphQL queries, XML, raw text and other non-JSON bodies and messages are hidden whole if they mention one of those words or contain such a token. Binary WebSocket messages and gRPC metadata ending in `-bin` are always hidden.

Ordinary words such as author, keyword and max_tokens do not count. Masking goes by names and these patterns, so a secret stored under an unrelated name, such as a plain variable called `value1`, is returned as written. Mark such variables as secret.

When the assistant writes:

- It cannot see or replace a hidden value. What it leaves unsent or sends back as `<hidden>` is kept, and it cannot replace or remove it, not even with a `{{variable}}`.
- New literal credentials are refused. Use `{{variables}}`.
- The host of a request holding a hidden value cannot change.
- An edit based on an old read is rejected. Read again and repeat the change.
- It cannot set or change the file of a binary body or a multipart part. You pick files in Papan.
- It cannot change a variable that a script holding a hidden value names.
- It never sets the value of a secret variable. It can add one without a value for you to fill in.
- It cannot make a variable that has a value secret, or a secret one plain.

A password, token or API key you typed into a request is kept in memory only. It is dropped when the request's address (including the variables in it), a script that applies to it or its TLS check changes outside the app.

## Proto files

The assistant can add `.proto` files to the collection's protos folder:

- Relative paths only, no symlinks, at most 200 files of 5 MiB at a time.
- Papan compiles only files up to 1 MiB. Send the imported files too; `google/protobuf` files are built in.
- A file with different content is only overwritten when the assistant asks for that.
- It is told which saved requests a change affects. The definitions decide which field a value is sent as, so they cannot change for a request whose message holds a hidden value.

## Scanning and removal

After your code changes, the assistant can scan the code again and use `compare_endpoints` to compare the endpoints it found with a collection. The report lists:

- requests that match,
- endpoints without a request,
- requests whose endpoint was no longer found.

It deletes nothing. The assistant is told to show you the list of missing requests and to mark for removal only what you agree to.

Matching rules:

- HTTP compares method and path.
- WebSocket compares the path.
- GraphQL compares the root fields.
- SOAP compares the action or operation.
- gRPC compares the service and method.

The base URL and the way path parameters are written do not count. When several requests could fit, or a hidden part makes the match unclear, the request is reported as ambiguous or not checked, never as removed. The list is only as complete as the scan.

## Limits

- **Not released.** MCP is only on the `feat/mcp-server` branch. No released version includes it.
- **Secrets under neutral names may be visible.** Masking goes by name and pattern. Mark variables that hold secrets as secret.
- **Scripts from Git or file edits are not held.** Only scripts written through MCP wait for approval. A script that arrives by a Git pull or that the assistant, or anyone, edits directly in the files is not held. The same applies to hosts: direct file edits and Git pulls are not covered by the host approval.
