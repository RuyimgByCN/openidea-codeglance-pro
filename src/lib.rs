//! CodeGlance Pro for OpenIDEA: manages minimap configuration, quick-toggle
//! commands, `when` context state, status bar quick menu, floating Hover Code
//! Lens overlay routing, and configuration syncing with the `minimap` editor
//! panel web page.

use openidea_plugin::host::{self, storage};
use openidea_plugin::views::{View, ViewEvent, Viewport, Views};
use openidea_plugin::{
    Appearance, Context, DecorationColors, DecorationFont, DecorationFontFamily,
    DecorationFontWeight, Error, Event, EventKind, FontInlineLabel, Invocation, Plugin, Position,
    StatusItem, StatusMenuEntry, TextEditor, register_plugin,
};
use serde::Serialize;
use serde_json::Value;

pub const VIEW: &str = "minimap";
pub const OVERLAY_LENS: &str = "hover-lens";
pub const STATUS_ITEM: &str = "codeglance-status";
pub const REGION_LABEL_SET: &str = "region-jump-labels";
const MAX_REGION_JUMP_LABELS: usize = 26;
const OVERRIDE_HIDDEN: &str = "override:hidden";
const OVERRIDE_CLEAN_MODE: &str = "override:cleanMode";
const OVERRIDE_HOVER_LENS: &str = "override:showHoverLens";
const CTX_HIDDEN: &str = "hidden";
const CTX_LENS_VISIBLE: &str = "lensVisible";

/// Returns a high-contrast default viewport frame color for the given IDE appearance.
pub fn default_viewport_color_for(appearance: Appearance) -> &'static str {
    match appearance {
        Appearance::Light => "#2b63d9",
        Appearance::Dark => "#589df6",
    }
}

fn appearance_name(appearance: Appearance) -> &'static str {
    match appearance {
        Appearance::Light => "light",
        Appearance::Dark => "dark",
    }
}

fn region_label_colors(appearance: Appearance) -> DecorationColors {
    match appearance {
        Appearance::Light => DecorationColors {
            foreground: Some("#ffffff".into()),
            background: Some("#2b63d9".into()),
        },
        Appearance::Dark => DecorationColors {
            foreground: Some("#111317".into()),
            background: Some("#589df6".into()),
        },
    }
}

fn starts_with_region_keyword(rest: &str) -> bool {
    let rest = rest.trim_start();
    let rest = rest.strip_prefix('#').map_or(rest, str::trim_start);
    let Some((prefix, tail)) = rest.split_at_checked(6) else {
        return false;
    };
    if !prefix.eq_ignore_ascii_case("region") {
        return false;
    }
    tail.is_empty()
        || tail.starts_with(char::is_whitespace)
        || tail.starts_with(':')
        || tail.starts_with("*/")
        || tail.starts_with("-->")
}

fn is_region_marker_line(line: &str) -> bool {
    let trimmed = line.trim_start();
    if let Some(rest) = trimmed.strip_prefix("//") {
        let rest = rest.trim_start();
        if rest.starts_with("MARK:") {
            return true;
        }
        return starts_with_region_keyword(rest);
    }
    if let Some(rest) = trimmed.strip_prefix("/*") {
        return starts_with_region_keyword(rest);
    }
    if let Some(rest) = trimmed.strip_prefix("<!--") {
        return starts_with_region_keyword(rest);
    }
    if let Some(rest) = trimmed.strip_prefix('#') {
        let rest = rest.trim_start();
        if let Some((prefix, tail)) = rest.split_at_checked(6)
            && prefix.eq_ignore_ascii_case("region")
        {
            return tail.is_empty()
                || tail.starts_with(char::is_whitespace)
                || tail.starts_with(':');
        }
    }
    false
}

