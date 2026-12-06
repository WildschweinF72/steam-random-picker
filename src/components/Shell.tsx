import { useEffect, useRef, type ReactNode } from "react";
import type { Bootstrap, SteamProfile } from "../types";
import { Avatar, Dot, Logo, cx } from "./ui";

export function Shell({
  profile,
  boot,
  active,
  resetKey,
  onNavigate,
  onOpenSettings,
  children,
}: {
  profile: SteamProfile | null;
  boot: Bootstrap;
  active: "home" | "friends" | "compare" | "result";
  resetKey: string;
  onNavigate: (route: "home" | "friends") => void;
  onOpenSettings: () => void;
  children: ReactNode;
}) {
  const friendsActive = active === "friends" || active === "compare" || active === "result";
  const familyStatus = boot.family
    ? `Family library: ${boot.family.appCount} apps imported`
    : "Family library: not imported";
  const contentRef = useRef<HTMLElement>(null);

  useEffect(() => {
    contentRef.current?.scrollTo({ top: 0 });
  }, [resetKey]);

  return (
    <div className="app">
      <header className="topbar">
        <div className="brand">
          <Logo size={18} />
          <span>Steam Random Picker</span>
        </div>
        <nav className="tabs" aria-label="Sections">
          <button
            type="button"
            className={cx("tab", active === "home" && "is-active")}
            onClick={() => onNavigate("home")}
          >
            Overview
          </button>
          <button
            type="button"
            className={cx("tab", friendsActive && "is-active")}
            onClick={() => onNavigate("friends")}
          >
            Friends
          </button>
        </nav>
        <div className="topbar__spacer" />
        <button type="button" className="userchip" onClick={onOpenSettings} title="Account and settings">
          <Avatar src={profile?.avatarMedium} name={profile?.personaName ?? "?"} size={18} />
          <span className="userchip__name">{profile?.personaName ?? "Not signed in"}</span>
          <span className="userchip__caret" aria-hidden="true">
            ▾
          </span>
        </button>
      </header>

      <main className="content" ref={contentRef}>
        {children}
      </main>

      <footer className="statusbar">
        <span className="statusbar__item">
          <Dot on={(profile?.personaState ?? 0) > 0} />
          {profile ? profile.personaStateLabel : "Not signed in"}
        </span>
        {profile && (
          <>
            <span className="statusbar__sep" />
            <span className="statusbar__item mono">{profile.steamid}</span>
          </>
        )}
        <span className="statusbar__spacer" />
        <span className="statusbar__item">by WildschweinF</span>
        <span className="statusbar__sep" />
        <span className="statusbar__item">{familyStatus}</span>
        <span className="statusbar__sep" />
        <span className="statusbar__item">v{boot.appVersion}</span>
      </footer>
    </div>
  );
}
