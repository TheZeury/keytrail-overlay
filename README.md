# KeyTrail Overlay

A minimal keystroke history overlay for Windows.

## Run

```powershell
cargo run --release
```

The window is transparent, borderless, and always-on-top by default.

## Configure

Edit `keytrail.toml` next to the executable or in the project root while using `cargo run`.

Key naming supports two modes:

- `vk`: identify keys by Windows virtual-key code.
- `scan`: identify keys by scan code + extended-key bit.

Use the `[vk_names]` and `[scan_names]` tables to override labels.
