//! A fast, Numi-style text calculator.
//!
//! The window is intentionally drawn entirely by egui (including the title
//! strip) so it can match the compact dark look of the reference app without
//! depending on a platform-specific toolbar.

mod engine;

use std::collections::BTreeSet;
use std::path::PathBuf;

use eframe::egui;
use egui::text::{LayoutJob, TextFormat};
use egui::{
    Align2, Color32, CornerRadius, FontId, Frame, Id, Margin, Pos2, Rect, RichText, Sense, Stroke,
    Vec2, ViewportBuilder, ViewportCommand, WindowLevel,
};

use engine::{DocumentEval, LineKind, evaluate_document};

// ---------------------------------------------------------------------------
// Palette (sampled/likened to the attached screenshot of Numi)
// ---------------------------------------------------------------------------

const BG: Color32 = Color32::from_rgb(33, 34, 38);
const MENU_BG: Color32 = Color32::from_rgb(42, 43, 47);
const TEXT: Color32 = Color32::from_rgb(228, 231, 233);
const MUTED: Color32 = Color32::from_rgb(92, 92, 96);
const DIM: Color32 = Color32::from_rgb(85, 85, 82);
const GREEN: Color32 = Color32::from_rgb(157, 209, 78);
const BLUE: Color32 = Color32::from_rgb(129, 194, 234);
const AMBER: Color32 = Color32::from_rgb(209, 154, 102);
const COMMENT: Color32 = Color32::from_rgb(111, 116, 118);
const ERROR: Color32 = Color32::from_rgb(224, 108, 117);

const TITLE_H: f32 = 34.0;
const BOTTOM_H: f32 = 39.0;
const PAD_LEFT: f32 = 40.0;
const PAD_RIGHT: f32 = 37.0;
const RESULT_W: f32 = 150.0;
const TEXT_SIZE: f32 = 14.0;
const LINE_H: f32 = 26.0;
const WINDOW_RADIUS: u8 = 10;

const DEFAULT_DOCUMENT: &str = "76.25+85+76+61+42\n24mm in inches\nx = 5\n\ny = 2\nx+y\n";

// ---------------------------------------------------------------------------
// Application
// ---------------------------------------------------------------------------

struct NumiApp {
    content: String,
    evaluated_content: String,
    eval: DocumentEval,
    precision: usize,
    show_menu: bool,
    menu_opened_at: f64,
    toast: Option<(String, f64)>,
    focus_editor: bool,
    screenshot: Option<PathBuf>,
    screenshot_requested: bool,
    frames: u64,
}

impl NumiApp {
    fn new(cc: &eframe::CreationContext<'_>, screenshot: Option<PathBuf>) -> Self {
        configure_style(&cc.egui_ctx);
        let eval = evaluate_document(DEFAULT_DOCUMENT, 4);
        Self {
            content: DEFAULT_DOCUMENT.to_string(),
            evaluated_content: DEFAULT_DOCUMENT.to_string(),
            eval,
            precision: 4,
            show_menu: false,
            menu_opened_at: 0.0,
            toast: None,
            focus_editor: true,
            screenshot,
            screenshot_requested: false,
            frames: 0,
        }
    }

    fn re_evaluate(&mut self) {
        if self.content != self.evaluated_content {
            self.eval = evaluate_document(&self.content, self.precision);
            self.evaluated_content = self.content.clone();
        }
    }

    fn show_toast(&mut self, ctx: &egui::Context, text: impl Into<String>) {
        let now = ctx.input(|i| i.time);
        self.toast = Some((text.into(), now));
        ctx.request_repaint();
    }

    fn copy_total(&mut self, ctx: &egui::Context) {
        let text = self
            .eval
            .total
            .as_ref()
            .map(|v| v.display(self.precision))
            .unwrap_or_else(|| "0".to_string());
        ctx.copy_text(text.clone());
        self.show_toast(ctx, format!("Copied {text}"));
    }

