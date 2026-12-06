import type { Access, Friend, SharedGame } from "./types";

export type Tone = "neutral" | "accent" | "green" | "amber" | "red";

export function groupLabel(friends: Friend[]): string {
  if (friends.length === 0) return "No friends";
  if (friends.length === 1) return friends[0].personaName;
  const names = friends.map((friend) => friend.personaName);
  if (names.length === 2) return `${names[0]} & ${names[1]}`;
  return `${names.slice(0, -1).join(", ")} & ${names[names.length - 1]}`;
}

export interface AccessInfo {
  label: string;
  tone: Tone;
  detail: string;
}

function copyCount(count: number): string {
  return `${count} ${count === 1 ? "copy" : "copies"}`;
}

export function accessInfo(
  game: SharedGame,
  { familyStatus = false }: { familyStatus?: boolean } = {},
): AccessInfo {
  const riskTone = familyStatus ? "red" : "amber";
  const players = 1 + game.friendAccesses.length;
  const everyone = players > 2;
  const sharedCopies = game.familyCopies;
  const separateCopies = game.familyMemberCopies;
  const totalCopies = sharedCopies + separateCopies;
  const copies = copyCount(totalCopies);
  let copyBreakdown = "";
  if (separateCopies > 0) {
    const separate = `${copyCount(separateCopies)} owned separately by family members`;
    copyBreakdown =
      sharedCopies > 0
        ? ` (${sharedCopies} shared family ${
            sharedCopies === 1 ? "copy" : "copies"
          } plus ${separate})`
        : ` (${separate})`;
  }
  const familyPlayers = game.familyPlayers;
  const familyText = `${familyPlayers} family ${
    familyPlayers === 1 ? "member" : "members"
  } in this group`;
  const outsideText =
    game.outsideOwners > 0
      ? ` ${game.outsideOwners} ${
          game.outsideOwners === 1 ? "player owns" : "players own"
        } a separate copy outside the family.`
      : "";

  if (game.allOwn) {
    return {
      label: everyone ? "Owned by everyone" : "Owned by both",
      tone: "green",
      detail: everyone
        ? `All ${players} players own this game, so it can be played together right away.`
        : "Both players own this game, so it can be played together right away.",
    };
  }
  if (game.isFree) {
    return {
      label: "Free to play",
      tone: "accent",
      detail:
        "Free on Steam. Whoever does not own it yet can add it to their library at no cost.",
    };
  }
  if (game.familyLicenseRisk) {
    return {
      label: totalCopies === 0 ? "Family sharing" : `Family · ${copies}`,
      tone: riskTone,
      detail:
        totalCopies === 0
          ? `Steam did not report a usable copy, so ${familyText} cannot be confirmed to play at the same time.${outsideText}`
          : `The group has ${copies} for ${familyText}${copyBreakdown}. That is not enough for everyone in the family to play at the same time.${outsideText}`,
    };
  }
  if (totalCopies > 0) {
    return {
      label: `Family · ${copies}`,
      tone: "green",
      detail: `Shared through Steam Families. The group has ${copies}, enough for ${familyText} at the same time${copyBreakdown}.${outsideText}`,
    };
  }
  return {
    label: "Access unclear",
    tone: "neutral",
    detail:
      "The app could not verify that everyone can access this game at the same time. Check the Steam library before playing.",
  };
}

export function accessShort(access: Access): string {
  switch (access) {
    case "owned":
      return "owned";
    case "family":
      return "family";
    case "free":
      return "free to play";
  }
}

export function reviewLabel(percent: number | null, count: number | null): string {
  if (percent === null || count === null || count <= 0) return "No review data";
  return `${percent}% of ${new Intl.NumberFormat("en-US").format(count)} reviews positive`;
}