/// Scans `text` for region / fold markers and builds up to 26 concise overlay
/// quick-jump labels (`[A]`..`[Z]`) styled for the current IDE appearance.
pub fn collect_region_jump_labels(text: &str, appearance: Appearance) -> Vec<FontInlineLabel> {
    let colors = region_label_colors(appearance);
    let font = DecorationFont {
        family: Some(DecorationFontFamily::Ui),
        size_percent: Some(90),
        weight: Some(DecorationFontWeight::Semibold),
        style: None,
    };
    let mut labels = Vec::new();
    for (line_idx, line) in text.lines().enumerate() {
        if !is_region_marker_line(line) {
            continue;
        }
        let letter = (b'A' + labels.len() as u8) as char;
        let character = line
            .chars()
            .take_while(|c| c.is_whitespace())
            .map(|c| c.len_utf16() as u32)
            .sum();
        labels.push(FontInlineLabel {
            position: Position {
                line: line_idx as u32,
                character,
            },
            text: format!("[{letter}]"),
            colors: Some(colors.clone()),
            font: Some(font.clone()),
        });
        if labels.len() >= MAX_REGION_JUMP_LABELS {
            break;
        }
    }
    labels
}

/// Normalized plugin configuration sent to the editor panel web view.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MinimapConfig {
    pub enabled: bool,
    pub pixels_per_line: u32,
    pub clean_mode: bool,
    pub render_mode: String,
    pub viewport_style: String,
    pub use_custom_viewport_color: bool,
    pub viewport_color: String,
    pub show_hover_lens: bool,
    pub hover_lens_style: String,
    pub hover_lens_lines: u32,
    pub show_vcs_changes: bool,
    pub show_problems: bool,
    pub show_selections: bool,
    pub show_region_comments: bool,
    pub auto_hide_short_files: u32,
    pub max_lines: u32,
}

impl Default for MinimapConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            pixels_per_line: 3,
            clean_mode: true,
            render_mode: "syntax".into(),
            viewport_style: "shaded".into(),
            use_custom_viewport_color: false,
            viewport_color: default_viewport_color_for(Appearance::Light).into(),
            show_hover_lens: true,
            hover_lens_style: "overlay".into(),
            hover_lens_lines: 9,
            show_vcs_changes: true,
            show_problems: true,
            show_selections: true,
            show_region_comments: true,
            auto_hide_short_files: 0,
            max_lines: 50_000,
        }
    }
}

fn storage_bool(key: &str) -> Option<bool> {
    match storage::get(key).ok().flatten().as_deref() {
        Some("true") => Some(true),
        Some("false") => Some(false),
        _ => None,
    }
}

fn setting_enum(key: &str, allowed: &[&str], default: &str) -> String {
    host::setting_string(key)
        .filter(|v| allowed.contains(&v.as_str()))
        .unwrap_or_else(|| default.to_owned())
}

fn setting_u32(key: &str, min: u32, max: u32, default: u32) -> u32 {
    let parsed = host::setting_number(key)
        .or_else(|| host::setting_string(key).and_then(|s| s.trim().parse::<f64>().ok()));
    match parsed {
        Some(v) if v.is_finite() => (v.round() as i64).clamp(i64::from(min), i64::from(max)) as u32,
        _ => default,
    }
}

fn valid_hex_color(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let hex = trimmed.strip_prefix('#')?;
    if (hex.len() == 6 || hex.len() == 8) && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(format!("#{hex}"))
    } else {
        None
    }
}