    // -----------------------------------------------------------------------
    // Window chrome
    // -----------------------------------------------------------------------

    fn title_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let rect = ui.max_rect();

        // Drag anywhere along the title strip except the buttons.
        let drag_rect = Rect::from_min_max(
            Pos2::new(rect.left() + 62.0, rect.top()),
            Pos2::new(
                (rect.right() - 118.0).max(rect.left() + 100.0),
                rect.bottom(),
            ),
        );
        let drag = ui.interact(drag_rect, Id::unique("title_drag"), Sense::drag());
        if drag.drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }

        // Traffic lights, like the reference app's compact title strip.  macOS
        // greys them out while the window is in the background, which is also
        // the state the attached reference picture was taken in.
        let cy = rect.center().y;
        let active =
            self.screenshot.is_none() && ctx.input(|i| i.viewport().focused.unwrap_or(true));
        let inactive = Color32::from_rgb(77, 78, 81);
        for (i, (color, id)) in [
            (Color32::from_rgb(255, 95, 87), "close"),
            (Color32::from_rgb(254, 188, 46), "min"),
            (Color32::from_rgb(40, 200, 64), "zoom"),
        ]
        .into_iter()
        .enumerate()
        {
            let center = Pos2::new(rect.left() + 19.0 + i as f32 * 20.0, cy);
            let hit = Rect::from_center_size(center, Vec2::splat(20.0));
            let resp = ui.interact(hit, Id::unique(("traffic", id)), Sense::click());
            let radius = if resp.hovered() { 5.6 } else { 5.2 };
            ui.painter()
                .circle_filled(center, radius, if active { color } else { inactive });
            if resp.hovered() && active {
                let glyph = match id {
                    "close" => "×",
                    "min" => "–",
                    _ => "+",
                };
                ui.painter().text(
                    center,
                    Align2::CENTER_CENTER,
                    glyph,
                    FontId::proportional(11.0),
                    Color32::from_rgb(60, 40, 35),
                );
            }
            if resp.clicked() {
                match id {
                    "close" => ctx.send_viewport_cmd(ViewportCommand::Close),
                    "min" => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
                    _ => {
                        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                        ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
                    }
                }
            }
        }

        // Centered title.
        ui.painter().text(
            Pos2::new(rect.center().x, cy),
            Align2::CENTER_CENTER,
            "Numi",
            FontId::proportional(13.0),
            MUTED,
        );

        // Right-hand icons: plus (new) and menu.
        let plus_center = Pos2::new(rect.right() - 41.0, cy);
        let plus_hit = Rect::from_center_size(plus_center, Vec2::splat(28.0));
        let plus_resp = ui.interact(plus_hit, Id::unique("new_doc"), Sense::click());
        let plus_color = if plus_resp.hovered() { TEXT } else { MUTED };
        let p = ui.painter();
        p.line_segment(
            [
                Pos2::new(plus_center.x - 7.0, plus_center.y),
                Pos2::new(plus_center.x + 7.0, plus_center.y),
            ],
            Stroke::new(1.5, plus_color),
        );
        p.line_segment(
            [
                Pos2::new(plus_center.x, plus_center.y - 7.0),
                Pos2::new(plus_center.x, plus_center.y + 7.0),
            ],
            Stroke::new(1.5, plus_color),
        );
        if plus_resp.clicked() {
            self.content.clear();
            self.evaluated_content.clear();
            self.eval = evaluate_document("", self.precision);
            self.focus_editor = true;
        }

        let menu_center = Pos2::new(rect.right() - 17.0, cy);
        let menu_hit = Rect::from_center_size(menu_center, Vec2::splat(28.0));
        let menu_resp = ui.interact(menu_hit, Id::unique("menu_button"), Sense::click());
        let menu_color = if menu_resp.hovered() { TEXT } else { MUTED };
        let p = ui.painter();
        for i in -1..=1 {
            let y = menu_center.y + i as f32 * 4.5;
            p.line_segment(
                [
                    Pos2::new(menu_center.x - 7.0, y),
                    Pos2::new(menu_center.x + 7.0, y),
                ],
                Stroke::new(1.5, menu_color),
            );
        }
        if menu_resp.clicked() {
            self.show_menu = !self.show_menu;
            if self.show_menu {
                self.menu_opened_at = ctx.input(|i| i.time);
            }
        }
    }

    fn bottom_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let rect = ui.max_rect();
        let cy = rect.center().y;

        // Gear: a small ring with spokes.
        let gear_center = Pos2::new(rect.left() + 15.0, cy);
        let gear_hit = Rect::from_center_size(gear_center, Vec2::splat(28.0));
        let gear_resp = ui.interact(gear_hit, Id::unique("gear"), Sense::click());
        let gear_color = if gear_resp.hovered() { TEXT } else { DIM };
        let p = ui.painter();
        p.circle_stroke(gear_center, 7.0, Stroke::new(1.2, gear_color));
        p.circle_filled(gear_center, 2.0, gear_color);
        for i in 0..8 {
            let a = std::f32::consts::TAU * i as f32 / 8.0;
            let from = Pos2::new(gear_center.x + a.cos() * 7.5, gear_center.y + a.sin() * 7.5);
            let to = Pos2::new(
                gear_center.x + a.cos() * 10.0,
                gear_center.y + a.sin() * 10.0,
            );
            p.line_segment([from, to], Stroke::new(1.2, gear_color));
        }
        if gear_resp.clicked() {
            self.show_menu = !self.show_menu;
            if self.show_menu {
                self.menu_opened_at = ctx.input(|i| i.time);
            }
        }

        // The pill from the reference app.  It keeps the same shape and
        // position; this build simply has nothing to activate.
        let pill = Rect::from_center_size(Pos2::new(rect.left() + 59.0, cy), Vec2::new(60.0, 24.0));
        let pill_resp = ui.interact(pill, Id::unique("activate"), Sense::click());
        let pill_stroke = if pill_resp.hovered() {
            Stroke::new(1.0, MUTED)
        } else {
            Stroke::new(1.0, Color32::from_rgb(84, 84, 82))
        };
        ui.painter().rect(
            pill,
            CornerRadius::same(12),
            BG,
            pill_stroke,
            egui::StrokeKind::Inside,
        );
        ui.painter().text(
            pill.center(),
            Align2::CENTER_CENTER,
            "Activate",
            FontId::proportional(12.0),
            if pill_resp.hovered() { MUTED } else { DIM },
        );
        if pill_resp.clicked() {
            self.show_toast(ctx, "This local build needs no activation.");
        }

        // Always-visible total.
        let total_text = match &self.eval.total {
            Some(value) => format!("Total: {}", value.display(self.precision)),
            None => "Total: 0".to_string(),
        };
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            total_text,
            FontId::proportional(13.5),
            Color32::from_rgb(90, 90, 88),
        );

        // Arrow: copy the total.
        let arrow_center = Pos2::new(rect.right() - 20.0, cy);
        let arrow_hit = Rect::from_center_size(arrow_center, Vec2::splat(30.0));
        let arrow_resp = ui.interact(arrow_hit, Id::unique("copy_total"), Sense::click());
        let arrow_color = if arrow_resp.hovered() { TEXT } else { DIM };
        let p = ui.painter();
        p.line_segment(
            [
                Pos2::new(arrow_center.x - 10.0, arrow_center.y),
                Pos2::new(arrow_center.x + 8.0, arrow_center.y),
            ],
            Stroke::new(1.5, arrow_color),
        );
        p.line_segment(
            [
                Pos2::new(arrow_center.x + 2.0, arrow_center.y - 6.0),
                Pos2::new(arrow_center.x + 8.0, arrow_center.y),
            ],
            Stroke::new(1.5, arrow_color),
        );
        p.line_segment(
            [
                Pos2::new(arrow_center.x + 2.0, arrow_center.y + 6.0),
                Pos2::new(arrow_center.x + 8.0, arrow_center.y),
            ],
            Stroke::new(1.5, arrow_color),
        );
        if arrow_resp.clicked() {
            self.copy_total(ctx);
        }
    }

    // -----------------------------------------------------------------------
    // Editor and results
    // -----------------------------------------------------------------------

    fn editor(&mut self, ui: &mut egui::Ui, _ctx: &egui::Context) {
        let full = ui.available_rect_before_wrap();

        let edit_w = (full.width() - PAD_LEFT - PAD_RIGHT - RESULT_W).max(120.0);
        let right_x = full.right() - PAD_RIGHT;
        let font = FontId::monospace(TEXT_SIZE);
        let vars: BTreeSet<String> = self.eval.variables.iter().cloned().collect();
        let line_count = self.content.split('\n').count();
        let available_rows = ((full.height() - 24.0) / LINE_H).ceil().max(14.0) as usize;
        let desired_rows = (line_count + 1).max(available_rows);

        let clip = full;
        let mut output: Option<egui::text_edit::TextEditOutput> = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_min_width(full.width());
                ui.set_min_height(full.height());
                ui.add_space(16.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(PAD_LEFT);
                    ui.vertical(|ui| {
                        ui.set_width(edit_w);
                        let mut layouter =
                            |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap_width: f32| {
                                let mut job = highlight_job(buf.as_str(), &vars, font.clone());
                                job.wrap.max_width = wrap_width;
                                ui.fonts_mut(|f| f.layout_job(job))
                            };
                        let out = egui::TextEdit::multiline(&mut self.content)
                            .font(font.clone())
                            .text_color(TEXT)
                            .frame(Frame::NONE)
                            .margin(Margin::ZERO)
                            .desired_width(edit_w)
                            .desired_rows(desired_rows)
                            .layouter(&mut layouter)
                            .show(ui);
                        output = Some(out);
                    });
                });
            });

        if let Some(out) = output {
            if self.focus_editor {
                out.response.request_focus();
                self.focus_editor = false;
            }

            let clip = ui.clip_rect().intersect(clip);
            let painter = ui.painter().with_clip_rect(clip);
            let mut line_idx = 0usize;
            let mut starts_line = true;
            for row in &out.galley.rows {
                if starts_line {
                    if let Some(eval) = self.eval.lines.get(line_idx) {
                        match (&eval.result, &eval.error, &eval.kind) {
                            (Some(text), _, _)
                                if !matches!(
                                    eval.kind,
                                    LineKind::Empty | LineKind::Header | LineKind::Comment
                                ) =>
                            {
                                let y = out.galley_pos.y + row.pos.y + row.row.size.y * 0.5;
                                painter.text(
                                    Pos2::new(right_x, y),
                                    Align2::RIGHT_CENTER,
                                    text,
                                    FontId::monospace(TEXT_SIZE),
                                    GREEN,
                                );
                            }
                            (_, Some(_), LineKind::Error) => {
                                let y = out.galley_pos.y + row.pos.y + row.row.size.y * 0.5;
                                painter.text(
                                    Pos2::new(right_x, y),
                                    Align2::RIGHT_CENTER,
                                    "error",
                                    FontId::proportional(12.0),
                                    ERROR,
                                );
                            }
                            _ => {}
                        }
                    }
                }
                starts_line = row.ends_with_newline;
                if row.ends_with_newline {
                    line_idx += 1;
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // Overlays
    // -----------------------------------------------------------------------

    fn menus(&mut self, ctx: &egui::Context) {
        if !self.show_menu {
            return;
        }
        let screen = ctx.content_rect();
        let pos = Pos2::new(screen.right() - 208.0, 52.0);
        let mut close = false;
        egui::Area::new(Id::unique("app_menu"))
            .fixed_pos(pos)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                Frame::NONE
                    .fill(MENU_BG)
                    .stroke(Stroke::new(1.0, Color32::from_rgb(60, 63, 65)))
                    .corner_radius(8)
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_width(184.0);
                        let item = |ui: &mut egui::Ui, label: &str| -> bool {
                            ui.add(
                                egui::Button::new(RichText::new(label).color(TEXT).size(13.0))
                                    .frame(false)
                                    .min_size(Vec2::new(168.0, 27.0)),
                            )
                            .clicked()
                        };
                        if item(ui, "Copy total") {
                            self.copy_total(ctx);
                            close = true;
                        }
                        if item(ui, "Copy all") {
                            ctx.copy_text(self.content.clone());
                            self.show_toast(ctx, "Document copied");
                            close = true;
                        }
                        if item(ui, "Clear document") {
                            self.content.clear();
                            self.evaluated_content.clear();
                            self.eval = evaluate_document("", self.precision);
                            self.focus_editor = true;
                            close = true;
                        }
                        ui.separator();
                        ui.label(RichText::new("Precision").color(DIM).size(11.0));
                        for value in [2usize, 4, 6, 8] {
                            let label = if value == self.precision {
                                format!("✓ {value} decimals")
                            } else {
                                format!("   {value} decimals")
                            };
                            if item(ui, &label) {
                                self.precision = value;
                                self.evaluated_content.clear();
                                self.re_evaluate();
                                close = true;
                            }
                        }
                        ui.separator();
                        ui.label(
                            RichText::new("A local Numi-style calculator")
                                .color(DIM)
                                .size(11.0),
                        );
                    });
            });
        if close {
            self.show_menu = false;
        } else {
            let now = ctx.input(|i| i.time);
            if now - self.menu_opened_at > 0.12 && ctx.input(|i| i.pointer.any_click()) {
                // Clicking outside the little panel dismisses it.
                let rect = Rect::from_min_size(pos, Vec2::new(200.0, 300.0));
                if !ctx
                    .pointer_latest_pos()
                    .map(|p| rect.contains(p))
                    .unwrap_or(false)
                {
                    self.show_menu = false;
                }
            }
        }
    }

    fn toast(&mut self, ctx: &egui::Context) {
        let Some((text, start)) = self.toast.clone() else {
            return;
        };
        let now = ctx.input(|i| i.time);
        if now - start > 2.4 {
            self.toast = None;
            return;
        }
        let screen = ctx.content_rect();
        let pos = Pos2::new(screen.center().x, screen.bottom() - BOTTOM_H - 22.0);
        egui::Area::new(Id::unique("toast"))
            .fixed_pos(pos - Vec2::new(0.0, 12.0))
            .order(egui::Order::Tooltip)
            .show(ctx, |ui| {
                Frame::NONE
                    .fill(Color32::from_rgb(54, 58, 60))
                    .corner_radius(7)
                    .inner_margin(Margin::symmetric(12, 7))
                    .show(ui, |ui| {
                        ui.label(RichText::new(text).color(TEXT).size(12.0));
                    });
            });
        ctx.request_repaint();
    }
}

