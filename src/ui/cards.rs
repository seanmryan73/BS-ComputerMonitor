// Author  : Sean Ryan
// Company : BagPipes

//! Compact metric cards — fill bar, mini sparkline, peak tick, pulse animation.

use egui::{Align, Align2, Color32, CornerRadius, FontFamily, FontId, Layout, Rect, Sense, Ui, Vec2};

use crate::{
    app::{CardVisibility, MonitorApp},
    models::{fmt_bytes, fmt_bps_parts, FpsSnapshot, HudMode, PingSnapshot, ProcEntry, SystemSnapshot},
};

use super::widgets::{bar_fill_gradient, glow_card, mini_sparkline};

// ── Grid entry point ──────────────────────────────────────────────────────────

pub fn show_grid(
    app: &mut MonitorApp,
    ui: &mut Ui,
    snap: &SystemSnapshot,
    fps: &FpsSnapshot,
    ping: &PingSnapshot,
    vis: &CardVisibility,
) {
    let st = Style { font_size: vis.compact_font_size, mode: vis.hud_mode };
    ui.spacing_mut().item_spacing.y = 2.0;

    {
        let hist = app.hist_cpu.as_vec();
        compact_row(ui, &app.theme, st, Row {
            label: "CPU", accent: app.theme.accent_cpu,
            val: &compact_cpu_val(snap), val_color: compact_cpu_color(app, snap),
            fill_pct: Some(snap.cpu.total_usage), sub: &compact_cpu_sub(snap),
            spark: &hist, spark_max: 100.0, peak_pct: Some(app.peak_cpu),
        });
    }
    {
        let hist = app.hist_mem.as_vec();
        compact_row(ui, &app.theme, st, Row {
            label: "MEM", accent: app.theme.accent_mem,
            val: &compact_mem_val(snap), val_color: compact_mem_color(app, snap),
            fill_pct: Some(snap.memory.usage_percent()), sub: &compact_mem_sub(snap),
            spark: &hist, spark_max: 100.0, peak_pct: Some(app.peak_mem),
        });
    }
    // The TOP rows sit next to the totals they break down.
    draw_card_anim(ui, app, 6, |ui, app| top_row(ui, app, snap, TopKind::Cpu, st));
    draw_card_anim(ui, app, 7, |ui, app| top_row(ui, app, snap, TopKind::Mem, st));
    draw_card_anim(ui, app, 0, |ui, app| {
        let val  = compact_fps_val(fps);
        let col  = compact_fps_color(app, fps);
        let sub  = compact_fps_sub(fps);
        // Always reserve bar space (0% when idle) so the row height never
        // changes as fps_gaming() flickers — that was making the cards
        // below FPS visibly bounce.
        let bar  = Some(if fps_gaming(fps) { (fps.fps / 120.0 * 100.0).clamp(0.0, 100.0) } else { 0.0 });
        let hist = app.hist_fps.as_vec();
        let top  = ui.cursor().top();
        compact_row(ui, &app.theme, st, Row {
            label: "FPS", accent: app.theme.accent_net, val: &val, val_color: col,
            fill_pct: bar, sub: &sub, spark: &hist, spark_max: 120.0, peak_pct: None,
        });
        if fps_gaming(fps) && !fps.window_title.is_empty() {
            let rect = Rect::from_min_max(
                egui::pos2(ui.max_rect().left(), top),
                egui::pos2(ui.max_rect().right(), ui.cursor().top()),
            );
            let hint = if fps.low_1pct_fps.is_some() {
                format!("{}\n1% low: frame rate of the slowest 1% of recent frames", fps.window_title)
            } else {
                format!("{}\n1% low needs the app to run as Administrator", fps.window_title)
            };
            ui.interact(rect, ui.scope_id().with("fps_title"), Sense::hover()).on_hover_text(hint);
        }
    });
    draw_card_anim(ui, app, 1, |ui, app| {
        let val  = compact_gpu_val(snap);
        let col  = compact_gpu_color(app, snap);
        let sub  = compact_gpu_sub(snap);
        let bar  = snap.gpu.utilization_percent.filter(|_| snap.gpu.available);
        let hist = app.hist_gpu.as_vec();
        let peak = if snap.gpu.available { Some(app.peak_gpu) } else { None };
        compact_row(ui, &app.theme, st, Row {
            label: "GPU", accent: app.theme.accent_gpu, val: &val, val_color: col,
            fill_pct: bar, sub: &sub, spark: &hist, spark_max: 100.0, peak_pct: peak,
        });
    });
    draw_card_anim(ui, app, 2, |ui, app| {
        let val     = compact_net_val(snap);
        let sub     = compact_net_sub(snap);
        let cap_bps = vis.net_cap_mbps * 125_000.0_f32;
        let rx_pct  = (snap.network.total_rx_bps as f32 / cap_bps * 100.0).clamp(0.0, 100.0);
        let col = if rx_pct >= 90.0      { app.theme.crit }
                  else if rx_pct >= 70.0 { app.theme.warn }
                  else                   { app.theme.accent_net };
        let hist     = app.hist_rx.as_vec();
        let hist_max = hist.iter().cloned().fold(cap_bps as f64, f64::max);
        let peak_pct = (app.peak_net_rx / cap_bps * 100.0).clamp(0.0, 100.0);
        compact_row(ui, &app.theme, st, Row {
            label: "NET", accent: app.theme.accent_net, val: &val, val_color: col,
            fill_pct: Some(rx_pct), sub: &sub, spark: &hist, spark_max: hist_max as f32,
            peak_pct: Some(peak_pct),
        });
    });
    draw_card_anim(ui, app, 3, |ui, app| {
        let val  = compact_disk_val(snap);
        let col  = compact_disk_color(app, snap);
        let sub  = compact_disk_sub(snap);
        let bar  = snap.system_disk().map(|d| d.usage_percent());
        let hist = app.hist_disk.as_vec();
        let top  = ui.cursor().top();
        compact_row(ui, &app.theme, st, Row {
            label: "DISK", accent: app.theme.accent_disk, val: &val, val_color: col,
            fill_pct: bar, sub: &sub, spark: &hist, spark_max: 100.0, peak_pct: Some(app.peak_disk),
        });
        // Every drive on hover; the card itself shows the Windows drive.
        if snap.disks.len() > 1 {
            let rect = Rect::from_min_max(
                egui::pos2(ui.max_rect().left(), top),
                egui::pos2(ui.max_rect().right(), ui.cursor().top()),
            );
            let theme = &app.theme;
            ui.interact(rect, ui.scope_id().with("disk_list"), Sense::hover())
                .on_hover_ui(|ui| disk_tooltip(ui, theme, snap));
        }
    });
    draw_card_anim(ui, app, 4, |ui, app| {
        let val  = compact_temp_val(snap);
        let col  = compact_temp_color(app, snap);
        let sub  = match snap.temps.gpu_celsius {
            Some(t) => format!("GPU  {t:.0}°C"),
            None if snap.temps.cpu_celsius.is_some() => format!("peak  {:.0}°C", app.peak_temp),
            None => "no sensor".into(),
        };
        let bar  = snap.temps.cpu_celsius.map(|t| t.clamp(0.0, 100.0));
        let hist = app.hist_temp_cpu.as_vec();
        let peak = snap.temps.cpu_celsius.map(|_| app.peak_temp);
        compact_row(ui, &app.theme, st, Row {
            label: "TEMP", accent: app.theme.accent_temp, val: &val, val_color: col,
            fill_pct: bar, sub: &sub, spark: &hist, spark_max: 100.0, peak_pct: peak,
        });
    });
    draw_card_anim(ui, app, 5, |ui, app| {
        let val  = compact_ping_val(ping);
        let col  = compact_ping_color(app, ping);
        let sub  = compact_ping_sub(ping);
        // Scale gauge 0–200 ms; clamp so > 200 ms just pegs the bar.
        let bar  = ping.latency_ms.map(|ms| (ms as f32 / 200.0 * 100.0).clamp(0.0, 100.0));
        let hist = app.hist_ping.as_vec();
        compact_row(ui, &app.theme, st, Row {
            label: "PING", accent: app.theme.accent_net, val: &val, val_color: col,
            fill_pct: bar, sub: &sub, spark: &hist, spark_max: 200.0, peak_pct: None,
        });
    });
}