impl MinimapConfig {
    /// Loads effective configuration by combining plugin settings and quick-toggle overrides.
    pub fn load() -> Self {
        let d = Self::default();
        let base_enabled = host::setting_bool("enabled").unwrap_or(d.enabled);
        let enabled = storage_bool(OVERRIDE_HIDDEN).map_or(base_enabled, |hidden| !hidden);
        let clean_mode = storage_bool(OVERRIDE_CLEAN_MODE)
            .unwrap_or_else(|| host::setting_bool("cleanMode").unwrap_or(d.clean_mode));
        let show_hover_lens = storage_bool(OVERRIDE_HOVER_LENS)
            .unwrap_or_else(|| host::setting_bool("showHoverLens").unwrap_or(d.show_hover_lens));
        let default_viewport_color = default_viewport_color_for(host::appearance());
        let viewport_color = host::setting_string("viewportColor")
            .as_deref()
            .and_then(valid_hex_color)
            .unwrap_or_else(|| default_viewport_color.to_owned());
        Self {
            enabled,
            pixels_per_line: setting_u32("pixelsPerLine", 2, 4, d.pixels_per_line),
            clean_mode,
            render_mode: setting_enum(
                "renderMode",
                &["syntax", "monochrome", "accent"],
                &d.render_mode,
            ),
            viewport_style: setting_enum(
                "viewportStyle",
                &["shaded", "outline", "minimal"],
                &d.viewport_style,
            ),
            use_custom_viewport_color: host::setting_bool("useCustomViewportColor")
                .unwrap_or(d.use_custom_viewport_color),
            viewport_color,
            show_hover_lens,
            hover_lens_style: setting_enum(
                "hoverLensStyle",
                &["overlay", "docked"],
                &d.hover_lens_style,
            ),
            hover_lens_lines: setting_u32("hoverLensLines", 5, 21, d.hover_lens_lines),
            show_vcs_changes: host::setting_bool("showVcsChanges").unwrap_or(d.show_vcs_changes),
            show_problems: host::setting_bool("showProblems").unwrap_or(d.show_problems),
            show_selections: host::setting_bool("showSelections").unwrap_or(d.show_selections),
            show_region_comments: host::setting_bool("showRegionComments")
                .unwrap_or(d.show_region_comments),
            auto_hide_short_files: setting_u32(
                "autoHideShortFiles",
                0,
                10_000,
                d.auto_hide_short_files,
            ),
            max_lines: setting_u32("maxLines", 1_000, 500_000, d.max_lines),
        }
    }
}

fn refresh_status_menu(config: &MinimapConfig) {
    let tooltip = format!(
        "CodeGlance Pro — Minimap: {}, Clean Mode: {}, Hover Lens: {}",
        if config.enabled { "On" } else { "Hidden" },
        if config.clean_mode { "On" } else { "Off" },
        if config.show_hover_lens {
            config.hover_lens_style.as_str()
        } else {
            "Off"
        }
    );
    let item = StatusItem {
        text: String::new(),
        tooltip: Some(tooltip),
        command: Some("toggle".into()),
    };
    let entries = vec![
        StatusMenuEntry::action(
            if config.enabled {
                "Hide Minimap"
            } else {
                "Show Minimap"
            },
            "toggle",
        ),
        StatusMenuEntry::action(
            if config.clean_mode {
                "Disable Clean Mode"
            } else {
                "Enable Clean Mode"
            },
            "toggle-clean",
        ),
        StatusMenuEntry::action(
            if config.show_hover_lens {
                "Disable Hover Code Lens"
            } else {
                "Enable Hover Code Lens"
            },
            "toggle-hover-lens",
        ),
        StatusMenuEntry::Separator,
        StatusMenuEntry::action("Open CodeGlance Pro Settings…", "open-settings"),
    ];
    let _ = host::set_status_item_menu(STATUS_ITEM, &item, &entries);
}

fn sync_context_and_broadcast_for(editor: Option<TextEditor>) -> MinimapConfig {
    let config = MinimapConfig::load();
    let appearance = appearance_name(host::appearance());
    let _ = host::set_context(CTX_HIDDEN, !config.enabled);
    if !config.enabled || !config.show_hover_lens || config.hover_lens_style != "overlay" {
        let _ = host::set_context(CTX_LENS_VISIBLE, false);
    }
    let visible_lines = editor
        .and_then(|ed| ed.visible_lines().ok().flatten())
        .map(|(first, last)| [first, last]);
    let mut payload = serde_json::json!({
        "op": "config",
        "config": config,
        "appearance": appearance,
    });
    if let Some(range) = visible_lines {
        payload["visibleLines"] = serde_json::json!(range);
    }
    if let Ok(raw) = serde_json::to_string(&payload) {
        let _ = host::post_view_message(VIEW, &raw);
    }
    refresh_status_menu(&config);
    config
}

