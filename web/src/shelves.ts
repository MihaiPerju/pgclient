import { emptyWorkspace, type Workspace } from "./Pane";
import { textKey } from "./tabs";

/** What each tab had on the servers it is not pointed at now: the editor and the results, by tab and then by server. */
export type Shelves = Record<string, Record<string, Workspace>>;

export const shelfKey = (tabId: string, serverId: string) => `${textKey(tabId)}@${serverId}`;

/** Points a tab at another server: what it holds is put on the shelf of the one it leaves, and what it had on the new one comes back, or an empty editor if it never had any. */
export function switchServer(shelves: Shelves, tabId: string, from: string | null, to: string, current: Workspace): { shelves: Shelves; workspace: Workspace } {
  if (from === null) return { shelves, workspace: current };
  const own = { ...shelves[tabId], [from]: current };
  const { [to]: back, ...rest } = own;
  return { shelves: { ...shelves, [tabId]: rest }, workspace: back ?? emptyWorkspace };
}

/** The text kept on disk for the servers a tab is not pointed at. The text of the one it is pointed at is kept by the tab itself. */
export function shelvedTexts(saved: Record<string, string>, tabIds: string[]): Record<string, Record<string, string>> {
  const found: Record<string, Record<string, string>> = {};
  for (const tabId of tabIds) {
    const prefix = `${textKey(tabId)}@`;
    for (const [key, text] of Object.entries(saved)) {
      if (key.startsWith(prefix)) (found[tabId] ??= {})[key.slice(prefix.length)] = text;
    }
  }
  return found;
}
