import type { SavedServer } from "./gateway";
import { LAYOUT_KEY } from "./tabs";

export const PROFILE_KEY = "pgclient.profile";

/** The profiles the servers name, each once, in order. */
export function profilesOf(servers: SavedServer[]): string[] {
  return [...new Set(servers.map((server) => server.profile).filter((profile): profile is string => !!profile))].sort();
}

/** A server in no profile shows in every profile; no profile chosen shows every server. */
export function inProfile(server: SavedServer, profile: string | null): boolean {
  return profile === null || !server.profile || server.profile === profile;
}

/** Where a profile's tabs are kept. All keeps the key tabs always had. */
export function layoutKeyOf(profile: string | null): string {
  return profile === null ? LAYOUT_KEY : `${LAYOUT_KEY}@profile:${profile}`;
}
