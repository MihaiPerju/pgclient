export const TOKEN_KEY = "pgclient.serveToken";

interface Store {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}

/** The address pgclient-serve prints carries its token once; it is kept so the plain address works after, and taken out of the address bar. */
export function takeToken(href: string, storage: Store): { token: string | null; cleanUrl: string | null } {
  const url = new URL(href);
  const given = url.searchParams.get("token");
  if (!given) return { token: storage.getItem(TOKEN_KEY), cleanUrl: null };
  storage.setItem(TOKEN_KEY, given);
  url.searchParams.delete("token");
  return { token: given, cleanUrl: url.toString() };
}
