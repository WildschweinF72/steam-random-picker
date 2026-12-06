import { useCallback, useEffect, useRef, useState } from "react";
import { api, asError, type AppErrorLike } from "./api";
import type { Bootstrap, Friend, PickedGame, PickFilters, SteamProfile } from "./types";
import { defaultFilters } from "./types";
import { Shell } from "./components/Shell";
import { Settings } from "./components/Settings";
import { Logo, Spinner } from "./components/ui";
import { Onboarding } from "./screens/Onboarding";
import { Dashboard } from "./screens/Dashboard";
import { Friends } from "./screens/Friends";
import { Compare } from "./screens/Compare";
import { Result } from "./screens/Result";

type Route =
  | { kind: "home" }
  | { kind: "friends" }
  | { kind: "compare"; friends: Friend[] }
  | { kind: "result"; friends: Friend[]; pick: PickedGame };

function fallbackProfile(boot: Bootstrap): SteamProfile {
  const steamid = boot.steamid ?? "";
  return {
    steamid,
    personaName: "Steam user",
    avatar: "",
    avatarMedium: "",
    avatarFull: "",
    profileUrl: `https://steamcommunity.com/profiles/${steamid}`,
    personaState: 0,
    personaStateLabel: "Unknown",
    currentGame: null,
    lastLogoff: null,
    created: null,
    countryCode: null,
    realName: null,
    visibility: null,
  };
}

function Splash({ label, error }: { label: string; error?: AppErrorLike }) {
  return (
    <div className="splash">
      <div className="splash__box">
        <Logo size={22} />
        {error ? (
          <>
            <p className="splash__error">{error.message}</p>
            {error.hint && <p className="splash__hint">{error.hint}</p>}
            <button type="button" className="btn btn--sm" onClick={() => window.location.reload()}>
              Restart
            </button>
          </>
        ) : (
          <div className="splash__text">
            <Spinner size={12} />
            <span>{label}</span>
          </div>
        )}
      </div>
    </div>
  );
}

export default function App() {
  const [boot, setBoot] = useState<Bootstrap | null>(null);
  const [bootError, setBootError] = useState<AppErrorLike | null>(null);
  const [profile, setProfile] = useState<SteamProfile | null>(null);
  const [route, setRoute] = useState<Route>({ kind: "home" });
  const [filters, setFilters] = useState<PickFilters>(defaultFilters);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [toast, setToast] = useState<string | null>(null);
  const [dataVersion, setDataVersion] = useState(0);
  const [selectedFriends, setSelectedFriends] = useState<Friend[]>([]);
  const [excludedByGroup, setExcludedByGroup] = useState<Record<string, number[]>>({});
  const startupRefreshStarted = useRef(false);

  const refresh = useCallback(async () => {
    try {
      const next = await api.bootstrap();
      setBoot(next);
      setDataVersion((value) => value + 1);
      setBootError(null);
      if (next.hasSession && next.hasApiKey) {
        try {
          setProfile(await api.me());
        } catch {
          setProfile((current) => current ?? next.cachedMe ?? fallbackProfile(next));
        }
      } else {
        setProfile(null);
        setRoute({ kind: "home" });
      }
    } catch (value) {
      setBootError(asError(value));
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  useEffect(() => {
    if (!boot?.hasApiKey || !boot.hasSession || startupRefreshStarted.current) return;
    startupRefreshStarted.current = true;
    void api
      .refreshFamilyOnStartup()
      .then((info) => {
        if (info) void refresh();
      })
      .catch((value) => {
        const error = asError(value);
        if (error.code !== "familyCancelled" && error.code !== "noFamily") {
          setToast("Steam family could not be refreshed automatically. Use Settings to refresh it.");
        }
      });
  }, [boot?.hasApiKey, boot?.hasSession, refresh]);

  useEffect(() => {
    if (!toast) return;
    const timer = setTimeout(() => setToast(null), 3200);
    return () => clearTimeout(timer);
  }, [toast]);

  const logout = useCallback(async () => {
    await api.logout();
    setRoute({ kind: "home" });
    setSelectedFriends([]);
    setExcludedByGroup({});
    setSettingsOpen(false);
    await refresh();
  }, [refresh]);

  if (bootError) {
    return <Splash label="" error={bootError} />;
  }
  if (!boot) {
    return <Splash label="Starting…" />;
  }
  if (!boot.hasApiKey || !boot.hasSession) {
    return <Onboarding boot={boot} onChanged={refresh} />;
  }
  if (!profile) {
    return <Splash label="Loading profile…" />;
  }

  const excludedKey =
    route.kind === "compare" || route.kind === "result"
      ? route.friends
          .map((friend) => friend.steamid)
          .sort()
          .join(",")
      : "";
  const excludedAppids = excludedByGroup[excludedKey] ?? [];

  return (
    <>
      <Shell
        profile={profile}
        boot={boot}
        active={route.kind}
        resetKey={
          route.kind === "result"
            ? `result:${route.pick.game.appid}`
            : route.kind === "compare"
              ? `compare:${route.friends.map((friend) => friend.steamid).join(",")}`
              : route.kind
        }
        onNavigate={(target) => setRoute({ kind: target })}
        onOpenSettings={() => setSettingsOpen(true)}
      >
        {route.kind === "home" && (
          <Dashboard
            profile={profile}
            boot={boot}
            onFindFriend={() => setRoute({ kind: "friends" })}
            onOpenSettings={() => setSettingsOpen(true)}
            onLogout={logout}
          />
        )}

        {route.kind === "friends" && (
          <Friends
            selected={selectedFriends}
            onSelectionChange={setSelectedFriends}
            onCompare={() => {
              if (selectedFriends.length === 0) return;
              setRoute({ kind: "compare", friends: selectedFriends });
            }}
          />
        )}

        {route.kind === "compare" && (
          <Compare
            friends={route.friends}
            filters={filters}
            version={String(dataVersion)}
            onFiltersChange={setFilters}
            onBack={() => setRoute({ kind: "friends" })}
            onPicked={(pick) => setRoute({ kind: "result", friends: route.friends, pick })}
            onOpenSettings={() => setSettingsOpen(true)}
            excludedAppids={excludedAppids}
            onExcludedChange={(next) =>
              setExcludedByGroup((previous) => ({ ...previous, [excludedKey]: next }))
            }
          />
        )}

        {route.kind === "result" && (
          <Result
            pick={route.pick}
            friends={route.friends}
            filters={filters}
            excludedAppids={excludedAppids}
            onBack={() => setRoute({ kind: "compare", friends: route.friends })}
            onPicked={(pick) => setRoute({ kind: "result", friends: route.friends, pick })}
          />
        )}
      </Shell>

      <Settings
        open={settingsOpen}
        boot={boot}
        onClose={() => setSettingsOpen(false)}
        onChanged={refresh}
        onLogout={logout}
        onToast={setToast}
      />

      {toast && (
        <div className="toast" role="status">
          {toast}
        </div>
      )}
    </>
  );
}
