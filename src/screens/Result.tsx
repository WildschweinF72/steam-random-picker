import { useEffect, useState } from "react";
import { api, asError, type AppErrorLike } from "../api";
import type { Friend, GameDetail, PickedGame, PickFilters } from "../types";
import { accessInfo, accessShort, groupLabel, reviewLabel } from "../labels";
import {
  ErrorBox,
  ModeTags,
  Spinner,
  SteamImage,
  Tag,
  formatCount,
} from "../components/ui";

export function Result({
  pick,
  friends,
  filters,
  excludedAppids,
  onBack,
  onPicked,
}: {
  pick: PickedGame;
  friends: Friend[];
  filters: PickFilters;
  excludedAppids: number[];
  onBack: () => void;
  onPicked: (pick: PickedGame) => void;
}) {
  const game = pick.game;
  const label = groupLabel(friends);
  const [detail, setDetail] = useState<GameDetail | null>(null);
  const [detailError, setDetailError] = useState<AppErrorLike | null>(null);
  const [launchError, setLaunchError] = useState<AppErrorLike | null>(null);
  const [launching, setLaunching] = useState(false);
  const [rerolling, setRerolling] = useState(false);
  const info = accessInfo(game);

  useEffect(() => {
    let active = true;
    setDetail(null);
    setDetailError(null);
    setLaunchError(null);
    api
      .gameDetail(game.appid)
      .then((value) => {
        if (active) setDetail(value);
      })
      .catch((value) => {
        if (active) setDetailError(asError(value));
      });
    return () => {
      active = false;
    };
  }, [game.appid]);

  const hero = detail?.screenshots?.[0] ?? game.heroImage;
  const modes =
    game.multiplayer.labels.length > 0
      ? game.multiplayer.labels.join(", ")
      : game.multiplayer.shared === false
        ? "Single-player only"
        : "Unknown";

  async function launch() {
    setLaunching(true);
    setLaunchError(null);
    try {
      await api.launchGame(game.appid);
    } catch (value) {
      setLaunchError(asError(value));
    } finally {
      setLaunching(false);
    }
  }

  async function reroll() {
    if (rerolling) return;
    setRerolling(true);
    try {
      onPicked(
        await api.randomPick(
          friends.map((friend) => friend.steamid),
          filters,
          excludedAppids,
        ),
      );
    } catch (value) {
      const parsed = asError(value);
      if (parsed.code === "noComparison") {
        onBack();
      } else {
        setLaunchError(parsed);
      }
    } finally {
      setRerolling(false);
    }
  }

  return (
    <div className="screen">
      <div className="crumbs">
        <button type="button" className="linkbtn" onClick={onBack}>
          Back to list
        </button>
        <span>/</span>
        <span>{label}</span>
      </div>

      <div className="pagehead">
        <div>
          <h1>Pick result</h1>
          <p className="pagehead__sub">Drawn at random from {formatCount(pick.candidates)} games</p>
        </div>
        <div className="pagehead__actions">
          <button type="button" className="btn" onClick={() => void reroll()} disabled={rerolling}>
            {rerolling ? <Spinner size={12} /> : null}
            {rerolling ? "Picking…" : "Roll again"}
          </button>
        </div>
      </div>

      <section className="panel result">
        <div className="result__hero">
          <SteamImage src={hero} alt="" />
        </div>

        <div className="result__content">
          <div className="result__art">
            <SteamImage src={game.capsuleImage} alt={game.name}>
              <span>{game.name.slice(0, 2).toUpperCase()}</span>
            </SteamImage>
          </div>

          <div className="result__body">
            <h1>{detail?.name ?? game.name}</h1>
            <p className="result__sub">
              App ID {game.appid}
              {detail?.releaseDate ? ` · ${detail.releaseDate}` : ""}
              {detail?.metacritic ? ` · Metacritic ${detail.metacritic}` : ""}
            </p>

            <div className="taglist">
              <Tag tone={info.tone} title={info.detail}>
                {info.label}
              </Tag>
              <ModeTags multiplayer={game.multiplayer} max={3} />
            </div>

            <p className="result__desc">
              {detail?.shortDescription ??
                game.shortDescription ??
                "No store description available for this game."}
            </p>

            <p className="result__owned">
              You: {accessShort(game.myAccess)}
              {friends.map((friend) => {
                const access = game.friendAccesses.find(
                  (entry) => entry.steamid === friend.steamid,
                );
                return (
                  <span key={friend.steamid}>
                    {" · "}
                    {friend.personaName}: {access ? accessShort(access.access) : "unknown"}
                  </span>
                );
              })}
            </p>
            {(info.tone === "amber" || info.tone === "red") && (
              <p className="result__owned">{info.detail}</p>
            )}

            <div className="result__actions">
              <button type="button" className="btn btn--primary btn--lg" onClick={() => void launch()} disabled={launching}>
                {launching ? <Spinner size={12} /> : null}
                {launching ? "Opening Steam…" : "Launch in Steam"}
              </button>
              <button type="button" className="btn btn--lg" onClick={() => api.openShop(game.appid)}>
                Store page
              </button>
            </div>

            {launchError && (
              <div style={{ marginTop: 8 }}>
                <ErrorBox message={launchError.message} hint={launchError.hint} />
              </div>
            )}
            {detailError && (
              <p className="result__owned">
                Store details could not be loaded. Launching and the store link still work.
              </p>
            )}
          </div>
        </div>

        <div className="kv">
          <div className="kv__item">
            <span className="kv__key">Developer</span>
            <span className="kv__val">{detail?.developers.join(", ") || "—"}</span>
          </div>
          <div className="kv__item">
            <span className="kv__key">Publisher</span>
            <span className="kv__val">{detail?.publishers.join(", ") || "—"}</span>
          </div>
          <div className="kv__item">
            <span className="kv__key">Genres</span>
            <span className="kv__val">{detail?.genres.join(", ") || "—"}</span>
          </div>
          <div className="kv__item">
            <span className="kv__key">Modes</span>
            <span className="kv__val">{modes}</span>
          </div>
          <div className="kv__item">
            <span className="kv__key">Reviews</span>
            <span className="kv__val">{reviewLabel(game.reviewPercent, game.reviewCount)}</span>
          </div>
          <div className="kv__item">
            <span className="kv__key">
              {friends.length > 1 ? "Owned by everyone" : "Owned by both"}
            </span>
            <span className="kv__val">{game.allOwn ? "Yes" : "No"}</span>
          </div>
        </div>

        {detail && detail.screenshots.length > 1 && (
          <div className="shots">
            {detail.screenshots.slice(1, 4).map((shot) => (
              <SteamImage key={shot} src={shot} alt={`${game.name} screenshot`} />
            ))}
          </div>
        )}
      </section>
    </div>
  );
}
