import type { SavedServer } from "./gateway";
import { inProfile, layoutKeyOf, profilesOf } from "./profiles";

const at = (id: string, profile?: string | null): SavedServer => ({ id, name: id, host: "h", port: 1, user: "u", profile });

test("the profiles are the different ones the servers name, in order", () => {
  expect(profilesOf([at("a", "swans"), at("b", "fannilla"), at("c"), at("d", "swans")])).toEqual(["fannilla", "swans"]);
});

test("a profile shows its own servers and those in no profile; all shows every server", () => {
  expect(inProfile(at("a", "swans"), "swans")).toBe(true);
  expect(inProfile(at("a", "swans"), "fannilla")).toBe(false);
  expect(inProfile(at("loose"), "fannilla")).toBe(true);
  expect(inProfile(at("a", "swans"), null)).toBe(true);
});

test("each profile keeps its tabs under its own key, and all keeps the key tabs always had", () => {
  expect(layoutKeyOf(null)).toBe("tabs");
  expect(layoutKeyOf("swans")).toBe("tabs@profile:swans");
});