/// Render an optional card with a height-collapse animation.
///
/// `slot` indexes [fps=0, gpu=1, net=2, disk=3, temp=4, ping=5, top_cpu=6, top_mem=7].
fn draw_card_anim<F>(ui: &mut Ui, app: &mut MonitorApp, slot: usize, draw_fn: F)
where
    F: FnOnce(&mut Ui, &mut MonitorApp),
{
    let scale    = app.card_anim.scale[slot];
    let stored_h = app.card_anim.height[slot];

    if scale <= 0.001 { return; }

    if scale >= 0.999 {
        let top = ui.cursor().top();
        draw_fn(ui, app);
        let spacing = ui.spacing().item_spacing.y;
        let h = (ui.cursor().top() - top - spacing).max(0.0);
        if h > 4.0 { app.card_anim.height[slot] = h; }
    } else {
        let alloc_h = (stored_h * scale).max(1.0);
        let avail_w = ui.available_width();
        let (clip_rect, _) = ui.allocate_exact_size(Vec2::new(avail_w, alloc_h), Sense::hover());
        let full_rect = Rect::from_min_size(clip_rect.min, Vec2::new(avail_w, stored_h));
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(full_rect)
                .layout(Layout::top_down(Align::LEFT))
                .id_salt(slot),
        );
        child.set_clip_rect(child.clip_rect().intersect(clip_rect));
        draw_fn(&mut child, app);
    }
}

