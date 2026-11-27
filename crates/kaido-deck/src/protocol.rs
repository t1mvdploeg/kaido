//! Wire protocol of the Mirabox HSV293S (pure functions, no I/O).

/// Size of one HID report: the report id (always 0) plus 512 bytes of data.
pub const REPORT_LEN: usize = 513;
/// Logical slots: 15 keys plus 3 side-display squares.
pub const SLOT_COUNT: usize = 18;

/// `table[native - 1]` is the logical slot.
const TABLE: [u8; SLOT_COUNT] = [4, 10, 16, 3, 9, 15, 2, 8, 14, 1, 7, 13, 0, 6, 12, 5, 11, 17];

/// A command report: header `CRT`, then the ASCII `tag` and `extra` bytes, zero-padded.
pub fn command(tag: &str, extra: &[u8]) -> [u8; REPORT_LEN] {
    let mut p = [0u8; REPORT_LEN];
    p[1..6].copy_from_slice(&[0x43, 0x52, 0x54, 0, 0]);
    let body: Vec<u8> = tag.bytes().chain(extra.iter().copied()).collect();
    p[6..6 + body.len()].copy_from_slice(&body);
    p
}

/// Logical slot -> native index (1..=18).
pub fn native_index(slot: u8) -> Option<u8> {
    TABLE.iter().position(|s| *s == slot).map(|i| i as u8 + 1)
}

/// Code from an input report -> logical slot.
pub fn slot_from_code(code: u8) -> Option<u8> {
    TABLE.get((code as usize).checked_sub(1)?).copied()
}

/// `None` for a slot >= 18 or an empty jpeg.
pub fn image_packets(slot: u8, jpeg: &[u8]) -> Option<Vec<[u8; REPORT_LEN]>> {
    let native = native_index(slot)?;
    if jpeg.is_empty() {
        return None;
    }
    let mut extra = (jpeg.len() as u32).to_be_bytes().to_vec();
    extra.push(native);
    let mut out = vec![command("BAT", &extra)];
    for chunk in jpeg.chunks(512) {
        let mut p = [0u8; REPORT_LEN];
        p[1..1 + chunk.len()].copy_from_slice(chunk);
        out.push(p);
    }
    Some(out)
}

/// Brightness report; `percent` is clamped to 100.
pub fn brightness(percent: u8) -> [u8; REPORT_LEN] {
    command("LIG", &[0, 0, percent.min(100)])
}

/// Boot logo upload. Always `None`: the command is not in mirajazz (no `set_logo_image`) and not verified for
/// this device (5548:6670), and a guess would write to flash. See docs/deck-protocol.md.
pub fn logo_packets(_data: &[u8]) -> Option<Vec<[u8; REPORT_LEN]>> {
    None
}

/// Logical slot of a key press. hidapi on Windows strips the report id (a leading 0), so accept both shapes.
pub fn parse_press(report: &[u8]) -> Option<u8> {
    let r = if report.first() == Some(&0) { &report[1..] } else { report };
    if r.len() < 10 || &r[..3] != b"ACK" || &r[5..7] != b"OK" {
        return None;
    }
    slot_from_code(r[9])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn command_layout() {
        let p = command("LIG", &[0, 0, 100]);
        assert_eq!(p.len(), 513);
        assert_eq!(&p[..12], &[0, 0x43, 0x52, 0x54, 0, 0, 0x4C, 0x49, 0x47, 0, 0, 100]);
        assert!(p[12..].iter().all(|b| *b == 0));
    }
    #[test] fn index_table() {
        assert_eq!(native_index(4), Some(1));
        assert_eq!(native_index(0), Some(13));
        assert_eq!(native_index(17), Some(18));
        assert_eq!(native_index(18), None);
        assert_eq!(slot_from_code(1), Some(4));
        assert_eq!(slot_from_code(13), Some(0));
        assert_eq!(slot_from_code(0), None);
        assert_eq!(slot_from_code(19), None);
    }
    #[test] fn image_is_chunked() {
        let p = image_packets(4, &[0xAA; 600]).unwrap();
        assert_eq!(p.len(), 3);
        assert_eq!(&p[0][..14], &[0, 0x43, 0x52, 0x54, 0, 0, 0x42, 0x41, 0x54, 0, 0, 0x02, 0x58, 1]);
        assert_eq!(p[1][0], 0); assert!(p[1][1..].iter().all(|b| *b == 0xAA));
        assert_eq!(p[2][0], 0); assert!(p[2][1..89].iter().all(|b| *b == 0xAA));
        assert!(p[2][89..].iter().all(|b| *b == 0));
        assert!(image_packets(18, &[1]).is_none());
        assert!(image_packets(0, &[]).is_none());
    }
    #[test] fn brightness_packet() {
        assert_eq!(&brightness(40)[6..12], &[b'L', b'I', b'G', 0, 0, 40]);
        assert_eq!(brightness(250)[11], 100);
    }
    #[test] fn logo_packets_refuse_without_a_verified_command() {
        assert!(logo_packets(&[]).is_none());
        assert!(logo_packets(&[0u8; 1500]).is_none());
    }
    #[test] fn press_with_and_without_report_id() {
        // hidapi strips the leading 00 (report id) on Windows; the raw report has it
        let raw = [0, 0x41, 0x43, 0x4B, 0, 0, 0x4F, 0x4B, 0, 0, 13, 0, 0];
        assert_eq!(parse_press(&raw), Some(0));
        assert_eq!(parse_press(&raw[1..]), Some(0));
        assert_eq!(parse_press(&[0, 0x41, 0x43, 0x4B, 0, 0, 0x4F, 0x4B, 0, 0, 0]), None);
        // right length and ACK, but not an OK report
        assert_eq!(parse_press(&[0x41, 0x43, 0x4B, 0, 0, 0x58, 0x58, 0, 0, 13]), None);
        assert_eq!(parse_press(&[1, 2, 3]), None);
        assert_eq!(parse_press(&[]), None);
    }
}
