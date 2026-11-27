# Extending Kaido

Kaido is meant to be forked. This guide shows three ways to change it, from small to
large: add a widget to the side screen, add or change a key, or ignore Kaido's app and
drive the deck from your own program. Paths are relative to the repository root.

## How it fits together

- `crates/kaido-deck` talks to the deck over USB (HID). It knows nothing about sessions.
  The app imports it with `use kaido_deck as deck;` in `src-tauri/src/lib.rs`.
- `src-tauri/src/board.rs` decides what each of the 18 slots shows (`SlotView`) and what a
  press does (`Action`). It is plain Rust with unit tests, no UI.
- `ui/render.js` and `ui/deck/strip.js` draw those slot views as pictures (canvas, 85×85
  pixels per key). The webview sends the finished JPEGs back to Rust (`deck_frame` in
  `lib.rs`), which sends them to the deck.
- Slots are numbered row by row over 6 columns (`row * 6 + column`). Column 5, so slots
  5, 11 and 17, is the side screen. See `docs/deck-protocol.md` for the native numbering.

## Recipe 1: a widget on the side screen

A widget draws the three squares of the side screen. The nine built-in ones are in
`ui/deck/strip.js`, each registered with

```js
add(id, group, name, text, draw)   // draw(ctx, r, t, D)
```

`r` is the square (0 top, 1 middle, 2 bottom), `t` the frame number, `D` the data
(`D.counts.busy|waiting|done`, `D.limits[r]`, `D.sessions`, `D.now_ms`). `ctx` is a canvas
context of 85×85 pixels. Helpers such as `sky`, `text` and `GREY` are defined at the top
of the same file.

1. Add a widget just above `function draw(` in `ui/deck/strip.js`. This one shows the
   number of busy sessions in the middle square:

   ```js
   add('z1', 'Just for fun', 'Busy counter',
     'One number: how many sessions are busy right now.',
     (ctx, r, t, D) => {
       sky(ctx, null);
       if (r !== 1) return; // only the middle square draws; the others stay black
       text(ctx, String(D.counts.busy), 42.5, 52, '#93b2ff', 36);
       text(ctx, 'busy', 42.5, 70, GREY, 12, 600);
     });
   ```

2. Look at it without a deck. Open this in a browser (no server needed) and the demo
   sessions animate; the widget shows in the right-hand column:

   ```
   ui/index.html?page=strip&w=z1
   ```

   Add `&tick=3` for one still frame, which is handy for screenshots.
3. Let the app accept the id. The settings are sanitised in Rust, and ids that are not
   known are dropped: add `"z1"` to `WIDGET_IDS` in `src-tauri/src/settings.rs` (and bump
   the array length). `WIDGET_IDS` is also the default for a new install, so the widget is
   on from the start. `ui/app/data.js` only holds the demo data of the browser page.
4. Turn it on in the app under Settings › Deck (the side display). The list is built from
   `KaidoStrip.WIDGETS`, so your widget appears there by itself. Selected widgets take
   turns every few minutes.

## Recipe 2: a key

The overview uses all 15 keys: 12 sessions (`SESSION_SLOTS` in `board.rs`) and three
controls (new, quiet, and the "waiting" key). So a new key either takes over one of those
or lives on a page, such as the detail page of a session. The constants at the top of
`board.rs` (`KEY_BACK`, `KEY_OPEN`, `KEY_QUIET`, ...) say which slot does what.

The path of a press:

1. The deck reports a native key; `kaido-deck` turns it into a slot and calls the callback
   with `DeckEvent::Press(slot)`.
2. `lib.rs` passes it to `press_slot`, which calls `Board::press(slot, now_ms)` in
   `board.rs`. That changes the board and returns an `Action` (`Focus`, `Decide`,
   `Launch`, `None`).
3. `press_slot` carries the action out (focus a window, answer a question, start a
   session).

The path of a picture: `Board::view` fills `slots` with `SlotView` values. A control key
looks like this (simplified; in `board.rs` it sits in a `match`):

```rust
slots[KEY_QUIET as usize] = SlotView::Control { icon: "quiet".into(), label: "quiet".into(), sub: "sound on".into(), active: false };
```

`ui/render.js` (`drawSlot`) turns that into pixels. A control uses an icon from the
`ICON` table (a small bitmap as strings of `0` and `1`) and a colour from
`CONTROL_COLOR`. To add a key:

1. Pick the slot and give it a `KEY_...` constant in `board.rs`.
2. In `base_view` set `slots[KEY_...]` to a `SlotView::Control` with a new `icon` name.
3. Add that icon to `ICON` in `ui/render.js` (and a colour in `CONTROL_COLOR` if you want
   one). For a completely different look, add a new `SlotView` variant and a branch in
   `drawSlot`.
4. In `Board::press`, handle the slot. If it must do something outside the board, add an
   `Action` variant and handle it in `press_slot` in `lib.rs`.
5. Add a test next to the existing ones in `board.rs` (see `pressing_a_session_opens_its_page`
   for the shape: build a `Board`, call `press`, look at `view`).

## Recipe 3: your own deck software

The driver is a separate crate, `crates/kaido-deck`, with no dependency on the rest of
Kaido. Use it as a path or git dependency and skip the app entirely. Start with:

- `crates/kaido-deck/README.md`: what it offers and how to call it.
- `crates/kaido-deck/examples/hello.rs`: the smallest program that shows a picture.
- `docs/deck-protocol.md`: the raw USB/HID protocol of the Mirabox HSV293S (command
  header, sending an image, slot numbers, key presses, pitfalls), for another language or
  another deck of the same family.

The core API is `deck::device::spawn(on_event)`, which returns a sender for `DeckCommand`
(`Frame`, `Brightness`, `BootLogo`, `Shutdown`) and calls you back with `DeckEvent`
(`Connected`, `Disconnected`, `Press(slot)`). Frames are JPEGs, one per slot.

## Claude's usage limits (optional)

Kaido shows Claude's five-hour and weekly limits when `~/.claude/usage-limits.json` exists.
Kaido only reads it; a statusline script writes it. The format (read
`src-tauri/src/sessions/limits.rs`):

```json
{"rate_limits": {"five_hour": {"used_percentage": 23.6, "resets_at": 1790000000},
                 "seven_day": {"used_percentage": 14, "resets_at": 1790400000}}}
```

`resets_at` is in seconds since the epoch; a window past its reset is ignored. Claude Code
passes `rate_limits` to statusline scripts on stdin, so a script can write that part on
to the file (untested sketch, needs `jq`):

```sh
#!/bin/sh
input=$(cat)
echo "$input" | jq '{rate_limits}' > ~/.claude/usage-limits.json
echo "my status line"
```

## Building and testing

```
npm install
npm test        # Rust tests of the crate and the app, and the node tests of the UI
npm run dev     # run the app (on macOS: npm run dev:mac)
npm run build   # a release build
```

`npm test` runs `cargo test` for `crates/kaido-deck` and `src-tauri`, then the node tests.
Run the cargo builds with `nice -n 19` if your machine is slow; they are heavy.

## Keeping up with upstream

Fork on GitHub, then add the original as a second remote and pull from it:

```
git remote add upstream https://github.com/t1mvdploeg/kaido.git
git pull upstream main
```

Keep your changes small and in the places named above (an `add(...)` block, a constant, a
`match` arm) and merges stay simple. Conflicts are most likely in `strip.js` (the widget
list) and `settings.rs` (`WIDGET_IDS`).