fn sync_context_and_broadcast() -> MinimapConfig {
    sync_context_and_broadcast_for(None)
}

fn toggle_override(storage_key: &str, current: bool, invert_stored: bool) -> Result<(), Error> {
    let next = !current;
    let stored = if invert_stored { !next } else { next };
    storage::set(storage_key, if stored { "true" } else { "false" })
}

fn clear_overrides_for_changed_keys(data: &str) {
    let keys: Vec<String> = serde_json::from_str(data).unwrap_or_default();
    let touches = |name: &str| {
        keys.is_empty()
            || keys
                .iter()
                .any(|k| k == name || k.ends_with(&format!(".{name}")))
    };
    if touches("enabled") {
        let _ = storage::delete(OVERRIDE_HIDDEN);
    }
    if touches("cleanMode") {
        let _ = storage::delete(OVERRIDE_CLEAN_MODE);
    }
    if touches("showHoverLens") {
        let _ = storage::delete(OVERRIDE_HOVER_LENS);
    }
}

#[derive(Default)]
pub struct CodeGlancePro {
    region_labels_active: bool,
}

impl CodeGlancePro {
    fn toggle_region_jump_labels(
        &mut self,
        editor: Option<TextEditor>,
    ) -> Result<Option<String>, Error> {
        if self.region_labels_active {
            host::clear_decorations(REGION_LABEL_SET)?;
            self.region_labels_active = false;
            return Ok(Some("CodeGlance Pro: Region jump labels cleared".into()));
        }
        let Some(editor) = editor else {
            return Ok(Some(
                "CodeGlance Pro: No active editor for region jump labels".into(),
            ));
        };
        let doc = editor.document()?;
        let labels = collect_region_jump_labels(&doc.text, host::appearance());
        if labels.is_empty() {
            return Ok(Some("CodeGlance Pro: No region markers found".into()));
        }
        host::set_font_labels(&editor.path(), REGION_LABEL_SET, &labels)?;
        self.region_labels_active = true;
        Ok(Some(format!(
            "CodeGlance Pro: Region jump labels shown ({})",
            labels.len()
        )))
    }

    fn dispatch(&mut self, id: &str, editor: Option<TextEditor>) -> Result<Option<String>, Error> {
        let current = MinimapConfig::load();
        match id {
            "toggle" => {
                toggle_override(OVERRIDE_HIDDEN, current.enabled, true)?;
                let updated = sync_context_and_broadcast();
                Ok(Some(if updated.enabled {
                    "CodeGlance Pro: Minimap enabled".into()
                } else {
                    "CodeGlance Pro: Minimap hidden".into()
                }))
            }
            "toggle-clean" => {
                toggle_override(OVERRIDE_CLEAN_MODE, current.clean_mode, false)?;
                let updated = sync_context_and_broadcast();
                Ok(Some(if updated.clean_mode {
                    "CodeGlance Pro: Clean Mode on".into()
                } else {
                    "CodeGlance Pro: Clean Mode off".into()
                }))
            }
            "toggle-hover-lens" => {
                toggle_override(OVERRIDE_HOVER_LENS, current.show_hover_lens, false)?;
                let updated = sync_context_and_broadcast();
                Ok(Some(if updated.show_hover_lens {
                    "CodeGlance Pro: Hover Code Lens on".into()
                } else {
                    "CodeGlance Pro: Hover Code Lens off".into()
                }))
            }
            "toggle-region-jump-labels" => self.toggle_region_jump_labels(editor),
            "open-settings" => {
                host::open_settings(None)?;
                Ok(None)
            }
            _ => Err(Error::NotFound(format!("command {id}"))),
        }
    }
}

impl Plugin for CodeGlancePro {
    fn activate(&mut self, _ctx: &Context) -> Result<(), Error> {
        let _ = host::subscribe(EventKind::SettingsChanged);
        let _ = host::set_context(CTX_LENS_VISIBLE, false);
        sync_context_and_broadcast();
        Ok(())
    }

