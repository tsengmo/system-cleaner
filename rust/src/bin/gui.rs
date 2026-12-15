//! 系統清理工具 GUI 版（v5.2.1）
//!
//! 清理邏輯與 CLI 版共用 lib.rs；清理在背景執行緒執行，
//! 逐行訊息透過 channel 送回視窗即時顯示，UI 不凍結。
//! v5.2.1：深色主題、卡片化版面、管理員重啟按鈕（功能不變）。

#![cfg_attr(windows, windows_subsystem = "windows")]

use eframe::egui;
use std::sync::mpsc::{channel, Receiver, Sender};
use system_cleaner::{execute, human, is_admin, Options};

// ---- 配色（深藍底 + 藍色強調，呼應程式圖示）----
const BG: egui::Color32 = egui::Color32::from_rgb(15, 23, 42); // slate-900
const PANEL: egui::Color32 = egui::Color32::from_rgb(30, 41, 59); // slate-800
const PANEL_LIGHT: egui::Color32 = egui::Color32::from_rgb(40, 53, 74);
const BORDER: egui::Color32 = egui::Color32::from_rgb(51, 65, 85); // slate-700
const TEXT: egui::Color32 = egui::Color32::from_rgb(226, 232, 240); // slate-200
const MUTED: egui::Color32 = egui::Color32::from_rgb(148, 163, 184); // slate-400
const ACCENT: egui::Color32 = egui::Color32::from_rgb(37, 99, 235); // blue-600
const ACCENT_HOVER: egui::Color32 = egui::Color32::from_rgb(59, 130, 246); // blue-500
const GREEN: egui::Color32 = egui::Color32::from_rgb(74, 222, 128); // green-400
const GREEN_BG: egui::Color32 = egui::Color32::from_rgb(20, 45, 32);
const AMBER: egui::Color32 = egui::Color32::from_rgb(252, 211, 77); // amber-300
const AMBER_BG: egui::Color32 = egui::Color32::from_rgb(58, 42, 12);
const LOG_BG: egui::Color32 = egui::Color32::from_rgb(2, 6, 23); // slate-950
const LOG_TEXT: egui::Color32 = egui::Color32::from_rgb(165, 243, 252); // cyan-200

enum Msg {
    Line(String),
    Done { total: u64, dry_run: bool },
}

