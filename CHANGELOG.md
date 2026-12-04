# Changelog

Changes to the `rustcanvas` crate. The `rustcanvas-cli` crate is versioned independently (see [docs/publishing.md](docs/publishing.md)). Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow [SemVer](https://semver.org/) (below 1.0 a breaking change is a minor bump).

## [0.1.1]

### Added
- Interactive swipe back. A touch that starts within `EDGE_BACK_W` (24 pt) of the left screen edge, in an app whose `App::back()` is `Some`, claims the sequence and the top screen follows the finger.
  - `App::back_drag(BackDrag, &mut Cx) -> bool`: the new trait method receives `Update(p)`, then `Commit { v }` or `Cancel { v }`. It has a default (a drag of more than 60 pt runs `back()` on release, as the iOS edge swipe did), so existing `App` impls keep compiling and behaving as before.
  - `BackDrag` and `EDGE_BACK_W`, exported from the crate root.
  - `Nav::drag`, `Nav::drag_end`, `Nav::back_drag` (the one-line forward from `App::back_drag`) and `Nav::is_dragging`. The swipe, the pop that finishes it and the spring back all run on the Rust clock, so tests and agents fast-forward them like any animation.

### Changed
- `Nav::pop` and `Nav::pop_to_root` continue from where a swipe back or a spring back has the top screen.
- The iOS and Android hosts send the edge touch to Rust instead of recognising the back swipe themselves. Use the hosts from the same release (the C ABI is unchanged).

## [0.1.0]

First release: the framework (`App`, `Ui`, runtime, flex layout, scroll areas and virtualized lists, gesture arena with pinch, `Nav` with slide transitions, shaped text layout, accessibility tree, agent API and headless renderer behind the `render` feature, `host!` bindings, plugin API).

[0.1.1]: https://github.com/trmquang93/rustcanvas/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/trmquang93/rustcanvas/releases/tag/v0.1.0
