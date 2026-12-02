//! num-craft — a fast text calculator in the spirit of Numi.
//!
//! The window is intentionally drawn entirely by egui (including the title
//! strip) so it can match the compact dark look of the reference app without
//! depending on a platform-specific toolbar.

mod engine;

use std::collections::BTreeSet;
use std::path::PathBuf;

use eframe::egui;
use egui::text::{LayoutJob, TextFormat};
use egui::text_selection::CCursorRange;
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
const GREEN: Color32 = Color32::from_rgb(157, 209, 78);
const BLUE: Color32 = Color32::from_rgb(129, 194, 234);
const AMBER: Color32 = Color32::from_rgb(209, 154, 102);
const COMMENT: Color32 = Color32::from_rgb(111, 116, 118);
const ERROR: Color32 = Color32::from_rgb(224, 108, 117);

const TITLE_H: f32 = 34.0;
const MENU_H: f32 = 27.0;
const BOTTOM_H: f32 = 39.0;
const PAD_LEFT: f32 = 40.0;
const PAD_RIGHT: f32 = 37.0;
const RESULT_W: f32 = 150.0;
const TEXT_SIZE: f32 = 14.0;
const LINE_H: f32 = 26.0;
const WINDOW_RADIUS: u8 = 10;
const APP_NAME: &str = "num-craft";
const EDITOR_ID: &str = "num-craft-editor";

const DEFAULT_DOCUMENT: &str = "76.25+85+76+61+42\n24mm in inches\nx = 5\n\n\ny = 2\nx+y\n";

