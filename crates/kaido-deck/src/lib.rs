//! Driver for the Mirabox HSV293S LCD deck (15 keys plus a side display) over HID.
//! `protocol` builds and parses the raw reports, `frames` keeps the per-key images,
//! and `device` runs the HID thread that sends frames and reports key presses.
//!
//! Slots are logical: 0..18, row by row over 6 columns (column 5 is the side display).
//! See `docs/deck-protocol.md` in the repository for the wire format.

pub mod protocol;
pub mod frames;
pub mod device;
