//! 系統清理工具 GUI 版（v5.3.3）
//!
//! 首頁為六模組單欄列表（快取清理、殘留清理、系統清理、應用管理、
//! 空間分析、重複檔案，v5.3.3 回到 v5.2.1 單欄版面），每模組流程統一：掃描 → 結果清單勾選 →
//! 預覽容量 → 確認清理 → 結果總計。清理邏輯在 lib.rs / modules.rs，
//! 與 CLI 版共用；掃描與清理在背景執行緒執行，UI 不凍結。

#![cfg_attr(windows, windows_subsystem = "windows")]

use eframe::egui;
use std::sync::mpsc::{channel, Receiver, Sender};
use system_cleaner::modules::{
    checked_size, clean_items, scan_module, ItemAction, ModuleKind, ScanItem,
};
use system_cleaner::{execute, human, is_admin, Options};

// ---- 配色（深藍底 + 藍色強調，沿用 v5.2）----
const BG: egui::Color32 = egui::Color32::from_rgb(15, 23, 42);
const PANEL: egui::Color32 = egui::Color32::from_rgb(30, 41, 59);
const PANEL_LIGHT: egui::Color32 = egui::Color32::from_rgb(40, 53, 74);
const BORDER: egui::Color32 = egui::Color32::from_rgb(51, 65, 85);
const TEXT: egui::Color32 = egui::Color32::from_rgb(226, 232, 240);
const MUTED: egui::Color32 = egui::Color32::from_rgb(148, 163, 184);
const ACCENT: egui::Color32 = egui::Color32::from_rgb(37, 99, 235);
const ACCENT_HOVER: egui::Color32 = egui::Color32::from_rgb(59, 130, 246);
const GREEN: egui::Color32 = egui::Color32::from_rgb(74, 222, 128);
const GREEN_BG: egui::Color32 = egui::Color32::from_rgb(20, 45, 32);
const AMBER: egui::Color32 = egui::Color32::from_rgb(252, 211, 77);
const AMBER_BG: egui::Color32 = egui::Color32::from_rgb(58, 42, 12);
const LOG_BG: egui::Color32 = egui::Color32::from_rgb(2, 6, 23);
const LOG_TEXT: egui::Color32 = egui::Color32::from_rgb(165, 243, 252);
const CARD_ICON_COLORS: [egui::Color32; 6] = [
    egui::Color32::from_rgb(37, 99, 235),
    egui::Color32::from_rgb(217, 119, 6),
    egui::Color32::from_rgb(5, 150, 105),
    egui::Color32::from_rgb(124, 58, 237),
    egui::Color32::from_rgb(8, 145, 178),
    egui::Color32::from_rgb(219, 39, 119),
];

enum Msg {
    Line(String),
    /// 完整清理（execute）完成。
    Done { total: u64, dry_run: bool },
    ScanDone { idx: usize, items: Vec<ScanItem> },
    CleanDone { idx: usize, total: u64 },
    OneClickDone {
        results: Vec<(usize, Vec<ScanItem>, u64)>,
        total: u64,
    },
}