// ── Compact row ───────────────────────────────────────────────────────────────

/// How every card is drawn this frame.
#[derive(Clone, Copy)]
pub(super) struct Style {
    pub font_size: f32,
    pub mode: HudMode,
}

/// One card's content.
struct Row<'a> {
    label: &'a str,
    accent: Color32,
    val: &'a str,
    val_color: Color32,
    /// 0–100 fill bar; None = no bar.
    fill_pct: Option<f32>,
    /// Secondary info; "" = none.
    sub: &'a str,
    /// History for the mini sparkline; &[] = none.
    spark: &'a [f64],
    /// Normalisation ceiling for the sparkline.
    spark_max: f32,
    /// Session peak 0–100, a tick on the fill bar.
    peak_pct: Option<f32>,
}

fn compact_row(ui: &mut Ui, theme: &crate::theme::Theme, st: Style, row: Row) {
    const BAR_H:  f32 = 3.0;
    const BAR_GAP: f32 = 4.0;

    let Row { label, accent, val, val_color, fill_pct, sub: sub_label, spark: spark_data, spark_max, peak_pct } = row;
    let font_size = st.font_size;
    let show_bar = st.mode.shows_bar();
    let top_y = ui.cursor().top();

    glow_card(ui, theme, accent, |ui| {
        let has_sub = st.mode.shows_detail() && !sub_label.is_empty();

        // Bar space is always reserved (even with no bar) so every row has the
        // same height — keeps compact_window_height exact and stops rows
        // bouncing when a sensor appears/disappears. Minimal draws no bar.
        let bar_reserve = if show_bar { BAR_H + BAR_GAP } else { 0.0 };
        let row_h = st.mode.row_height(font_size, has_sub);

        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), row_h), Sense::hover());
        let p = ui.painter();

        let content_bot = rect.max.y - bar_reserve;
        let cy = (rect.min.y + content_bot) * 0.5;

        // Left accent spine
        let spine_h = (font_size * 0.65).clamp(12.0, 28.0);
        p.rect_filled(
            egui::Rect::from_center_size(egui::pos2(rect.min.x + 1.5, cy), Vec2::new(3.0, spine_h)),
            CornerRadius::same(2),
            accent,
        );

        // Mini sparkline — trend ghost in the right zone, drawn before text so it sits behind
        if st.mode.shows_detail() && spark_data.len() >= 2 && spark_max > 0.0 {
            let spark_x0 = rect.min.x + rect.width() * 0.25;
            let spark_rect = egui::Rect::from_min_max(
                egui::pos2(spark_x0, rect.min.y + 2.0),
                egui::pos2(rect.max.x - 4.0, content_bot - 2.0),
            );
            if spark_rect.width() > 10.0 && spark_rect.height() > 4.0 {
                mini_sparkline(p, spark_rect, spark_data, spark_max, val_color);
            }
        }

        // Label + optional sub-label stacked on the left
        let tx = rect.min.x + 11.0;
        if has_sub {
            p.text(egui::pos2(tx, cy - 7.0), Align2::LEFT_CENTER, label,
                FontId::new(10.5, FontFamily::Monospace), accent);
            p.text(egui::pos2(tx, cy + 7.0), Align2::LEFT_CENTER, sub_label,
                FontId::new(9.5, FontFamily::Proportional), theme.text_subtle);
        } else {
            p.text(egui::pos2(tx, cy), Align2::LEFT_CENTER, label,
                FontId::new(10.5, FontFamily::Monospace), accent);
        }

        // Value — right-aligned, neon glow
        let vp  = egui::pos2(rect.max.x - 4.0, cy);
        let fid = FontId::new(font_size, FontFamily::Monospace);
        let [r, g, b, _] = val_color.to_array();
        let halo = Color32::from_rgba_unmultiplied(r, g, b, 18);
        for (dx, dy) in [(-1.0f32, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
            p.text(egui::pos2(vp.x + dx, vp.y + dy), Align2::RIGHT_CENTER, val, fid.clone(), halo);
        }
        p.text(vp, Align2::RIGHT_CENTER, val, fid, val_color);

        // Fill bar
        if let Some(pct) = fill_pct.filter(|_| show_bar) {
            let bar_top = rect.max.y - BAR_H;
            let bar_bot = rect.max.y;
            let full = egui::Rect::from_min_max(
                egui::pos2(rect.min.x, bar_top),
                egui::pos2(rect.max.x, bar_bot),
            );
            p.rect_filled(full, CornerRadius::same(2),
                Color32::from_rgba_unmultiplied(r, g, b, 22));
            let fill_w = rect.width() * (pct / 100.0).clamp(0.0, 1.0);
            if fill_w > 0.5 {
                let fill_rect = egui::Rect::from_min_max(
                    egui::pos2(rect.min.x, bar_top),
                    egui::pos2(rect.min.x + fill_w, bar_bot),
                );
                let left_col  = Color32::from_rgba_unmultiplied(r, g, b, 190);
                let right_col = Color32::from_rgba_unmultiplied(
                    (r as u32 * 50 / 100).min(255) as u8,
                    (g as u32 * 60 / 100).min(255) as u8,
                    (b as u32 * 55 / 100).min(255) as u8,
                    110,
                );
                bar_fill_gradient(p, fill_rect, left_col, right_col);
            }
            // Session peak tick
            if let Some(peak) = peak_pct {
                let peak_x = rect.min.x + rect.width() * (peak / 100.0).clamp(0.0, 1.0);
                if peak_x > rect.min.x + 2.0 {
                    p.rect_filled(
                        egui::Rect::from_min_max(
                            egui::pos2(peak_x - 1.0, bar_top - 1.0),
                            egui::pos2(peak_x + 1.0, bar_bot + 1.0),
                        ),
                        CornerRadius::ZERO,
                        // Text colour, not white: white vanishes on the light themes.
                        Color32::from_rgba_unmultiplied(
                            theme.text_primary.r(), theme.text_primary.g(), theme.text_primary.b(), 200),
                    );
                }
            }
        }
    });

    // The card is painted text, so a screen reader sees nothing unless it gets a label node
    // (vault Egui-UI-Standards § Accessibility). Costs nothing until a reader connects.
    {
        let bot_y = (ui.cursor().top() - ui.spacing().item_spacing.y).max(top_y + 1.0);
        let card_rect = egui::Rect::from_min_max(
            egui::pos2(ui.max_rect().left(), top_y),
            egui::pos2(ui.max_rect().right(), bot_y),
        );
        let spoken = spoken_label(label, val, sub_label);
        ui.interact(card_rect, ui.scope_id().with(("card_a11y", label)), Sense::hover())
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &spoken));
    }

    // Threshold pulse — animated glow rings in warn/crit state
    let is_warn = val_color == theme.warn;
    let is_crit = val_color == theme.crit;
    if is_warn || is_crit {
        let bot_y = (ui.cursor().top() - ui.spacing().item_spacing.y).max(top_y + 1.0);
        let card_rect = egui::Rect::from_min_max(
            egui::pos2(ui.max_rect().left(), top_y),
            egui::pos2(ui.max_rect().right(), bot_y),
        );
        let t = ui.ctx().input(|i| i.time) as f32;
        let freq = if is_crit { 1.8_f32 } else { 1.0 };
        let wave = (t * freq * std::f32::consts::TAU).sin() * 0.5 + 0.5;
        let [r, g, b, _] = val_color.to_array();
        let max_a = if is_crit { 80u8 } else { 50u8 };
        let alpha = (wave * max_a as f32) as u8 + if is_crit { 15u8 } else { 8u8 };

        let painter = ui.painter();
        for i in 1u8..=3 {
            let a = (alpha as u32 * 3 / (i as u32 * i as u32 + 2)).min(255) as u8;
            if a > 1 {
                let spread = i as f32 * 1.8;
                painter.rect_stroke(
                    card_rect.expand(spread),
                    CornerRadius::from(7.0 + spread),
                    egui::Stroke::new(1.2, Color32::from_rgba_unmultiplied(r, g, b, a)),
                    egui::StrokeKind::Middle,
                );
            }
        }
        // ~10 fps is plenty for a 1 Hz pulse; see AMBIENT_REPAINT for why it isn't shorter.
        ui.ctx().request_repaint_after(crate::app::AMBIENT_REPAINT);
    }
}

