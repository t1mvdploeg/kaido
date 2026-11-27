# Mirabox HSV293S: USB/HID protocol

This describes what Kaido sends to and reads from the deck. It is written from the
code (`crates/kaido-deck/src/protocol.rs`, `device.rs`, `frames.rs`) and its tests, and
was checked against one device only. Treat anything not listed here as unknown.

## Device

| Item | Value |
| --- | --- |
| USB vendor / product id | `5548:6670` (`0x5548`, `0x6670`) |
| HID usage page | `0xFFA0` (select the interface with this usage page) |
| Report size | 513 bytes: byte 0 is the report id, always `0x00`, then 512 bytes of data |
| Keys | 15 LCD keys, 3 rows of 5 |
| Side screen | 3 more squares (logical slots 5, 11, 17) |

Every report you write is exactly 513 bytes, zero-padded.

## Command header

A command report is:

```
00 | 43 52 54 00 00 | tag (ASCII) | extra bytes | zero padding up to 513 bytes
```

`43 52 54` is `CRT`, followed by `00 00`. The tag is an ASCII word. Kaido uses these:

| Tag | Extra bytes | Meaning |
| --- | --- | --- |
| `DIS` | none | sent first when a session starts |
| `LIG` | `00 00 <percent>` | brightness, percent clamped to 100 |
| `CLE` | `00 00 00 FF` | clear all keys |
| `BAT` | 4-byte length, 1-byte native index | announce one image, see below |
| `STP` | none | sent after a batch of images, to show them |
| `CONNECT` | none | keep-alive, Kaido sends it every 10 seconds |

Session start in Kaido: `DIS`, then `LIG` with the saved level, then `CLE`.
On shutdown it sends `CLE` again so the keys go blank.

## Sending an image

1. A `BAT` command report. Extra bytes: the JPEG length as 4 bytes big-endian
   (for example 600 bytes is `00 00 02 58`), then the native index (1 to 18).
2. The JPEG itself, in chunks of 512 bytes. Each chunk is one 513-byte report:
   byte 0 is `0x00`, bytes 1 and up are the data, the last chunk is zero-padded.
3. One `STP` command after the images you want to show.

Key images are 85 x 85 pixels (see `S = 85` in `ui/render.js`). The three squares
of the side screen use the same size and together form one standing strip.

## Slot numbers

Kaido uses logical slots 0 to 17, numbered row by row over 6 columns: slot
`row * 6 + column`, where column 5 is the side screen. The deck uses its own
native index 1 to 18. Both directions use this table (`TABLE` in `protocol.rs`);
`table[native - 1]` is the logical slot:

| Native | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 | 16 | 17 | 18 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Logical | 4 | 10 | 16 | 3 | 9 | 15 | 2 | 8 | 14 | 1 | 7 | 13 | 0 | 6 | 12 | 5 | 11 | 17 |

So the 15 keys are logical slots 0 to 4 (top row), 6 to 10 (middle) and 12 to 16
(bottom). Logical slots 5, 11 and 17 are the three squares of the side screen, native
16, 17 and 18. The native order runs down each column, starting from the right (column 4 first, then 3 down to 0); the three side-screen squares come last, as native 16 to 18.

## Key presses

The deck sends an input report when a key is pressed. After dropping an optional
leading `00` (the report id) the layout is:

```
41 43 4B 00 00 4F 4B 00 00 <code> ...
```

That is `ACK`, `00 00`, `OK`, `00 00`, then the code at offset 9. The code is the
native index (1 to 18); look it up in the table above to get the logical slot.
Reports that are shorter than 10 bytes, do not start with `ACK`, or do not have `OK`
at offset 5 are ignored.

Whether the report id is present depends on the platform: the raw report has it,
hidapi on Windows strips it. Accept both shapes, as `parse_press` does.

## Pitfalls

- **Do not send too many images at once.** The deck reports no key presses while it
  takes in pictures. Thirteen keys in one round (about 400 ms) made it deaf. Kaido
  sends at most 6 images per 333 ms and spreads the rest over the next windows,
  taking turns so every changed key gets updated.
- Only send images that changed; Kaido keeps the last shown image per slot.
- **No boot logo.** The command for it is unknown for this device, so Kaido does not
  send one. A wrong guess might write to flash, so do not try.

## Untested sketch

A rough Python outline with the `hid` binding of hidapi. It has not been run
against a deck; use it only as a starting point.

```python
# untested sketch
import hid
d = hid.device()
d.open(0x5548, 0x6670)  # may pick the wrong interface: check usage page 0xFFA0
def cmd(tag, extra=b""):
    return (b"\x00\x43\x52\x54\x00\x00" + tag + extra).ljust(513, b"\x00")
d.write(cmd(b"DIS")); d.write(cmd(b"LIG", bytes([0, 0, 100]))); d.write(cmd(b"CLE", bytes([0, 0, 0, 0xFF])))
jpeg = open("key.jpg", "rb").read()          # 85 x 85 JPEG
d.write(cmd(b"BAT", len(jpeg).to_bytes(4, "big") + bytes([1])))  # native index 1
for i in range(0, len(jpeg), 512):
    d.write(b"\x00" + jpeg[i:i + 512].ljust(512, b"\x00"))
d.write(cmd(b"STP"))
while True:                                  # print native key codes
    r = bytes(d.read(513, 100))
    r = r[1:] if r[:1] == b"\x00" else r
    if r[:3] == b"ACK" and r[5:7] == b"OK":
        print("native key", r[9])
```
