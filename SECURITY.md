# Security

Report vulnerabilities privately through
[GitHub security advisories](https://github.com/Monkleys/openactuation/security/advisories/new), not in a
public issue.

openactuation makes no network connections. It listens on a named pipe (Windows) or Unix socket (macOS, Linux)
that only the current user can open, for two commands: `show` and `quit`. A client only talks to a pipe
owned by its own user, so another user can't pose as the running copy.

The settings window shows only pages built into the program: it can't navigate anywhere else, and the
page runs under a strict Content Security Policy.

## Elevated rights

**Windows.** With *Type into admin windows* on, a Task Scheduler task starts openactuation with admin rights at
login, without a UAC prompt, so typed keys reach programs running as administrator. The task starts a
copy in `C:\Program Files\openactuation`, which only administrators can change: a program running as
the user can't replace what the task starts. Without it, a per-user Run entry starts a copy
in `%LOCALAPPDATA%\Programs\openactuation` with normal rights.

**Linux.** openactuation never runs as root. A udev rule gives the logged-in user access to the
supported keyboards and to `/dev/uinput`, the virtual keyboard it types through. With access to
`/dev/uinput`, any program the user runs can type, on Wayland too, where programs normally can't send
keys to each other. `openactuation uninstall` removes the rule it installed; removing the .deb removes
the package's rule.

## Logs

Key events are logged only at the `trace` level (`OA_LOG=trace`), because such a log records what is
typed. On macOS and Linux the log, the socket and their folder are readable only by the user.
