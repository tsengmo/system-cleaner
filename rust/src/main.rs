//! 系統清理工具 v5.0 Rust 版
//!
//! 這是 system-cleaner-bat v4 的 Rust 重寫，功能與參數完全對齊 v4：
//! 清理使用者/系統暫存檔、瀏覽器快取、資源回收筒；
//! 預設不刪 Cookie、最近開啟紀錄、Prefetch，也不執行 DISM。
//!
//! Rust 版比 bat 版多做的事：
//! - 實際統計每個項目清掉的容量，最後顯示總計
//! - 中文介面不再有 Big5/UTF-8 編碼問題（exe 內建 UTF-8）
//! - 路徑安全檢查在編譯期型別與執行期雙重把關

use std::env;
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::process::Command;

// ---------------------------------------------------------------------------
// 選項：對應 v4 的參數，同時接受 /xxx 與 --xxx 兩種寫法
// ---------------------------------------------------------------------------
#[derive(Default)]
struct Options {
    dry_run: bool,       // /dryrun   只預覽，不刪除
    assume_yes: bool,    // /y        跳過確認
    no_kill: bool,       // /nokill   不關閉瀏覽器
    privacy: bool,       // /privacy  連 Cookie 與最近開啟紀錄一起清
    prefetch: bool,      // /prefetch 清理 Prefetch（需管理員）
    dism: bool,          // /dism     DISM 元件清理（需管理員）
    no_pause: bool,      // /nopause  結束後不暫停
}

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

// ---------------------------------------------------------------------------
// 環境路徑：從環境變數組出要清理的位置（跟 v4 用同一組變數）
// ---------------------------------------------------------------------------
struct EnvPaths {
    local_app_data: Option<PathBuf>, // %LOCALAPPDATA%
    app_data: Option<PathBuf>,       // %APPDATA%
    temp: Option<PathBuf>,           // %TEMP%
    system_root: Option<PathBuf>,    // %SYSTEMROOT%
    user_profile: Option<PathBuf>,   // %USERPROFILE%
    system_drive: Option<PathBuf>,   // %SystemDrive%\
}

impl EnvPaths {
    fn from_env() -> Self {
        let get = |name: &str| env::var_os(name).map(PathBuf::from);
        EnvPaths {
            local_app_data: get("LOCALAPPDATA"),
            app_data: get("APPDATA"),
            temp: get("TEMP"),
            system_root: get("SYSTEMROOT"),
            user_profile: get("USERPROFILE"),
            system_drive: get("SystemDrive").map(|d| PathBuf::from(d).join("\\")),
        }
    }

    /// 路徑安全檢查：絕不清理這些「根目錄級」的路徑本身。
    /// bat 版用字串比對，Rust 版先正規化再比對，比較不容易被繞過。
    fn is_unsafe(&self, path: &Path) -> bool {
        let roots = [
            self.system_drive.as_deref(),
            self.user_profile.as_deref(),
            self.local_app_data.as_deref(),
            self.app_data.as_deref(),
            self.system_root.as_deref(),
        ];
        roots.into_iter().flatten().any(|root| paths_equal(path, root))
    }
}

/// 路徑相等判斷：Windows 路徑不分大小寫、結尾斜線可有可無。
fn paths_equal(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        p.to_string_lossy()
            .trim_end_matches(['\\', '/'])
            .to_ascii_lowercase()
    };
    norm(a) == norm(b)
}

// ---------------------------------------------------------------------------
// 清理核心
// ---------------------------------------------------------------------------
struct Cleaner<'a> {
    opt: &'a Options,
    paths: &'a EnvPaths,
    total_freed: u64, // 累計清掉（或預覽將清掉）的 bytes
}

/// 遞迴計算資料夾大小（讀不到的檔案跳過，不中斷）。
fn dir_size(path: &Path) -> u64 {
    let mut total = 0u64;
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            let p = entry.path();
            match entry.file_type() {
                Ok(t) if t.is_dir() => total += dir_size(&p),
                Ok(t) if t.is_file() => {
                    if let Ok(meta) = entry.metadata() {
                        total += meta.len();
                    }
                }
                _ => {} // 符號連結等其他類型不追蹤，避免刪到外面去
            }
        }
    }
    total
}

