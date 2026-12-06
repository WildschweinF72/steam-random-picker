import { useEffect, useRef, useState } from "react";
import { api, asError, type AppErrorLike } from "../api";
import type { ComparisonResult, Friend, PickedGame, PickFilters, SharedGame } from "../types";
import { accessInfo, groupLabel } from "../labels";
import {
  Checkbox,
  ErrorBox,
  ModeTags,
  Skeleton,
  Spinner,
  SteamImage,
  Tag,
  cx,
  formatCount,
} from "../components/ui";

function GameRow({
  game,
  excluded,
  excludeDisabled,
  onOpen,
  onToggleExcluded,
}: {
  game: SharedGame;
  excluded: boolean;
  excludeDisabled: boolean;
  onOpen: () => void;
  onToggleExcluded: () => void;
}) {
  const info = accessInfo(game, { familyStatus: true });
  return (
    <div className={cx("trow trow--games", excluded && "is-excluded")}>
      <button
        type="button"
        className="gamerow__open"
        onClick={onOpen}
        title="Open the Steam Store page"
      >
        <span className="cell">
          <SteamImage src={game.headerImage} alt="" className="thumb">
            <span style={{ fontSize: 10 }}>{game.appid}</span>
          </SteamImage>
          <span className="cell__stack">
            <span className="cell__name">{game.name}</span>
            <span className={cx("cell__sub", excluded && "cell__sub--excluded")}>
              {excluded
                ? "Excluded from random picks"
                : game.reviewPercent !== null
                  ? `${game.reviewPercent}% positive`
                  : "No review data"}
            </span>
          </span>
        </span>
        <span className="cell taglist">
          <ModeTags multiplayer={game.multiplayer} max={2} />
        </span>
        <span className="cell">
          <Tag tone={info.tone} title={info.detail}>
            {info.label}
          </Tag>
        </span>
        <span className="cell mono dim">{game.appid}</span>
      </button>
      <button
        type="button"
        className={cx("exclude-btn", excluded && "is-on")}
        aria-pressed={excluded}
        disabled={excludeDisabled}
        aria-label={`${excluded ? "Include" : "Exclude"} ${game.name} ${
          excluded ? "again" : "from random picks"
        }`}
        title={
          excluded
            ? `Include ${game.name} again`
            : `Exclude ${game.name} from random picks`
        }
        onClick={onToggleExcluded}
      >
        <svg viewBox="0 0 12 12" aria-hidden="true">
          <path d="m2.5 2.5 7 7m0-7-7 7" fill="none" stroke="currentColor" strokeWidth="1.7" />
        </svg>
      </button>
    </div>
  );
}

