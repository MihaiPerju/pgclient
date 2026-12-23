import type { QueryEvent } from "./gateway";
import { httpGateway } from "./httpGateway";

function respond(body: BodyInit, status = 200) {
  return new Response(body, { status, headers: { "content-type": "application/json" } });
}

function streamed(chunks: string[]) {
  const encoder = new TextEncoder();
  return new Response(
    new ReadableStream({
      start(controller) {
        chunks.forEach((chunk) => controller.enqueue(encoder.encode(chunk)));
        controller.close();
      },
    }),
  );
}

test("a command is posted by its desktop name, with its arguments and the token", async () => {
  const fetch = vi.fn(async () => respond(JSON.stringify(["app"])));
  const gateway = httpGateway("tok", fetch);

  expect(await gateway.listDatabases("s1")).toEqual(["app"]);
  expect(fetch).toHaveBeenCalledWith("/api/list_databases", {
    method: "POST",
    headers: { "content-type": "application/json", "x-pgclient-token": "tok" },
    body: JSON.stringify({ serverId: "s1" }),
  });
});

test("a failure rejects with the server's message, as the desktop app does", async () => {
  const gateway = httpGateway("tok", async () => respond(JSON.stringify("no such server"), 400));
  await expect(gateway.listDatabases("nope")).rejects.toBe("no such server");
});

test("a refused token says how to get back in", async () => {
  const gateway = httpGateway("tok", async () => new Response("", { status: 401 }));
  await expect(gateway.listServers()).rejects.toMatch(/pgclient-serve/);
});

test("a query resolves with its id and passes on each event, even split across chunks", async () => {
  const events: QueryEvent[] = [];
  const gateway = httpGateway("tok", async () =>
    streamed(['{"id":7}\n{"type":"result_star', 'ted","columns":["one"]}\n{"type":"rows","rows":[["1"]]}\n', '{"type":"finished","elapsed_ms":3}\n']),
  );

  expect(await gateway.runQuery("s1", "db", "select 1", (event) => events.push(event))).toBe(7);
  await vi.waitFor(() => expect(events).toHaveLength(3));
  expect(events).toEqual([
    { type: "result_started", columns: ["one"] },
    { type: "rows", rows: [["1"]] },
    { type: "finished", elapsed_ms: 3 },
  ]);
});

test("a query that cannot start rejects with why", async () => {
  const gateway = httpGateway("tok", async () => respond(JSON.stringify("connection refused"), 400));
  await expect(gateway.runQuery("s1", "db", "select 1", () => {})).rejects.toBe("connection refused");
});

test("saving a file downloads it in the browser", async () => {
  const click = vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => {});
  URL.createObjectURL = vi.fn(() => "blob:x");
  URL.revokeObjectURL = vi.fn();
  const fetch = vi.fn();

  expect(await httpGateway("tok", fetch).saveFile("servers.json", "{}")).toBe("servers.json");
  expect(click).toHaveBeenCalled();
  expect(fetch).not.toHaveBeenCalled();
});
