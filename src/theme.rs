// Author  : Sean Ryan
// Company : BagPipes

//! Colour palette and egui style configuration.

use egui::{Color32, CornerRadius, Margin, Stroke, Visuals};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub enum ThemeId {
    CoralStorm,
    Shibui,
    /// Replaced Kasane on 2026-12-20 (vault); a saved "Kasane" loads as DarkRoom. The default since
    /// 2026-12-23, as in every BagPipes app.
    #[serde(alias = "Kasane")]
    #[default]
    DarkRoom,
    ColdSteel,
    Jizo,
    HotSteel,
    Terminal,
    Washi,
    // Added 2026-12-15 at the end, so no saved choice moves.
    VerdigrisSteel,
    CopperSteel,
}

impl ThemeId {
    pub fn label(self) -> &'static str {
        match self {
            ThemeId::CoralStorm => "Coral Storm",
            ThemeId::Shibui     => "Shibui",
            ThemeId::DarkRoom   => "DarkRoom",
            ThemeId::ColdSteel  => "Cold Steel",
            ThemeId::Jizo       => "Jizo",
            ThemeId::HotSteel   => "Hot Steel",
            ThemeId::Terminal   => "Terminal",
            ThemeId::Washi      => "Washi",
            ThemeId::VerdigrisSteel => "Verdigris Steel",
            ThemeId::CopperSteel    => "Copper Steel",
        }
    }

    pub const ALL: &'static [ThemeId] = &[
        ThemeId::CoralStorm,
        ThemeId::Shibui,
        ThemeId::DarkRoom,
        ThemeId::ColdSteel,
        ThemeId::Jizo,
        ThemeId::HotSteel,
        ThemeId::Terminal,
        ThemeId::Washi,
        ThemeId::VerdigrisSteel,
        ThemeId::CopperSteel,
    ];
}

#[derive(Clone, Copy)]
pub struct Theme {
    // Surfaces
    pub bg: Color32,
    pub card_bg: Color32,
    pub card_border: Color32,
    pub titlebar_bg: Color32,
    pub hover_bg: Color32,
    /// The vault's `border`: the outline of popups, menus, tooltips and windows.
    pub border: Color32,

    // Text
    pub text_primary: Color32,
    pub text_subtle: Color32,
    pub text_dim: Color32,

    /// The theme's own accent: title, Settings chrome, links and the hover/active glow.
    pub accent: Color32,

    // Metric accents
    pub accent_cpu: Color32,
    pub accent_mem: Color32,
    pub accent_gpu: Color32,
    pub accent_net: Color32,
    pub accent_disk: Color32,
    pub accent_temp: Color32,

    // Health
    pub ok: Color32,
    pub warn: Color32,
    pub crit: Color32,
}

// Palettes are the vault's Theme-Palettes-and-Templates.md table as of 2026-12-23b, mapped onto this
// app's fields the same way for every theme: bg = background, card_bg = text_dim = panel,
// titlebar_bg = slider_track, card_border = widget_border, hover_bg = selection_bg, border = border,
// text_primary = text, text_subtle = text_muted, ok/warn/crit = success/warning/error.
//
// The metric accents (CPU, MEM, GPU, NET, DISK, TEMP) are this app's own, not vault tokens, and each theme
// has its own six since 2026.1229.0 (the bright set; before, the dark themes shared one neon set). Each set starts
// from the theme's `accent` and `accent_alt` hues and fills in around them, at a lightness that clears 4.5:1
// on `bg` and `card_bg` (they are drawn as text there) with a margin. The six stay apart from each other and
// from `warn`/`crit`, so a card going amber or red under load is a visible change. Tests pin all three rules.

impl Default for Theme {
    fn default() -> Self { Self::from_id(ThemeId::default()) }
}

