import { invoke } from "@tauri-apps/api/core";
import type {
  Bootstrap,
  ComparisonResult,
  FamilyInfo,
  Friend,
  GameDetail,
  PickedGame,
  PickFilters,
  SteamProfile,
} from "./types";

export interface AppErrorLike {
  code: string;
  message: string;
  hint?: string | null;
}

export function asError(value: unknown): AppErrorLike {
  if (value && typeof value === "object" && "message" in value) {
    const candidate = value as Record<string, unknown>;
    return {
      code: typeof candidate.code === "string" ? candidate.code : "unknown",
      message: typeof candidate.message === "string" ? candidate.message : "Unknown error.",
      hint: typeof candidate.hint === "string" ? candidate.hint : null,
    };
  }
  if (value instanceof Error) {
    return { code: "unknown", message: value.message, hint: null };
  }
  return { code: "unknown", message: String(value), hint: null };
}

export const api = {
  bootstrap: () => invoke<Bootstrap>("bootstrap"),
  saveApiKey: (key: string) => invoke<Bootstrap>("save_api_key", { key }),
  steamLogin: () => invoke<string>("steam_login"),
  cancelLogin: () => invoke<void>("cancel_login"),
  logout: () => invoke<void>("logout"),
  me: () => invoke<SteamProfile>("me"),
  myLibraryCount: () => invoke<number>("my_library_count"),
  friends: () => invoke<Friend[]>("friends"),
  compare: (friendSteamids: string[], filters: PickFilters) =>
    invoke<ComparisonResult>("compare", { friendSteamids, filters }),
  randomPick: (friendSteamids: string[], filters: PickFilters, excludedAppids: number[]) =>
    invoke<PickedGame>("random_pick", { friendSteamids, filters, excludedAppids }),
  gameDetail: (appid: number) => invoke<GameDetail>("game_detail", { appid }),
  launchGame: (appid: number) => invoke<void>("launch_game", { appid }),
  openShop: (appid: number) => invoke<void>("open_shop", { appid }),
  openExternal: (url: string) => invoke<void>("open_external", { url }),
  importFamily: () => invoke<FamilyInfo>("import_family"),
  refreshFamilyOnStartup: () => invoke<FamilyInfo | null>("refresh_family_on_startup"),
  clearFamilyLibrary: () => invoke<void>("clear_family_library"),
  clearCache: () => invoke<void>("clear_cache"),
};
