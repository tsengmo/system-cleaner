//! 系統清理工具 CLI 版
//!
//! 清理邏輯在 lib.rs，與 GUI 版（src/bin/gui.rs）共用。
//! 參數與輸出行為與 v5.0.0 完全一致。

use std::env;
use std::io::{self, BufRead, Write};
use system_cleaner::modules::{checked_size, clean_items, scan_duplicates_in, scan_module, ModuleKind};
use system_cleaner::{check_update, execute, human, is_admin, Options, VERSION};

struct Args {
    opt: Options,
    module: Option<ModuleKind>,
    module_path: Option<String>,
}

enum Parsed {
    Run(Args),
    Help,
    Version,
    /// 未知參數：印用法並以非 0 結束，絕不落入清理確認。
    Unknown(String),
}

fn parse_args() -> Parsed {
    let mut opt = Options::default();
    let mut module: Option<ModuleKind> = None;
    let mut module_path: Option<String> = None;
    let mut iter = env::args().skip(1).peekable();
    while let Some(arg) = iter.next() {
        // --module <name> [path]：工具模組（path 僅 duplicates 用）
        if arg.eq_ignore_ascii_case("--module") || arg.eq_ignore_ascii_case("/module") {
            match iter.next().and_then(|n| ModuleKind::from_id(&n)) {
                Some(kind) => {
                    module = Some(kind);
                    if kind == ModuleKind::Duplicates {
                        if let Some(next) = iter.peek() {
                            if !next.starts_with('-') && (!next.starts_with('/') || std::path::Path::new(next).exists()) {
                                module_path = iter.next();
                            }
                        }
                    }
                }
                None => {
                    eprintln!("[警告] --module 需要模組名稱：cache / residue / system / apps / storage / duplicates");
                    return Parsed::Unknown("--module".to_string());
                }
            }
            continue;
        }
        // 統一格式：去掉開頭的 / 或 --，轉小寫後比對
        let key = arg.trim_start_matches(['/', '-']).to_ascii_lowercase();
        match key.as_str() {
            "dryrun" | "dry-run" => opt.dry_run = true,
            "y" | "yes" => opt.assume_yes = true,
            "nokill" | "no-kill" => opt.no_kill = true,
            "privacy" => opt.privacy = true,
            "prefetch" => opt.prefetch = true,
            "dism" => opt.dism = true,
            "nopause" | "no-pause" => opt.no_pause = true,
            "?" | "help" | "h" => return Parsed::Help,
            "version" | "v" => return Parsed::Version,
            _ => return Parsed::Unknown(arg.clone()),
        }
    }
    Parsed::Run(Args { opt, module, module_path })
}

fn print_help() {
    println!("系統清理工具 v{VERSION} Rust 版");
    println!();
    println!("用法：system-cleaner [參數]（/xxx 與 --xxx 都可以）");
    println!();
    println!("  /dryrun     只預覽將清理的項目與容量，不刪除檔案");
    println!("  /y          不詢問確認，直接執行");
    println!("  /nokill     不強制關閉瀏覽器");
    println!("  /privacy    另外清理 Cookie 文字檔與最近開啟紀錄");
    println!("  /prefetch   另外清理 Prefetch，需要系統管理員身分");
    println!("  /dism       另外執行 DISM 元件清理，需要系統管理員身分");
    println!("  /nopause    完成後不暫停等待按鍵");
    println!("  /?          顯示說明");
    println!("  --version   顯示版本（-V、/version 亦可）");
    println!();
    println!("工具模組：--module <名稱>，先掃描報告，/dryrun 只看不刪");
    println!("  cache       快取清理（瀏覽器快取）");
    println!("  residue     殘留清理（預設不勾，CLI 不自動刪，請用 GUI 勾選）");
    println!("  system      系統清理（暫存、INetCache）");
    println!("  apps        應用管理（已安裝清單，唯讀）");
    println!("  storage     空間分析（最大資料夾排行，唯讀）");
    println!("  duplicates  重複檔案（可加資料夾路徑，預設下載資料夾）");
    println!();
    println!("範例：system-cleaner /dryrun");
    println!("範例：system-cleaner /privacy");
    println!("範例：system-cleaner --module storage /dryrun");
}