impl Theme {
    pub fn from_id(id: ThemeId) -> Self {
        match id {
            // Dark teal, mint accent.
            ThemeId::CoralStorm => Self {
                bg:           Color32::from_rgb(0x07, 0x10, 0x10),
                card_bg:      Color32::from_rgb(0x13, 0x21, 0x22),
                card_border:  Color32::from_rgb(0x87, 0x9c, 0x97),
                titlebar_bg:  Color32::from_rgb(0x19, 0x2b, 0x2b),
                hover_bg:     Color32::from_rgb(0x8f, 0x56, 0x54),
                border:       Color32::from_rgb(0x22, 0x31, 0x31),
                text_primary: Color32::from_rgb(0xff, 0xf4, 0xee),
                text_subtle:  Color32::from_rgb(0xcc, 0xba, 0xb0),
                text_dim:     Color32::from_rgb(0x13, 0x21, 0x22),
                accent:       Color32::from_rgb(0xd2, 0xf8, 0xdc),
                accent_cpu:   Color32::from_rgb(0x00, 0xda, 0x77),
                accent_mem:   Color32::from_rgb(0xff, 0x81, 0xec),
                accent_gpu:   Color32::from_rgb(0x00, 0xd2, 0xcf),
                accent_net:   Color32::from_rgb(0xff, 0x99, 0x6e),
                accent_disk:  Color32::from_rgb(0xb8, 0xc2, 0x00),
                accent_temp:  Color32::from_rgb(0xbb, 0xa8, 0xff),
                ok:           Color32::from_rgb(0xa2, 0xd3, 0xa3),
                warn:         Color32::from_rgb(0xe3, 0xbe, 0x8c),
                crit:         Color32::from_rgb(0xd2, 0x91, 0x90),
            },
            // Deep green (2026-10-11b, restored 2026-12-03): lime accent, rose accent_alt.
            ThemeId::Shibui => Self {
                bg:           Color32::from_rgb(0x23, 0x2a, 0x27),
                card_bg:      Color32::from_rgb(0x19, 0x29, 0x23),
                card_border:  Color32::from_rgb(0x41, 0xa4, 0x5e),
                titlebar_bg:  Color32::from_rgb(0x1c, 0x37, 0x2e),
                hover_bg:     Color32::from_rgb(0xa0, 0x54, 0x4c),
                border:       Color32::from_rgb(0x2c, 0x57, 0x39),
                text_primary: Color32::from_rgb(0xe9, 0xec, 0xeb),
                text_subtle:  Color32::from_rgb(0x92, 0xc8, 0xa2),
                text_dim:     Color32::from_rgb(0x19, 0x29, 0x23),
                accent:       Color32::from_rgb(0x9a, 0xe8, 0x7c),
                accent_cpu:   Color32::from_rgb(0xaf, 0xc5, 0x00),
                accent_mem:   Color32::from_rgb(0xff, 0x8c, 0xc1),
                accent_gpu:   Color32::from_rgb(0x00, 0xd6, 0xad),
                accent_net:   Color32::from_rgb(0xfe, 0x7c, 0xff),
                accent_disk:  Color32::from_rgb(0x00, 0xcd, 0xea),
                accent_temp:  Color32::from_rgb(0xd0, 0x9d, 0xff),
                ok:           Color32::from_rgb(0x56, 0xdc, 0x5d),
                warn:         Color32::from_rgb(0xdc, 0xb1, 0x56),
                crit:         Color32::from_rgb(0xe5, 0x80, 0x80),
            },
            // Mid greys, the lightest dark theme (vault 2026-12-20, replacing Kasane): sage accent, near-white border.
            ThemeId::DarkRoom => Self {
                bg:           Color32::from_rgb(0x40, 0x40, 0x40),
                card_bg:      Color32::from_rgb(0x35, 0x35, 0x35),
                card_border:  Color32::from_rgb(0x5b, 0x96, 0x83),
                titlebar_bg:  Color32::from_rgb(0x2b, 0x2b, 0x2b),
                hover_bg:     Color32::from_rgb(0x6b, 0x61, 0x6c),
                border:       Color32::from_rgb(0xcc, 0xd1, 0xea),
                text_primary: Color32::from_rgb(0xe5, 0xe8, 0xf7),
                text_subtle:  Color32::from_rgb(0xb2, 0xb5, 0xc8),
                text_dim:     Color32::from_rgb(0x35, 0x35, 0x35),
                accent:       Color32::from_rgb(0x79, 0x91, 0x89),
                accent_cpu:   Color32::from_rgb(0x00, 0xd7, 0xaf),
                accent_mem:   Color32::from_rgb(0xff, 0x9f, 0xef),
                accent_gpu:   Color32::from_rgb(0x00, 0xd0, 0xee),
                accent_net:   Color32::from_rgb(0xff, 0xad, 0x22),
                accent_disk:  Color32::from_rgb(0x7c, 0xd4, 0x07),
                accent_temp:  Color32::from_rgb(0xc3, 0xb4, 0xff),
                ok:           Color32::from_rgb(0xa6, 0xf6, 0xa8),
                warn:         Color32::from_rgb(0xfe, 0xe0, 0xb8),
                crit:         Color32::from_rgb(0xfe, 0xa7, 0x9f),
            },
            // The default. Sean's Sandbox palette (2026-12-14): neutral grey surfaces, pale-blue accent,
            // a bright border.
            ThemeId::ColdSteel => Self {
                bg:           Color32::from_rgb(0x11, 0x12, 0x12),
                card_bg:      Color32::from_rgb(0x1b, 0x1d, 0x1d),
                card_border:  Color32::from_rgb(0x78, 0x7a, 0x7a),
                titlebar_bg:  Color32::from_rgb(0x24, 0x26, 0x26),
                hover_bg:     Color32::from_rgb(0x66, 0x68, 0x68),
                border:       Color32::from_rgb(0xd0, 0xd3, 0xd3),
                text_primary: Color32::from_rgb(0xe9, 0xe9, 0xe9),
                text_subtle:  Color32::from_rgb(0xaa, 0xb1, 0xb1),
                text_dim:     Color32::from_rgb(0x1b, 0x1d, 0x1d),
                accent:       Color32::from_rgb(0xa8, 0xd2, 0xfe),
                accent_cpu:   Color32::from_rgb(0x7c, 0xbd, 0xff),
                accent_mem:   Color32::from_rgb(0xfb, 0xa1, 0x00),
                accent_gpu:   Color32::from_rgb(0xb6, 0xaa, 0xff),
                accent_net:   Color32::from_rgb(0xbf, 0xbf, 0x00),
                accent_disk:  Color32::from_rgb(0x00, 0xce, 0xe7),
                accent_temp:  Color32::from_rgb(0xff, 0x96, 0x86),
                ok:           Color32::from_rgb(0x71, 0xbf, 0x82),
                warn:         Color32::from_rgb(0xbf, 0xa0, 0x6d),
                crit:         Color32::from_rgb(0xd6, 0x6e, 0x64),
            },
            // Light, the only light theme. Wada combination 200, "Moss Garden" (vault 2026-12-23b): grey stone,
            // moss accent, carmine.
            ThemeId::Jizo => Self {
                bg:           Color32::from_rgb(0xd8, 0xd9, 0xca),
                card_bg:      Color32::from_rgb(0xe4, 0xe5, 0xd8),
                card_border:  Color32::from_rgb(0x59, 0x68, 0x59),
                titlebar_bg:  Color32::from_rgb(0xca, 0xcb, 0xbb),
                hover_bg:     Color32::from_rgb(0x96, 0xb7, 0x95),
                border:       Color32::from_rgb(0x7b, 0x7c, 0x6e),
                text_primary: Color32::from_rgb(0x13, 0x18, 0x0e),
                text_subtle:  Color32::from_rgb(0x45, 0x4c, 0x3f),
                text_dim:     Color32::from_rgb(0xe4, 0xe5, 0xd8),
                accent:       Color32::from_rgb(0x4b, 0x68, 0x4a),
                accent_cpu:   Color32::from_rgb(0x00, 0x5f, 0x5e),
                accent_mem:   Color32::from_rgb(0xad, 0x00, 0x29),
                accent_gpu:   Color32::from_rgb(0x00, 0x57, 0x95),
                accent_net:   Color32::from_rgb(0xa7, 0x00, 0x61),
                accent_disk:  Color32::from_rgb(0x99, 0x00, 0x97),
                accent_temp:  Color32::from_rgb(0x7b, 0x21, 0xbb),
                ok:           Color32::from_rgb(0x06, 0x57, 0x1e),
                warn:         Color32::from_rgb(0x74, 0x47, 0x00),
                crit:         Color32::from_rgb(0x65, 0x04, 0x0f),
            },
            // Near-black with a pink accent.
            ThemeId::HotSteel => Self {
                bg:           Color32::from_rgb(0x0c, 0x0a, 0x0b),
                card_bg:      Color32::from_rgb(0x16, 0x14, 0x14),
                card_border:  Color32::from_rgb(0x75, 0x70, 0x71),
                titlebar_bg:  Color32::from_rgb(0x1e, 0x1c, 0x1d),
                hover_bg:     Color32::from_rgb(0x30, 0x5c, 0x61),
                border:       Color32::from_rgb(0x28, 0x26, 0x26),
                text_primary: Color32::from_rgb(0xdb, 0xd6, 0xd7),
                text_subtle:  Color32::from_rgb(0xa3, 0x9c, 0x9e),
                text_dim:     Color32::from_rgb(0x16, 0x14, 0x14),
                accent:       Color32::from_rgb(0xdf, 0x6a, 0x92),
                accent_cpu:   Color32::from_rgb(0xff, 0x8f, 0xb3),
                accent_mem:   Color32::from_rgb(0xc0, 0xbf, 0x00),
                accent_gpu:   Color32::from_rgb(0xff, 0x97, 0x7d),
                accent_net:   Color32::from_rgb(0x3f, 0xda, 0x50),
                accent_disk:  Color32::from_rgb(0xf8, 0x81, 0xff),
                accent_temp:  Color32::from_rgb(0xf4, 0xa5, 0x00),
                ok:           Color32::from_rgb(0x79, 0xbf, 0x7d),
                warn:         Color32::from_rgb(0xc3, 0x9e, 0x60),
                crit:         Color32::from_rgb(0xd9, 0x70, 0x66),
            },
            // Wada combination 2: Tyrian-blue surfaces, ice-blue accent (2026-12-05).
            ThemeId::Terminal => Self {
                bg:           Color32::from_rgb(0x04, 0x11, 0x1b),
                card_bg:      Color32::from_rgb(0x0b, 0x1a, 0x25),
                card_border:  Color32::from_rgb(0x4a, 0x73, 0x7d),
                titlebar_bg:  Color32::from_rgb(0x13, 0x22, 0x2e),
                hover_bg:     Color32::from_rgb(0x26, 0x51, 0x71),
                border:       Color32::from_rgb(0x1c, 0x2b, 0x37),
                text_primary: Color32::from_rgb(0xe3, 0xf1, 0xf5),
                text_subtle:  Color32::from_rgb(0x95, 0xb8, 0xc1),
                text_dim:     Color32::from_rgb(0x0b, 0x1a, 0x25),
                accent:       Color32::from_rgb(0x80, 0xcb, 0xde),
                accent_cpu:   Color32::from_rgb(0x00, 0xcd, 0xef),
                accent_mem:   Color32::from_rgb(0xff, 0x9e, 0x00),
                accent_gpu:   Color32::from_rgb(0x7d, 0xbc, 0xff),
                accent_net:   Color32::from_rgb(0xcd, 0xba, 0x00),
                accent_disk:  Color32::from_rgb(0x00, 0xdb, 0x6a),
                accent_temp:  Color32::from_rgb(0xff, 0x97, 0x82),
                ok:           Color32::from_rgb(0x79, 0xbf, 0x7d),
                warn:         Color32::from_rgb(0xc3, 0x9e, 0x60),
                crit:         Color32::from_rgb(0xd9, 0x70, 0x66),
            },
            // Dark since 2026-12-18 (Sean's "Washi Dark", from Wada 290): olive-black page, a panel sunk
            // below it, pink accent.
            ThemeId::Washi => Self {
                bg:           Color32::from_rgb(0x1e, 0x18, 0x04),
                card_bg:      Color32::from_rgb(0x07, 0x0f, 0x0a),
                card_border:  Color32::from_rgb(0xa2, 0xa5, 0x7d),
                titlebar_bg:  Color32::from_rgb(0x10, 0x21, 0x17),
                hover_bg:     Color32::from_rgb(0x2d, 0x4f, 0x39),
                border:       Color32::from_rgb(0x1a, 0x2c, 0x20),
                text_primary: Color32::from_rgb(0xb6, 0xbb, 0x97),
                text_subtle:  Color32::from_rgb(0x81, 0x87, 0x87),
                text_dim:     Color32::from_rgb(0x07, 0x0f, 0x0a),
                accent:       Color32::from_rgb(0xe9, 0xb4, 0xb7),
                accent_cpu:   Color32::from_rgb(0xff, 0x93, 0x9d),
                accent_mem:   Color32::from_rgb(0xbb, 0xc1, 0x00),
                accent_gpu:   Color32::from_rgb(0xff, 0x86, 0xdb),
                accent_net:   Color32::from_rgb(0x27, 0xdb, 0x5a),
                accent_disk:  Color32::from_rgb(0xd4, 0x9b, 0xff),
                accent_temp:  Color32::from_rgb(0x00, 0xd1, 0xd5),
                ok:           Color32::from_rgb(0x81, 0xce, 0x92),
                warn:         Color32::from_rgb(0xd8, 0xaa, 0x70),
                crit:         Color32::from_rgb(0xfc, 0xcd, 0xcb),
            },
            // Wada 340 on Cold Steel's lightness (2026-12-15): sea-green accent.
            ThemeId::VerdigrisSteel => Self {
                bg:           Color32::from_rgb(0x10, 0x13, 0x12),
                card_bg:      Color32::from_rgb(0x1a, 0x1d, 0x1d),
                card_border:  Color32::from_rgb(0x77, 0x7b, 0x7a),
                titlebar_bg:  Color32::from_rgb(0x23, 0x26, 0x26),
                hover_bg:     Color32::from_rgb(0x65, 0x69, 0x68),
                border:       Color32::from_rgb(0xcf, 0xd3, 0xd2),
                text_primary: Color32::from_rgb(0xe8, 0xe9, 0xe9),
                text_subtle:  Color32::from_rgb(0xa8, 0xb2, 0xaf),
                text_dim:     Color32::from_rgb(0x1a, 0x1d, 0x1d),
                accent:       Color32::from_rgb(0x95, 0xe7, 0xd4),
                accent_cpu:   Color32::from_rgb(0x00, 0xd3, 0xc7),
                accent_mem:   Color32::from_rgb(0xff, 0x9c, 0x4c),
                accent_gpu:   Color32::from_rgb(0x00, 0xcb, 0xfa),
                accent_net:   Color32::from_rgb(0xdd, 0xb2, 0x00),
                accent_disk:  Color32::from_rgb(0x4b, 0xd9, 0x49),
                accent_temp:  Color32::from_rgb(0xff, 0x90, 0xb1),
                ok:           Color32::from_rgb(0x85, 0xd3, 0x88),
                warn:         Color32::from_rgb(0xbf, 0x84, 0x1e),
                crit:         Color32::from_rgb(0xe7, 0x7e, 0x77),
            },
            // Wada 256 on Cold Steel's lightness (2026-12-15): cinnamon accent.
            ThemeId::CopperSteel => Self {
                bg:           Color32::from_rgb(0x14, 0x11, 0x10),
                card_bg:      Color32::from_rgb(0x1f, 0x1c, 0x1b),
                card_border:  Color32::from_rgb(0x7c, 0x79, 0x77),
                titlebar_bg:  Color32::from_rgb(0x28, 0x25, 0x24),
                hover_bg:     Color32::from_rgb(0x6a, 0x67, 0x65),
                border:       Color32::from_rgb(0xd5, 0xd1, 0xd0),
                text_primary: Color32::from_rgb(0xea, 0xe9, 0xe8),
                text_subtle:  Color32::from_rgb(0xb7, 0xad, 0xaa),
                text_dim:     Color32::from_rgb(0x1f, 0x1c, 0x1b),
                accent:       Color32::from_rgb(0xfb, 0xb9, 0x9f),
                accent_cpu:   Color32::from_rgb(0xff, 0x9b, 0x58),
                accent_mem:   Color32::from_rgb(0x4d, 0xd9, 0x48),
                accent_gpu:   Color32::from_rgb(0xe2, 0xaf, 0x00),
                accent_net:   Color32::from_rgb(0x00, 0xd1, 0xd5),
                accent_disk:  Color32::from_rgb(0xff, 0x8e, 0xb8),
                accent_temp:  Color32::from_rgb(0xaf, 0xc5, 0x00),
                ok:           Color32::from_rgb(0x86, 0xd4, 0x89),
                warn:         Color32::from_rgb(0xbf, 0x84, 0x1d),
                crit:         Color32::from_rgb(0xe8, 0x7f, 0x78),
            },
        }
    }

