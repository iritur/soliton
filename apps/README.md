# apps — first-party applications

An application is a component with a manifest and a capability sandbox: it holds exactly
what its manifest declares plus what the user granted through the powerbox. Applications
are written against `sol-app` and build unchanged on a Linux host for testing.

| Crate      | Owns                                                     | Milestone |
|------------|----------------------------------------------------------|-----------|
| `terminal` | terminal emulator (VTE parser from `alacritty_terminal`) | M3        |
| `files`    | file manager                                             | M3        |
| `editor`   | text and code editor                                     | M3        |

Planned, not yet present: `viewer` (images, video), `monitor` (processes, memory, I/O),
`music`. Settings lives in the shell (`ui/shell`). A new application is one directory
here and one manifest — no edit anywhere else (R-MOD-3).
