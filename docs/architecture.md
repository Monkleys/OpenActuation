# Architecture

Three crates:

- `openactuation-core`: key ids, layouts, the actuation engine, settings, errors, and the `Device` trait. No I/O.
- `openactuation-devices`: HID access, keyboard detection, the drivers, and `probe`.
- `openactuation`: the app, as a library (`src/lib.rs`) with a small command line (`src/main.rs`).

## Flow

1. `DeviceSource::detect` opens a connected keyboard that a driver supports.
2. `app::run` takes it over unless it should pause: the driver's vendor app is running, the user paused,
   or the OS won't accept typed keys (`Platform::input_ready`, the Windows lock screen).
3. Depth reports go to the `Engine`, which compares each key with its press and release thresholds and
   produces key events.
4. A `Platform` sends them to the OS: `SendInput` on Windows, Quartz events on macOS, a uinput
   virtual keyboard on Linux.
5. Typing is handed back on every exit path. On the engine thread this happens in `Drop`, which also
   runs on a panic. A panic on another thread can end the process without unwinding the engine thread,
   so a panic hook stops the engine and waits for the hand-back first.

Keys are identified by USB HID usage (`KeyId`). Drivers translate their own codes into these, and the
platform code translates them into scan codes or macOS key codes.

Settings are stored per keyboard, by device id, with a default entry for new keyboards.

## Settings window

A system web view (WebView2, WebKit, WebKitGTK) showing `ui/index.html`, served from inside the binary. The engine
runs on its own thread and shares status, live key depths, the device and the settings with the window
through `app::Shared`. The keyboard drawing comes from the device's layout.

The page (`ui/index.html`, `app.js`, `app.css`) runs under a Content Security Policy without
`unsafe-inline`, so it has no inline scripts, styles or event handlers. The web view may only show
the built-in pages.

## Single instance

A named pipe (Windows) or Unix socket (macOS, Linux), restricted to the current user, keeps a second copy from
starting and carries two commands: `show` and `quit`. On Windows the pipe is owned by the user and clients
check that owner, since pipe names are shared by all users. On macOS and Linux an `flock` on a lock file
decides which copy runs, so two copies starting at once can't both take the socket. If the channel can't
be set up, the app runs without it.