    /// True for Jizo only (Washi went dark on 2026-12-18): the background is closer to white than to black. `apply` picks
    /// egui's light base from this, so no theme needs a "light" flag.
    pub fn is_light(&self) -> bool {
        luminance(self.bg) > 0.5
    }

    pub fn apply(&self, ctx: &egui::Context) {
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert(
            "JetBrainsMono".to_owned(),
            std::sync::Arc::new(egui::FontData::from_static(include_bytes!(
                "../assets/JetBrainsMono-Regular.ttf"
            ))),
        );
        fonts.font_data.insert(
            "CascadiaMono".to_owned(),
            std::sync::Arc::new(egui::FontData::from_static(include_bytes!(
                "../assets/CascadiaMono.ttf"
            ))),
        );
        // JetBrains Mono as primary monospace (numbers/values), Cascadia as fallback.
        fonts.families.entry(egui::FontFamily::Monospace).or_default().insert(0, "JetBrainsMono".to_owned());
        // Proportional labels use CascadiaMono for a uniform mono aesthetic.
        fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "CascadiaMono".to_owned());
        ctx.set_fonts(fonts);

        let mut style = (*ctx.global_style()).clone();
        let light = self.is_light();
        let mut visuals = if light { Visuals::light() } else { Visuals::dark() };

