//! 系統清理工具 CLI 版
//!
//! 清理邏輯在 lib.rs，與 GUI 版（src/bin/gui.rs）共用。
//! 參數與輸出行為與 v5.0.0 完全一致。

use std::env;
use std::io::{self, BufRead, Write};
use system_cleaner::{execute, is_admin, Options};

fn parse_args() -> Option<Options> {
    let mut opt = Options::default();
    for arg in env::args().skip(1) {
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
            "?" | "help" | "h" => return None, // None = 顯示說明
            other => eprintln!("[警告] 不認識的參數：{other}（已忽略）"),
        }
    }
    Some(opt)
}

fn print_help() {
    println!("系統清理工具 v5.0 Rust 版");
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
    println!();
    println!("範例：system-cleaner /dryrun");
    println!("範例：system-cleaner /privacy");
}

fn main() {
    let Some(opt) = parse_args() else {
        print_help();
        return;
    };
    let admin = is_admin();

    println!("============================================");
    println!("系統清理工具 v5.0 Rust 版");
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
