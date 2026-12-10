# Razer Huntsman V2 Analog

USB ID `1532:0266`. Driver: `crates/openactuation-devices/src/razer/huntsman_v2_analog.rs`.

## Protocol

**Mode command.** A 90-byte feature report (report ID 0) sent to interface 3:

| Byte | Value |
| --- | --- |
| 1 | `0x0D` (transaction id) |
| 5 | `0x02` (argument length) |
| 6 | `0x00` (command class) |
| 7 | `0x04` (command id) |
| 8 | mode |
| 88 | XOR of bytes 2 to 87 |

All other bytes are 0. Mode `0x03` makes the keyboard report key depth and stop typing. Mode `0x00`
returns it to normal. The keyboard is in normal mode after it's plugged in.

**Depth reports.** Input report `0x07` from the vendor collection on interface 1 (usage page `0x01`,
usage `0x00`), sent only in mode `0x03`:

```
07 key depth key depth ... (zero padded)
```

- Each report lists every key that is down. A key missing from a report is up.
- `key` is the AT-101 key number (`` ` `` = 1, Tab = 16, A = 31, Space = 61, Esc = 110, F1 = 112). The
  full mapping is in the driver.
- `depth` is 0 to 255, where 255 is the sensor's limit.
- About 700 reports per second while keys are moving.

On Windows, interface 1 appears as several HID devices, one per collection. Only one of them sends
report `0x07`. On Linux and macOS each interface is one device that carries all its collections.

Tested on Windows 11 and on Ubuntu 24.04 (hidraw, typing through uinput).

## How it was found

1. With a lowered actuation set in Synapse, force-closing Synapse undid it. So actuation is handled by
   Synapse on the computer, not stored in the keyboard.
2. Synapse's `mapping_engine.dll` contains names like `defaultMakeActuation` and
   `analogKeyboardReportID`, which suggests Synapse reads key depth and types the keys itself.
3. Reading the HID collections with hidapi while Synapse was running showed report `0x07` on interface 1.
   It stopped when Synapse closed.
4. A USB capture of Synapse quitting (USBPcap, filter `usbhid.setup.bRequest == 0x09`) showed one
   command besides lighting updates: class `0x00`, id `0x04`, argument `0x00`. This is Razer's device
   mode command (documented by OpenRazer), where `0x03` is driver mode. Sending `0x03` started the
   depth reports and stopped the keyboard typing.
5. Pressing every key once in order and recording the codes gave the AT-101 numbering.

## Notes

- On Windows, a HID read with a timeout waits about 15 ms when there is no data. Reading several
  collections in turn falls behind the report rate, so the driver finds the collection that sends `0x07`
  and only reads that one.
- The keyboard can drop back to normal mode after sleep or a replug, so the app re-sends mode `0x03`
  every 10 seconds while no key is held.
