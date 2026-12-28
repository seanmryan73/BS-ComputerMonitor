// Author  : Sean Ryan
// Company : BagPipes

//! Colour palette and egui style configuration.

use egui::{Color32, CornerRadius, Margin, Stroke, Visuals};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub enum ThemeId {
    CoralStorm,
    Shibui,
    Kasane,
    /// The default, as in every BagPipes app (Sean, 2026-12-15; Terminal was until then).
    #[default]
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
            ThemeId::Kasane     => "Kasane",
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
        ThemeId::Kasane,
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

// Palettes are the vault's Theme-Palettes-and-Templates.md table as of 2026-12-18d, mapped onto this
// app's fields the same way for every theme: bg = background, card_bg = text_dim = panel,
// titlebar_bg = slider_track, card_border = widget_border, hover_bg = selection_bg, border = border,
// text_primary = text, text_subtle = text_muted, ok/warn/crit = success/warning/error.
//
// The metric accents are this app's own and are drawn as text on cards and the window, so they must
// reach 4.5:1 on bg and card_bg. The dark themes share the neon set below, with a few reds lifted per
// theme where a surface is too light for them; Jizo, the one light theme, has a darker set of the same hues.
const ACCENT_CPU:  Color32 = Color32::from_rgb(0xff, 0x55, 0x33);
const ACCENT_MEM:  Color32 = Color32::from_rgb(0x00, 0xff, 0xdd);
const ACCENT_GPU:  Color32 = Color32::from_rgb(0xff, 0x88, 0x66);
const ACCENT_NET:  Color32 = Color32::from_rgb(0x00, 0xdd, 0xbb);
const ACCENT_DISK: Color32 = Color32::from_rgb(0xff, 0x44, 0x22);
const ACCENT_TEMP: Color32 = Color32::from_rgb(0xff, 0x22, 0x00);

const LIGHT_CPU:  Color32 = Color32::from_rgb(0x9f, 0x35, 0x20);
const LIGHT_MEM:  Color32 = Color32::from_rgb(0x00, 0x65, 0x57);
const LIGHT_GPU:  Color32 = Color32::from_rgb(0x87, 0x48, 0x36);
const LIGHT_NET:  Color32 = Color32::from_rgb(0x00, 0x66, 0x56);
const LIGHT_DISK: Color32 = Color32::from_rgb(0xa7, 0x2d, 0x16);
const LIGHT_TEMP: Color32 = Color32::from_rgb(0xb2, 0x18, 0x00);

impl Default for Theme {
    fn default() -> Self { Self::from_id(ThemeId::default()) }
}

impl Theme {
    pub fn from_id(id: ThemeId) -> Self {
        match id {
            // Dark teal. Temperature lifted: the shared red is 4.32:1 on this background.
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
                accent_cpu:   ACCENT_CPU,
                accent_mem:   ACCENT_MEM,
                accent_gpu:   ACCENT_GPU,
                accent_net:   ACCENT_NET,
                accent_disk:  ACCENT_DISK,
                accent_temp:  Color32::from_rgb(0xff, 0x39, 0x1b),
                ok:           Color32::from_rgb(0xa2, 0xd3, 0xa3),
                warn:         Color32::from_rgb(0xe3, 0xbe, 0x8c),
                crit:         Color32::from_rgb(0xd2, 0x91, 0x90),
            },
            // Deep green (2026-10-11b, restored 2026-12-03). Its background is the lightest of the dark
            // themes, so the disk and temperature reds are lifted to reach 4.5:1.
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
                accent_cpu:   ACCENT_CPU,
                accent_mem:   ACCENT_MEM,
                accent_gpu:   ACCENT_GPU,
                accent_net:   ACCENT_NET,
                accent_disk:  Color32::from_rgb(0xff, 0x55, 0x36),
                accent_temp:  Color32::from_rgb(0xff, 0x55, 0x3b),
                ok:           Color32::from_rgb(0x56, 0xdc, 0x5d),
                warn:         Color32::from_rgb(0xdc, 0xb1, 0x56),
                crit:         Color32::from_rgb(0xe5, 0x80, 0x80),
            },
            // Neutral grey with an orchid accent. Temperature lifted to reach 4.5:1 on the panel.
            ThemeId::Kasane => Self {
                bg:           Color32::from_rgb(0x17, 0x18, 0x18),
                card_bg:      Color32::from_rgb(0x22, 0x24, 0x24),
                card_border:  Color32::from_rgb(0x6c, 0x80, 0x7f),
                titlebar_bg:  Color32::from_rgb(0x2b, 0x2d, 0x2d),
                hover_bg:     Color32::from_rgb(0x51, 0x3c, 0x4a),
                border:       Color32::from_rgb(0x3a, 0x3c, 0x3c),
                text_primary: Color32::from_rgb(0xea, 0xeb, 0xeb),
                text_subtle:  Color32::from_rgb(0xaa, 0xb1, 0xb0),
                text_dim:     Color32::from_rgb(0x22, 0x24, 0x24),
                accent:       Color32::from_rgb(0xb8, 0x81, 0xa7),
                accent_cpu:   ACCENT_CPU,
                accent_mem:   ACCENT_MEM,
                accent_gpu:   ACCENT_GPU,
                accent_net:   ACCENT_NET,
                accent_disk:  ACCENT_DISK,
                accent_temp:  Color32::from_rgb(0xff, 0x48, 0x2b),
                ok:           Color32::from_rgb(0x69, 0xc1, 0x7e),
                warn:         Color32::from_rgb(0xb6, 0x95, 0x5e),
                crit:         Color32::from_rgb(0xdc, 0xaf, 0xac),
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
                accent_cpu:   ACCENT_CPU,
                accent_mem:   ACCENT_MEM,
                accent_gpu:   ACCENT_GPU,
                accent_net:   ACCENT_NET,
                accent_disk:  ACCENT_DISK,
                accent_temp:  Color32::from_rgb(0xff, 0x48, 0x2b), // lifted: the shared red is 4.42:1 on this panel
                ok:           Color32::from_rgb(0x71, 0xbf, 0x82),
                warn:         Color32::from_rgb(0xbf, 0xa0, 0x6d),
                crit:         Color32::from_rgb(0xd6, 0x6e, 0x64),
            },
            // Light. Wada combination 295: straw yellow and ultramarine (2026-12-05b).
            ThemeId::Jizo => Self {
                bg:           Color32::from_rgb(0xd9, 0xd6, 0x9c),
                card_bg:      Color32::from_rgb(0xdf, 0xdd, 0xb6),
                card_border:  Color32::from_rgb(0x36, 0x64, 0x8f),
                titlebar_bg:  Color32::from_rgb(0xd9, 0xc0, 0x9f),
                hover_bg:     Color32::from_rgb(0x99, 0xb4, 0xd0),
                border:       Color32::from_rgb(0xc8, 0xb0, 0x91),
                text_primary: Color32::from_rgb(0x1e, 0x0e, 0x3f),
                text_subtle:  Color32::from_rgb(0x22, 0x50, 0x79),
                text_dim:     Color32::from_rgb(0xdf, 0xdd, 0xb6),
                accent:       Color32::from_rgb(0x00, 0x6e, 0xb8),
                accent_cpu:   LIGHT_CPU,
                accent_mem:   LIGHT_MEM,
                accent_gpu:   LIGHT_GPU,
                accent_net:   LIGHT_NET,
                accent_disk:  LIGHT_DISK,
                accent_temp:  LIGHT_TEMP,
                ok:           Color32::from_rgb(0x00, 0x5c, 0x27),
                warn:         Color32::from_rgb(0x6f, 0x47, 0x00),
                crit:         Color32::from_rgb(0x61, 0x00, 0x12),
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
                accent_cpu:   ACCENT_CPU,
                accent_mem:   ACCENT_MEM,
                accent_gpu:   ACCENT_GPU,
                accent_net:   ACCENT_NET,
                accent_disk:  ACCENT_DISK,
                accent_temp:  ACCENT_TEMP,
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
                accent_cpu:   ACCENT_CPU,
                accent_mem:   ACCENT_MEM,
                accent_gpu:   ACCENT_GPU,
                accent_net:   ACCENT_NET,
                accent_disk:  ACCENT_DISK,
                accent_temp:  ACCENT_TEMP,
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
                accent_cpu:   ACCENT_CPU,
                accent_mem:   ACCENT_MEM,
                accent_gpu:   ACCENT_GPU,
                accent_net:   ACCENT_NET,
                accent_disk:  ACCENT_DISK,
                accent_temp:  ACCENT_TEMP,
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
                accent_cpu:   ACCENT_CPU,
                accent_mem:   ACCENT_MEM,
                accent_gpu:   ACCENT_GPU,
                accent_net:   ACCENT_NET,
                accent_disk:  ACCENT_DISK,
                accent_temp:  Color32::from_rgb(0xff, 0x48, 0x2b), // lifted: the shared red is 4.42:1 on this panel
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
                accent_cpu:   ACCENT_CPU,
                accent_mem:   ACCENT_MEM,
                accent_gpu:   ACCENT_GPU,
                accent_net:   ACCENT_NET,
                accent_disk:  ACCENT_DISK,
                accent_temp:  Color32::from_rgb(0xff, 0x48, 0x2b), // lifted: the shared red is 4.42:1 on this panel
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

    /// Cold Steel is the default in every BagPipes app (Sean, 2026-12-15, ending this app's
    /// Terminal exception). Changing it changes what every new install and every Reset looks like.
    #[test]
    fn the_default_theme_is_cold_steel() {
        assert!(ThemeId::default() == ThemeId::ColdSteel);
    }

    /// Saved `theme_id` values are variant names, so the two added themes must not rename or
    /// reorder the older ones, and an old file naming Terminal or Washi still loads it.
    #[test]
    fn saved_theme_names_still_load() {
        for (json, id) in [
            ("\"Terminal\"", ThemeId::Terminal),
            ("\"Washi\"", ThemeId::Washi),
            ("\"CopperSteel\"", ThemeId::CopperSteel),
        ] {
            assert!(serde_json::from_str::<ThemeId>(json).ok() == Some(id), "{json}");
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