export function Compare({
  friends,
  filters,
  version,
  onFiltersChange,
  onBack,
  onPicked,
  onOpenSettings,
  excludedAppids,
  onExcludedChange,
}: {
  friends: Friend[];
  filters: PickFilters;
  version: string;
  onFiltersChange: (filters: PickFilters) => void;
  onBack: () => void;
  onPicked: (pick: PickedGame) => void;
  onOpenSettings: () => void;
  excludedAppids: number[];
  onExcludedChange: (appids: number[]) => void;
}) {
  const [result, setResult] = useState<ComparisonResult | null>(null);
  const [loading, setLoading] = useState(true);
  const [refreshing, setRefreshing] = useState(false);
  const [error, setError] = useState<AppErrorLike | null>(null);
  const [rolling, setRolling] = useState(false);
  const [pickError, setPickError] = useState<AppErrorLike | null>(null);
  const requestRef = useRef(0);
  const dataContextRef = useRef("");
  const friendKey = friends.map((friend) => friend.steamid).join(",");
  const dataContext = `${friendKey}|${version}`;
  const isGroup = friends.length > 1;
  const label = groupLabel(friends);
  const excluded = new Set(excludedAppids);

  async function load(showSkeleton: boolean) {
    const token = ++requestRef.current;
    if (showSkeleton) setLoading(true);
    else setRefreshing(true);
    setError(null);
    try {
      const data = await api.compare(
        friends.map((friend) => friend.steamid),
        filters,
      );
      if (token === requestRef.current) setResult(data);
    } catch (value) {
      if (token === requestRef.current) {
        setError(asError(value));
        setResult(null);
      }
    } finally {
      if (token === requestRef.current) {
        setLoading(false);
        setRefreshing(false);
      }
    }
  }

  useEffect(() => {
    const contextChanged = dataContextRef.current !== dataContext;
    if (contextChanged) {
      dataContextRef.current = dataContext;
      setResult(null);
    }
    void load(contextChanged || result === null);
  }, [dataContext, filters]);

  async function roll() {
    if (rolling || refreshing) return;
    setRolling(true);
    setPickError(null);
    try {
      const picked = await api.randomPick(
        friends.map((friend) => friend.steamid),
        filters,
        excludedAppids,
      );
      onPicked(picked);
    } catch (value) {
      setPickError(asError(value));
    } finally {
      setRolling(false);
    }
  }

  const games = (result?.games ?? []).filter(
    (game) => !game.familyLicenseRisk && game.multiplayer.shared !== null,
  );
  const shown = games.length;
  const total = result?.stats.sharedTotal ?? 0;
  const excludedTotal = excludedAppids.length;
  const playableCount = games.filter((game) => !excluded.has(game.appid)).length;
  const toggleExcluded = (appid: number) => {
    if (rolling || refreshing || loading) return;
    const next = new Set(excludedAppids);
    if (next.has(appid)) next.delete(appid);
    else next.add(appid);
    onExcludedChange([...next]);
  };
  let subtitle = isGroup ? "Comparing all selected libraries" : "Comparing both libraries";
  if (result) {
    subtitle = `${formatCount(playableCount)} games ${
      isGroup ? "all of you can play" : "you can both play"
    }`;
  } else if (error) {
    subtitle = "The comparison could not be loaded";
  }

  return (
    <div className="screen">
      <div className="crumbs">
        <button type="button" className="linkbtn" onClick={onBack}>
          Friends
        </button>
        <span>/</span>
        <span>{label}</span>
      </div>

      <div className="pagehead">
        <div>
          <h1>{label}</h1>
          <p className="pagehead__sub">{subtitle}</p>
        </div>
      </div>

      <div className="toolbar">
        <Checkbox
          checked={filters.multiplayerOnly}
          onChange={(value) => onFiltersChange({ ...filters, multiplayerOnly: value })}
          label="Multiplayer only"
          title="Hide games without a shared multiplayer mode"
        />
        <Checkbox
          checked={filters.includeFamilyShared}
          onChange={(value) => onFiltersChange({ ...filters, includeFamilyShared: value })}
          label="Include family sharing"
          title="Keep games that rely on Steam Families for access"
        />
        <span className="toolbar__spacer" />
        {excludedTotal > 0 && (
          <>
            <span className="toolbar__meta">{formatCount(excludedTotal)} excluded</span>
            <button type="button" className="linkbtn" onClick={() => onExcludedChange([])}>
              Clear exclusions
            </button>
          </>
        )}
        {refreshing && (
          <span className="toolbar__meta">
            <Spinner size={11} /> Updating
          </span>
        )}
        <span
          className="toolbar__meta"
          title="Games with unknown modes or too few family copies are hidden automatically"
        >
          {formatCount(shown)} of {formatCount(total)} shared
        </span>
      </div>
      {total > shown && (
        <p className="dim" style={{ marginTop: 6, fontSize: 11.5 }}>
          Hidden games: unknown modes, too few family copies, or filtered out.
        </p>
      )}

      {error && (
        <div style={{ marginTop: 10 }}>
          <ErrorBox message={error.message} hint={error.hint} onRetry={() => void load(true)} />
        </div>
      )}

      {result && result.warnings.length > 0 && (
        <details className="warnings" style={{ marginTop: 10 }}>
          <summary>
            {result.warnings.length} data note{result.warnings.length === 1 ? "" : "s"}
          </summary>
          <ul>
            {result.warnings.map((warning) => (
              <li key={warning}>{warning}</li>
            ))}
          </ul>
          {!result.stats.familyApps && (
            <button type="button" className="linkbtn" style={{ marginTop: 6 }} onClick={onOpenSettings}>
              Family library settings
            </button>
          )}
        </details>
      )}

      {loading ? (
        <div className="table">
          <div className="thead thead--games">
            <span>Game</span>
            <span>Modes</span>
            <span>Access</span>
            <span>App ID</span>
            <span aria-hidden="true" />
          </div>
          {Array.from({ length: 9 }).map((_, index) => (
            <div key={index} className="trow trow--games trow--games-skeleton">
              <span className="cell">
                <Skeleton height={34} width={72} />
                <span className="cell__stack">
                  <Skeleton height={11} width={120} />
                  <Skeleton height={9} width={64} />
                </span>
              </span>
              <span className="cell">
                <Skeleton height={16} width={90} />
              </span>
              <span className="cell">
                <Skeleton height={16} width={70} />
              </span>
              <span className="cell" />
              <span className="cell" />
            </div>
          ))}
        </div>
      ) : error && !result ? (
        <div className="empty">
          <h3>Nothing to compare</h3>
          <p>The comparison failed. Fix the problem above and retry.</p>
        </div>
      ) : games.length > 0 ? (
        <div className="table">
          <div className="thead thead--games">
            <span>Game</span>
            <span>Modes</span>
            <span>Access</span>
            <span>App ID</span>
            <span aria-hidden="true" />
          </div>
          {games.map((game) => (
            <GameRow
              key={game.appid}
              game={game}
              excluded={excluded.has(game.appid)}
              excludeDisabled={rolling || loading || refreshing}
              onOpen={() => void api.openShop(game.appid)}
              onToggleExcluded={() => toggleExcluded(game.appid)}
            />
          ))}
        </div>
      ) : (
        !error && (
          <div className="empty">
            <h3>No playable games found</h3>
            <p>
              {result
                ? "Games with an unknown mode or too few family copies are hidden automatically. Nothing else matches the current filters."
                : isGroup
                  ? "Nothing matched for this group. One of the libraries may be restricted, or there is no game all of you can play."
                  : "Nothing matched for this pair. One of the libraries may be restricted, or you do not own any game in common."}
            </p>
          </div>
        )
      )}

      {pickError && (
        <div style={{ marginTop: 10 }}>
          <ErrorBox message={pickError.message} hint={pickError.hint} />
        </div>
      )}

      <div className="actionbar">
        <span className="actionbar__text">
          {formatCount(playableCount)} playable game{playableCount === 1 ? "" : "s"} in the pool
          {excludedTotal > 0 ? ` · ${formatCount(excludedTotal)} excluded` : ""}
        </span>
        <div className="actionbar__right">
          <span className="dim" style={{ fontSize: 11.5 }}>
            {excludedTotal > 0 ? "Excluded games skipped · " : ""}
            One game at random
          </span>
          <button
            type="button"
            className="btn btn--primary btn--lg"
            onClick={() => void roll()}
            disabled={loading || refreshing || playableCount === 0 || rolling}
          >
            {rolling ? <Spinner size={13} /> : null}
            {rolling ? "Picking…" : "Pick a random game"}
          </button>
        </div>
      </div>
    </div>
  );
}
