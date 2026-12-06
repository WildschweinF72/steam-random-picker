import { useEffect, useMemo, useState } from "react";
import { api, asError, type AppErrorLike } from "../api";
import type { Friend } from "../types";
import { Avatar, Dot, ErrorBox, Skeleton, cx, formatCount } from "../components/ui";

const MAX_GROUP_SIZE = 10;

export function Friends({
  selected,
  onSelectionChange,
  onCompare,
}: {
  selected: Friend[];
  onSelectionChange: (friends: Friend[]) => void;
  onCompare: () => void;
}) {
  const [friends, setFriends] = useState<Friend[] | null>(null);
  const [error, setError] = useState<AppErrorLike | null>(null);
  const [loading, setLoading] = useState(true);
  const [query, setQuery] = useState("");

  async function load() {
    setLoading(true);
    setError(null);
    try {
      setFriends(await api.friends());
    } catch (value) {
      setError(asError(value));
      setFriends(null);
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    void load();
  }, []);

  const filtered = useMemo(() => {
    if (!friends) return [];
    const needle = query.trim().toLowerCase();
    if (!needle) return friends;
    return friends.filter(
      (friend) =>
        friend.personaName.toLowerCase().includes(needle) ||
        (friend.realName ?? "").toLowerCase().includes(needle),
    );
  }, [friends, query]);

  const selectedIds = useMemo(
    () => new Set(selected.map((friend) => friend.steamid)),
    [selected],
  );
  const selectedCount = selected.length;
  const atLimit = selectedCount >= MAX_GROUP_SIZE;
  const onlineCount = friends?.filter((friend) => friend.personaState > 0).length ?? 0;
  const unavailable = Boolean(error) && friends === null;

  function toggle(friend: Friend) {
    if (selectedIds.has(friend.steamid)) {
      onSelectionChange(selected.filter((selectedFriend) => selectedFriend.steamid !== friend.steamid));
    } else if (!atLimit) {
      onSelectionChange([...selected, friend]);
    }
  }

  const subtitle = unavailable
    ? "The list could not be loaded"
    : friends
      ? `${formatCount(friends.length)} on your list · ${formatCount(onlineCount)} online${
          selectedCount > 0 ? ` · ${formatCount(selectedCount)} selected` : ""
        }`
      : "Loading your Steam friends list";

  return (
    <div className="screen">
      <div className="pagehead">
        <div>
          <h1>Friends</h1>
          <p className="pagehead__sub">{subtitle}</p>
        </div>
        <div className="pagehead__actions">
          <button type="button" className="btn" onClick={() => void load()} disabled={loading}>
            Refresh
          </button>
          <button
            type="button"
            className="btn btn--primary"
            onClick={onCompare}
            disabled={selectedCount === 0 || unavailable}
          >
            {selectedCount > 0
              ? `Compare ${formatCount(selectedCount)} ${selectedCount === 1 ? "friend" : "friends"}`
              : "Compare selected"}
          </button>
        </div>
      </div>

      {error && (
        <div className="mb">
          <ErrorBox message={error.message} hint={error.hint} onRetry={() => void load()} />
        </div>
      )}

      {unavailable ? (
        <div className="empty">
          <h3>Friends list unavailable</h3>
          <p>
            Steam did not return your friends list. Fix the problem above, then retry.
          </p>
        </div>
      ) : (
        <>
          <div className="toolbar">
            <input
              className="input input--search"
              placeholder="Search by name"
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              spellCheck={false}
            />
            <span className="toolbar__spacer" />
            <span className="toolbar__meta">
              {atLimit ? `Group limit: ${MAX_GROUP_SIZE}` : `Up to ${MAX_GROUP_SIZE} friends per group`}
            </span>
            {selectedCount > 0 && (
              <button
                type="button"
                className="linkbtn"
                onClick={() => onSelectionChange([])}
              >
                Clear selection
              </button>
            )}
            <span className="toolbar__meta">
              {friends ? `${formatCount(filtered.length)} of ${formatCount(friends.length)}` : "—"}
            </span>
          </div>

          <div className="table">
            <div className="thead thead--friends">
              <span aria-hidden="true" />
              <span>Name</span>
              <span>Status</span>
              <span>SteamID64</span>
              <span />
            </div>

            {loading &&
              Array.from({ length: 7 }).map((_, index) => (
                <div key={index} className="trow trow--friends">
                  <span className="cell cell--select">
                    <Skeleton height={14} width={14} />
                  </span>
                  <span className="cell">
                    <Skeleton height={22} width={22} />
                    <Skeleton height={11} width="40%" />
                  </span>
                  <span className="cell">
                    <Skeleton height={11} width={70} />
                  </span>
                  <span className="cell">
                    <Skeleton height={11} width={110} />
                  </span>
                  <span className="cell" />
                </div>
              ))}

            {!loading &&
              filtered.map((friend) => {
                const isSelected = selectedIds.has(friend.steamid);
                return (
                  <button
                    key={friend.steamid}
                    type="button"
                    className={cx("trow trow--friends", isSelected && "is-selected")}
                    aria-pressed={isSelected}
                    disabled={!isSelected && atLimit}
                    title={!isSelected && atLimit ? `Up to ${MAX_GROUP_SIZE} friends per group` : undefined}
                    onClick={() => toggle(friend)}
                  >
                    <span className="cell cell--select">
                      <span className={cx("pickcheck", isSelected && "is-on")} aria-hidden="true">
                        ✓
                      </span>
                    </span>
                    <span className="cell">
                      <Avatar src={friend.avatarMedium} name={friend.personaName} size={22} />
                      <span className="cell__name">{friend.personaName}</span>
                    </span>
                    <span className="cell">
                      <Dot on={friend.personaState > 0} />
                      <span className="cell__name muted">
                        {friend.currentGame ? `Playing ${friend.currentGame}` : friend.personaStateLabel}
                      </span>
                    </span>
                    <span className="cell mono dim">{friend.steamid}</span>
                    <span className="cell cell--end">{isSelected ? "Selected" : "Select"}</span>
                  </button>
                );
              })}
          </div>

          {!loading && friends && filtered.length === 0 && (
            <div className="empty">
              <h3>{friends.length === 0 ? "No friends returned" : "No match"}</h3>
              <p>
                {friends.length === 0
                  ? "Steam returned an empty friends list. Check that your friends list is set to public in Steam's privacy settings."
                  : "Try a different name."}
              </p>
            </div>
          )}
        </>
      )}
    </div>
  );
}
