## 0.3.0
- Upgrade to OpenIDEA Plugin API 1.26 (`engines.openidea = "^1.26"`).
- Add theme-aware default viewport color (`appearance`).
- Add `CodeGlance Pro: Toggle Region Jump Labels` overlay command (`set_font_labels`).

## 0.2.2
- Align minimap overlay controls and Hover Code Lens line numbers with OpenIDEA `#9865` CSS tokens (`--openidea-bg-elevated` on `.hud-btn`, `--openidea-fg-faint` on `.lens-ln`).

## 0.2.1
- Build against OpenIDEA `v0.1.58` (`engines.openidea = "^1.21"`).
- Synchronize exact editor visible line bounds (`editor.visible_lines()`) into the minimap viewport frame.

## 0.2.0
- Upgrade to OpenIDEA Plugin API 1.21 (`engines.openidea = "^1.21"`).
- Add wide floating **Hover Code Lens** overlay (`[[contributes.overlays]]`) with dynamic height/anchor placement (`hoverLensStyle = "overlay" | "docked"`).
- Add **Status Bar** icon & quick-toggle menu (`Toggle Minimap`, `Toggle Clean Mode`, `Toggle Hover Code Lens`, `Open Settings`) and HUD settings gear button (`host::open_settings`).
- Upgrade Settings UI with API 1.21 segmented controls, slider (`hoverLensLines`), custom viewport color picker (`viewportColor`), and conditional visibility (`when`).
- Add `[capabilities.reasons]` and localized Overview / What's New Markdown docs.

## 0.1.0
- Initial release: syntax/semantic minimap, docked hover code lens, region comment markers, Clean Mode & monochrome/accent palettes, folding and soft-wrap sync, VCS/problem/selection markers, and quick toggles.
