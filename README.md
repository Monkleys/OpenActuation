<img src="assets/app-icon-1024.png" width="96" alt="">

# openactuation

Set the actuation point of an analog keyboard without the vendor's software. Windows, macOS and Linux.

![The settings window](docs/screenshot.png)

Analog keyboards measure how far each key is pressed. The vendor's software uses that to let you choose
the depth at which a key registers, but the setting only works while that software is running.
openactuation does the same job on its own.

## Supported keyboards

| Keyboard | USB ID | Windows | macOS | Linux |
| --- | --- | --- | --- | --- |
| Razer Huntsman V2 Analog | `1532:0266` | yes | untested | yes |

Tested on Windows 11 and Ubuntu 24.04. macOS builds in CI but hasn't been tried with the keyboard yet.

To add a keyboard, see [docs/adding-a-keyboard.md](docs/adding-a-keyboard.md).

## Install

**Windows:** download the zip from [Releases](https://github.com/Monkleys/openactuation/releases), run
`openactuation.exe` and turn on *Start at login*. The program isn't signed, so SmartScreen will warn
about it.

**macOS:** download the tar.gz from [Releases](https://github.com/Monkleys/openactuation/releases), then:

```sh
xattr -d com.apple.quarantine ./openactuation
./openactuation
```

Allow Input Monitoring and Accessibility when macOS asks.

**Linux:** on Debian and Ubuntu, download the .deb from
[Releases](https://github.com/Monkleys/openactuation/releases) and open it, or
`sudo apt install ./openactuation_*.deb`. Then start openactuation from the app menu.

On other distributions, download the tar.gz and run `./openactuation install`. It asks for your password
once, to let it use the keyboard without root. It needs WebKitGTK and libayatana-appindicator.

Typing goes through a virtual keyboard (uinput), so it works on X11, Wayland and the console.

**From source** (Rust 1.88 or newer; on Linux first `sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev`):

```sh
cargo install --git https://github.com/Monkleys/openactuation openactuation
```

## Use

The tray icon opens the settings window. Set the actuation depth for all keys, or click a key and give
it its own. The release gap is how far a key has to come back up before it counts as released.

While openactuation runs, it does the typing: the keyboard is switched to a mode where it only reports
key depth. If typing ever stops, unplug and replug the keyboard, or run `openactuation stop`.

Virtual machine consoles (VMware, VirtualBox) read the keyboard hardware directly and don't see keys typed
by openactuation. Pause it from the tray while typing into a VM, or pass the keyboard through to the VM
and run openactuation inside it.

It pauses while Razer Synapse is running. On Windows, *Admin windows* starts it with admin rights so
keys also reach programs running as administrator.

Commands: `run`, `stop`, `install`, `uninstall`, `monitor`, `probe`. See `openactuation --help`.

## Docs

- [Razer Huntsman V2 Analog](docs/devices/razer-huntsman-v2-analog.md): the protocol and how it was found
- [Adding a keyboard](docs/adding-a-keyboard.md)
- [Architecture](docs/architecture.md)
- [Contributing](CONTRIBUTING.md)

## License

MIT. The bundled fonts (Michroma, IBM Plex Sans, DSEG) are under the SIL Open Font License; the
licence texts are in `crates/openactuation/ui/assets/fonts`.

Not affiliated with Razer Inc.