// ---------------------------------------------------------------------------
// Menus and file sheets
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum MenuKind {
    File,
    Edit,
    View,
    Help,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SheetMode {
    Open,
    SaveAs,
    Export,
}

#[derive(Clone)]
enum MenuAction {
    New,
    Open,
    Save,
    SaveAs,
    Export,
    Quit,
    Cut,
    Copy,
    Paste,
    SelectAll,
    CopyTotal,
    Precision(usize),
    ToggleOnTop,
    About,
}

struct MenuEntry {
    action: Option<MenuAction>,
    label: String,
    shortcut: String,
    checked: bool,
    separator: bool,
}

impl MenuEntry {
    fn item(action: MenuAction, label: &str, shortcut: &str) -> Self {
        Self {
            action: Some(action),
            label: label.to_string(),
            shortcut: shortcut.to_string(),
            checked: false,
            separator: false,
        }
    }

    fn checked(action: MenuAction, label: &str, checked: bool) -> Self {
        Self {
            action: Some(action),
            label: label.to_string(),
            shortcut: String::new(),
            checked,
            separator: false,
        }
    }

    fn rule() -> Self {
        Self {
            action: None,
            label: String::new(),
            shortcut: String::new(),
            checked: false,
            separator: true,
        }
    }
}

struct FileSheet {
    mode: SheetMode,
    path: String,
    error: Option<String>,
    focus: bool,
}

struct NumiApp {
    content: String,
    evaluated_content: String,
    eval: DocumentEval,
    precision: usize,
    menu_opened_at: f64,
    menu: Option<MenuKind>,
    menu_anchor: Pos2,
    file_sheet: Option<FileSheet>,
    file_path: Option<PathBuf>,
    saved_content: String,
    always_on_top: bool,
    show_about: bool,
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
            menu_opened_at: 0.0,
            menu: None,
            menu_anchor: Pos2::ZERO,
            file_sheet: None,
            file_path: None,
            saved_content: DEFAULT_DOCUMENT.to_string(),
            always_on_top: false,
            show_about: false,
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
            APP_NAME,
            FontId::proportional(13.0),
            MUTED,
        );

        // Right-hand icons: plus (new) and menu.
        let plus_center = Pos2::new(rect.right() - 41.0, cy);
        let plus_hit = Rect::from_center_size(plus_center, Vec2::splat(28.0));
        let plus_resp = ui
            .interact(plus_hit, Id::unique("new_doc"), Sense::click())
            .on_hover_text("Add calculation");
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
            self.new_document();
        }

        let menu_center = Pos2::new(rect.right() - 17.0, cy);
        let menu_hit = Rect::from_center_size(menu_center, Vec2::splat(28.0));
        let menu_resp = ui
            .interact(menu_hit, Id::unique("menu_button"), Sense::click())
            .on_hover_text("All calculations");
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
            self.menu = if self.menu == Some(MenuKind::File) {
                None
            } else {
                Some(MenuKind::File)
            };
            self.menu_anchor = Pos2::new(
                (menu_center.x - 250.0).max(8.0),
                (rect.bottom() + 4.0).min(ctx.content_rect().bottom() - 340.0),
            );
        }
    }

    fn bottom_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let rect = ui.max_rect();
        let cy = rect.center().y;

        // Gear: a fine-toothed ring with three spokes and a hollow hub, drawn
        // to the size and position of the reference app's settings control.
        let gear_center = Pos2::new(rect.left() + 19.0, cy);
        let gear_hit = Rect::from_center_size(gear_center, Vec2::splat(30.0));
        let gear_resp = ui
            .interact(gear_hit, Id::unique("gear"), Sense::click())
            .on_hover_text("Settings");
        let control_color = Color32::from_rgb(77, 78, 81);
        let gear_color = if gear_resp.hovered() {
            TEXT
        } else {
            control_color
        };
        let p = ui.painter();
        p.circle_stroke(gear_center, 5.6, Stroke::new(1.4, gear_color));
        for i in 0..16 {
            let a = std::f32::consts::TAU * i as f32 / 16.0;
            let from = Pos2::new(gear_center.x + a.cos() * 6.2, gear_center.y + a.sin() * 6.2);
            let to = Pos2::new(gear_center.x + a.cos() * 7.9, gear_center.y + a.sin() * 7.9);
            p.line_segment([from, to], Stroke::new(1.3, gear_color));
        }
        for i in 0..3 {
            let a = std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * i as f32 / 3.0;
            let from = Pos2::new(gear_center.x + a.cos() * 2.3, gear_center.y + a.sin() * 2.3);
            let to = Pos2::new(gear_center.x + a.cos() * 5.6, gear_center.y + a.sin() * 5.6);
            p.line_segment([from, to], Stroke::new(1.3, gear_color));
        }
        p.circle_stroke(gear_center, 2.0, Stroke::new(1.3, gear_color));
        if gear_resp.clicked() {
            self.menu = if self.menu == Some(MenuKind::View) {
                None
            } else {
                Some(MenuKind::View)
            };
            self.menu_anchor = Pos2::new(
                (rect.right() - 262.0).max(8.0),
                (rect.top() - 300.0).max(8.0),
            );
        }

        // The pill from the reference app.  It keeps the same shape and
        // position; this build simply has nothing to activate.
        let pill = Rect::from_center_size(Pos2::new(rect.left() + 66.0, cy), Vec2::new(62.0, 19.0));
        let pill_resp = ui.interact(pill, Id::unique("activate"), Sense::click());
        let pill_stroke = if pill_resp.hovered() {
            Stroke::new(1.0, MUTED)
        } else {
            Stroke::new(1.0, control_color)
        };
        ui.painter().rect(
            pill,
            CornerRadius::same(9),
            BG,
            pill_stroke,
            egui::StrokeKind::Inside,
        );
        ui.painter().text(
            pill.center(),
            Align2::CENTER_CENTER,
            "Activate",
            FontId::proportional(14.0),
            if pill_resp.hovered() {
                Color32::from_rgb(110, 111, 114)
            } else {
                Color32::from_rgb(84, 85, 88)
            },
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
            FontId::proportional(13.9),
            Color32::from_rgb(90, 90, 88),
        );
        let total_resp = ui
            .interact(
                Rect::from_center_size(rect.center(), Vec2::new(160.0, 24.0)),
                Id::unique("total_text"),
                Sense::click(),
            )
            .on_hover_text("Click to copy");
        if total_resp.clicked() {
            self.copy_total(ctx);
        }

        // Arrow: copy the total.
        let arrow_center = Pos2::new(rect.right() - 15.5, cy);
        let arrow_hit = Rect::from_center_size(arrow_center, Vec2::splat(34.0));
        let arrow_resp = ui
            .interact(arrow_hit, Id::unique("copy_total"), Sense::click())
            .on_hover_text("Copy to Clipboard");
        let arrow_color = if arrow_resp.hovered() {
            TEXT
        } else {
            control_color
        };
        let p = ui.painter();
        p.line_segment(
            [
                Pos2::new(arrow_center.x - 11.0, arrow_center.y),
                Pos2::new(arrow_center.x + 9.5, arrow_center.y),
            ],
            Stroke::new(1.5, arrow_color),
        );
        p.line_segment(
            [
                Pos2::new(arrow_center.x + 2.5, arrow_center.y - 7.0),
                Pos2::new(arrow_center.x + 9.5, arrow_center.y),
            ],
            Stroke::new(1.5, arrow_color),
        );
        p.line_segment(
            [
                Pos2::new(arrow_center.x + 2.5, arrow_center.y + 7.0),
                Pos2::new(arrow_center.x + 9.5, arrow_center.y),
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
                ui.add_space(9.0);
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
                            .id(Id::unique(EDITOR_ID))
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

    fn new_document(&mut self) {
        self.content.clear();
        self.evaluated_content.clear();
        self.eval = evaluate_document("", self.precision);
        self.file_path = None;
        self.saved_content.clear();
        self.focus_editor = true;
        self.file_sheet = None;
        self.menu = None;
    }

    fn document_name(&self) -> String {
        let name = self
            .file_path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Untitled".to_string());
        if self.content != self.saved_content {
            format!("{name} •")
        } else {
            name
        }
    }

    fn suggested_path(&self, mode: SheetMode) -> String {
        if let Some(path) = &self.file_path {
            if mode != SheetMode::Export {
                return path.to_string_lossy().to_string();
            }
        }
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let documents = home.join("Documents");
        let folder = if documents.is_dir() { documents } else { home };
        let name = match mode {
            SheetMode::Open => "calculations.txt",
            SheetMode::SaveAs => "calculations.txt",
            SheetMode::Export => "calculations.txt",
        };
        folder.join(name).to_string_lossy().to_string()
    }

    fn open_sheet(&mut self, mode: SheetMode) {
        self.file_sheet = Some(FileSheet {
            mode,
            path: self.suggested_path(mode),
            error: None,
            focus: true,
        });
        self.menu = None;
    }

    fn save(&mut self, ctx: &egui::Context) {
        let Some(path) = self.file_path.clone() else {
            self.open_sheet(SheetMode::SaveAs);
            return;
        };
        match std::fs::write(&path, self.content.as_bytes()) {
            Ok(()) => {
                self.saved_content = self.content.clone();
                self.show_toast(ctx, format!("Saved {}", path.display()));
            }
            Err(err) => self.show_toast(ctx, format!("Could not save: {err}")),
        }
    }

    fn apply_file_sheet(&mut self, sheet: &FileSheet) -> Result<String, String> {
        let path = expand_path(&sheet.path);
        if sheet.path.trim().is_empty() {
            return Err("Type a file path first.".to_string());
        }
        match sheet.mode {
            SheetMode::Open => {
                let mut text = std::fs::read_to_string(&path)
                    .map_err(|err| format!("Could not open {}: {err}", path.display()))?;
                if let Some(stripped) = text.strip_prefix('\u{feff}') {
                    text = stripped.to_string();
                }
                self.content = text.clone();
                self.saved_content = text;
                self.file_path = Some(path.clone());
                self.evaluated_content.clear();
                self.eval = evaluate_document(&self.content, self.precision);
                self.focus_editor = true;
                Ok(format!("Opened {}", path.display()))
            }
            SheetMode::SaveAs => {
                if let Some(parent) = path.parent() {
                    if !parent.as_os_str().is_empty() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                }
                std::fs::write(&path, self.content.as_bytes())
                    .map_err(|err| format!("Could not save {}: {err}", path.display()))?;
                self.file_path = Some(path.clone());
                self.saved_content = self.content.clone();
                self.focus_editor = true;
                Ok(format!("Saved {}", path.display()))
            }
            SheetMode::Export => {
                if let Some(parent) = path.parent() {
                    if !parent.as_os_str().is_empty() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                }
                std::fs::write(&path, self.content.as_bytes())
                    .map_err(|err| format!("Could not export {}: {err}", path.display()))?;
                self.focus_editor = true;
                Ok(format!("Exported {}", path.display()))
            }
        }
    }

    fn perform(&mut self, action: MenuAction, ctx: &egui::Context) {
        match action {
            MenuAction::New => self.new_document(),
            MenuAction::Open => self.open_sheet(SheetMode::Open),
            MenuAction::Save => self.save(ctx),
            MenuAction::SaveAs => self.open_sheet(SheetMode::SaveAs),
            MenuAction::Export => self.open_sheet(SheetMode::Export),
            MenuAction::Quit => ctx.send_viewport_cmd(ViewportCommand::Close),
            MenuAction::Cut => self.edit_copy(ctx, true),
            MenuAction::Copy => self.edit_copy(ctx, false),
            MenuAction::Paste => self.edit_paste(ctx),
            MenuAction::SelectAll => self.select_all(ctx),
            MenuAction::CopyTotal => self.copy_total(ctx),
            MenuAction::Precision(value) => {
                self.precision = value;
                self.evaluated_content.clear();
                self.re_evaluate();
            }
            MenuAction::ToggleOnTop => {
                self.always_on_top = !self.always_on_top;
                ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if self.always_on_top {
                    WindowLevel::AlwaysOnTop
                } else {
                    WindowLevel::Normal
                }));
            }
            MenuAction::About => self.show_about = true,
        }
    }

    fn menu_entries(&self, kind: MenuKind) -> Vec<MenuEntry> {
        match kind {
            MenuKind::File => vec![
                MenuEntry::item(MenuAction::New, "New Calculation", "⌘N"),
                MenuEntry::item(MenuAction::Open, "Open…", "⌘O"),
                MenuEntry::rule(),
                MenuEntry::item(MenuAction::Save, "Save", "⌘S"),
                MenuEntry::item(MenuAction::SaveAs, "Save As…", "⇧⌘S"),
                MenuEntry::item(MenuAction::Export, "Export as Text…", ""),
                MenuEntry::rule(),
                MenuEntry::item(MenuAction::Quit, "Quit num-craft", "⌘Q"),
            ],
            MenuKind::Edit => vec![
                MenuEntry::item(MenuAction::Cut, "Cut", "⌘X"),
                MenuEntry::item(MenuAction::Copy, "Copy", "⌘C"),
                MenuEntry::item(MenuAction::Paste, "Paste", "⌘V"),
                MenuEntry::item(MenuAction::SelectAll, "Select All", "⌘A"),
                MenuEntry::rule(),
                MenuEntry::item(MenuAction::CopyTotal, "Copy Total", ""),
            ],
            MenuKind::View => {
                let mut entries = vec![
                    MenuEntry::checked(
                        MenuAction::Precision(2),
                        "2 decimal places",
                        self.precision == 2,
                    ),
                    MenuEntry::checked(
                        MenuAction::Precision(4),
                        "4 decimal places",
                        self.precision == 4,
                    ),
                    MenuEntry::checked(
                        MenuAction::Precision(6),
                        "6 decimal places",
                        self.precision == 6,
                    ),
                    MenuEntry::checked(
                        MenuAction::Precision(8),
                        "8 decimal places",
                        self.precision == 8,
                    ),
                    MenuEntry::rule(),
                ];
                entries.push(MenuEntry::checked(
                    MenuAction::ToggleOnTop,
                    "Always on Top",
                    self.always_on_top,
                ));
                entries
            }
            MenuKind::Help => vec![MenuEntry::item(MenuAction::About, "About num-craft", "")],
        }
    }

    fn menu_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let rect = ui.max_rect();
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 1.0;
            ui.add_space(10.0);
            for (kind, label) in [
                (MenuKind::File, "File"),
                (MenuKind::Edit, "Edit"),
                (MenuKind::View, "View"),
                (MenuKind::Help, "Help"),
            ] {
                let selected = self.menu == Some(kind);
                let width = 22.0 + label.chars().count() as f32 * 6.6;
                let (row, response) =
                    ui.allocate_exact_size(Vec2::new(width, 21.0), Sense::click());
                if selected || response.hovered() {
                    ui.painter().rect_filled(
                        row,
                        CornerRadius::same(5),
                        if selected {
                            Color32::from_rgb(54, 56, 60)
                        } else {
                            Color32::from_rgb(47, 49, 52)
                        },
                    );
                }
                ui.painter().text(
                    row.center(),
                    Align2::CENTER_CENTER,
                    label,
                    FontId::proportional(12.0),
                    if selected {
                        TEXT
                    } else {
                        Color32::from_rgb(176, 180, 182)
                    },
                );
                if response.clicked() {
                    self.menu = if selected { None } else { Some(kind) };
                    self.menu_anchor = row.left_bottom() + Vec2::new(0.0, 3.0);
                    self.menu_opened_at = ctx.input(|i| i.time);
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(14.0);
                ui.label(
                    RichText::new(self.document_name())
                        .size(11.0)
                        .color(Color32::from_rgb(96, 99, 101)),
                );
            });
        });
        ui.painter().line_segment(
            [
                Pos2::new(rect.left() + 10.0, rect.bottom() - 0.5),
                Pos2::new(rect.right() - 10.0, rect.bottom() - 0.5),
            ],
            Stroke::new(1.0, Color32::from_rgb(41, 42, 46)),
        );
    }

    fn menu_popup(&mut self, ctx: &egui::Context) {
        let Some(kind) = self.menu else {
            return;
        };
        let entries = self.menu_entries(kind);
        let mut chosen = None;
        let area = egui::Area::new(Id::unique(("menu_popup", kind as u8)))
            .fixed_pos(self.menu_anchor)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                Frame::NONE
                    .fill(MENU_BG)
                    .stroke(Stroke::new(1.0, Color32::from_rgb(62, 65, 68)))
                    .corner_radius(8)
                    .inner_margin(Margin::symmetric(5, 5))
                    .show(ui, |ui| {
                        ui.set_width(252.0);
                        for entry in &entries {
                            if entry.separator {
                                let (rule, _) =
                                    ui.allocate_exact_size(Vec2::new(252.0, 8.0), Sense::hover());
                                ui.painter().line_segment(
                                    [
                                        Pos2::new(rule.left() + 8.0, rule.center().y),
                                        Pos2::new(rule.right() - 8.0, rule.center().y),
                                    ],
                                    Stroke::new(1.0, Color32::from_rgb(58, 61, 64)),
                                );
                                continue;
                            }
                            let (row, response) =
                                ui.allocate_exact_size(Vec2::new(252.0, 25.0), Sense::click());
                            if response.hovered() {
                                ui.painter().rect_filled(
                                    row.shrink2(Vec2::new(1.0, 1.0)),
                                    CornerRadius::same(5),
                                    Color32::from_rgb(52, 55, 59),
                                );
                            }
                            if entry.checked {
                                ui.painter().text(
                                    Pos2::new(row.left() + 12.0, row.center().y),
                                    Align2::LEFT_CENTER,
                                    "✓",
                                    FontId::proportional(12.0),
                                    GREEN,
                                );
                            }
                            ui.painter().text(
                                Pos2::new(row.left() + 27.0, row.center().y),
                                Align2::LEFT_CENTER,
                                &entry.label,
                                FontId::proportional(12.5),
                                TEXT,
                            );
                            if !entry.shortcut.is_empty() {
                                ui.painter().text(
                                    Pos2::new(row.right() - 12.0, row.center().y),
                                    Align2::RIGHT_CENTER,
                                    &entry.shortcut,
                                    FontId::proportional(11.0),
                                    Color32::from_rgb(112, 115, 117),
                                );
                            }
                            if response.clicked() {
                                chosen = Some(entry.action.clone());
                            }
                        }
                    });
            });

        if let Some(action) = chosen.flatten() {
            self.menu = None;
            self.perform(action, ctx);
            return;
        }
        let now = ctx.input(|i| i.time);
        if now - self.menu_opened_at > 0.12 && ctx.input(|i| i.pointer.any_click()) {
            if let Some(pos) = ctx.pointer_latest_pos() {
                if !area.response.rect.contains(pos) {
                    self.menu = None;
                }
            }
        }
    }

    fn file_sheet_ui(&mut self, ctx: &egui::Context) {
        let Some(mut sheet) = self.file_sheet.take() else {
            return;
        };
        let (title, hint, confirm_label) = match sheet.mode {
            SheetMode::Open => (
                "Open a calculation",
                "Type the full path of a text file.",
                "Open",
            ),
            SheetMode::SaveAs => (
                "Save calculation",
                "Type where the document should be saved.",
                "Save",
            ),
            SheetMode::Export => (
                "Export as text",
                "Write a plain-text copy without changing the open document.",
                "Export",
            ),
        };
        let mut close = false;
        let mut confirm = false;
        egui::Window::new(title)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .collapsible(false)
            .resizable(false)
            .movable(false)
            .title_bar(false)
            .frame(
                Frame::NONE
                    .fill(Color32::from_rgb(38, 39, 43))
                    .stroke(Stroke::new(1.0, Color32::from_rgb(62, 65, 68)))
                    .corner_radius(10)
                    .inner_margin(Margin::same(16)),
            )
            .show(ctx, |ui| {
                ui.set_width(420.0);
                ui.label(RichText::new(title).size(14.0).color(TEXT));
                ui.add_space(2.0);
                ui.label(
                    RichText::new(hint)
                        .size(11.5)
                        .color(Color32::from_rgb(130, 133, 135)),
                );
                ui.add_space(8.0);
                let response = ui.add(
                    egui::TextEdit::singleline(&mut sheet.path)
                        .id(Id::unique("file-path-field"))
                        .font(FontId::monospace(12.0))
                        .desired_width(408.0)
                        .margin(Margin::symmetric(8, 6)),
                );
                if sheet.focus {
                    response.request_focus();
                    sheet.focus = false;
                }
                if let Some(error) = &sheet.error {
                    ui.add_space(5.0);
                    ui.label(RichText::new(error).size(11.0).color(ERROR));
                }
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new(confirm_label).color(TEXT).size(12.0))
                                .fill(Color32::from_rgb(52, 60, 66))
                                .min_size(Vec2::new(74.0, 25.0)),
                        )
                        .clicked()
                    {
                        confirm = true;
                    }
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Cancel").color(MUTED).size(12.0))
                                .frame(false)
                                .min_size(Vec2::new(62.0, 25.0)),
                        )
                        .clicked()
                    {
                        close = true;
                    }
                    if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        confirm = true;
                    }
                });
            });

        if close {
            self.focus_editor = true;
            return;
        }
        if confirm {
            match self.apply_file_sheet(&sheet) {
                Ok(message) => {
                    self.show_toast(ctx, message);
                    self.focus_editor = true;
                }
                Err(error) => {
                    sheet.error = Some(error);
                    self.file_sheet = Some(sheet);
                }
            }
        } else {
            self.file_sheet = Some(sheet);
        }
    }

    fn about_ui(&mut self, ctx: &egui::Context) {
        if !self.show_about {
            return;
        }
        let mut close = false;
        egui::Window::new("About num-craft")
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .collapsible(false)
            .resizable(false)
            .movable(false)
            .title_bar(false)
            .frame(
                Frame::NONE
                    .fill(Color32::from_rgb(38, 39, 43))
                    .stroke(Stroke::new(1.0, Color32::from_rgb(62, 65, 68)))
                    .corner_radius(10)
                    .inner_margin(Margin::same(18)),
            )
            .show(ctx, |ui| {
                ui.set_width(330.0);
                ui.label(RichText::new("num-craft").size(19.0).color(TEXT));
                ui.label(
                    RichText::new("A fast text calculator with inline results.")
                        .size(12.0)
                        .color(Color32::from_rgb(140, 143, 145)),
                );
                ui.add_space(10.0);
                ui.label(
                    RichText::new(
                        "Every line calculates as you type. Variables carry down the page, \
                         sum adds the lines above, and units convert with “in”.",
                    )
                    .size(11.5)
                    .color(Color32::from_rgb(174, 177, 179)),
                );
                ui.add_space(10.0);
                if ui
                    .add(
                        egui::Button::new(RichText::new("Close").color(TEXT).size(12.0))
                            .fill(Color32::from_rgb(52, 60, 66))
                            .min_size(Vec2::new(68.0, 25.0)),
                    )
                    .clicked()
                {
                    close = true;
                }
            });
        if close {
            self.show_about = false;
        }
    }

    fn selection_chars(&self, ctx: &egui::Context) -> Option<(usize, usize)> {
        let state = egui::text_edit::TextEditState::load(ctx, Id::unique(EDITOR_ID))?;
        let range = state.cursor.char_range()?;
        let [start, end] = range.sorted_cursors();
        Some((start.index.0, end.index.0))
    }

    fn edit_copy(&mut self, ctx: &egui::Context, cut: bool) {
        let Some((start, end)) = self.selection_chars(ctx) else {
            if cut {
                return;
            }
            ctx.copy_text(self.content.clone());
            self.show_toast(ctx, "Document copied");
            return;
        };
        if start == end {
            if cut {
                return;
            }
            ctx.copy_text(self.content.clone());
            self.show_toast(ctx, "Document copied");
            return;
        }
        let text: String = self.content.chars().skip(start).take(end - start).collect();
        ctx.copy_text(text);
        if cut {
            let byte_start = char_to_byte(&self.content, start);
            let byte_end = char_to_byte(&self.content, end);
            self.content.replace_range(byte_start..byte_end, "");
            self.evaluated_content.clear();
            self.focus_editor = true;
            self.show_toast(ctx, "Cut");
        }
    }

    fn edit_paste(&mut self, ctx: &egui::Context) {
        let Some(text) = system_clipboard() else {
            self.show_toast(ctx, "Nothing to paste");
            return;
        };
        if text.is_empty() {
            return;
        }
        let count = self.content.chars().count();
        let (start, end) = self.selection_chars(ctx).unwrap_or((count, count));
        let byte_start = char_to_byte(&self.content, start);
        let byte_end = char_to_byte(&self.content, end);
        self.content.replace_range(byte_start..byte_end, &text);
        self.evaluated_content.clear();
        self.focus_editor = true;
    }

    fn select_all(&mut self, ctx: &egui::Context) {
        let id = Id::unique(EDITOR_ID);
        if let Some(mut state) = egui::text_edit::TextEditState::load(ctx, id) {
            state
                .cursor
                .set_char_range(Some(CCursorRange::select_all_str(&self.content)));
            state.store(ctx, id);
        }
        ctx.memory_mut(|m| m.request_focus(id));
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.file_sheet.is_some() {
                self.file_sheet = None;
                self.focus_editor = true;
            } else if self.show_about {
                self.show_about = false;
            } else {
                self.menu = None;
            }
        }
        if self.file_sheet.is_some() {
            return;
        }
        let command = egui::Modifiers::COMMAND;
        let (new, open, save_as, save, quit) = ctx.input_mut(|i| {
            (
                i.consume_key(command, egui::Key::N),
                i.consume_key(command, egui::Key::O),
                i.consume_key(command | egui::Modifiers::SHIFT, egui::Key::S),
                i.consume_key(command, egui::Key::S),
                i.consume_key(command, egui::Key::Q),
            )
        });
        if new {
            self.new_document();
        }
        if open {
            self.open_sheet(SheetMode::Open);
        }
        if save_as {
            self.open_sheet(SheetMode::SaveAs);
        } else if save {
            self.save(ctx);
        }
        if quit {
            ctx.send_viewport_cmd(ViewportCommand::Close);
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
        self.handle_shortcuts(ctx);

        // One rounded card fills the whole window; the panels above it are
        // transparent so the corners can show the desktop through.
        ui.painter()
            .rect_filled(ui.max_rect(), CornerRadius::same(WINDOW_RADIUS), BG);

        egui::Panel::top("title_bar")
            .show_separator_line(false)
            .exact_size(TITLE_H)
            .frame(Frame::NONE)
            .show(ui, |ui| self.title_bar(ui, ctx));

        egui::Panel::top("menu_bar")
            .show_separator_line(false)
            .exact_size(MENU_H)
            .frame(Frame::NONE)
            .show(ui, |ui| self.menu_bar(ui, ctx));

        egui::Panel::bottom("bottom_bar")
            .show_separator_line(false)
            .exact_size(BOTTOM_H)
            .frame(Frame::NONE)
            .show(ui, |ui| self.bottom_bar(ui, ctx));

        egui::CentralPanel::default()
            .frame(Frame::NONE)
            .show(ui, |ui| self.editor(ui, ctx));

        self.menu_popup(ctx);
        self.file_sheet_ui(ctx);
        self.about_ui(ctx);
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

fn char_to_byte(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map(|(byte, _)| byte)
        .unwrap_or(text.len())
}

fn expand_path(input: &str) -> PathBuf {
    let trimmed = input.trim();
    if trimmed == "~" {
        return std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
    }
    if let Some(rest) = trimmed.strip_prefix("~/") {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join(rest);
        }
    }
    PathBuf::from(trimmed)
}