/// What a screen reader says for a card: "CPU 17.8 percent, 2.1 GHz, 16c". Symbols a reader
/// skips or misreads are spelled out; the sub-line is included even in modes that hide it.
fn spoken_label(label: &str, val: &str, sub: &str) -> String {
    let speak = |s: &str| {
        s.replace("°C", " degrees Celsius")
            .replace('%', " percent")
            .replace('↓', "down ")
            .replace('↑', "up ")
            .replace('×', "times ")
            .replace('—', "no reading")
            .replace(" · ", ", ")
            .replace('…', "")
    };
    let mut out = format!("{label} {}", speak(val));
    if !sub.is_empty() {
        out.push_str(", ");
        out.push_str(&speak(sub));
    }
    out
}

// ── Value formatters ──────────────────────────────────────────────────────────

fn compact_cpu_val(snap: &SystemSnapshot) -> String {
    format!("{:.1}%", snap.cpu.total_usage)
}
fn compact_cpu_color(app: &MonitorApp, snap: &SystemSnapshot) -> Color32 {
    let p = snap.cpu.total_usage;
    if p >= 85.0 { app.theme.crit } else if p >= 60.0 { app.theme.warn } else { app.theme.accent_cpu }
}
fn compact_cpu_sub(snap: &SystemSnapshot) -> String {
    cpu_sub(snap.cpu.live_mhz, snap.cpu.frequency_mhz, snap.cpu.logical_cores)
}

