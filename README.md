# Steam Random Picker

You don't know what games to play with your friends? That's the reason this app exists.

Pick a few friends, let it look through everyone's Steam libraries, and get one game the whole group can actually play. No spreadsheet, no scrolling through the store for an hour.

## What it does

The app compares your library with the libraries of the friends you select. A game only ends up in the pool if everyone can access it.

It also checks the multiplayer data Steam provides. By default the picker only includes games with a shared multiplayer mode; turn off **Multiplayer only** if singleplayer games should be in the pool too.

Games with unknown mode data are skipped either way, and the same goes for family-shared games when there aren't enough copies for the family members in your group.

Once you have a list, hit **Pick a random game**. If you don't want a specific game in the pool, mark it with the red X. You can clear those exclusions later, and **Roll again** gives you another pick without repeating the last game when there are alternatives.

## Steam Family

Steam doesn't offer a public API for Steam Families. To include family-shared games, the app opens a Steam window and reads the family library with your Steam login in that window. You can start the import from Settings; after the first one it refreshes on startup.

A family-shared game is only offered when the family has enough copies for the selected family members to play at the same time. Friends outside the family still need their own copy.

## Download

Grab the installer from the [latest release](https://github.com/WildschweinF72/steam-random-picker/releases/latest). Run it and start the app; there is no dev setup.

On first launch, paste your Steam web API key and sign in through Steam OpenID.

## What you need

- 64-bit Windows 10 or 11
- A Steam account with a public profile and public game details
- A Steam web API key. The app links you to Steam's key page during setup, so you don't have to hunt it down.

The installer isn't code-signed yet, so Windows SmartScreen may warn you. That's expected.

## Running from source

Only needed if you want to build it yourself. Install Node.js 20.19 or newer and Rust 1.77 or newer. On Windows, Tauri also needs the Microsoft C++ Build Tools and WebView2; see [Tauri's prerequisites](https://v2.tauri.app/start/prerequisites/).

```bash
npm install
npm run tauri dev
```

To build the Windows installer:

```bash
npm run tauri build
```

The installer ends up in `src-tauri/target/release/bundle/nsis/`.

## A few notes

Your API key is stored in the Windows Credential Manager. The session file only stores your SteamID and when it was saved, and the app has no backend of its own. It talks to Steam directly.

Private libraries outside your Steam Family can't be compared. Steam also doesn't expose every multiplayer mode, so unknown games are skipped.

The current build targets 64-bit Windows.

Made by [WildschweinF](https://github.com/WildschweinF72).

## License

MIT. See [LICENSE](LICENSE).
