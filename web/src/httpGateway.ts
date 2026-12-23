import type { Gateway, QueryEvent } from "./gateway";

type Fetch = (input: string, init: RequestInit) => Promise<Response>;

const REFUSED = "pgclient-serve refused this tab: open the address it printed, with ?token=…, again.";

async function failure(response: Response): Promise<string> {
  if (response.status === 401) return REFUSED;
  const text = await response.text();
  try {
    return String(JSON.parse(text));
  } catch {
    return text || `${response.status} ${response.statusText}`;
  }
}

/** Calls pgclient-serve, which runs the desktop app's commands by the same names, so it behaves like `tauriGateway`. */
export function httpGateway(token: string, fetch: Fetch = window.fetch.bind(window)): Gateway {
  const post = (command: string, args: object) =>
    fetch(`/api/${command}`, {
      method: "POST",
      headers: { "content-type": "application/json", "x-pgclient-token": token },
      body: JSON.stringify(args),
    });

  const call = async <T>(command: string, args: object = {}): Promise<T> => {
    const response = await post(command, args);
    if (!response.ok) throw await failure(response);
    return response.json();
  };

  return {
    listServers: () => call("list_servers"),
    saveServer: (draft) => call("save_server", { draft }),
    removeServer: (id) => call("remove_server", { id }),
    exportServers: (includePasswords) => call("export_servers", { includePasswords }),
    saveFile: async (fileName, contents) => {
      const link = document.createElement("a");
      link.href = URL.createObjectURL(new Blob([contents]));
      link.download = fileName;
      link.click();
      URL.revokeObjectURL(link.href);
      return fileName;
    },
    importServers: (text) => call("import_servers", { text }),
    metrics: (serverId, database) => call("metrics", { serverId, database }),
    sessions: (serverId, database) => call("sessions", { serverId, database }),
    stopSession: (serverId, database, pid, how) => call("stop_session", { serverId, database, pid, how }),
    listTables: (serverId, database) => call("list_tables", { serverId, database }),
    listColumns: (serverId, database, schema, table) => call("list_columns", { serverId, database, schema, table }),
    catalog: (serverId, database) => call("catalog", { serverId, database }),
    listDatabases: (serverId) => call("list_databases", { serverId }),
    runQuery: async (serverId, database, sql, onEvent) => {
      const response = await post("run_query", { serverId, database, sql });
      if (!response.ok || !response.body) throw await failure(response);
      return readRun(response.body, onEvent);
    },
    cancelQuery: (id) => call("cancel_query", { id }),
    loadQueries: () => call("load_queries"),
    saveQuery: (key, text) => call("save_query", { key, text }),
    describeResult: (serverId, database, sql) => call("describe_result", { serverId, database, sql }),
    applyChanges: (serverId, database, schema, table, changes) => call("apply_changes", { serverId, database, schema, table, changes }),
  };
}

/** The run's id is the first line; it resolves with that while the rest keep arriving, one event per line. */
function readRun(body: ReadableStream<Uint8Array>, onEvent: (event: QueryEvent) => void): Promise<number> {
  return new Promise((resolve, reject) => {
    const reader = body.getReader();
    const decoder = new TextDecoder();
    let pending = "";
    let id: number | null = null;
    const take = (line: string) => {
      if (!line.trim()) return;
      const value = JSON.parse(line);
      if (id === null) resolve((id = value.id));
      else onEvent(value);
    };
    (async () => {
      for (;;) {
        const { done, value } = await reader.read();
        if (done) break;
        pending += decoder.decode(value, { stream: true });
        const lines = pending.split("\n");
        pending = lines.pop() ?? "";
        lines.forEach(take);
      }
      take(pending);
      if (id === null) reject("the query ended before it started");
    })().catch((error) => (id === null ? reject(String(error)) : onEvent({ type: "failed", message: String(error) })));
  });
}