struct App {
    privacy: bool,
    prefetch: bool,
    dism: bool,
    no_kill: bool,
    admin: bool,
    running: bool,
    show_confirm: bool,
    log: Vec<String>,
    summary: Option<(bool, u64)>, // (是否預覽, 總容量)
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
            show_confirm: false,
            log: Vec::new(),
            summary: None,
            rx: None,
        }
    }

    fn start(&mut self, dry_run: bool, ctx: &egui::Context) {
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
        let (tx, rx): (Sender<Msg>, Receiver<Msg>) = channel();
        self.rx = Some(rx);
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

    fn poll(&mut self) {
        if let Some(rx) = &self.rx {
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    Msg::Line(line) => self.log.push(line),
                    Msg::Done { total, dry_run } => {
                        self.running = false;
                        self.summary = Some((dry_run, total));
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
            fonts.font_data.insert(
                "msjh".to_owned(),
                egui::FontData::from_owned(bytes).into(),
            );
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

/// 深色主題 + 字級 + 圓角間距。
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
        style.text_styles.insert(
            TextStyle::Heading,
            FontId::new(26.0, FontFamily::Proportional),
        );
        style
            .text_styles
            .insert(TextStyle::Body, FontId::new(15.0, FontFamily::Proportional));
        style.text_styles.insert(
            TextStyle::Button,
            FontId::new(16.0, FontFamily::Proportional),
        );
        style
            .text_styles
            .insert(TextStyle::Small, FontId::new(13.0, FontFamily::Proportional));
        style.text_styles.insert(
            TextStyle::Monospace,
            FontId::new(13.0, FontFamily::Monospace),
        );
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

/// 選項列：勾選框 + 粗體標題，下一行縮排小字說明。
fn option_row(ui: &mut egui::Ui, value: &mut bool, title: &str, desc: &str) {
    ui.checkbox(
        value,
        egui::RichText::new(title).size(15.5).strong().color(TEXT),
    );
    ui.horizontal(|ui| {
        ui.add_space(26.0);
        ui.label(egui::RichText::new(desc).size(13.0).color(MUTED));
    });
    ui.add_space(4.0);
}

/// 以系統管理員身分重新啟動自己（觸發 UAC），成功啟動後關閉目前視窗。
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

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = &ui.ctx().clone();
        self.poll();

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(BG)
                    .inner_margin(egui::Margin::same(20)),
            )
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                // ---- 標題列 ----
                ui.horizontal(|ui| {
                    // 圖示感色塊（呼應藍底圖示）
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(48.0, 48.0), egui::Sense::hover());
                    ui.painter().rect_filled(rect, egui::CornerRadius::same(12), ACCENT);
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
                            egui::RichText::new("暫存檔 · 瀏覽器快取 · 資源回收筒，一鍵清乾淨")
                                .size(13.5)
                                .color(MUTED),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        egui::Frame::new()
                            .fill(PANEL_LIGHT)
                            .corner_radius(egui::CornerRadius::same(255))
                            .stroke(egui::Stroke::new(1.0, BORDER))
                            .inner_margin(egui::Margin::symmetric(12, 4))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new("v5.2.1").size(13.0).strong().color(TEXT),
                                );
                            });
                        if self.admin {
                            egui::Frame::new()
                                .fill(GREEN_BG)
                                .corner_radius(egui::CornerRadius::same(255))
                                .inner_margin(egui::Margin::symmetric(12, 4))
                                .show(ui, |ui| {
                                    ui.label(
                                        egui::RichText::new("系統管理員")
                                            .size(13.0)
                                            .strong()
                                            .color(GREEN),
                                    );
                                });
                        }
                    });
                });
                ui.add_space(14.0);

                // ---- 說明卡 ----
                card().show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("●").size(13.0).color(GREEN));
                        ui.label(
                            egui::RichText::new("將清理：")
                                .size(15.0)
                                .strong()
                                .color(TEXT),
                        );
                        ui.label(
                            egui::RichText::new("使用者與系統暫存檔、瀏覽器快取、資源回收筒")
                                .size(15.0)
                                .color(TEXT),
                        );
                    });
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("●").size(13.0).color(MUTED));
                        ui.label(
                            egui::RichText::new("不會刪除：")
                                .size(15.0)
                                .strong()
                                .color(TEXT),
                        );
                        ui.label(
                            egui::RichText::new("下載、文件、桌面、瀏覽器密碼與書籤")
                                .size(15.0)
                                .color(MUTED),
                        );
                    });
                });
                ui.add_space(12.0);

                // ---- 非管理員提示條 ----
                if !self.admin {
                    egui::Frame::new()
                        .fill(AMBER_BG)
                        .corner_radius(egui::CornerRadius::same(12))
                        .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(120, 84, 20)))
                        .inner_margin(egui::Margin::same(14))
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(
                                        "目前不是系統管理員身分，系統暫存檔與進階項目會略過。",
                                    )
                                    .size(14.5)
                                    .color(AMBER),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        #[cfg(windows)]
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    egui::RichText::new("以系統管理員身分重新啟動")
                                                        .size(14.0)
                                                        .strong()
                                                        .color(egui::Color32::from_rgb(30, 20, 0)),
                                                )
                                                .fill(AMBER)
                                                .corner_radius(egui::CornerRadius::same(8))
                                                .min_size(egui::vec2(0.0, 36.0)),
                                            )
                                            .clicked()
                                        {
                                            restart_as_admin(ctx);
                                        }
                                    },
                                );
                            });
                        });
                    ui.add_space(12.0);
                }

                // ---- 選項卡 ----
                card().show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(
                        egui::RichText::new("清理選項")
                            .size(16.0)
                            .strong()
                            .color(TEXT),
                    );
                    ui.add_space(6.0);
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
                });
                ui.add_space(14.0);

                // ---- 按鈕列（撐滿寬度平分）----
                let btn_w = {
                    let reserve = if self.running { 120.0 } else { 0.0 };
                    ((ui.available_width() - reserve - 10.0) / 2.0).max(140.0)
                };
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            !self.running,
                            egui::Button::new(
                                egui::RichText::new("預覽掃描")
                                    .size(16.0)
                                    .strong()
                                    .color(TEXT),
                            )
                            .fill(PANEL_LIGHT)
                            .stroke(egui::Stroke::new(1.0, BORDER))
                            .corner_radius(egui::CornerRadius::same(10))
                            .min_size(egui::vec2(btn_w, 46.0)),
                        )
                        .clicked()
                    {
                        self.start(true, ctx);
                    }
                    if ui
                        .add_enabled(
                            !self.running,
                            egui::Button::new(
                                egui::RichText::new("開始清理")
                                    .size(16.0)
                                    .strong()
                                    .color(egui::Color32::WHITE),
                            )
                            .fill(ACCENT)
                            .corner_radius(egui::CornerRadius::same(10))
                            .min_size(egui::vec2(btn_w, 46.0)),
                        )
                        .clicked()
                    {
                        self.show_confirm = true;
                    }
                    if self.running {
                        ui.add_space(6.0);
                        ui.spinner();
                        ui.label(egui::RichText::new("執行中…").size(15.0).color(MUTED));
                    }
                });

                // ---- 總計 ----
                if let Some((dry_run, total)) = self.summary {
                    ui.add_space(14.0);
                    egui::Frame::new()
                        .fill(GREEN_BG)
                        .corner_radius(egui::CornerRadius::same(12))
                        .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(34, 90, 55)))
                        .inner_margin(egui::Margin::same(16))
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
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
                                ui.label(
                                    egui::RichText::new("（不含資源回收筒）")
                                        .size(13.0)
                                        .color(MUTED),
                                );
                            });
                        });
                }

                // ---- Log ----
                ui.add_space(14.0);
                let log_height = (ui.available_height() - 4.0).max(110.0);
                egui::Frame::new()
                    .fill(LOG_BG)
                    .corner_radius(egui::CornerRadius::same(12))
                    .stroke(egui::Stroke::new(1.0, BORDER))
                    .inner_margin(egui::Margin::same(14))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        egui::ScrollArea::vertical()
                            .stick_to_bottom(true)
                            .max_height(log_height)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                if self.log.is_empty() {
                                    ui.label(
                                        egui::RichText::new("執行結果會顯示在這裡，先按「預覽掃描」看看能清出多少。")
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

        // ---- 確認對話框 ----
        if self.show_confirm {
            let mut open = true;
            egui::Window::new("確認執行")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.set_min_width(360.0);
                    ui.label(
                        egui::RichText::new("警告：瀏覽器會被強制關閉，未儲存的表單或分頁狀態可能遺失。")
                            .size(15.0)
                            .color(AMBER),
                    );
                    ui.label(
                        egui::RichText::new("確定要開始清理嗎？")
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
                            self.show_confirm = false;
                            self.start(false, ctx);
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
                            self.show_confirm = false;
                        }
                    });
                });
            if !open {
                self.show_confirm = false;
            }
        }
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("系統清理工具 v5.2.1")
            .with_inner_size([760.0, 680.0])
            .with_min_inner_size([600.0, 540.0]),
        ..Default::default()
    };
    eframe::run_native(
        "系統清理工具 v5.2.1",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}
