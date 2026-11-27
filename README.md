<p align="center">
  <img src="docs/readme/logo.png" alt="Kaido logo" width="96">
</p>

<h1 align="center">Kaido</h1>

<p align="center">
  <b>All your Claude Code and Codex sessions as pixel characters on an LCD deck: see at a glance which ones are busy, done or waiting for you.</b>
</p>

<p align="center">
  <a href="https://github.com/t1mvdploeg/kaido/actions/workflows/ci.yml"><img src="https://github.com/t1mvdploeg/kaido/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="MIT license"></a>
</p>

<p align="center">
  <img src="docs/readme/hero.gif" alt="Kaido on the deck: one character per session, in front of a sun that shows the status" width="100%">
</p>

Kaido turns a Mirabox HSV293S (a Stream Deck clone with 15 LCD keys) into a status board for your AI coding sessions. Each session gets a key with its own character in front of a half sun. The colour of the sun is the status: **blue** busy, **orange** waiting for you, **green** done. Press the key to see the details or to bring the right terminal window to the front. When a session asks for permission, you approve or deny it from the deck.

The same sessions are on your screen too: a tray or menu bar icon with a flyout, a main window, and Sidekicks that walk along your taskbar.

<p align="center">
  <img src="docs/readme/main-window.png" alt="Main window with the groups Needs attention, Busy and Done, the pending question with Approve and Deny, and the limits" width="100%">
</p>

## Install

1. Download the installer from [Releases](https://github.com/t1mvdploeg/kaido/releases): NSIS for Windows, `.dmg` for macOS.
2. **Mac:** the app is not notarised. Try to open it, then go to System Settings › Privacy & Security › "Open Anyway". macOS then asks for Accessibility and Automation permissions; Kaido needs them to find the right window. macOS may ask again after an update: turn them back on.
3. **Approving from the deck:** open Kaido; the setup checklist shows the hook and copies the block that belongs in `~/.claude/settings.json` (and for Codex in `~/.codex/hooks.json`). Prefer a script? That needs a clone of the repo and Node: `node scripts/kaido-hook.mjs install` (also `status` and `uninstall`; a backup is saved next to each file, `*.kaido-bak`).
4. **VS Code:** this needs a clone of the repo and Node: go to `vscode-extension/`, run `npm run package`, then `code --install-extension kaido-vscode.vsix`.

Shortcut: `Ctrl+Alt+K` (Windows) or `⌃⌥K` (Mac) brings the session that has been waiting longest to the front.

## Build from source

You need Node.js and Rust; on Windows also the MSVC build tools.

```sh
npm install
npm run dev        # Windows
npm run dev:mac    # Mac, after running scripts/mac-signing.sh once
npm run build      # installer in src-tauri/target/release/bundle/
npm test
```

On the Mac, `scripts/mac-signing.sh` creates a local certificate once, so macOS remembers your permissions after each build. Without a deck, the interface also runs on its own in a browser with sample data: open `ui/index.html?demo=waiting` (also `quiet`, `many`, `empty`, `together`).

## What it does

- **On the deck:** one key per interactive session, with model, effort, context, usage and time. Approve, deny, jump to the window, start a new session or silence Kaido for an hour. A side screen with limits and a clock, and screensavers.
- **On your computer:** a tray icon in the colour of the most urgent status, a flyout, the main window, a wardrobe where each project gets its own accessory and colour, night mode, and Sidekicks on the taskbar.

<table>
  <tr>
    <td width="62%" valign="top"><img src="docs/readme/deck-session.png" alt="Session page on the deck with model, effort, context, usage and time, plus approve and deny"></td>
    <td width="38%" valign="top"><img src="docs/readme/flyout.png" alt="Flyout with the pending question at the top, the other sessions and the limits"></td>
  </tr>
  <tr>
    <td valign="top"><img src="docs/readme/wardrobe.png" alt="Wardrobe settings: accessory and colour per project"></td>
    <td valign="top"><img src="docs/readme/sidekicks.png" alt="Sidekicks on the taskbar, one with a question in a speech bubble"></td>
  </tr>
</table>

<p align="center">
  <img src="docs/readme/transition.gif" alt="From busy to done: the blue sun sets, the character jumps with confetti and a green sun rises" width="100%">
</p>

## How it works

- **Sessions** come from `~/.claude/sessions/` and the transcripts in there, and for Codex from the files under `~/.codex`. Claude's limits are optional: they come from `~/.claude/usage-limits.json`, which a statusline script writes (see `docs/extending.md`). Apart from the optional summary by Claude Haiku (with an API key), nothing leaves your computer.
- **Drawing:** the webview draws each key as an image and Rust sends it to the deck over HID, with its own small driver.
- **Approving:** a `PermissionRequest` hook in Claude Code and Codex sends the request to Kaido on `127.0.0.1:5182`. Kaido waits up to 30 seconds for a press. If there is no answer, or Kaido is not running, the normal prompt simply appears in the session.

## What it does not do

- Other decks: only the Mirabox HSV293S (USB `5548:6670`) is recognised.
- The deck has not been tested on macOS yet; the app itself does run there.
- Kaido never takes over your screen on its own: only a press or click brings a window to the front.

## For developers

- [`docs/extending.md`](docs/extending.md): extend it with a widget, a key or your own software for the deck.
- [`docs/deck-protocol.md`](docs/deck-protocol.md): the protocol of the HSV293S.
- [`crates/kaido-deck`](crates/kaido-deck/README.md): the deck driver as a standalone crate.

License: [MIT](LICENSE).

<sub>Clawd is an Anthropic character and the Codex robot is OpenAI's; they belong to those companies. Kaido is not affiliated with either.</sub>
