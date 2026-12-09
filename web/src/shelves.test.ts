import { idle } from "./results";
import { emptyWorkspace } from "./Pane";
import { shelfKey, shelvedTexts, switchServer, type Shelves } from "./shelves";

const working = (text: string) => ({ text, run: { ...idle, status: "done" as const } });

test("a tab keeps what it had on a server, and shows it again when it is pointed back", () => {
  const away = switchServer({}, "t1", "s1", "s2", working("select 1"));
  expect(away.workspace).toEqual(emptyWorkspace);

  const back = switchServer(away.shelves, "t1", "s2", "s1", working("select 2"));
  expect(back.workspace).toEqual(working("select 1"));
  expect(back.shelves.t1.s2).toEqual(working("select 2"));
});

test("a server the tab never had starts with an empty editor and no results", () => {
  const { workspace } = switchServer({}, "t1", "s1", "s2", working("select 1"));
  expect(workspace.text).toBe("");
  expect(workspace.run.status).toBe("idle");
});

test("a tab with no server before has nothing to keep", () => {
  const { shelves, workspace } = switchServer({}, "t1", null, "s1", working("typed with nowhere to run"));
  expect(shelves).toEqual({});
  expect(workspace.text).toBe("typed with nowhere to run");
});

test("the shelves of other tabs are left alone", () => {
  const before: Shelves = { t2: { s9: working("other") } };
  expect(switchServer(before, "t1", "s1", "s2", working("x")).shelves.t2).toEqual(before.t2);
});

test("what was kept on disk for each server of each tab is found again, without the current text of the tab", () => {
  const saved = { "tab:t1": "current", [shelfKey("t1", "s2")]: "on s2", [shelfKey("t2", "s1")]: "elsewhere", other: "x" };
  expect(shelvedTexts(saved, ["t1"])).toEqual({ t1: { s2: "on s2" } });
});
