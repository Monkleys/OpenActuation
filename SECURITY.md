# Security

Report vulnerabilities privately through
[GitHub security advisories](https://github.com/Monkleys/openactuation/security/advisories/new), not in a
public issue.

openactuation makes no network connections. It listens on a named pipe (Windows) or Unix socket (macOS, Linux)
that only the current user can open, for two commands: `show` and `quit`. On Windows it runs with admin
rights if *Admin windows* is turned on.

Key events are logged only at the `trace` level (`OA_LOG=trace`), because such a log records what is
typed.
