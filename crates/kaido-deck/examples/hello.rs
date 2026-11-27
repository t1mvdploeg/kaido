//! Prints key presses and fills every key with one test image. Stop with Ctrl+C.
use kaido_deck::device::{spawn, DeckCommand, DeckEvent};
use std::sync::mpsc;

fn main() {
    let (events, connected) = mpsc::channel();
    let deck = spawn(move |e| {
        match e {
            DeckEvent::Press(n) => println!("Press({n})"),
            DeckEvent::Connected => println!("Connected"),
            DeckEvent::Disconnected => println!("Disconnected"),
        }
        let _ = events.send(e);
    });
    let jpeg = include_bytes!("../tests/fixtures/key.jpg").to_vec();
    // The driver re-sends its stored frames after a reconnect, so frames only need to go out once;
    // the Connected event is the moment the deck is ready for the first batch.
    for e in connected {
        if e == DeckEvent::Connected {
            let _ = deck.send(DeckCommand::Frame((0..18).map(|s| (s, jpeg.clone())).collect()));
            let _ = deck.send(DeckCommand::Brightness(60));
        }
    }
}
