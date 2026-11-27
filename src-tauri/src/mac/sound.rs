/// The system "Glass" sound; returns at once.
pub fn play() {
    // waited for on a thread, so no zombie is left behind
    std::thread::spawn(|| { let _ = std::process::Command::new("afplay").arg("/System/Library/Sounds/Glass.aiff").status(); });
}