struct App {
    // 完整清理選項（系統清理模組內）
    privacy: bool,
    prefetch: bool,
    dism: bool,
    no_kill: bool,
    admin: bool,
    running: bool,
    show_confirm_full: bool,
    confirm_clean_idx: Option<usize>,
    log: Vec<String>,
    summary: Option<(bool, u64)>,
    // 模組卡片牆狀態
    results: [Option<Vec<ScanItem>>; 6],
    last_result: [Option<String>; 6],
    /// 一鍵清理勾選的模組（預設只勾安全項目：快取＋系統）。
    checked_modules: [bool; 6],
    show_confirm_oneclick: bool,
    selected: Option<usize>,
    rx: Option<Receiver<Msg>>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        setup_fonts(&cc.egui_ctx);
        setup_style(&cc.egui_ctx);
        App {
            privacy: false,
            prefetch: false,
            dism: false,
            no_kill: false,
            admin: is_admin(),
            running: false,
            show_confirm_full: false,
            confirm_clean_idx: None,
            log: Vec::new(),
            summary: None,
            results: Default::default(),
            last_result: Default::default(),
            checked_modules: [true, false, true, false, false, false],
            show_confirm_oneclick: false,
            selected: None,
            rx: None,
        }
    }

    fn channel(&mut self) -> Sender<Msg> {
        let (tx, rx) = channel();
        self.rx = Some(rx);
        tx
    }

    fn start_full(&mut self, dry_run: bool, ctx: &egui::Context) {
        let opt = Options {
            dry_run,
            assume_yes: true,
            no_kill: self.no_kill,
            privacy: self.privacy,
            prefetch: self.prefetch,
            dism: self.dism,
            no_pause: true,
            quiet_children: true,
        };
        self.log.clear();
        self.summary = None;
        self.running = true;
        let tx = self.channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let tx_log = tx.clone();
            let ctx_log = ctx.clone();
            let total = execute(&opt, &mut move |line| {
                let _ = tx_log.send(Msg::Line(line));
                ctx_log.request_repaint();
            });
            let _ = tx.send(Msg::Done {
                total,
                dry_run: opt.dry_run,
            });
            ctx.request_repaint();
        });
    }

    fn start_scan(&mut self, idx: usize, ctx: &egui::Context) {
        let kind = ModuleKind::all()[idx];
        self.selected = Some(idx);
        self.running = true;
        self.log = vec![format!("掃描中：{}…", kind.title())];
        let tx = self.channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let items = scan_module(kind);
            let _ = tx.send(Msg::ScanDone { idx, items });
            ctx.request_repaint();
        });
    }

    fn start_clean(&mut self, idx: usize, ctx: &egui::Context) {
        let Some(items) = self.results[idx].clone() else {
            return;
        };
        self.running = true;
        self.log.clear();
        let tx = self.channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let tx_log = tx.clone();
            let ctx_log = ctx.clone();
            let total = clean_items(&items, &mut move |line| {
                let _ = tx_log.send(Msg::Line(line));
                ctx_log.request_repaint();
            });
            let _ = tx.send(Msg::CleanDone { idx, total });
            ctx.request_repaint();
        });
    }

    /// 一鍵清理：依序掃描＋清理勾選模組。
    /// 安全模組（快取/系統）清掃描預設勾選項目；殘留/重複檔案項目
    /// 預設不勾，一鍵只掃描報告、需單卡勾選確認才刪；唯讀模組只報告。
    fn start_oneclick(&mut self, ctx: &egui::Context) {
        let selected: Vec<usize> = (0..6).filter(|&i| self.checked_modules[i]).collect();
        if selected.is_empty() {
            return;
        }
        self.running = true;
        self.summary = None;
        self.log = vec!["一鍵清理開始…".to_string()];
        let tx = self.channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let mut results = Vec::new();
            let mut grand_total = 0u64;
            for idx in selected {
                let kind = ModuleKind::all()[idx];
                let _ = tx.send(Msg::Line(format!("掃描中：{}…", kind.title())));
                ctx.request_repaint();
                let items = scan_module(kind);
                let mut cleaned = 0u64;
                if kind.read_only() {
                    let _ = tx.send(Msg::Line(format!(
                        "{}：{} 項（唯讀報告，未刪除）",
                        kind.title(),
                        items.len()
                    )));
                } else if matches!(kind, ModuleKind::Residue | ModuleKind::Duplicates) {
                    let _ = tx.send(Msg::Line(format!(
                        "{}：掃描 {} 項，項目預設不勾，請在下方清單勾選確認後清理（未刪除）",
                        kind.title(),
                        items.len()
                    )));
                } else {
                    let tx_log = tx.clone();
                    let ctx_log = ctx.clone();
                    cleaned = clean_items(&items, &mut move |line| {
                        let _ = tx_log.send(Msg::Line(line));
                        ctx_log.request_repaint();
                    });
                    let _ = tx.send(Msg::Line(format!(
                        "{}：已清 {}",
                        kind.title(),
                        human(cleaned)
                    )));
                }
                grand_total += cleaned;
                results.push((idx, items, cleaned));
                ctx.request_repaint();
            }
            let _ = tx.send(Msg::OneClickDone {
                results,
                total: grand_total,
            });
            ctx.request_repaint();
        });
    }

    fn poll(&mut self) {
        if let Some(rx) = &self.rx {
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    Msg::Line(line) => self.log.push(line),
                    Msg::Done { total, dry_run } => {
                        self.running = false;
                        self.summary = Some((dry_run, total));
                        let idx = ModuleKind::all()
                            .iter()
                            .position(|k| *k == ModuleKind::System)
                            .unwrap();
                        self.last_result[idx] = Some(if dry_run {
                            format!("預覽可清 {}", human(total))
                        } else {
                            format!("已清 {}", human(total))
                        });
                    }
                    Msg::ScanDone { idx, items } => {
                        self.running = false;
                        let kind = ModuleKind::all()[idx];
                        let total: u64 = items.iter().map(|i| i.size).sum();
                        self.last_result[idx] = Some(if kind.read_only() {
                            format!("{} 項 · {}", items.len(), human(total))
                        } else {
                            format!(
                                "{} 項 · 勾選 {}",
                                items.len(),
                                human(checked_size(&items))
                            )
                        });
                        self.log = vec![format!(
                            "{} 掃描完成：{} 項{}",
                            kind.title(),
                            items.len(),
                            if kind.read_only() {
                                "（唯讀報告）"
                            } else {
                                "，勾選後按「清理勾選項目」"
                            }
                        )];
                        self.results[idx] = Some(items);
                    }
                    Msg::CleanDone { idx, total } => {
                        self.running = false;
                        self.summary = Some((false, total));
                        self.last_result[idx] = Some(format!("已清 {}", human(total)));
                        self.results[idx] = None;
                    }
                    Msg::OneClickDone { results, total } => {
                        self.running = false;
                        self.summary = Some((false, total));
                        for (idx, items, cleaned) in results {
                            let kind = ModuleKind::all()[idx];
                            self.last_result[idx] = Some(if kind.read_only() {
                                format!("{} 項（唯讀）", items.len())
                            } else if cleaned > 0 {
                                format!("已清 {}", human(cleaned))
                            } else {
                                format!("{} 項 · 待勾選確認", items.len())
                            });
                            self.results[idx] = Some(items);
                        }
                        self.log
                            .push(format!("一鍵清理完成，共清出 {}", human(total)));
                    }
                }
            }
        }
    }
}