/// Live clock when PDH has it; otherwise the base clock, labelled as such, because on Windows
/// sysinfo's figure never moves with load.
fn cpu_sub(live_mhz: Option<u64>, base_mhz: u64, cores: usize) -> String {
    match live_mhz {
        Some(mhz) => format!("{:.1} GHz · {cores}c", mhz as f32 / 1000.0),
        None => format!("base {:.1} GHz · {cores}c", base_mhz as f32 / 1000.0),
    }
}

fn compact_mem_val(snap: &SystemSnapshot) -> String {
    format!("{:.1}%", snap.memory.usage_percent())
}
fn compact_mem_color(app: &MonitorApp, snap: &SystemSnapshot) -> Color32 {
    let p = snap.memory.usage_percent();
    if p >= 90.0 { app.theme.crit } else if p >= 70.0 { app.theme.warn } else { app.theme.accent_mem }
}
fn compact_mem_sub(snap: &SystemSnapshot) -> String {
    format!("{} / {}", fmt_bytes(snap.memory.used_bytes), fmt_bytes(snap.memory.total_bytes))
}

// ── TOP CPU / TOP MEM ─────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq)]
enum TopKind { Cpu, Mem }

impl TopKind {
    fn fmt(self, e: &ProcEntry) -> String {
        match self {
            TopKind::Cpu if e.cpu_pct < 10.0 => format!("{:.1}%", e.cpu_pct),
            TopKind::Cpu => format!("{:.0}%", e.cpu_pct),
            TopKind::Mem => fmt_bytes(e.mem_bytes),
        }
    }
}

