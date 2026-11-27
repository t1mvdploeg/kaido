# kaido-deck

Rust driver for the Mirabox HSV293S LCD deck: 15 LCD keys plus a 3-square side display, over USB HID
(`5548:6670`). It sends key images and brightness, and reports key presses. The only dependency is `hidapi`.

## Slot numbers

Slots are numbered `0..18`, row by row over 6 columns: slot `row * 6 + column`. Columns 0 to 4 are the keys,
column 5 is the side display. The deck itself uses a different native index; the driver translates both ways.
The full protocol and the mapping table are in [docs/deck-protocol.md](../../docs/deck-protocol.md).

## Use

```toml
[dependencies]
kaido-deck = { git = "https://github.com/t1mvdploeg/kaido" }
```

```rust
use kaido_deck::device::{spawn, DeckCommand, DeckEvent};

let deck = spawn(|event| match event {
    DeckEvent::Press(slot) => println!("pressed {slot}"),
    DeckEvent::Connected | DeckEvent::Disconnected => {}
});
deck.send(DeckCommand::Brightness(60)).unwrap();
// DeckCommand::Frame(vec![(slot, jpeg_bytes)]) sets key images (85 x 85 JPEG).
```

`spawn` starts a thread that opens the deck, reconnects every 2 seconds when it is gone, and keeps the latest
image per slot so it can redraw after a reconnect. Only changed images are sent. The callback runs on that thread.

A runnable example is in `examples/hello.rs`: `cargo run --example hello`. It prints key presses and fills every
slot with the same test image, so it does not show the numbering; the slot number of each press is printed instead.

## Limits

- At most 6 key images per 333 ms. The deck stops reporting presses while it takes in pictures, so more at once
  made it deaf; the rest waits for the next window.
- No boot logo: the command is not verified for this device, so the driver refuses it.
- Tested on Windows; not tested with the deck on macOS (it builds there).
- Checked against one device.

## License

MIT