/// egui 預設字型沒有中文，載入 Windows 內建微軟正黑體；找不到就用預設。
fn setup_fonts(ctx: &egui::Context) {
    let candidates = [
        r"C:\Windows\Fonts\msjh.ttc",
        r"C:\Windows\Fonts\msjh.ttf",
        r"C:\Windows\Fonts\mingliu.ttc",
    ];
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            let mut fonts = egui::FontDefinitions::default();
            fonts
                .font_data
                .insert("msjh".to_owned(), egui::FontData::from_owned(bytes).into());
            for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                fonts
                    .families
                    .entry(family)
                    .or_default()
                    .insert(0, "msjh".to_owned());
            }
            ctx.set_fonts(fonts);
            return;
        }
    }
}

fn setup_style(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = PANEL;
    visuals.extreme_bg_color = LOG_BG;
    visuals.faint_bg_color = PANEL;
    visuals.override_text_color = Some(TEXT);
    visuals.selection.bg_fill = ACCENT;
    visuals.selection.stroke = egui::Stroke::new(1.0, egui::Color32::WHITE);
    visuals.hyperlink_color = ACCENT_HOVER;
    visuals.window_corner_radius = egui::CornerRadius::same(12);
    visuals.window_stroke = egui::Stroke::new(1.0, BORDER);
    visuals.widgets.noninteractive.bg_fill = PANEL;
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, TEXT);
    visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::same(8);
    visuals.widgets.inactive.bg_fill = PANEL_LIGHT;
    visuals.widgets.inactive.weak_bg_fill = PANEL_LIGHT;
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, TEXT);
    visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(8);
    visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(51, 65, 85);
    visuals.widgets.hovered.weak_bg_fill = egui::Color32::from_rgb(51, 65, 85);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, egui::Color32::WHITE);
    visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(8);
    visuals.widgets.active.bg_fill = ACCENT;
    visuals.widgets.active.weak_bg_fill = ACCENT;
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0, egui::Color32::WHITE);
    visuals.widgets.active.corner_radius = egui::CornerRadius::same(8);
    visuals.widgets.open.bg_fill = PANEL_LIGHT;
    visuals.widgets.open.corner_radius = egui::CornerRadius::same(8);
    ctx.set_visuals(visuals);

    ctx.all_styles_mut(|style| {
        use egui::{FontFamily, FontId, TextStyle};
        style
            .text_styles
            .insert(TextStyle::Heading, FontId::new(26.0, FontFamily::Proportional));
        style
            .text_styles
            .insert(TextStyle::Body, FontId::new(15.0, FontFamily::Proportional));
        style
            .text_styles
            .insert(TextStyle::Button, FontId::new(16.0, FontFamily::Proportional));
        style
            .text_styles
            .insert(TextStyle::Small, FontId::new(13.0, FontFamily::Proportional));
        style
            .text_styles
            .insert(TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace));
        style.spacing.item_spacing = egui::vec2(10.0, 8.0);
        style.spacing.button_padding = egui::vec2(16.0, 8.0);
        style.spacing.interact_size.y = 28.0;
    });
}

fn card() -> egui::Frame {
    egui::Frame::new()
        .fill(PANEL)
        .corner_radius(egui::CornerRadius::same(12))
        .stroke(egui::Stroke::new(1.0, BORDER))
        .inner_margin(egui::Margin::same(16))
}