/// `name` cut to `max` chars with an ellipsis.
fn short_name(name: &str, max: usize) -> String {
    if name.chars().count() <= max { return name.to_owned(); }
    let mut s: String = name.chars().take(max.saturating_sub(1)).collect();
    s.push('…');
    s
}

/// Names for the sub-line, "chrome ×24 · code · rustc", cut to `max_w` px: the first name is
/// elided to fit, and #2/#3 are appended only while they fit whole.
fn compact_top_sub(ui: &Ui, list: &[ProcEntry], max_w: f32, color: Color32) -> String {
    let font = FontId::new(9.5, FontFamily::Proportional);
    let width = |s: &str| ui.ctx().fonts_mut(|f| f.layout_no_wrap(s.to_owned(), font.clone(), color).size().x);
    let Some(first) = list.first() else { return String::new() };
    let full = if first.count > 1 { format!("{} ×{}", first.name, first.count) } else { first.name.clone() };
    let mut n = full.chars().count();
    let mut sub = full.clone();
    while n > 1 && width(&sub) > max_w {
        n -= 1;
        sub = short_name(&full, n);
    }
    for e in list.iter().skip(1).take(2) {
        let more = format!("{sub} · {}", e.name);
        if width(&more) > max_w { break; }
        sub = more;
    }
    sub
}

/// One TOP row: #1's figure as the value, the leading names underneath, a top-5 table on hover.
/// The value is a number only: at the larger value sizes a name beside it left no room.
fn top_row(ui: &mut Ui, app: &MonitorApp, snap: &SystemSnapshot, kind: TopKind, st: Style) {
    let fs = st.font_size;
    let theme = &app.theme;
    let (label, accent, list) = match kind {
        TopKind::Cpu => ("TOP CPU", theme.accent_cpu, &snap.top_cpu),
        TopKind::Mem => ("TOP MEM", theme.accent_mem, &snap.top_mem),
    };

    let (val, col, bar, sub) = match list.first() {
        None => ("—".to_owned(), accent, None, "waiting…".to_owned()),
        Some(e) => {
            let pct = match kind {
                TopKind::Cpu => e.cpu_pct,
                TopKind::Mem if snap.memory.total_bytes > 0 =>
                    e.mem_bytes as f32 / snap.memory.total_bytes as f32 * 100.0,
                TopKind::Mem => 0.0,
            };
            let (warn, crit) = if kind == TopKind::Cpu { (60.0, 85.0) } else { (70.0, 90.0) };
            let col = if pct >= crit { theme.crit } else if pct >= warn { theme.warn } else { accent };
            let val = kind.fmt(e);
            // The sub-line sits left of the value: what's left after it, a gap and frame padding.
            let val_w = ui.ctx().fonts_mut(|f| {
                f.layout_no_wrap(val.clone(), FontId::new(fs, FontFamily::Monospace), col).size().x
            });
            let max_sub_w = (ui.available_width() - val_w - 36.0).max(20.0);
            let sub = compact_top_sub(ui, list, max_sub_w, theme.text_subtle);
            (val, col, Some(pct), sub)
        }
    };

    let top = ui.cursor().top();
    compact_row(ui, theme, st, Row {
        label, accent, val: &val, val_color: col, fill_pct: bar, sub: &sub,
        spark: &[], spark_max: 100.0, peak_pct: None,
    });
    let rect = Rect::from_min_max(
        egui::pos2(ui.max_rect().left(), top),
        egui::pos2(ui.max_rect().right(), ui.cursor().top()),
    );
    if list.is_empty() { return; }
    ui.interact(rect, ui.scope_id().with(label), Sense::hover())
        .on_hover_ui(|ui| top_tooltip(ui, theme, kind, list));
}

fn top_tooltip(ui: &mut Ui, theme: &crate::theme::Theme, kind: TopKind, list: &[ProcEntry]) {
    use egui::RichText;
    let mono = |s: String| RichText::new(s).monospace().color(theme.text_primary);
    egui::Grid::new(("top_tooltip", kind == TopKind::Cpu))
        .num_columns(3)
        .spacing([14.0, 2.0])
        .show(ui, |ui| {
            for (i, e) in list.iter().enumerate() {
                ui.label(mono(format!("{}. {}", i + 1, e.name)));
                ui.label(mono(if e.count > 1 { format!("×{}", e.count) } else { String::new() }));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(mono(kind.fmt(e))));
                ui.end_row();
            }
        });
    if kind == TopKind::Mem {
        ui.label(RichText::new("Working set, summed per name").small().color(theme.text_primary));
    }
}