impl eframe::App for NumiApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.frames += 1;
        self.re_evaluate();
        let ctx = ui.ctx().clone();
        let ctx = &ctx;

        // One rounded card fills the whole window; the panels above it are
        // transparent so the corners can show the desktop through.
        ui.painter()
            .rect_filled(ui.max_rect(), CornerRadius::same(WINDOW_RADIUS), BG);

        egui::Panel::top("title_bar")
            .show_separator_line(false)
            .exact_size(TITLE_H)
            .frame(Frame::NONE)
            .show(ui, |ui| self.title_bar(ui, ctx));

        egui::Panel::bottom("bottom_bar")
            .show_separator_line(false)
            .exact_size(BOTTOM_H)
            .frame(Frame::NONE)
            .show(ui, |ui| self.bottom_bar(ui, ctx));

        egui::CentralPanel::default()
            .frame(Frame::NONE)
            .show(ui, |ui| self.editor(ui, ctx));

        self.menus(ctx);
        self.toast(ctx);

        if self.screenshot.is_some() {
            // Keep the frame clock running even while the window is not the
            // focused app.  This is what makes an unattended check possible.
            ctx.send_viewport_cmd(ViewportCommand::RequestPaintWhileHidden);
            ctx.request_repaint();
            if self.frames >= 120 && !self.screenshot_requested {
                self.screenshot_requested = true;
                let path = self.screenshot.clone().unwrap();
                ctx.request_screenshot(move |image| {
                    let ok = save_screenshot(&path, &image);
                    std::process::exit(if ok { 0 } else { 1 });
                });
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Syntax highlighting
// ---------------------------------------------------------------------------

fn text_format(font: FontId, color: Color32) -> TextFormat {
    TextFormat {
        font_id: font,
        color,
        line_height: Some(LINE_H),
        ..Default::default()
    }
}

fn line_colors(line: &str, vars: &BTreeSet<String>) -> Vec<Color32> {
    let chars: Vec<char> = line.chars().collect();
    let mut colors = vec![TEXT; chars.len()];
    if chars.is_empty() {
        return colors;
    }
    let first_char = chars.iter().position(|c| !c.is_whitespace());
    if let Some(first) = first_char {
        if chars[first] == '#' {
            for c in colors.iter_mut() {
                *c = AMBER;
            }
            return colors;
        }
    }

    let mut in_quote = false;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '"' {
            in_quote = !in_quote;
            colors[i] = COMMENT;
            i += 1;
            continue;
        }
        if in_quote {
            colors[i] = COMMENT;
            i += 1;
            continue;
        }
        if c == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
            for col in colors.iter_mut().skip(i) {
                *col = COMMENT;
            }
            break;
        }
        i += 1;
    }

    // Assignment target before a top-level '=' gets the blue variable color.
    let mut depth = 0i32;
    let mut in_quote = false;
    let mut eq_char_idx = None;
    for (idx, c) in chars.iter().enumerate() {
        match c {
            '"' => in_quote = !in_quote,
            '(' if !in_quote => depth += 1,
            ')' if !in_quote => depth -= 1,
            '=' if !in_quote && depth == 0 => {
                let prev = if idx > 0 { Some(chars[idx - 1]) } else { None };
                let next = chars.get(idx + 1).copied();
                if prev != Some('=')
                    && prev != Some('>')
                    && prev != Some('<')
                    && prev != Some('!')
                    && next != Some('=')
                {
                    eq_char_idx = Some(idx);
                    break;
                }
            }
            _ => {}
        }
    }
    if let Some(eq) = eq_char_idx {
        let mut end = eq;
        while end > 0 && chars[end - 1].is_whitespace() {
            end -= 1;
        }
        let mut start = 0;
        while start < end && chars[start].is_whitespace() {
            start += 1;
        }
        let name: String = chars[start..end].iter().collect();
        if !name.is_empty()
            && name
                .chars()
                .next()
                .map(|c| c.is_alphabetic() || c == '_')
                .unwrap_or(false)
        {
            for col in colors.iter_mut().take(end).skip(start) {
                if *col == TEXT {
                    *col = BLUE;
                }
            }
        }
    }

    // Highlight references to known variables.
    let mut i = 0;
    while i < chars.len() {
        if colors[i] == COMMENT || colors[i] == AMBER {
            i += 1;
            continue;
        }
        if chars[i].is_alphabetic() || chars[i] == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            if vars.contains(&word) {
                for col in colors.iter_mut().take(i).skip(start) {
                    *col = BLUE;
                }
            }
        } else {
            i += 1;
        }
    }

    colors
}

