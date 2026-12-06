import { useEffect, useState, type ReactNode } from "react";
import { api, asError, type AppErrorLike } from "../api";
import type { Bootstrap, SteamProfile } from "../types";
import {
  Avatar,
  Dot,
  ErrorBox,
  Skeleton,
  Tag,
  formatCount,
  formatDate,
  formatDateTime,
} from "../components/ui";

function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="row">
      <span className="row__key">{label}</span>
      <span className="row__value">{children}</span>
    </div>
  );
}

export function Dashboard({
  profile,
  boot,
  onFindFriend,
  onOpenSettings,
  onLogout,
}: {
  profile: SteamProfile;
  boot: Bootstrap;
  onFindFriend: () => void;
  onOpenSettings: () => void;
  onLogout: () => Promise<void>;
}) {
  const [friendsTotal, setFriendsTotal] = useState<number | null>(null);
  const [friendsOnline, setFriendsOnline] = useState<number | null>(null);
  const [libraryCount, setLibraryCount] = useState<number | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<AppErrorLike | null>(null);
  const [logoutError, setLogoutError] = useState<AppErrorLike | null>(null);
  const [loggingOut, setLoggingOut] = useState(false);
  const familyText = boot.family
    ? boot.familyImportedAt
      ? `Family-shared games are included from the library last refreshed on ${formatDateTime(boot.familyImportedAt)}. It refreshes automatically on every app start; use Settings if your family changed in between.`
      : "Family-shared games are included from the imported library. It refreshes automatically on every app start."
    : "Family-shared games stay excluded until you import your Steam Family library.";

  async function loadSummary() {
    setLoading(true);
    setError(null);
    try {
      const [friends, count] = await Promise.all([api.friends(), api.myLibraryCount()]);
      setFriendsTotal(friends.length);
      setFriendsOnline(friends.filter((friend) => friend.personaState > 0).length);
      setLibraryCount(count);
    } catch (value) {
      setError(asError(value));
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    void loadSummary();
  }, []);

  return (
    <div className="screen">
      <div className="pagehead">
        <div>
          <h1>Overview</h1>
          <p className="pagehead__sub">Signed in as {profile.personaName}</p>
        </div>
        <div className="pagehead__actions">
          <button type="button" className="btn" onClick={onOpenSettings}>
            Settings
          </button>
          <button type="button" className="btn btn--primary" onClick={onFindFriend}>
            Choose friends
          </button>
        </div>
      </div>

      {error && (
        <div className="mb">
          <ErrorBox message={error.message} hint={error.hint} onRetry={() => void loadSummary()} />
        </div>
      )}

      <div className="cols">
        <section className="panel">
          <div className="panel__head">
            <h2>Account</h2>
            <button type="button" className="linkbtn" onClick={() => api.openExternal(profile.profileUrl)}>
              Steam profile ↗
            </button>
          </div>
          <div className="accountrow">
            <Avatar src={profile.avatarFull || profile.avatarMedium} name={profile.personaName} size={42} />
            <div className="accountrow__text">
              <div className="accountrow__name">{profile.personaName}</div>
              <div className="accountrow__meta">
                <Dot on={profile.personaState > 0} />
                {profile.personaStateLabel}
                {profile.currentGame ? ` · Playing ${profile.currentGame}` : ""}
              </div>
            </div>
          </div>
          <div className="rows">
            <Row label="SteamID64">
              <span className="mono">{profile.steamid}</span>
            </Row>
            <Row label="Member since">{formatDate(profile.created)}</Row>
            <Row label="Country">{profile.countryCode ?? "—"}</Row>
            <Row label="Session">Stored locally, no password</Row>
          </div>
          {logoutError && (
            <div className="panel__alert">
              <ErrorBox message={logoutError.message} hint={logoutError.hint} />
            </div>
          )}
          <div className="panelfoot">
            <span className="hint">Signed in through Steam OpenID</span>
            <button
              type="button"
              className="btn btn--sm"
              disabled={loggingOut}
              onClick={async () => {
                setLoggingOut(true);
                setLogoutError(null);
                try {
                  await onLogout();
                } catch (value) {
                  setLogoutError(asError(value));
                } finally {
                  setLoggingOut(false);
                }
              }}
            >
              {loggingOut ? "Signing out…" : "Sign out"}
            </button>
          </div>
        </section>

        <section className="panel">
          <div className="panel__head">
            <h2>Library</h2>
            <button type="button" className="linkbtn" onClick={() => void loadSummary()} disabled={loading}>
              Refresh
            </button>
          </div>
          <div className="rows">
            <Row label="Games owned">
              {loading ? (
                <Skeleton height={11} width={48} />
              ) : libraryCount === null ? (
                <span className="dim">Unavailable</span>
              ) : (
                formatCount(libraryCount)
              )}
            </Row>
            <Row label="Steam friends">
              {loading ? (
                <Skeleton height={11} width={40} />
              ) : friendsTotal === null ? (
                <span className="dim">Unavailable</span>
              ) : (
                formatCount(friendsTotal)
              )}
            </Row>
            <Row label="Online now">
              {loading ? (
                <Skeleton height={11} width={40} />
              ) : friendsOnline === null ? (
                <span className="dim">Unavailable</span>
              ) : (
                formatCount(friendsOnline)
              )}
            </Row>
            <Row label="Family library">
              {boot.family ? (
                <span>
                  {formatCount(boot.family.appCount)} apps
                  <span className="dim"> · {boot.family.groupName}</span>
                </span>
              ) : (
                <span className="dim">Not imported</span>
              )}
            </Row>
          </div>
          <div className="panelfoot">
            <span className="hint">Library and friend lists are cached for 30 minutes.</span>
          </div>
        </section>
      </div>

      <section className="panel">
        <div className="panel__head">
          <h2>Game picker</h2>
        </div>
        <div className="panel__body panel__body--inline">
          <p className="prose">
            Compares your library with one or more friends, keeps games the whole group can play at
            the same time, and draws one at random.
          </p>
          <button type="button" className="btn btn--primary" onClick={onFindFriend}>
            Choose friends
          </button>
        </div>
      </section>

      <section className="panel">
        <div className="panel__head">
          <h2>Family sharing</h2>
          {boot.family ? (
            <Tag tone="accent">Imported</Tag>
          ) : (
            <Tag tone="amber">Not imported</Tag>
          )}
        </div>
        <div className="panel__body panel__body--inline">
          <p className="prose">{familyText}</p>
          <button type="button" className="btn" onClick={onOpenSettings}>
            {boot.family ? "Manage" : "Import family library"}
          </button>
        </div>
      </section>
    </div>
  );
}