// UI apps (editors, browsers) render at 1–5 fps via DXGI and get captured by WGC/ETW.
// Only treat as a game if fps meets a minimum that no real UI app sustains.
const MIN_GAME_FPS: f32 = 10.0;

fn fps_gaming(fps: &FpsSnapshot) -> bool {
    fps.active && fps.fps >= MIN_GAME_FPS
}

fn compact_fps_val(fps: &FpsSnapshot) -> String {
    if fps_gaming(fps) { format!("{:.0} fps", fps.fps) } else { "— fps".into() }
}
fn compact_fps_color(app: &MonitorApp, fps: &FpsSnapshot) -> Color32 {
    if !fps_gaming(fps)      { app.theme.text_subtle }
    else if fps.fps >= 60.0  { app.theme.accent_net }
    else if fps.fps >= 30.0  { app.theme.warn }
    else                     { app.theme.crit }
}
fn compact_fps_sub(fps: &FpsSnapshot) -> String {
    if fps_gaming(fps) { fps_detail(fps.fps, fps.low_1pct_fps) } else { "no game".into() }
}

/// "16.7 ms · 1% 48": frame time always, the 1% low when ETW measured one. The window title
/// moved to the card's hover, where it isn't cut to 18 characters.
fn fps_detail(fps: f32, low_1pct: Option<f32>) -> String {
    let ms = if fps > 0.0 { 1000.0 / fps } else { 0.0 };
    match low_1pct {
        Some(low) => format!("{ms:.1} ms · 1% {low:.0}"),
        None => format!("{ms:.1} ms"),
    }
}

fn compact_gpu_val(snap: &SystemSnapshot) -> String {
    if snap.gpu.available {
        snap.gpu.utilization_percent.map(|p| format!("{p:.0}%")).unwrap_or_else(|| "—".into())
    } else { "—".into() }
}
fn compact_gpu_color(app: &MonitorApp, snap: &SystemSnapshot) -> Color32 {
    match snap.gpu.utilization_percent.filter(|_| snap.gpu.available) {
        Some(p) if p >= 90.0 => app.theme.crit,
        Some(p) if p >= 70.0 => app.theme.warn,
        Some(_)              => app.theme.accent_gpu,
        None                 => app.theme.text_subtle,
    }
}
fn compact_gpu_sub(snap: &SystemSnapshot) -> String {
    if !snap.gpu.available { return "unavailable".into(); }
    if snap.gpu.vram_total_bytes > 0 {
        format!("{} / {}", fmt_bytes(snap.gpu.vram_used_bytes), fmt_bytes(snap.gpu.vram_total_bytes))
    } else if !snap.gpu.name.is_empty() {
        let n = &snap.gpu.name;
        if n.chars().count() > 18 { format!("{}…", n.chars().take(17).collect::<String>()) } else { n.clone() }
    } else {
        String::new()
    }
}

fn compact_net_val(snap: &SystemSnapshot) -> String {
    let (num, unit) = fmt_bps_parts(snap.network.total_rx_bps);
    format!("↓{num} {unit}")
}
fn compact_net_sub(snap: &SystemSnapshot) -> String {
    let (num, unit) = fmt_bps_parts(snap.network.total_tx_bps);
    format!("↑{num} {unit}")
}

fn compact_disk_val(snap: &SystemSnapshot) -> String {
    snap.system_disk().map(|d| format!("{:.0}%", d.usage_percent())).unwrap_or_else(|| "—".into())
}
fn compact_disk_color(app: &MonitorApp, snap: &SystemSnapshot) -> Color32 {
    snap.system_disk()
        .map(|d| {
            let p = d.usage_percent();
            if p >= 95.0 { app.theme.crit } else if p >= 85.0 { app.theme.warn } else { app.theme.accent_disk }
        })
        .unwrap_or(app.theme.text_subtle)
}
fn compact_disk_sub(snap: &SystemSnapshot) -> String {
    snap.system_disk().map(|d| {
        let free = d.total_bytes.saturating_sub(d.used_bytes);
        format!("{} {} free", d.mount.trim_end_matches('\\'), fmt_bytes(free))
    }).unwrap_or_default()
}