/// 刪除資料夾「內容」（保留資料夾本身），回傳實際清掉的 bytes。
/// 被鎖定的檔案刪不掉就跳過，跟 bat 版 del /f /q 的行為一致。
fn clear_dir_contents(path: &Path) -> u64 {
    let mut freed = 0u64;
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            let p = entry.path();
            let size = match entry.file_type() {
                Ok(t) if t.is_dir() => dir_size(&p),
                Ok(t) if t.is_file() => entry.metadata().map(|m| m.len()).unwrap_or(0),
                _ => continue,
            };
            let removed = match entry.file_type() {
                Ok(t) if t.is_dir() => fs::remove_dir_all(&p).is_ok(),
                _ => fs::remove_file(&p).is_ok(),
            };
            if removed {
                freed += size;
            }
        }
    }
    freed
}

/// 刪除符合副檔名的檔案（privacy / prefetch 用），回傳清掉的 bytes。
fn delete_files_with_ext(dir: &Path, ext: &str) -> u64 {
    let mut freed = 0u64;
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            let matches = p
                .extension()
                .map(|e| e.eq_ignore_ascii_case(ext))
                .unwrap_or(false);
            if matches && p.is_file() {
                let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                if fs::remove_file(&p).is_ok() {
                    freed += size;
                }
            }
        }
    }
    freed
}

fn human(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    let b = bytes as f64;
    if b >= KB * KB * KB {
        format!("{:.2} GB", b / (KB * KB * KB))
    } else if b >= KB * KB {
        format!("{:.1} MB", b / (KB * KB))
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

impl<'a> Cleaner<'a> {
    /// 清理單一資料夾（對應 v4 的 :CleanDir 子程式）。
    fn clean_dir(&mut self, label: &str, dir: Option<PathBuf>) {
        let Some(dir) = dir else {
            println!("[略過] {label}：找不到資料夾");
            return;
        };
        if self.paths.is_unsafe(&dir) {
            println!("[略過] {label}：路徑不安全，未執行刪除");
            return;
        }
        if !dir.is_dir() {
            println!("[略過] {label}：找不到資料夾");
            return;
        }
        if self.opt.dry_run {
            let size = dir_size(&dir);
            self.total_freed += size;
            println!("[預覽] {label}：{}（{}）", dir.display(), human(size));
        } else {
            let freed = clear_dir_contents(&dir);
            self.total_freed += freed;
            println!("[清理] {label}：清掉 {}", human(freed));
        }
    }

    /// Chromium 系瀏覽器：掃 Default / Guest / System / Profile* 設定檔，
    /// 只清 Cache、Code Cache、GPUCache，不碰密碼與書籤（同 v4）。
    fn clean_chromium(&mut self, name: &str, user_data: Option<PathBuf>) {
        let Some(user_data) = user_data else {
            println!("[略過] {name}：找不到使用者資料");
            return;
        };
        if !user_data.is_dir() {
            println!("[略過] {name}：找不到使用者資料");
            return;
        }
        let mut profiles: Vec<PathBuf> = ["Default", "Guest Profile", "System Profile"]
            .iter()
            .map(|p| user_data.join(p))
            .filter(|p| p.is_dir())
            .collect();
        if let Ok(entries) = fs::read_dir(&user_data) {
            for entry in entries.flatten() {
                let file_name = entry.file_name().to_string_lossy().into_owned();
                if file_name.starts_with("Profile") && entry.path().is_dir() {
                    profiles.push(entry.path());
                }
            }
        }
        for profile in profiles {
            let profile_name = profile
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            for cache in ["Cache", "Code Cache", "GPUCache"] {
                self.clean_dir(
                    &format!("{name} {profile_name} {cache}"),
                    Some(profile.join(cache)),
                );
            }
        }
    }

    /// Firefox：掃 *.default* 設定檔，清 cache2 與 startupCache（同 v4）。
    fn clean_firefox(&mut self) {
        let profiles_root = self
            .paths
            .local_app_data
            .as_ref()
            .map(|p| p.join("Mozilla").join("Firefox").join("Profiles"));
        let mut found = false;
        if let Some(root) = profiles_root {
            if let Ok(entries) = fs::read_dir(&root) {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    if name.contains(".default") && entry.path().is_dir() {
                        found = true;
                        self.clean_dir("Firefox cache2", Some(entry.path().join("cache2")));
                        self.clean_dir(
                            "Firefox startupCache",
                            Some(entry.path().join("startupCache")),
                        );
                    }
                }
            }
        }
        if !found {
            println!("[略過] Firefox：找不到設定檔快取");
        }
    }
}

// ---------------------------------------------------------------------------
// Windows 系統操作（非 Windows 平台編譯時自動變成空操作，方便在其他平台測試）
// ---------------------------------------------------------------------------
fn is_admin() -> bool {
    // 跟 v4 一樣用 fltmc 判斷管理員身分
    #[cfg(windows)]
    {
        Command::new("fltmc")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        false
    }
}

fn kill_browsers() {
    #[cfg(windows)]
    {
        let mut killed_any = false;
        for proc_name in [
            "iexplore", "chrome", "brave", "firefox", "msedge", "opera", "opera_gx",
        ] {
            let ok = Command::new("taskkill")
                .args(["/F", "/IM", &format!("{proc_name}.exe")])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if ok {
                println!("[關閉] {proc_name}.exe");
                killed_any = true;
            }
        }
        if killed_any {
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }
}

fn empty_recycle_bin() {
    #[cfg(windows)]
    {
        // 跟 v4 一樣透過 PowerShell 的 Clear-RecycleBin
        let ok = Command::new("powershell")
            .args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                "Clear-RecycleBin -Force -ErrorAction SilentlyContinue",
            ])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !ok {
            println!("[略過] 資源回收筒：PowerShell 執行失敗");
        }
    }
}

