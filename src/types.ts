export type Access = "owned" | "family" | "free";

export interface Multiplayer {
  shared: boolean | null;
  coOp: boolean;
  online: boolean;
  local: boolean;
  remotePlay: boolean;
  labels: string[];
}

export interface SteamProfile {
  steamid: string;
  personaName: string;
  avatar: string;
  avatarMedium: string;
  avatarFull: string;
  profileUrl: string;
  personaState: number;
  personaStateLabel: string;
  currentGame: string | null;
  lastLogoff: number | null;
  created: number | null;
  countryCode: string | null;
  realName: string | null;
  visibility: number | null;
}

export interface Friend extends SteamProfile {
  friendSince: number;
}

export interface FriendAccess {
  steamid: string;
  access: Access;
}

export interface SharedGame {
  appid: number;
  name: string;
  heroImage: string;
  headerImage: string;
  capsuleImage: string;
  wideCapsuleImage: string;
  shortDescription: string | null;
  isFree: boolean;
  myAccess: Access;
  friendAccesses: FriendAccess[];
  allOwn: boolean;
  familyLicenseRisk: boolean;
  familyCopies: number;
  familyMemberCopies: number;
  familyPlayers: number;
  outsideOwners: number;
  multiplayer: Multiplayer;
  reviewPercent: number | null;
  reviewCount: number | null;
  storeDetailsKnown: boolean;
}

export interface ComparisonStats {
  myOwnedGames: number;
  familyApps: number;
  sharedTotal: number;
  shownTotal: number;
  multiplayerTotal: number;
  unknownTotal: number;
  singleplayerTotal: number;
}

export interface ComparisonResult {
  friends: Friend[];
  games: SharedGame[];
  stats: ComparisonStats;
  warnings: string[];
  builtAt: number;
}

export interface PickFilters {
  multiplayerOnly: boolean;
  includeFamilyShared: boolean;
}

export interface PickedGame {
  game: SharedGame;
  candidates: number;
}

export interface GameDetail {
  appid: number;
  name: string;
  shortDescription: string | null;
  description: string | null;
  genres: string[];
  categories: string[];
  developers: string[];
  publishers: string[];
  releaseDate: string | null;
  isFree: boolean;
  metacritic: number | null;
  screenshots: string[];
  headerImage: string | null;
}

export interface FamilyInfo {
  groupName: string;
  memberCount: number;
  appCount: number;
}

export interface Bootstrap {
  hasApiKey: boolean;
  hasSession: boolean;
  steamid: string | null;
  family: FamilyInfo | null;
  familyImportedAt: number | null;
  cachedMe: SteamProfile | null;
  appVersion: string;
}

export const defaultFilters: PickFilters = {
  multiplayerOnly: true,
  includeFamilyShared: true,
};