fn disk_tooltip(ui: &mut Ui, theme: &crate::theme::Theme, snap: &SystemSnapshot) {
    use egui::RichText;
    let mono = |s: String| RichText::new(s).monospace().color(theme.text_primary);
    egui::Grid::new("disk_tooltip").num_columns(3).spacing([14.0, 2.0]).show(ui, |ui| {
        for d in &snap.disks {
            ui.label(mono(d.mount.trim_end_matches('\\').to_owned()));
            ui.label(mono(format!("{:.0}%", d.usage_percent())));
            let free = d.total_bytes.saturating_sub(d.used_bytes);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(mono(format!("{} free", fmt_bytes(free))))
            });
            ui.end_row();
        }
    });
}

fn compact_temp_val(snap: &SystemSnapshot) -> String {
    snap.temps.cpu_celsius.map(|t| format!("{t:.0}°C")).unwrap_or_else(|| "—".into())
}
fn compact_temp_color(app: &MonitorApp, snap: &SystemSnapshot) -> Color32 {
    snap.temps.cpu_celsius
        .map(|t| if t >= 85.0 { app.theme.crit } else if t >= 70.0 { app.theme.warn } else { app.theme.accent_temp })
        .unwrap_or(app.theme.text_subtle)
}
fn compact_ping_val(ping: &PingSnapshot) -> String {
    if ping.unavailable {
        return "n/a".into();
    }
    if ping.sample_count == 0 {
        return "— ms".into();
    }
    match ping.latency_ms {
        Some(ms) => format!("{ms} ms"),
        None     => "— ms".into(),
    }
}

fn compact_ping_color(app: &MonitorApp, ping: &PingSnapshot) -> Color32 {
    if ping.unavailable || ping.sample_count == 0 {
        return app.theme.text_subtle;
    }
    if ping.loss_pct >= 100.0 {
        return app.theme.crit;
    }
    match ping.latency_ms {
        None                          => app.theme.crit,
        Some(ms) if ms > 150         => app.theme.crit,
        Some(ms) if ms > 50          => app.theme.warn,
        _                            => app.theme.accent_net,
    }
}

fn compact_ping_sub(ping: &PingSnapshot) -> String {
    if ping.unavailable {
        return "ICMP unavailable".into();
    }
    if ping.sample_count == 0 {
        return "measuring…".into();
    }
    if ping.loss_pct >= 100.0 {
        return "OFFLINE".into();
    }
    let quality = match ping.avg_ms as u32 {
        0..=20   => "EXCELLENT",
        21..=50  => "GOOD",
        51..=150 => "FAIR",
        _        => "POOR",
    };
    if ping.loss_pct > 0.0 {
        format!("avg {:.0}ms  loss {:.0}%", ping.avg_ms, ping.loss_pct)
    } else {
        format!("avg {:.0}ms  {quality}", ping.avg_ms)
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fps_detail_shows_frame_time_and_the_low_only_when_measured() {
        assert_eq!(fps_detail(60.0, Some(48.4)), "16.7 ms · 1% 48");
        assert_eq!(fps_detail(144.0, None), "6.9 ms");
    }

    #[test]
    fn spoken_labels_spell_out_what_a_reader_would_skip() {
        assert_eq!(spoken_label("CPU", "17.8%", "2.1 GHz · 16c"), "CPU 17.8 percent, 2.1 GHz, 16c");
        assert_eq!(spoken_label("TEMP", "61°C", ""), "TEMP 61 degrees Celsius");
        assert_eq!(spoken_label("NET", "↓691 B/s", "↑695 B/s"), "NET down 691 B/s, up 695 B/s");
        assert_eq!(spoken_label("FPS", "— fps", "no game"), "FPS no reading fps, no game");
    }

    #[test]
    fn cpu_sub_labels_the_base_clock_when_there_is_no_live_one() {
        assert_eq!(cpu_sub(Some(3412), 2400, 16), "3.4 GHz · 16c");
        assert_eq!(cpu_sub(None, 2400, 16), "base 2.4 GHz · 16c");
    }
}