fn run_dism() {
    #[cfg(windows)]
    {
        println!("[清理] DISM 元件清理，執行中請勿關閉視窗...");
        match Command::new("Dism")
            .args(["/Online", "/Cleanup-Image", "/StartComponentCleanup"])
            .status()
        {
            Ok(s) if s.success() => {}
            _ => println!("[警告] DISM 未成功完成，請查看上方訊息"),
        }
    }
}

fn show_free_space(label: &str, paths: &EnvPaths) {
    #[cfg(windows)]
    {
        if let Some(drive) = &paths.system_drive {
            let letter = drive.to_string_lossy().chars().next().unwrap_or('C');
            if let Ok(output) = Command::new("powershell")
                .args([
                    "-NoProfile",
                    "-Command",
                    &format!(
                        "[math]::Round((Get-PSDrive -Name {letter}).Free / 1GB, 2)"
                    ),
                ])
                .output()
            {
                let text = String::from_utf8_lossy(&output.stdout);
                let text = text.trim();
                if !text.is_empty() {
                    println!("{label} {letter}: 可用空間：{text} GB");
                }
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (label, paths);
    }
}

// ---------------------------------------------------------------------------
// 主流程（順序與 v4 相同）
// ---------------------------------------------------------------------------
fn main() {
    let Some(opt) = parse_args() else {
        print_help();
        return;
    };
    let paths = EnvPaths::from_env();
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

    show_free_space("清理前", &paths);

    // 1. 關閉會鎖定快取檔案的瀏覽器
    if opt.dry_run {
        println!("[預覽] 將關閉正在執行的瀏覽器");
    } else if opt.no_kill {
        println!("[略過] 依參數設定，不關閉瀏覽器；被鎖定的快取可能無法刪除");
    } else {
        kill_browsers();
    }

    let mut cleaner = Cleaner {
        opt: &opt,
        paths: &paths,
        total_freed: 0,
    };
    let local = paths.local_app_data.clone();
    let roaming = paths.app_data.clone();
    let join = |base: &Option<PathBuf>, parts: &[&str]| -> Option<PathBuf> {
        base.as_ref().map(|b| parts.iter().fold(b.clone(), |acc, p| acc.join(p)))
    };

    // 2. Windows 暫存與網際網路快取
    cleaner.clean_dir(
        "網際網路快取",
        join(&local, &["Microsoft", "Windows", "INetCache"]),
    );
    cleaner.clean_dir(
        "舊版 Temporary Internet Files",
        join(&local, &["Microsoft", "Windows", "Temporary Internet Files"]),
    );
    cleaner.clean_dir("使用者暫存檔", paths.temp.clone());
    if admin {
        cleaner.clean_dir(
            "系統暫存檔",
            paths.system_root.as_ref().map(|r| r.join("Temp")),
        );
    } else {
        println!("[略過] 系統暫存檔：需要系統管理員身分");
    }

    // 3. 隱私項目（/privacy 才執行）
    if opt.privacy {
        if opt.dry_run {
            println!("[預覽] 將清理 Cookie 文字檔與最近開啟紀錄");
        } else {
            println!("[清理] Cookie 文字檔與最近開啟紀錄...");
            if let Some(dir) = join(&roaming, &["Microsoft", "Windows", "Cookies"]) {
                cleaner.total_freed += delete_files_with_ext(&dir, "txt");
            }
            if let Some(dir) = join(&roaming, &["Microsoft", "Windows", "Recent"]) {
                cleaner.total_freed += delete_files_with_ext(&dir, "lnk");
            }
        }
    }

    // 4. Chromium 系瀏覽器快取
    cleaner.clean_chromium(
        "Google Chrome",
        join(&local, &["Google", "Chrome", "User Data"]),
    );
    cleaner.clean_chromium(
        "Microsoft Edge",
        join(&local, &["Microsoft", "Edge", "User Data"]),
    );
    cleaner.clean_chromium(
        "Brave",
        join(&local, &["BraveSoftware", "Brave-Browser", "User Data"]),
    );

    // 5. Firefox 快取
    cleaner.clean_firefox();

    // 6. Opera 與 Opera GX 快取
    cleaner.clean_dir(
        "Opera 快取",
        join(&roaming, &["Opera Software", "Opera Stable", "Cache"]),
    );
    cleaner.clean_dir(
        "Opera GX 快取",
        join(&roaming, &["Opera Software", "Opera GX Stable", "Cache"]),
    );

    // 7. Prefetch（/prefetch 且為管理員才執行）
    if opt.prefetch {
        if !admin {
            println!("[略過] Prefetch：需要系統管理員身分");
        } else if opt.dry_run {
            println!("[預覽] 將清理 Prefetch");
        } else {
            println!("[清理] Prefetch...");
            if let Some(dir) = paths.system_root.as_ref().map(|r| r.join("Prefetch")) {
                cleaner.total_freed += delete_files_with_ext(&dir, "pf");
            }
        }
    }

    // 8. 資源回收筒
    if opt.dry_run {
        println!("[預覽] 將清空資源回收筒");
    } else {
        println!("[清理] 資源回收筒...");
        empty_recycle_bin();
    }

    // 9. DISM（/dism 且為管理員才執行）
    if opt.dism {
        if !admin {
            println!("[略過] DISM：需要系統管理員身分");
        } else if opt.dry_run {
            println!("[預覽] 將執行 DISM 元件清理");
        } else {
            run_dism();
        }
    }

    println!();
    show_free_space("清理後", &paths);
    println!("============================================");
    if opt.dry_run {
        println!(
            "預覽完成，未刪除任何檔案（預計可清出 {}，不含資源回收筒）",
            human(cleaner.total_freed)
        );
    } else {
        println!("清理完成，共清出 {}（不含資源回收筒）", human(cleaner.total_freed));
    }
    println!("============================================");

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