#[cfg(target_os = "macos")]
fn system_clipboard() -> Option<String> {
    let output = std::process::Command::new("pbpaste").output().ok()?;
    String::from_utf8(output.stdout).ok()
}

#[cfg(target_os = "windows")]
fn system_clipboard() -> Option<String> {
    let output = std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", "Get-Clipboard"])
        .output()
        .ok()?;
    String::from_utf8(output.stdout).ok()
}

#[cfg(all(unix, not(target_os = "macos")))]
fn system_clipboard() -> Option<String> {
    let output = std::process::Command::new("xclip")
        .args(["-selection", "clipboard", "-o"])
        .output()
        .ok()?;
    String::from_utf8(output.stdout).ok()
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
        .with_title(APP_NAME);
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
        APP_NAME,
        options,
        Box::new(move |cc| Ok(Box::new(NumiApp::new(cc, screenshot)))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_app() -> NumiApp {
        NumiApp {
            content: "x = 5\n".to_string(),
            evaluated_content: String::new(),
            eval: evaluate_document("x = 5\n", 4),
            precision: 4,
            menu_opened_at: 0.0,
            menu: None,
            menu_anchor: Pos2::ZERO,
            file_sheet: None,
            file_path: None,
            saved_content: String::new(),
            always_on_top: false,
            show_about: false,
            toast: None,
            focus_editor: false,
            screenshot: None,
            screenshot_requested: false,
            frames: 0,
        }
    }

    #[test]
    fn save_as_then_open_round_trip() {
        let mut app = test_app();
        let folder = std::env::temp_dir().join(format!("num-craft-test-{}", std::process::id()));
        let path = folder.join("sums.txt");
        let sheet = FileSheet {
            mode: SheetMode::SaveAs,
            path: path.to_string_lossy().to_string(),
            error: None,
            focus: false,
        };
        app.apply_file_sheet(&sheet).expect("save as should work");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "x = 5\n");
        assert_eq!(app.file_path.as_ref(), Some(&path));
        assert!(app.document_name().contains("sums.txt"));
        assert!(!app.document_name().contains('•'));

        app.content = "1+1\n".to_string();
        assert!(app.document_name().contains('•'));

        let open = FileSheet {
            mode: SheetMode::Open,
            path: path.to_string_lossy().to_string(),
            error: None,
            focus: false,
        };
        app.apply_file_sheet(&open).expect("open should work");
        assert_eq!(app.content, "x = 5\n");
        assert!(app.document_name().contains("sums.txt"));
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn character_offsets_and_tilde_expansion() {
        assert_eq!(char_to_byte("aé中z", 0), 0);
        assert_eq!(char_to_byte("aé中z", 1), 1);
        assert_eq!(char_to_byte("aé中z", 2), 3);
        assert_eq!(char_to_byte("aé中z", 3), 6);
        assert_eq!(char_to_byte("aé中z", 4), 7);
        let expanded = expand_path("~/notes.txt");
        assert!(expanded.to_string_lossy().ends_with("/notes.txt"));
        assert!(!expanded.to_string_lossy().starts_with('~'));
    }
}