fn pill(ui: &mut egui::Ui, text: &str, fill: egui::Color32, color: egui::Color32) {
    egui::Frame::new()
        .fill(fill)
        .corner_radius(egui::CornerRadius::same(255))
        .stroke(egui::Stroke::new(1.0, BORDER))
        .inner_margin(egui::Margin::symmetric(12, 4))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).size(13.0).strong().color(color));
        });
}

fn option_row(ui: &mut egui::Ui, value: &mut bool, title: &str, desc: &str) {
    ui.checkbox(
        value,
        egui::RichText::new(title).size(15.5).strong().color(TEXT),
    );
    ui.horizontal(|ui| {
        ui.add_space(26.0);
        let w = (ui.available_width() - 26.0).max(120.0);
        ui.allocate_ui_with_layout(
            egui::vec2(w, 18.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_max_width(w);
                ui.add(egui::Label::new(
                    egui::RichText::new(desc).size(13.0).color(MUTED),
                ).wrap());
            },
        );
    });
    ui.add_space(4.0);
}

#[cfg(windows)]
fn restart_as_admin(ctx: &egui::Context) {
    if let Ok(exe) = std::env::current_exe() {
        let path = exe.to_string_lossy().replace('\'', "''");
        let cmd = format!("Start-Process -FilePath '{}' -Verb RunAs", path);
        let spawned = std::process::Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &cmd])
            .spawn();
        if spawned.is_ok() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl App {
    /// 六模組單欄列表（v5.3.3：六列固定等高、全部垂直置中對齊）。
    /// 每列內容高固定 80、frame 內距上下 12 → 列高一律 104，間距 10。
    /// 欄寬鎖定：圖示 48 + 間距 12 + 文字欄（剩餘寬，單行截斷不換行）
    /// + 間距 12 + 勾選格 72 + 間距 12 + 掃描格 88 = 列內寬，不溢出。
    /// 視窗 760 寬時列內寬約 672，文字欄約 428。
    fn module_list(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        const ROW_H: f32 = 80.0;
        let kinds = ModuleKind::all();
        for (idx, kind) in kinds.iter().enumerate() {
            let kind = *kind;
            let selected = self.selected == Some(idx);
            let row_w = ui.available_width();
            egui::Frame::new()
                .fill(if selected { PANEL_LIGHT } else { PANEL })
                .corner_radius(egui::CornerRadius::same(14))
                .stroke(egui::Stroke::new(
                    if selected { 2.0 } else { 1.0 },
                    if selected { ACCENT_HOVER } else { BORDER },
                ))
                .inner_margin(egui::Margin::symmetric(16, 12))
                .show(ui, |ui| {
                    let inner_w = (row_w - 32.0).max(300.0);
                    ui.set_width(inner_w);
                    ui.set_max_width(inner_w);
                    let text_w = (inner_w - 48.0 - 12.0 - 12.0 - 72.0 - 12.0 - 88.0).max(150.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(inner_w, ROW_H),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 12.0;
                            // 圖示：48×48，置於 48×80 格正中央
                            let (cell, _) = ui.allocate_exact_size(
                                egui::vec2(48.0, ROW_H),
                                egui::Sense::hover(),
                            );
                            let icon_rect = egui::Rect::from_center_size(
                                cell.center(),
                                egui::vec2(48.0, 48.0),
                            );
                            ui.painter().rect_filled(
                                icon_rect,
                                egui::CornerRadius::same(12),
                                CARD_ICON_COLORS[idx],
                            );
                            ui.painter().text(
                                icon_rect.center(),
                                egui::Align2::CENTER_CENTER,
                                kind.icon(),
                                egui::FontId::proportional(23.0),
                                egui::Color32::WHITE,
                            );
                            // 文字欄：三行固定高，整欄垂直置中，單行截斷不換行
                            ui.allocate_ui_with_layout(
                                egui::vec2(text_w, ROW_H),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    ui.set_max_width(text_w);
                                    ui.spacing_mut().item_spacing.y = 3.0;
                                    ui.add_space(7.0);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 8.0;
                                        ui.label(
                                            egui::RichText::new(kind.title())
                                                .size(17.0)
                                                .strong()
                                                .color(TEXT),
                                        );
                                        ui.label(
                                            egui::RichText::new(kind.subtitle())
                                                .size(12.0)
                                                .color(MUTED),
                                        );
                                    });
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(kind.desc())
                                                .size(13.0)
                                                .color(MUTED),
                                        )
                                        .truncate(),
                                    );
                                    let last = self.last_result[idx]
                                        .clone()
                                        .unwrap_or_else(|| "尚未掃描".to_string());
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(last)
                                                .size(13.0)
                                                .color(GREEN),
                                        )
                                        .truncate(),
                                    );
                                },
                            );
                            // 勾選格：72×80，勾選框垂直置中
                            ui.allocate_ui_with_layout(
                                egui::vec2(72.0, ROW_H),
                                egui::Layout::top_down(egui::Align::Center),
                                |ui| {
                                    ui.add_space(27.0);
                                    ui.checkbox(
                                        &mut self.checked_modules[idx],
                                        egui::RichText::new("一鍵").size(14.0).color(TEXT),
                                    );
                                },
                            );
                            // 掃描格：88×80，按鈕 88×40 垂直置中，六列一致
                            ui.allocate_ui_with_layout(
                                egui::vec2(88.0, ROW_H),
                                egui::Layout::top_down(egui::Align::Center),
                                |ui| {
                                    ui.add_space(20.0);
                                    if ui
                                        .add_enabled(
                                            !self.running,
                                            egui::Button::new(
                                                egui::RichText::new("掃描")
                                                    .size(15.0)
                                                    .strong()
                                                    .color(egui::Color32::WHITE),
                                            )
                                            .fill(ACCENT)
                                            .corner_radius(egui::CornerRadius::same(10))
                                            .min_size(egui::vec2(88.0, 40.0)),
                                        )
                                        .clicked()
                                    {
                                        self.start_scan(idx, ctx);
                                    }
                                },
                            );
                        },
                    );
                });
            ui.add_space(10.0);
        }
    }

    /// 選定模組的結果清單：勾選、預覽容量、確認清理。
    fn module_detail(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let Some(idx) = self.selected else {
            card().show(ui, |ui| {
                ui.set_max_width(ui.available_width());
                ui.label(
                    egui::RichText::new(
                        "點任一模組列的「掃描」開始。先掃描報告、勾選確認才會刪除；不會刪除下載、文件、桌面、瀏覽器密碼與書籤。",
                    )
                    .size(14.5)
                    .color(MUTED),
                );
            });
            return;
        };
        let kind = ModuleKind::all()[idx];
        card().show(ui, |ui| {
            ui.set_max_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!("{} {}", kind.title(), kind.subtitle()))
                        .size(17.0)
                        .strong()
                        .color(TEXT),
                );
                if kind.read_only() {
                    pill(ui, "唯讀報告", PANEL_LIGHT, MUTED);
                }
                if self.running {
                    ui.spinner();
                    ui.label(egui::RichText::new("執行中…").size(14.0).color(MUTED));
                }
            });
            ui.add_space(8.0);

            // 系統清理模組：完整清理選項（沿用 v5.2 行為）
            if kind == ModuleKind::System {
                ui.add_enabled_ui(!self.running, |ui| {
                    option_row(
                        ui,
                        &mut self.privacy,
                        "隱私模式",
                        "另外清理瀏覽器 Cookie 與最近開啟紀錄（網站會需要重新登入）",
                    );
                    option_row(
                        ui,
                        &mut self.prefetch,
                        "清理 Prefetch",
                        "另外清理程式預讀快取，需要系統管理員身分",
                    );
                    option_row(
                        ui,
                        &mut self.dism,
                        "DISM 元件清理",
                        "另外執行 Windows 元件存放區清理，需要系統管理員身分，時間較長",
                    );
                    option_row(
                        ui,
                        &mut self.no_kill,
                        "不關閉瀏覽器",
                        "保留開啟中的瀏覽器；被鎖定的快取可能無法刪除",
                    );
                });
                let btn_w = ((ui.available_width() - 10.0) / 2.0).max(140.0);
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            !self.running,
                            egui::Button::new(
                                egui::RichText::new("預覽掃描").size(15.0).strong().color(TEXT),
                            )
                            .fill(PANEL_LIGHT)
                            .stroke(egui::Stroke::new(1.0, BORDER))
                            .corner_radius(egui::CornerRadius::same(10))
                            .min_size(egui::vec2(btn_w, 42.0)),
                        )
                        .clicked()
                    {
                        self.start_full(true, ctx);
                    }
                    if ui
                        .add_enabled(
                            !self.running,
                            egui::Button::new(
                                egui::RichText::new("開始完整清理")
                                    .size(15.0)
                                    .strong()
                                    .color(egui::Color32::WHITE),
                            )
                            .fill(ACCENT)
                            .corner_radius(egui::CornerRadius::same(10))
                            .min_size(egui::vec2(btn_w, 42.0)),
                        )
                        .clicked()
                    {
                        self.show_confirm_full = true;
                    }
                });
                ui.add_space(8.0);
            }

            let Some(items) = &mut self.results[idx] else {
                ui.label(
                    egui::RichText::new("尚未掃描，按上方模組列的「掃描」。")
                        .size(14.0)
                        .color(MUTED),
                );
                return;
            };
            let max_size = items.iter().map(|i| i.size).max().unwrap_or(0).max(1);
            egui::ScrollArea::vertical()
                .id_salt(("module-items", idx))
                .max_height(320.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_max_width(ui.available_width());
                    for item in items.iter_mut() {
                        ui.horizontal(|ui| {
                            if item.action == ItemAction::ReportOnly {
                                ui.add_space(26.0);
                            } else {
                                ui.add_enabled(
                                    !self.running,
                                    egui::Checkbox::new(&mut item.checked, ""),
                                );
                            }
                            let text_w = (ui.available_width() - 8.0).max(160.0);
                            ui.allocate_ui_with_layout(
                                egui::vec2(text_w, 40.0),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    ui.set_max_width(text_w);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(
                                            egui::RichText::new(&item.label)
                                                .size(14.5)
                                                .strong()
                                                .color(TEXT),
                                        );
                                        ui.label(
                                            egui::RichText::new(human(item.size))
                                                .size(14.0)
                                                .strong()
                                                .color(GREEN),
                                        );
                                    });
                                    ui.add(egui::Label::new(
                                        egui::RichText::new(&item.detail).size(12.0).color(MUTED),
                                    ).wrap());
                                if kind == ModuleKind::Storage {
                                    let frac = item.size as f32 / max_size as f32;
                                    let bar_w = (ui.available_width() - 8.0).max(60.0);
                                    let (rect, _) = ui.allocate_exact_size(
                                        egui::vec2(bar_w, 8.0),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().rect_filled(
                                        rect,
                                        egui::CornerRadius::same(4),
                                        PANEL_LIGHT,
                                    );
                                    let mut fill = rect;
                                    fill.set_width(bar_w * frac);
                                    ui.painter().rect_filled(
                                        fill,
                                        egui::CornerRadius::same(4),
                                        ACCENT_HOVER,
                                    );
                                }
                                },
                            );
                        });
                        ui.add_space(4.0);
                    }
                });

            if !kind.read_only() {
                let items = self.results[idx].as_ref().unwrap();
                let checked = checked_size(items);
                let checked_count = items
                    .iter()
                    .filter(|i| i.checked && i.action != ItemAction::ReportOnly)
                    .count();
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(format!(
                        "已勾選 {checked_count} 項，預計釋放 {}",
                        human(checked)
                    ))
                    .size(15.0)
                    .strong()
                    .color(TEXT),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    {
                        if ui
                            .add_enabled(
                                !self.running && checked_count > 0,
                                egui::Button::new(
                                    egui::RichText::new("清理勾選項目")
                                        .size(15.0)
                                        .strong()
                                        .color(egui::Color32::WHITE),
                                )
                                .fill(ACCENT)
                                .corner_radius(egui::CornerRadius::same(10))
                                .min_size(egui::vec2(160.0, 42.0)),
                            )
                            .clicked()
                        {
                            self.confirm_clean_idx = Some(idx);
                        }
                    }
                });
            }
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = &ui.ctx().clone();
        self.poll();

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin::same(20)))
            .show(ui, |ui| {
                ui.set_max_width(ui.available_width());
                ui.set_max_width(ui.available_width());
                egui::ScrollArea::vertical()
                    .id_salt("main-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // ---- 標題列 ----
                        ui.horizontal(|ui| {
                            let (rect, _) =
                                ui.allocate_exact_size(egui::vec2(48.0, 48.0), egui::Sense::hover());
                            ui.painter()
                                .rect_filled(rect, egui::CornerRadius::same(12), ACCENT);
                            ui.painter().text(
                                rect.center(),
                                egui::Align2::CENTER_CENTER,
                                "清",
                                egui::FontId::proportional(24.0),
                                egui::Color32::WHITE,
                            );
                            ui.add_space(4.0);
                            ui.vertical(|ui| {
                                ui.label(
                                    egui::RichText::new("系統清理工具")
                                        .size(26.0)
                                        .strong()
                                        .color(TEXT),
                                );
                                ui.label(
                                    egui::RichText::new("先掃描、再清理 · 不上傳任何資料")
                                        .size(13.5)
                                        .color(MUTED),
                                );
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                pill(ui, "v5.3.3", PANEL_LIGHT, TEXT);
                                if self.admin {
                                    pill(ui, "系統管理員", GREEN_BG, GREEN);
                                }
                            });
                        });
                        ui.add_space(14.0);

                        if !self.admin {
                            egui::Frame::new()
                                .fill(AMBER_BG)
                                .corner_radius(egui::CornerRadius::same(12))
                                .stroke(egui::Stroke::new(
                                    1.0,
                                    egui::Color32::from_rgb(120, 84, 20),
                                ))
                                .inner_margin(egui::Margin::same(14))
                                .show(ui, |ui| {
                                    ui.set_max_width(ui.available_width());
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(
                                                "目前不是系統管理員身分，系統暫存檔與進階項目會略過。",
                                            )
                                            .size(14.5)
                                            .color(AMBER),
                                        )
                                        .wrap(),
                                    );
                                    ui.add_space(8.0);
                                    #[cfg(windows)]
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                egui::RichText::new(
                                                    "以系統管理員身分重新啟動",
                                                )
                                                .size(14.0)
                                                .strong()
                                                .color(egui::Color32::from_rgb(30, 20, 0)),
                                            )
                                            .fill(AMBER)
                                            .corner_radius(egui::CornerRadius::same(8))
                                            .min_size(egui::vec2(260.0, 36.0)),
                                        )
                                        .clicked()
                                    {
                                        restart_as_admin(ctx);
                                    }
                                });
                            ui.add_space(12.0);
                        }

                        // ---- 一鍵清理 ----
                        {
                            let n = self.checked_modules.iter().filter(|&&c| c).count();
                            ui.horizontal(|ui| {
                                let btn_w = ui.available_width()
                                    - if self.running { 36.0 } else { 0.0 };
                                if ui
                                    .add_enabled(
                                        !self.running && n > 0,
                                        egui::Button::new(
                                            egui::RichText::new(format!(
                                                "一鍵清理（已勾選 {n} 項）"
                                            ))
                                            .size(18.0)
                                            .strong()
                                            .color(egui::Color32::WHITE),
                                        )
                                        .fill(ACCENT)
                                        .corner_radius(egui::CornerRadius::same(12))
                                        .min_size(egui::vec2(btn_w, 52.0)),
                                    )
                                    .clicked()
                                {
                                    self.show_confirm_oneclick = true;
                                }
                                if self.running {
                                    ui.spinner();
                                }
                            });
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(
                                        "勾選下方模組後按一鍵，依序掃描＋清理；殘留/重複檔案只掃描，需勾選確認才刪。",
                                    )
                                    .size(13.5)
                                    .color(MUTED),
                                )
                                .wrap(),
                            );
                            ui.add_space(12.0);
                        }

                        // ---- 模組單欄列表 ----
                        self.module_list(ui, ctx);
                        ui.add_space(2.0);

                        // ---- 模組明細 ----
                        self.module_detail(ui, ctx);

                        // ---- 總計 ----
                        if let Some((dry_run, total)) = self.summary {
                            ui.add_space(14.0);
                            egui::Frame::new()
                                .fill(GREEN_BG)
                                .corner_radius(egui::CornerRadius::same(12))
                                .stroke(egui::Stroke::new(
                                    1.0,
                                    egui::Color32::from_rgb(34, 90, 55),
                                ))
                                .inner_margin(egui::Margin::same(16))
                                .show(ui, |ui| {
                                    ui.set_max_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            egui::RichText::new(if dry_run {
                                                "預覽完成，預計可清出"
                                            } else {
                                                "清理完成，共清出"
                                            })
                                            .size(16.0)
                                            .color(TEXT),
                                        );
                                        ui.label(
                                            egui::RichText::new(human(total))
                                                .size(28.0)
                                                .strong()
                                                .color(GREEN),
                                        );
                                    });
                                });
                        }

                        // ---- Log ----
                        ui.add_space(14.0);
                        egui::Frame::new()
                            .fill(LOG_BG)
                            .corner_radius(egui::CornerRadius::same(12))
                            .stroke(egui::Stroke::new(1.0, BORDER))
                            .inner_margin(egui::Margin::same(14))
                            .show(ui, |ui| {
                                ui.set_max_width(ui.available_width());
                                egui::ScrollArea::vertical()
                                    .id_salt("log-scroll")
                                    .stick_to_bottom(true)
                                    .max_height(180.0)
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        if self.log.is_empty() {
                                            ui.label(
                                                egui::RichText::new(
                                                    "執行結果會顯示在這裡，先掃描任一工具看看。",
                                                )
                                                .size(13.5)
                                                .color(MUTED),
                                            );
                                        }
                                        for line in &self.log {
                                            ui.label(
                                                egui::RichText::new(line)
                                                    .monospace()
                                                    .size(13.0)
                                                    .color(LOG_TEXT),
                                            );
                                        }
                                    });
                            });
                    });
            });

        // ---- 完整清理確認 ----
        if self.show_confirm_full {
            let mut open = true;
            egui::Window::new("確認執行")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.set_min_width(360.0);
                    ui.label(
                        egui::RichText::new(
                            "警告：瀏覽器會被強制關閉，未儲存的表單或分頁狀態可能遺失。",
                        )
                        .size(15.0)
                        .color(AMBER),
                    );
                    ui.label(
                        egui::RichText::new("確定要開始完整清理嗎？")
                            .size(15.0)
                            .color(TEXT),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("確定清理")
                                        .size(15.0)
                                        .strong()
                                        .color(egui::Color32::WHITE),
                                )
                                .fill(ACCENT)
                                .corner_radius(egui::CornerRadius::same(8))
                                .min_size(egui::vec2(130.0, 40.0)),
                            )
                            .clicked()
                        {
                            self.show_confirm_full = false;
                            self.start_full(false, ctx);
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("取消")
                                        .size(15.0)
                                        .strong()
                                        .color(TEXT),
                                )
                                .fill(PANEL_LIGHT)
                                .stroke(egui::Stroke::new(1.0, BORDER))
                                .corner_radius(egui::CornerRadius::same(8))
                                .min_size(egui::vec2(130.0, 40.0)),
                            )
                            .clicked()
                        {
                            self.show_confirm_full = false;
                        }
                    });
                });
            if !open {
                self.show_confirm_full = false;
            }
        }

        // ---- 一鍵清理確認 ----
        if self.show_confirm_oneclick {
            let names: Vec<&str> = (0..6)
                .filter(|&i| self.checked_modules[i])
                .map(|i| ModuleKind::all()[i].title())
                .collect();
            let mut open = true;
            egui::Window::new("確認一鍵清理")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.set_min_width(380.0);
                    ui.label(
                        egui::RichText::new(format!(
                            "將依序掃描＋清理：{}。",
                            names.join("、")
                        ))
                        .size(15.0)
                        .color(TEXT),
                    );
                    ui.label(
                        egui::RichText::new(
                            "快取/系統直接清理；殘留/重複檔案只掃描，勾選確認才刪。刪除後無法復原。",
                        )
                        .size(14.0)
                        .color(AMBER),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("確定一鍵清理")
                                        .size(15.0)
                                        .strong()
                                        .color(egui::Color32::WHITE),
                                )
                                .fill(ACCENT)
                                .corner_radius(egui::CornerRadius::same(8))
                                .min_size(egui::vec2(150.0, 40.0)),
                            )
                            .clicked()
                        {
                            self.show_confirm_oneclick = false;
                            self.start_oneclick(ctx);
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("取消")
                                        .size(15.0)
                                        .strong()
                                        .color(TEXT),
                                )
                                .fill(PANEL_LIGHT)
                                .stroke(egui::Stroke::new(1.0, BORDER))
                                .corner_radius(egui::CornerRadius::same(8))
                                .min_size(egui::vec2(110.0, 40.0)),
                            )
                            .clicked()
                        {
                            self.show_confirm_oneclick = false;
                        }
                    });
                });
            if !open {
                self.show_confirm_oneclick = false;
            }
        }

        // ---- 模組清理確認 ----
        if let Some(idx) = self.confirm_clean_idx {
            let kind = ModuleKind::all()[idx];
            let checked = self.results[idx]
                .as_ref()
                .map(|items| checked_size(items))
                .unwrap_or(0);
            let mut open = true;
            egui::Window::new("確認清理")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.set_min_width(360.0);
                    ui.label(
                        egui::RichText::new(format!(
                            "{}：將刪除勾選項目，預計釋放 {}。",
                            kind.title(),
                            human(checked)
                        ))
                        .size(15.0)
                        .color(TEXT),
                    );
                    ui.label(
                        egui::RichText::new("刪除後無法復原，確定要執行嗎？")
                            .size(15.0)
                            .color(AMBER),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("確定清理")
                                        .size(15.0)
                                        .strong()
                                        .color(egui::Color32::WHITE),
                                )
                                .fill(ACCENT)
                                .corner_radius(egui::CornerRadius::same(8))
                                .min_size(egui::vec2(130.0, 40.0)),
                            )
                            .clicked()
                        {
                            self.confirm_clean_idx = None;
                            self.start_clean(idx, ctx);
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("取消")
                                        .size(15.0)
                                        .strong()
                                        .color(TEXT),
                                )
                                .fill(PANEL_LIGHT)
                                .stroke(egui::Stroke::new(1.0, BORDER))
                                .corner_radius(egui::CornerRadius::same(8))
                                .min_size(egui::vec2(130.0, 40.0)),
                            )
                            .clicked()
                        {
                            self.confirm_clean_idx = None;
                        }
                    });
                });
            if !open {
                self.confirm_clean_idx = None;
            }
        }
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("系統清理工具 v5.3.3")
            .with_inner_size([760.0, 680.0])
            .with_min_inner_size([700.0, 600.0])
            .with_max_inner_size([900.0, 1000.0]),
        ..Default::default()
    };
    eframe::run_native(
        "系統清理工具 v5.3.3",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}
