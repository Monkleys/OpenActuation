<p align="center">
  <img src="assets/app-icon-1024.png" width="112" alt="">
</p>

<h1 align="center">openactuation</h1>

<p align="center">
  <b>Set your analog keyboard's actuation point without the vendor's software.</b><br>
  Per-key, live, open source. Windows, macOS and Linux.
</p>

<p align="center">
  <a href="https://github.com/Monkleys/openactuation/releases">Download</a> ·
  <a href="#supported-keyboards">Supported keyboards</a> ·
  <a href="#help-add-your-keyboard">Add your keyboard</a> ·
  <a href="docs/architecture.md">How it works</a>
</p>

<p align="center">
  <img src="docs/demo.gif" width="860" alt="The openactuation window: a drawing of the keyboard whose keys sink as they are pressed, a depth tube filling as a key goes down past its press point, and the settings beside it">
</p>

Analog keyboards measure how far each key is pressed, so you can choose the depth at which a key
registers. Normally that setting only works while the vendor's app runs in the background.
openactuation does the job itself: a small tray app, no account, no telemetry, nothing else running.

- **Pick the depth for every key, or for just a few.** Click W, A, S and D, give them 0.8 mm, and leave
  the rest at 2.5 mm.
- **See it as you type.** Keys sink on screen as you press them, and the depth tube shows exactly where a
  key fires and where it lets go.
- **Set the release point too.** The release gap is how far a key comes back up before it counts as
  released.
- **Stays out of the way.** It lives in the tray, starts at login, and pauses by itself when the vendor's
  app is open or the screen is locked.

## Supported keyboards

| Keyboard | USB ID | Windows | macOS | Linux |
| --- | --- | --- | --- | --- |
| Razer Huntsman V2 Analog | `1532:0266` | yes | untested | yes |

Tested on Windows 11 and Ubuntu 24.04. macOS builds in CI but hasn't been tried with the keyboard yet;
if you have a Mac and this keyboard, a report either way helps.

## Help add your keyboard

**We're looking for collaborators to add more keyboards.** openactuation has only been tested with one
keyboard so far, because that's the one we have. If you own another analog (Hall effect or optical)
keyboard, you can help even without writing any code:

1. Run `openactuation probe <vid:pid>` and press a few keys. It lists the keyboard's HID interfaces and
   prints what it sends.
2. Open a [new keyboard issue](https://github.com/Monkleys/openactuation/issues/new?template=new_keyboard.yml)
   with the output.

That's often enough to work out the rest together. If you'd like to write the driver yourself, it's
usually one Rust file; [docs/adding-a-keyboard.md](docs/adding-a-keyboard.md) walks through it, and
[the Huntsman's notes](docs/devices/razer-huntsman-v2-analog.md) show how its protocol was found. Testing
on macOS, and keyboard layouts other than ANSI, are just as welcome.

## Install

<details open>
<summary><b>Windows</b></summary>

Download the zip from [Releases](https://github.com/Monkleys/openactuation/releases), run
`openactuation.exe` and turn on *Start at login*. The program isn't signed yet, so SmartScreen will warn
about it.

</details>

<details>
<summary><b>macOS</b></summary>

Download the tar.gz from [Releases](https://github.com/Monkleys/openactuation/releases), then:

```sh
xattr -d com.apple.quarantine ./openactuation
./openactuation
```

Allow Input Monitoring and Accessibility when macOS asks.

</details>

<details>
<summary><b>Linux</b></summary>

On Debian and Ubuntu, download the .deb from [Releases](https://github.com/Monkleys/openactuation/releases)
and open it, or `sudo apt install ./openactuation_*.deb`. Then start openactuation from the app menu.

On other distributions, download the tar.gz and run `./openactuation install`. It asks for your password
once, to let it use the keyboard without root. It needs WebKitGTK and libayatana-appindicator.

Typing goes through a virtual keyboard (uinput), so it works on X11, Wayland and the console.

</details>

<details>
<summary><b>From source</b></summary>

Rust 1.88 or newer. On Linux, first
`sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev`.

```sh
cargo install --git https://github.com/Monkleys/openactuation openactuation
```

</details>

## Use

Click the tray icon to open the window.

- **All keys:** with nothing selected, the number at the top sets the depth for every key. Type it, or
  drag the red line on the depth tube.
- **Some keys:** click keys on the drawing to select them (they get a red outline) and set their own
  depth. **Done** or Escape goes back to all keys; **Use the shared point** gives them the shared depth
  again. Keys with their own depth show it on the cap.
- **Testing:** press any key and the tube shows how deep it went, where it fires and where it releases.

While openactuation runs, it does the typing: the keyboard is switched to a mode where it only reports key
depth. If typing ever stops, unplug and replug the keyboard, or run `openactuation stop`.

It pauses while Razer Synapse is running. On Windows, *Type into admin windows* starts it with admin
rights so keys also reach programs running as administrator; it then runs from a copy in Program
Files (see [SECURITY.md](SECURITY.md)).

Virtual machine consoles (VMware, VirtualBox) read the keyboard hardware directly and don't see keys typed
by openactuation. Pause it from the tray while typing into a VM, or pass the keyboard through to the VM
and run openactuation inside it.

Commands: `run`, `stop`, `install`, `uninstall`, `monitor`, `probe`. See `openactuation --help`.

## Docs

- [Adding a keyboard](docs/adding-a-keyboard.md)
- [Razer Huntsman V2 Analog](docs/devices/razer-huntsman-v2-analog.md): the protocol and how it was found
- [Architecture](docs/architecture.md)
- [Contributing](CONTRIBUTING.md) and [releasing](docs/releasing.md)

## License

MIT. The bundled font, IBM Plex Sans, is under the SIL Open Font License; the licence text is in
`crates/openactuation/ui/assets/fonts`. The interface art was rendered in Blender for this project.

Not affiliated with Razer Inc.
