import { takeToken } from "./serveToken";

function memory(initial: Record<string, string> = {}) {
  const items = { ...initial };
  return {
    getItem: (key: string) => items[key] ?? null,
    setItem: (key: string, value: string) => void (items[key] = value),
    items,
  };
}

test("the token in the address is kept and taken out of the address", () => {
  const storage = memory();
  const taken = takeToken("http://127.0.0.1:5480/?token=abc&x=1#top", storage);

  expect(taken).toEqual({ token: "abc", cleanUrl: "http://127.0.0.1:5480/?x=1#top" });
  expect(storage.items["pgclient.serveToken"]).toBe("abc");
});

test("without one in the address, the kept token is used and the address stays", () => {
  expect(takeToken("http://127.0.0.1:5480/", memory({ "pgclient.serveToken": "abc" }))).toEqual({ token: "abc", cleanUrl: null });
});

test("a newer token in the address replaces the kept one", () => {
  const storage = memory({ "pgclient.serveToken": "old" });
  expect(takeToken("http://127.0.0.1:5480/?token=new", storage).token).toBe("new");
  expect(storage.items["pgclient.serveToken"]).toBe("new");
});

test("no token anywhere is no token", () => {
  expect(takeToken("http://127.0.0.1:5480/", memory())).toEqual({ token: null, cleanUrl: null });
});
