//! 系統清理工具 GUI 版（v5.1）
//!
//! 清理邏輯與 CLI 版共用 lib.rs；清理在背景執行緒執行，
//! 逐行訊息透過 channel 送回視窗即時顯示，UI 不凍結。

#![cfg_attr(windows, windows_subsystem = "windows")]

use eframe::egui;
use std::sync::mpsc::{channel, Receiver, Sender};
use system_cleaner::{execute, human, is_admin, Options};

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
    summary: Option<String>,
    rx: Option<Receiver<Msg>>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        setup_fonts(&cc.egui_ctx);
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
                        self.summary = Some(if dry_run {
                            format!("預覽完成：預計可清出 {}（不含資源回收筒）", human(total))
                        } else {
                            format!("清理完成：共清出 {}（不含資源回收筒）", human(total))
                        });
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

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = &ui.ctx().clone();
        self.poll();

        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("系統清理工具 v5.1");
            ui.add_space(4.0);
            ui.label("將清理：使用者與系統暫存檔、瀏覽器快取、資源回收筒");
            ui.label("不會刪除：下載、文件、桌面、瀏覽器密碼與書籤");
            if !self.admin {
                ui.colored_label(
                    egui::Color32::from_rgb(200, 120, 0),
                    "目前不是系統管理員身分，系統暫存檔與進階項目會略過（右鍵以系統管理員身分執行可完整清理）",
                );
            }
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(4.0);

            ui.add_enabled_ui(!self.running, |ui| {
                ui.checkbox(&mut self.privacy, "隱私模式：另外清理 Cookie 與最近開啟紀錄");
                ui.checkbox(&mut self.prefetch, "另外清理 Prefetch（需要系統管理員身分）");
                ui.checkbox(&mut self.dism, "另外執行 DISM 元件清理（需要系統管理員身分，時間較長）");
                ui.checkbox(&mut self.no_kill, "不關閉瀏覽器（被鎖定的快取可能無法刪除）");
            });

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(!self.running, egui::Button::new("預覽掃描"))
                    .clicked()
                {
                    self.start(true, ctx);
                }
                if ui
                    .add_enabled(!self.running, egui::Button::new("開始清理"))
                    .clicked()
                {
                    self.show_confirm = true;
                }
                if self.running {
                    ui.spinner();
                    ui.label("執行中…");
                }
            });

            if let Some(summary) = &self.summary {
                ui.add_space(8.0);
                ui.strong(summary);
            }

            ui.add_space(8.0);
            ui.separator();
            let log_height = (ui.available_height() - 8.0).max(120.0);
            egui::ScrollArea::vertical()
                .stick_to_bottom(true)
                .max_height(log_height)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if self.log.is_empty() {
                        ui.weak("（執行結果會顯示在這裡）");
                    }
                    for line in &self.log {
                        ui.monospace(line);
                    }
                });
        });

        if self.show_confirm {
            let mut open = true;
            egui::Window::new("確認執行")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.label("警告：瀏覽器會被強制關閉，未儲存的表單或分頁狀態可能遺失。");
                    ui.label("確定要開始清理嗎？");
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("確定清理").clicked() {
                            self.show_confirm = false;
                            self.start(false, ctx);
                        }
                        if ui.button("取消").clicked() {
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
            .with_title("系統清理工具 v5.1")
            .with_inner_size([720.0, 560.0])
            .with_min_inner_size([520.0, 420.0]),
        ..Default::default()
    };
    eframe::run_native(
        "系統清理工具 v5.1",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}