        visuals.panel_fill = self.bg;
        visuals.window_fill = self.bg;
        visuals.faint_bg_color = self.card_bg;
        visuals.extreme_bg_color = if light { self.bg } else { Color32::from_rgb(3, 4, 8) };
        visuals.window_shadow = egui::Shadow::NONE;
        visuals.popup_shadow = egui::Shadow::NONE;

        visuals.widgets.noninteractive.bg_fill = self.card_bg;
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, self.text_subtle);
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, self.card_border);
        visuals.widgets.noninteractive.corner_radius = CornerRadius::same(4);
        visuals.widgets.noninteractive.expansion = 0.0;

        visuals.widgets.inactive.bg_fill = self.card_bg;
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, self.text_subtle);
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, self.card_border);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(4);
        visuals.widgets.inactive.expansion = 0.0;

        visuals.widgets.hovered.bg_fill = self.hover_bg;
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, self.accent);
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, self.accent);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(4);
        visuals.widgets.hovered.expansion = 0.0;                     // NEVER > 0 — causes layout shift/bounce

        visuals.widgets.active.bg_fill = self.hover_bg;
        visuals.widgets.active.fg_stroke = Stroke::new(1.0, self.accent);
        visuals.widgets.active.bg_stroke = Stroke::new(1.0, self.accent);
        visuals.widgets.active.corner_radius = CornerRadius::same(4);
        visuals.widgets.active.expansion = 0.0;                      // NEVER > 0 — causes layout shift/bounce

        visuals.widgets.open.bg_fill = self.hover_bg;
        visuals.widgets.open.fg_stroke = Stroke::new(1.0, self.accent);
        visuals.widgets.open.bg_stroke = Stroke::new(1.0, self.accent); // match other states — prevents open-state bounce
        visuals.widgets.open.corner_radius = CornerRadius::same(4);
        visuals.widgets.open.expansion = 0.0;

        // egui fills a plain button, a combo box and a grid's header band from weak_bg_fill, not
        // bg_fill: the same palette colours, or they stay egui's grey (vault 2026-12-17).
        let w = &mut visuals.widgets;
        for s in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
            s.weak_bg_fill = s.bg_fill;
        }

        visuals.override_text_color = Some(self.text_primary);
        // Hint text and ui.weak(): egui's text at 60 percent fell under 4.5:1 on the light theme.
        visuals.weak_text_color = Some(self.text_subtle);
        // ui.code sits on the track, as a plain button does (0.38 moved code_bg_color here).
        visuals.code.bg_color = self.titlebar_bg;
        // Popups, menus, tooltips and windows: outlined in the palette's border, with an accent cursor.
        visuals.window_stroke = Stroke::new(1.0, self.border);
        visuals.text_cursor.stroke = Stroke::new(2.0, self.accent);

        style.visuals = visuals;
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.window_margin = Margin::same(0);
        style.spacing.button_padding = egui::vec2(8.0, 4.0);

        // egui keeps a light and a dark style, and `set_global_style` writes only the one in use. Without
        // this, Windows in light mode shows egui's plain look instead of the theme.
        ctx.set_theme(egui::ThemePreference::Dark);
        ctx.set_global_style(style);
    }
}

