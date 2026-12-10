# Adding a keyboard

You need to know four things about the keyboard:

1. the command that makes it report key depth instead of typing,
2. the command that puts it back to normal,
3. which interface sends the depth reports, and their format,
4. the code it uses for each key.

If the vendor documents these, use that. Otherwise:

- Check that actuation is handled by the vendor's app: set a light actuation, force-close the app, and
  see whether it still applies.
- Run `openactuation probe <vid:pid>` (find the ids in Device Manager or System Information). It lists
  every HID interface and collection and prints raw reports while you press keys. Run it with the
  vendor's app open and closed.
- Capture the vendor app's USB traffic as it starts and quits (USBPcap or Wireshark,
  filter `usbhid.setup.bRequest == 0x09`) to find the commands.

[devices/razer-huntsman-v2-analog.md](devices/razer-huntsman-v2-analog.md) is a worked example. Keep a
second keyboard or a mouse nearby: while a keyboard is in depth mode, it doesn't type.

## Writing the driver

Copy `crates/openactuation-devices/src/razer/huntsman_v2_analog.rs`. A driver has:

- a `Driver` that lists its USB ids and opens the device. The ids also go into the Linux udev rules (`hid::paths` and `hid::open` help),
- a `Device` with `take_over`, `hand_back`, `read`, and `info`,
- a table from the keyboard's key codes to `KeyId`s (USB HID usages, in `openactuation_core::keys`),
- in `info`:
  - a layout: `ansi_full_size()`, `ansi_tkl()`, `ansi_60()`, or your own with `Layout::from_rows`,
  - `vendor_apps`: the vendor's software, so openactuation pauses while it runs (Windows process
    names, macOS path fragments, Linux names as in `/proc/<pid>/comm`),
  - `full_travel_mm`: the key travel at which the keyboard reports 255. Start with the switch's
    published total travel; if `monitor` shows a light press at a depth that looks too deep, lower it.

Requirements:

- `read` returns every key that is down, not only the ones that changed. Depth is 0 to 255.
- `read(0)` returns immediately.
- Errors: `hid::io` for failed reads and writes (reported as disconnected), `hid::open` for opening.

Add the driver to `DRIVERS` in `crates/openactuation-devices/src/lib.rs` and a row to the README table.

Drivers are HID only, and one keyboard is driven at a time: with several plugged in, the first one
found is used.

## Testing

Unit-test the report parser and key table with captured reports. Then:

- `cargo run -- monitor` takes the keyboard over for 20 seconds and prints each key press and its depth,
  without typing anything.
- `cargo run -- run --verbose`, and type.

Add a page under `docs/devices/` describing the protocol and how you found it.
