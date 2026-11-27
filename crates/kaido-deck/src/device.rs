//! Device thread: owns the HID handle, sends changed images, reports key presses.
use crate::frames::Frames;
use crate::protocol::{brightness, command, image_packets, logo_packets, parse_press, REPORT_LEN};
use hidapi::{HidApi, HidDevice};
use std::ops::ControlFlow;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::time::{Duration, Instant};

/// The deck reports no presses while it takes in pictures (11 nov: 13 keys a round, ~400 ms, made it deaf).
/// So at most this many keys per window; what is left waits for the next window, in turn.
const KEYS_PER_WINDOW: usize = 6;
const WINDOW: Duration = Duration::from_millis(333);

const VID: u16 = 0x5548;
const PID: u16 = 0x6670;
const USAGE_PAGE: u16 = 0xFFA0;

/// Frame: (logical slot, jpeg); Brightness: percent; BootLogo: answered true when written; Shutdown: answered once the keys are blank.
pub enum DeckCommand { Frame(Vec<(u8, Vec<u8>)>), Brightness(u8), BootLogo(Vec<u8>, Sender<bool>), Shutdown(Sender<()>) }

/// What the device thread reports: the deck appeared, went away, or a key (logical slot) was pressed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DeckEvent { Connected, Disconnected, Press(u8) }

/// Start the device thread and return the channel to command it. `on_event` is called on that thread.
/// The thread ends on `Shutdown` or when the returned sender is dropped.
pub fn spawn(on_event: impl Fn(DeckEvent) + Send + 'static) -> Sender<DeckCommand> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || run(rx, on_event));
    tx
}

fn open(api: &mut HidApi) -> Option<HidDevice> {
    api.refresh_devices().ok()?;
    let path = api
        .device_list()
        .find(|d| d.vendor_id() == VID && d.product_id() == PID && d.usage_page() == USAGE_PAGE)?
        .path()
        .to_owned();
    api.open_path(&path).ok()
}

fn send(dev: &HidDevice, packet: &[u8; REPORT_LEN]) -> Result<(), ()> {
    match dev.write(packet) {
        Ok(_) => Ok(()),
        Err(_) => Err(()),
    }
}

fn clear(dev: &HidDevice) {
    let _ = send(dev, &command("CLE", &[0, 0, 0, 0xFF]));
}

/// Take all waiting commands into `frames`. `Break` on Shutdown (with its acknowledgement) or a dropped sender.
fn drain(rx: &Receiver<DeckCommand>, frames: &mut Frames, level: &mut u8, dev: &HidDevice) -> ControlFlow<Option<Sender<()>>> {
    loop {
        match rx.try_recv() {
            Ok(DeckCommand::Frame(list)) => {
                for (slot, jpeg) in list { frames.set(slot as usize, jpeg); }
            }
            Ok(DeckCommand::Brightness(p)) => { *level = p; let _ = send(dev, &brightness(p)); }
            Ok(DeckCommand::BootLogo(data, answer)) => {
                let ok = logo_packets(&data).is_some_and(|ps| ps.iter().all(|p| send(dev, p).is_ok()));
                let _ = answer.send(ok);
            }
            Ok(DeckCommand::Shutdown(ack)) => return ControlFlow::Break(Some(ack)),
            Err(TryRecvError::Disconnected) => return ControlFlow::Break(None),
            Err(TryRecvError::Empty) => return ControlFlow::Continue(()),
        }
    }
}

/// One connected session. `Ok(true)` means shut down cleanly, `Err` means a read/write error.
fn session(dev: &HidDevice, rx: &Receiver<DeckCommand>, frames: &mut Frames, level: &mut u8, on_event: &dyn Fn(DeckEvent)) -> Result<bool, ()> {
    send(dev, &command("DIS", &[]))?;
    send(dev, &brightness(*level))?;
    send(dev, &command("CLE", &[0, 0, 0, 0xFF]))?;
    frames.forget_shown();
    on_event(DeckEvent::Connected);
    let mut last_keepalive = Instant::now();
    let (mut window, mut written, mut turn) = (Instant::now(), 0usize, 0usize);
    let mut buf = [0u8; REPORT_LEN];
    loop {
        if let ControlFlow::Break(ack) = drain(rx, frames, level, dev) {
            clear(dev);
            if let Some(ack) = ack { let _ = ack.send(()); }
            return Ok(true);
        }
        let mut wrote = false;
        if window.elapsed() >= WINDOW { window = Instant::now(); written = 0; }
        for slot in frames.next(turn, KEYS_PER_WINDOW - written) {
            let Some(jpeg) = frames.desired(slot) else { continue };
            if let Some(packets) = image_packets(slot as u8, jpeg) {
                for p in &packets { send(dev, p)?; }
                wrote = true;
                written += 1;
            }
            frames.mark_shown(slot);
            turn = slot + 1;
        }
        if wrote { send(dev, &command("STP", &[]))?; }
        if last_keepalive.elapsed() >= Duration::from_secs(10) {
            send(dev, &command("CONNECT", &[]))?;
            last_keepalive = Instant::now();
        }
        let n = dev.read_timeout(&mut buf, 15).map_err(|_| ())?;
        if let Some(slot) = parse_press(&buf[..n]) { on_event(DeckEvent::Press(slot)); }
    }
}

fn run(rx: Receiver<DeckCommand>, on_event: impl Fn(DeckEvent)) {
    let Ok(mut api) = HidApi::new() else { return };
    let mut frames = Frames::new();
    let mut level = 100u8;
    loop {
        if let Some(dev) = open(&mut api) {
            match session(&dev, &rx, &mut frames, &mut level, &on_event) {
                Ok(_) => return,
                Err(()) => on_event(DeckEvent::Disconnected),
            }
            drop(dev);
        }
        // Wait until 2 s after this attempt (frames arriving meanwhile must not shorten it), collecting commands.
        let until = Instant::now() + Duration::from_secs(2);
        while let Some(left) = until.checked_duration_since(Instant::now()) {
            match rx.recv_timeout(left) {
                Ok(DeckCommand::Frame(list)) => {
                    for (slot, jpeg) in list { frames.set(slot as usize, jpeg); }
                }
                Ok(DeckCommand::Brightness(p)) => level = p,
                Ok(DeckCommand::BootLogo(_, answer)) => { let _ = answer.send(false); }
                Ok(DeckCommand::Shutdown(ack)) => { let _ = ack.send(()); return }
                Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => break,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] #[ignore = "needs the deck on USB"]
    fn deck_smoke() {
        let (tx, rx) = std::sync::mpsc::channel();
        let deck = spawn(move |e| { let _ = tx.send(e); });
        assert_eq!(rx.recv_timeout(std::time::Duration::from_secs(5)), Ok(DeckEvent::Connected));
        let jpeg = include_bytes!("../tests/fixtures/key.jpg").to_vec();
        deck.send(DeckCommand::Frame((0..18).map(|s| (s, jpeg.clone())).collect())).unwrap();
        std::thread::sleep(std::time::Duration::from_secs(3));
        let (ack_tx, ack_rx) = std::sync::mpsc::channel();
        deck.send(DeckCommand::Shutdown(ack_tx)).unwrap();
        assert!(ack_rx.recv_timeout(std::time::Duration::from_millis(1500)).is_ok());
        assert!(!rx.try_iter().any(|e| e == DeckEvent::Disconnected));
    }
}