/// WCAG 2.x relative luminance.
fn luminance(c: Color32) -> f64 {
    let lin = |v: u8| {
        let s = f64::from(v) / 255.0;
        if s <= 0.040_45 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
}

/// WCAG 2.x contrast ratio, 1.0 to 21.0.
pub fn contrast(a: Color32, b: Color32) -> f64 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::{contrast, Theme, ThemeId};
    use egui::Color32;

    /// The vault's minimums on every surface (body text 7:1, muted and status text 4.5:1, the accent
    /// 3:1), plus 4.5:1 for the metric accents on the surfaces they are drawn on (cards and window;
    /// they are text here, not only strokes) and for body text on the hover/selection fill.
    #[test]
    fn every_theme_meets_contrast_minimums() {
        let mut failures = Vec::new();
        for &id in ThemeId::ALL {
            let t = Theme::from_id(id);
            let all = [("bg", t.bg), ("card_bg", t.card_bg), ("titlebar_bg", t.titlebar_bg)];
            let cards = &all[..2];
            let mut check = |token: &str, fg: Color32, min: f64, surfaces: &[(&str, Color32)]| {
                for &(surface, bg) in surfaces {
                    let ratio = contrast(fg, bg);
                    if ratio < min {
                        failures.push(format!("{}: {token} on {surface} = {ratio:.2} < {min}", id.label()));
                    }
                }
            };
            check("text_primary", t.text_primary, 7.0, &all);
            check("text_subtle", t.text_subtle, 4.5, &all);
            check("accent", t.accent, 3.0, &all);
            check("card_border", t.card_border, 3.0, &all);
            check("ok", t.ok, 4.5, &all);
            check("warn", t.warn, 4.5, &all);
            check("crit", t.crit, 4.5, &all);
            check("text_primary", t.text_primary, 4.5, &[("hover_bg", t.hover_bg)]);
            for (token, fg) in [
                ("accent_cpu", t.accent_cpu),
                ("accent_mem", t.accent_mem),
                ("accent_gpu", t.accent_gpu),
                ("accent_net", t.accent_net),
                ("accent_disk", t.accent_disk),
                ("accent_temp", t.accent_temp),
            ] {
                check(token, fg, 4.5, cards);
            }
        }
        assert!(failures.is_empty(), "contrast failures:
{}", failures.join("
"));
    }

    /// Pins the formula to published values, so a broken `contrast` cannot pass the gate above.
    #[test]
    fn contrast_matches_wcag_reference_values() {
        assert!((contrast(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 1e-9);
        assert!((contrast(Color32::from_rgb(0x77, 0x77, 0x77), Color32::WHITE) - 4.48).abs() < 0.01);
    }

    #[test]
    fn only_jizo_gets_the_light_base() {
        for &id in ThemeId::ALL {
            assert_eq!(
                Theme::from_id(id).is_light(),
                matches!(id, ThemeId::Jizo),
                "{}",
                id.label()
            );
        }
    }

    #[test]
    fn all_lists_every_variant_once_including_the_default() {
        let mut labels: Vec<_> = ThemeId::ALL.iter().map(|t| t.label()).collect();
        labels.sort_unstable();
        labels.dedup();
        assert_eq!(labels.len(), 10);
        assert!(ThemeId::ALL.contains(&ThemeId::default()));
    }

    /// DarkRoom is the default in every BagPipes app (vault, 2026-12-23; Cold Steel before). Changing it
    /// changes what every new install and every Reset looks like.
    #[test]
    fn the_default_theme_is_darkroom() {
        assert!(ThemeId::default() == ThemeId::DarkRoom);
    }

    /// Saved `theme_id` values are variant names, so the two added themes must not rename or
    /// reorder the older ones, and an old file naming Terminal or Washi still loads it.
    #[test]
    fn saved_theme_names_still_load() {
        for (json, id) in [
            ("\"Terminal\"", ThemeId::Terminal),
            ("\"Washi\"", ThemeId::Washi),
            ("\"CopperSteel\"", ThemeId::CopperSteel),
            ("\"DarkRoom\"", ThemeId::DarkRoom),
            // DarkRoom replaced Kasane (vault 2026-12-20): a user on Kasane keeps a theme, not the default.
            ("\"Kasane\"", ThemeId::DarkRoom),
        ] {
            assert!(serde_json::from_str::<ThemeId>(json).ok() == Some(id), "{json}");
        }
    }

    fn metrics(t: &Theme) -> [Color32; 6] {
        [t.accent_cpu, t.accent_mem, t.accent_gpu, t.accent_net, t.accent_disk, t.accent_temp]
    }

    /// OKLab distance, the vault's measure for "too close to tell apart" (BS-Themes `workbench::distance`).
    fn distance(a: Color32, b: Color32) -> f64 {
        fn oklab(c: Color32) -> [f64; 3] {
            let lin = |v: u8| {
                let s = f64::from(v) / 255.0;
                if s <= 0.040_45 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
            };
            let (r, g, b) = (lin(c.r()), lin(c.g()), lin(c.b()));
            let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
            let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
            let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
            [
                0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s,
                1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s,
                0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s,
            ]
        }
        let (p, q) = (oklab(a), oklab(b));
        ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2)).sqrt()
    }

    /// Each theme's six card colours can be told apart, and none is close to `warn` or `crit`, which
    /// replace it under load: the change has to show.
    #[test]
    fn card_colours_are_distinct_and_clear_of_warn_and_crit() {
        let mut failures = Vec::new();
        for &id in ThemeId::ALL {
            let t = Theme::from_id(id);
            let m = metrics(&t);
            for (i, &a) in m.iter().enumerate() {
                for &b in &m[i + 1..] {
                    let d = distance(a, b);
                    if d < 0.05 {
                        failures.push(format!("{}: two card colours {d:.3} apart", id.label()));
                    }
                }
                for (name, s) in [("warn", t.warn), ("crit", t.crit)] {
                    let d = distance(a, s);
                    if d < 0.09 {
                        failures.push(format!("{}: a card colour is {d:.3} from {name}", id.label()));
                    }
                }
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    /// The point of per-theme card colours: no two themes share a set, as the nine dark ones did.
    #[test]
    fn every_theme_has_its_own_card_colours() {
        for (i, &a) in ThemeId::ALL.iter().enumerate() {
            for &b in &ThemeId::ALL[i + 1..] {
                assert!(
                    metrics(&Theme::from_id(a)) != metrics(&Theme::from_id(b)),
                    "{} and {} share card colours",
                    a.label(),
                    b.label()
                );
            }
        }
    }

    /// Following Windows would show egui's own style whenever Windows is in the other mode.
    #[test]
    fn the_theme_does_not_follow_windows_light_or_dark_setting() {
        let ctx = egui::Context::default();
        Theme::from_id(ThemeId::default()).apply(&ctx);
        assert_eq!(ctx.options(|o| o.theme_preference), egui::ThemePreference::Dark);
    }
}