    fn run_command(
        &mut self,
        id: &str,
        ctx: &Invocation,
        _arg: Option<&str>,
    ) -> Result<Option<String>, Error> {
        self.dispatch(id, ctx.editor())
    }

    fn handle_events(&mut self, events: &[Event], _ctx: &Invocation) {
        for event in events {
            if let Event::Other { kind, data } = event
                && kind == "settings-changed"
            {
                clear_overrides_for_changed_keys(data);
                sync_context_and_broadcast();
            }
        }
    }
}

impl Views for CodeGlancePro {
    fn render(
        &mut self,
        view: &str,
        _viewport: Option<Viewport>,
        _ctx: &Invocation,
    ) -> Result<View, Error> {
        match view {
            VIEW => Ok(View::message(
                "CodeGlance Pro minimap renders inside its editor panel page.",
            )),
            OVERLAY_LENS => Ok(View::message(
                "CodeGlance Pro Hover Code Lens renders inside its overlay page.",
            )),
            _ => Err(Error::NotFound(view.into())),
        }
    }

    fn handle(&mut self, view: &str, event: ViewEvent, ctx: &Invocation) -> Result<(), Error> {
        if view != VIEW && view != OVERLAY_LENS {
            return Err(Error::NotFound(view.into()));
        }
        let ViewEvent::Message(raw) = event else {
            return Ok(());
        };
        let Ok(payload) = serde_json::from_str::<Value>(&raw) else {
            return Ok(());
        };
        match payload.get("op").and_then(Value::as_str) {
            Some("ready") => {
                sync_context_and_broadcast_for(ctx.editor());
                Ok(())
            }
            Some(
                op @ ("toggle"
                | "toggle-clean"
                | "toggle-hover-lens"
                | "toggle-region-jump-labels"
                | "open-settings"),
            ) => {
                self.dispatch(op, ctx.editor())?;
                Ok(())
            }
            Some("lens-show") => {
                let _ = host::set_context(CTX_LENS_VISIBLE, true);
                let _ = host::post_view_message(OVERLAY_LENS, &raw);
                Ok(())
            }
            Some("lens-hide") => {
                let _ = host::set_context(CTX_LENS_VISIBLE, false);
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

register_plugin!(CodeGlancePro, views);

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::mock::MockHost;

    fn install_host() -> MockHost {
        MockHost::install().with_capabilities(&["editor.read", "storage", "events"])
    }

    #[test]
    fn loads_defaults_and_clamps_out_of_range_settings() {
        let host = install_host();
        assert_eq!(MinimapConfig::load(), MinimapConfig::default());

        host.set_setting("pixelsPerLine", "\"9\"");
        host.set_setting("hoverLensLines", "1");
        host.set_setting("renderMode", "\"invalid\"");
        host.set_setting("viewportStyle", "\"outline\"");
        host.set_setting("hoverLensStyle", "\"docked\"");
        host.set_setting("useCustomViewportColor", "true");
        host.set_setting("viewportColor", "\"#ff5500\"");
        host.set_setting("autoHideShortFiles", "999999");
        host.set_setting("maxLines", "50");

        let cfg = MinimapConfig::load();
        assert_eq!(cfg.pixels_per_line, 4);
        assert_eq!(cfg.hover_lens_lines, 5);
        assert_eq!(cfg.render_mode, "syntax");
        assert_eq!(cfg.viewport_style, "outline");
        assert_eq!(cfg.hover_lens_style, "docked");
        assert!(cfg.use_custom_viewport_color);
        assert_eq!(cfg.viewport_color, "#ff5500");
        assert_eq!(cfg.auto_hide_short_files, 10_000);
        assert_eq!(cfg.max_lines, 1_000);
    }

    #[test]
    fn invalid_viewport_color_falls_back_to_default() {
        let host = install_host();
        host.set_setting("viewportColor", "\"not-a-color\"");
        assert_eq!(
            MinimapConfig::load().viewport_color,
            default_viewport_color_for(Appearance::Light)
        );
    }

    #[test]
    fn appearance_controls_default_viewport_color_and_preserves_custom_override() {
        let host = install_host();
        host.set_appearance(Appearance::Light);
        assert_eq!(
            MinimapConfig::load().viewport_color,
            default_viewport_color_for(Appearance::Light)
        );

        host.set_appearance(Appearance::Dark);
        assert_eq!(
            MinimapConfig::load().viewport_color,
            default_viewport_color_for(Appearance::Dark)
        );
        assert_ne!(
            default_viewport_color_for(Appearance::Light),
            default_viewport_color_for(Appearance::Dark)
        );

        let mut plugin = CodeGlancePro::default();
        plugin
            .activate(&host.context("ruyimg.codeglance-pro"))
            .unwrap();
        let (_, last) = host.view_messages().last().unwrap().clone();
        let payload: Value = serde_json::from_str(&last).unwrap();
        assert_eq!(payload["appearance"], "dark");

        // Custom viewportColor overrides the theme-aware default in both themes.
        host.set_setting("viewportColor", "\"#ff5500\"");
        assert_eq!(MinimapConfig::load().viewport_color, "#ff5500");
        host.set_appearance(Appearance::Light);
        assert_eq!(MinimapConfig::load().viewport_color, "#ff5500");
    }

    #[test]
    fn toggle_region_jump_labels_sets_and_clears_font_labels() {
        let host = MockHost::install()
            .with_capabilities(&["editor.read", "storage", "events", "project.read"]);
        host.set_project_root(Some("/proj"));
        host.set_appearance(Appearance::Dark);
        let source = "\
// region Setup
fn init() {}
  #region Parsing
fn parse() {}
// MARK: - Rendering
fn render() {}
/* region Cleanup */
fn cleanup() {}
// endregion
";
        host.open_editor("/proj/src/lib.rs", "rust", source, &[]);
        let mut plugin = CodeGlancePro::default();

        let shown = plugin
            .run_command("toggle-region-jump-labels", &host.invocation(), None)
            .unwrap();
        assert_eq!(
            shown.as_deref(),
            Some("CodeGlance Pro: Region jump labels shown (4)")
        );

        let labels_map = host.font_labels();
        let labels = labels_map
            .get(&(REGION_LABEL_SET.into(), "/proj/src/lib.rs".into()))
            .expect("expected region jump labels to be set");
        assert_eq!(labels.len(), 4);
        assert_eq!(labels[0].text, "[A]");
        assert_eq!(labels[0].position, Position { line: 0, character: 0 });
        assert_eq!(labels[1].text, "[B]");
        assert_eq!(labels[1].position, Position { line: 2, character: 2 });
        assert_eq!(labels[2].text, "[C]");
        assert_eq!(labels[2].position, Position { line: 4, character: 0 });
        assert_eq!(labels[3].text, "[D]");
        assert_eq!(labels[3].position, Position { line: 6, character: 0 });
        assert_eq!(labels[0].colors, Some(region_label_colors(Appearance::Dark)));
        assert_eq!(
            labels[0].font,
            Some(DecorationFont {
                family: Some(DecorationFontFamily::Ui),
                size_percent: Some(90),
                weight: Some(DecorationFontWeight::Semibold),
                style: None,
            })
        );

        let cleared = plugin
            .run_command("toggle-region-jump-labels", &host.invocation(), None)
            .unwrap();
        assert_eq!(
            cleared.as_deref(),
            Some("CodeGlance Pro: Region jump labels cleared")
        );
        assert!(host.font_labels().is_empty());
    }

    #[test]
    fn toggle_commands_update_context_storage_and_view_messages() {
        let host = install_host();
        let mut plugin = CodeGlancePro::default();
        plugin
            .activate(&host.context("ruyimg.codeglance-pro"))
            .unwrap();
        assert_eq!(
            host.context_keys().get(CTX_HIDDEN),
            Some(&openidea_plugin::ContextValue::Flag(false))
        );
        assert_eq!(
            host.context_keys().get(CTX_LENS_VISIBLE),
            Some(&openidea_plugin::ContextValue::Flag(false))
        );

        let msg = plugin
            .run_command("toggle", &host.invocation(), None)
            .unwrap();
        assert_eq!(msg.as_deref(), Some("CodeGlance Pro: Minimap hidden"));
        assert_eq!(
            host.context_keys().get(CTX_HIDDEN),
            Some(&openidea_plugin::ContextValue::Flag(true))
        );

        let msg = plugin
            .run_command("toggle-clean", &host.invocation(), None)
            .unwrap();
        assert_eq!(msg.as_deref(), Some("CodeGlance Pro: Clean Mode off"));

        let msg = plugin
            .run_command("toggle-hover-lens", &host.invocation(), None)
            .unwrap();
        assert_eq!(msg.as_deref(), Some("CodeGlance Pro: Hover Code Lens off"));

        let messages = host.view_messages();
        let (_, last) = messages.last().unwrap();
        let v: Value = serde_json::from_str(last).unwrap();
        assert_eq!(v["op"], "config");
        assert_eq!(v["config"]["enabled"], false);
        assert_eq!(v["config"]["cleanMode"], false);
        assert_eq!(v["config"]["showHoverLens"], false);
    }

    #[test]
    fn lens_overlay_messages_toggle_context_and_forward_payload() {
        let host = install_host();
        let mut plugin = CodeGlancePro::default();
        plugin
            .activate(&host.context("ruyimg.codeglance-pro"))
            .unwrap();

        let payload = r##"{"op":"lens-show","focusLine":42,"anchor":"top-right","items":[]}"##;
        plugin
            .handle(
                VIEW,
                ViewEvent::Message(payload.into()),
                &host.invocation(),
            )
            .unwrap();
        assert_eq!(
            host.context_keys().get(CTX_LENS_VISIBLE),
            Some(&openidea_plugin::ContextValue::Flag(true))
        );
        assert!(
            host.view_messages()
                .iter()
                .any(|(view, msg)| view == OVERLAY_LENS && msg == payload)
        );

        plugin
            .handle(
                VIEW,
                ViewEvent::Message(r#"{"op":"lens-hide"}"#.into()),
                &host.invocation(),
            )
            .unwrap();
        assert_eq!(
            host.context_keys().get(CTX_LENS_VISIBLE),
            Some(&openidea_plugin::ContextValue::Flag(false))
        );
    }

    #[test]
    fn settings_changed_clears_matching_override_and_ready_syncs_config() {
        let host = install_host();
        let mut plugin = CodeGlancePro::default();
        plugin
            .run_command("toggle", &host.invocation(), None)
            .unwrap();
        assert!(!MinimapConfig::load().enabled);

        host.set_setting("enabled", "true");
        plugin.handle_events(
            &[Event::Other {
                kind: "settings-changed".into(),
                data: r#"["ruyimg.codeglance-pro.enabled"]"#.into(),
            }],
            &host.invocation(),
        );
        assert!(MinimapConfig::load().enabled);
        assert_eq!(
            host.context_keys().get(CTX_HIDDEN),
            Some(&openidea_plugin::ContextValue::Flag(false))
        );

        let before = host.view_messages().len();
        plugin
            .handle(
                VIEW,
                ViewEvent::Message(r#"{"op":"ready"}"#.into()),
                &host.invocation(),
            )
            .unwrap();
        assert_eq!(host.view_messages().len(), before + 1);
    }

    #[test]
    fn ready_forwards_visible_lines_when_editor_present() {
        let host = install_host();
        host.open_editor("/proj/src/lib.rs", "rust", "line1\nline2\nline3\nline4\n", &[]);
        let mut plugin = CodeGlancePro::default();
        plugin
            .handle(
                VIEW,
                ViewEvent::Message(r#"{"op":"ready"}"#.into()),
                &host.invocation(),
            )
            .unwrap();
        let last = host.view_messages().last().unwrap().1.clone();
        assert!(last.contains(r#""op":"config""#));
    }
}