fn run_module(kind: ModuleKind, path: Option<String>, opt: &Options) {
    println!("============================================");
    println!("系統清理工具 v{VERSION} — {} {}", kind.title(), kind.subtitle());
    println!("============================================");
    let items = match (&kind, &path) {
        (ModuleKind::Duplicates, Some(dir)) => {
            scan_duplicates_in(std::path::Path::new(dir))
        }
        _ => scan_module(kind),
    };
    for item in &items {
        let mark = if item.checked { "[勾選]" } else { "[    ]" };
        println!("{mark} {} — {}", item.label, human(item.size));
        println!("       {}", item.detail);
    }
    println!();
    if kind.read_only() {
        println!("唯讀報告，未刪除任何檔案。");
        return;
    }
    println!("勾選項目預計釋放 {}。", human(checked_size(&items)));
    if opt.dry_run {
        println!("預覽模式，未刪除任何檔案。");
        return;
    }
    if checked_size(&items) == 0 {
        println!("沒有預設勾選的項目（殘留/重複檔案請用 GUI 逐項勾選），未刪除任何檔案。");
        return;
    }
    if !opt.assume_yes {
        print!("確定要清理勾選項目嗎？輸入 Y 後按 Enter：");
        let _ = io::stdout().flush();
        let mut line = String::new();
        let confirmed = io::stdin().lock().read_line(&mut line).is_ok()
            && line.trim().eq_ignore_ascii_case("y");
        if !confirmed {
            println!("已取消，未刪除任何檔案。");
            return;
        }
    }
    let total = clean_items(&items, &mut |line| println!("{line}"));
    println!("清理完成，共清出 {}。", human(total));
}

fn main() {
    let Args { opt, module, module_path } = match parse_args() {
        Parsed::Run(args) => args,
        Parsed::Help => {
            print_help();
            return;
        }
        Parsed::Version => {
            println!("system-cleaner v{VERSION}");
            return;
        }
        Parsed::Unknown(arg) => {
            eprintln!("[錯誤] 不認識的參數：{arg}");
            eprintln!();
            print_help();
            std::process::exit(2);
        }
    };
    // 背景查更新（只提示、不下載），結束前若已查到才顯示，不拖慢啟動。
    let (upd_tx, upd_rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = upd_tx.send(check_update());
    });
    let show_update = |rx: &std::sync::mpsc::Receiver<Option<(String, String)>>| {
        if let Ok(Some((ver, url))) = rx.try_recv() {
            println!("[更新] 有新版 v{ver}，下載：{url}");
        }
    };
    if let Some(kind) = module {
        run_module(kind, module_path, &opt);
        show_update(&upd_rx);
        pause(&opt);
        return;
    }
    let admin = is_admin();

    println!("============================================");
    println!("系統清理工具 v{VERSION} Rust 版");
    println!("============================================");
    println!();
    println!("將清理：使用者與系統暫存檔、瀏覽器快取、資源回收筒");
    println!("不會刪除：下載、文件、桌面、瀏覽器密碼與書籤");
    if opt.privacy {
        println!("隱私模式：另外清理 Cookie 文字檔與最近開啟紀錄");
    }
    if opt.prefetch {
        println!("進階模式：另外清理 Prefetch");
    }
    if opt.dism {
        println!("進階模式：另外執行 DISM 元件清理，所需時間較長");
    }
    if !admin {
        println!("目前不是系統管理員身分，系統暫存檔與進階項目會略過");
    }
    if opt.dry_run {
        println!("目前是預覽模式，只列出項目，不會刪除任何檔案");
    }
    println!();

    if !opt.dry_run && !opt.assume_yes {
        println!("警告：瀏覽器會被強制關閉，未儲存的表單或分頁狀態可能遺失");
        print!("確定要執行嗎？輸入 Y 後按 Enter：");
        let _ = io::stdout().flush();
        let mut line = String::new();
        let confirmed = io::stdin().lock().read_line(&mut line).is_ok()
            && line.trim().eq_ignore_ascii_case("y");
        if !confirmed {
            println!("已取消，未刪除任何檔案。");
            pause(&opt);
            return;
        }
        println!();
    }

    execute(&opt, &mut |line| println!("{line}"));

    show_update(&upd_rx);
    pause(&opt);
}

fn pause(opt: &Options) {
    if !opt.no_pause {
        print!("按 Enter 結束...");
        let _ = io::stdout().flush();
        let mut line = String::new();
        let _ = io::stdin().lock().read_line(&mut line);
    }
}
