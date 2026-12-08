# tui-story

A small ratatui toolkit shared by a few terminal apps on macOS (`files`, `transcribe` and others). Each part is a
default an app may restyle, redraw or leave out; the app keeps its own loop.

- `guard`: the terminal setup (raw mode, alternate screen, bracketed paste, the kitty keyboard flags, a bar cursor
  while typing), restored on exit, on panic and around `$EDITOR`.
- `field`: one text field that edits like a Mac field (Option by word, Cmd by line, selection, paste).
- `keys` and `contract`: an app's action table and the shared keymap, with a test that enforces it.
- Optional features: `keybar`, `help`, `menu` (the Enter menu), `dialog`, `list`; `testing` is the test harness.
- Also: `status`, `natural` (natural sort), `paths` (the pasteboard path codec), `theme`.

```toml
tui-story = { git = "https://github.com/mariusrud/tui-story", tag = "v0.1.2" }
```

The tests in `tests/` are the specification.