fn highlight_job(text: &str, vars: &BTreeSet<String>, font: FontId) -> LayoutJob {
    let mut job = LayoutJob::default();
    for (line_idx, line) in text.split('\n').enumerate() {
        if line_idx > 0 {
            job.append("\n", 0.0, text_format(font.clone(), TEXT));
        }
        let colors = line_colors(line, vars);
        let chars: Vec<char> = line.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let color = colors[i];
            let start = i;
            i += 1;
            while i < chars.len() && colors[i] == color {
                i += 1;
            }
            let s: String = chars[start..i].iter().collect();
            job.append(&s, 0.0, text_format(font.clone(), color));
        }
    }
    job
}

// ---------------------------------------------------------------------------
// Startup and screenshot mode
// ---------------------------------------------------------------------------

fn configure_style(ctx: &egui::Context) {
    ctx.all_styles_mut(|style| {
        style.visuals.dark_mode = true;
        style.visuals.panel_fill = BG;
        style.visuals.window_fill = BG;
        style.visuals.extreme_bg_color = BG;
        style.visuals.faint_bg_color = Color32::from_rgb(38, 40, 41);
        style.visuals.override_text_color = Some(TEXT);
        style.visuals.selection.bg_fill = Color32::from_rgb(48, 86, 128);
        style.visuals.selection.stroke = Stroke::new(1.0, Color32::from_rgb(120, 170, 220));
        style.visuals.text_cursor.stroke = Stroke::new(1.5, Color32::from_rgb(225, 225, 225));
        style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(44, 46, 48);
        style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(55, 58, 60);
        style.visuals.widgets.active.bg_fill = Color32::from_rgb(62, 65, 67);
        style.spacing.item_spacing = Vec2::new(6.0, 4.0);
        style
            .text_styles
            .insert(egui::TextStyle::Monospace, FontId::monospace(TEXT_SIZE));
    });
}

fn save_screenshot(path: &PathBuf, image: &egui::ColorImage) -> bool {
    let [w, h] = image.resolution();
    let mut bytes = Vec::with_capacity(w * h * 4);
    for pixel in image.pixels() {
        bytes.extend_from_slice(&[pixel.r(), pixel.g(), pixel.b(), pixel.a()]);
    }
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    match image::save_buffer_with_format(
        path,
        &bytes,
        w as u32,
        h as u32,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    ) {
        Ok(()) => {
            eprintln!("saved screenshot to {}", path.display());
            true
        }
        Err(err) => {
            eprintln!("could not save screenshot: {err}");
            false
        }
    }
}

fn parse_args() -> Option<PathBuf> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--screenshot" {
            if let Some(path) = args.get(i + 1) {
                return Some(PathBuf::from(path));
            }
            eprintln!("--screenshot needs a file path");
            std::process::exit(2);
        }
        if let Some(path) = arg.strip_prefix("--screenshot=") {
            return Some(PathBuf::from(path));
        }
        i += 1;
    }
    None
}

fn main() -> eframe::Result {
    let screenshot = parse_args();
    let screenshot_mode = screenshot.is_some();

    let mut viewport = ViewportBuilder::default()
        .with_inner_size([588.0, 556.0])
        .with_min_inner_size([430.0, 420.0])
        .with_decorations(false)
        .with_transparent(true)
        .with_title("Numi");
    if screenshot_mode {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(WindowLevel::AlwaysOnBottom);
        }
    }

    let mut options = eframe::NativeOptions {
        viewport,
        centered: true,
        run_and_return: true,
        ..Default::default()
    };

    #[cfg(target_os = "macos")]
    if screenshot_mode {
        options.event_loop_builder = Some(Box::new(|builder| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            builder.with_activate_ignoring_other_apps(false);
        }));
    }

    let _ = WindowLevel::Normal; // keep the enum imported on all platforms

    eframe::run_native(
        "Numi",
        options,
        Box::new(move |cc| Ok(Box::new(NumiApp::new(cc, screenshot)))),
    )
}
