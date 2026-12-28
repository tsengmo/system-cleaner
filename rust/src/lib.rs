//! 系統清理工具核心邏輯（CLI 與 GUI 共用）
//!
//! 這是 system-cleaner-bat v4 的 Rust 重寫，功能與參數完全對齊 v4：
//! 清理使用者/系統暫存檔、瀏覽器快取、資源回收筒；
//! 預設不刪 Cookie、最近開啟紀錄、Prefetch，也不執行 DISM。
//!
//! 清理流程透過 log callback 逐行回報訊息：CLI 版直接印到主控台，
//! GUI 版送進視窗的 log 區，兩邊共用同一套邏輯。

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub mod modules;

/// 程式版本：單一來源為 Cargo.toml 的 version，CLI/GUI 都讀這裡。
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// 逐行訊息回報的 callback 型別。
pub type Log<'a> = &'a mut (dyn FnMut(String) + Send);

// ---------------------------------------------------------------------------
// 選項：對應 v4 的參數，同時接受 /xxx 與 --xxx 兩種寫法
// ---------------------------------------------------------------------------
#[derive(Default, Clone)]
pub struct Options {
    pub dry_run: bool,    // /dryrun   只預覽，不刪除
    pub assume_yes: bool, // /y        跳過確認
    pub no_kill: bool,    // /nokill   不關閉瀏覽器
    pub privacy: bool,    // /privacy  連 Cookie 與最近開啟紀錄一起清
    pub prefetch: bool,   // /prefetch 清理 Prefetch（需管理員）
    pub dism: bool,       // /dism     DISM 元件清理（需管理員）
    pub no_pause: bool,   // /nopause  結束後不暫停
    /// GUI 版設 true：子程序（DISM）輸出丟棄，避免跳出主控台黑窗。
    /// CLI 版維持 false，行為與 v5.0.0 完全一致。
    pub quiet_children: bool,
}

// ---------------------------------------------------------------------------
// 環境路徑：從環境變數組出要清理的位置（跟 v4 用同一組變數）
// ---------------------------------------------------------------------------
pub struct EnvPaths {
    pub(crate) local_app_data: Option<PathBuf>, // %LOCALAPPDATA%
    pub(crate) app_data: Option<PathBuf>,       // %APPDATA%
    pub(crate) temp: Option<PathBuf>,           // %TEMP%
    pub(crate) system_root: Option<PathBuf>,    // %SYSTEMROOT%
    pub(crate) user_profile: Option<PathBuf>,   // %USERPROFILE%
    pub(crate) system_drive: Option<PathBuf>,   // %SystemDrive%\
}

impl EnvPaths {
    pub fn from_env() -> Self {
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
    pub(crate) fn is_unsafe(&self, path: &Path) -> bool {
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
pub struct Cleaner<'a> {
    opt: &'a Options,
    paths: &'a EnvPaths,
    pub total_freed: u64, // 累計清掉（或預覽將清掉）的 bytes
    log: Log<'a>,
}

impl<'a> Cleaner<'a> {
    pub fn new(opt: &'a Options, paths: &'a EnvPaths, log: Log<'a>) -> Self {
        Cleaner {
            opt,
            paths,
            total_freed: 0,
            log,
        }
    }

    fn say(&mut self, msg: String) {
        (self.log)(msg);
    }
}

/// 遞迴計算資料夾大小（讀不到的檔案跳過，不中斷）。
pub(crate) fn dir_size(path: &Path) -> u64 {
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
pub(crate) fn clear_dir_contents(path: &Path) -> u64 {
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

pub fn human(bytes: u64) -> String {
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

impl Cleaner<'_> {
    /// 清理單一資料夾（對應 v4 的 :CleanDir 子程式）。
    fn clean_dir(&mut self, label: &str, dir: Option<PathBuf>) {
        let Some(dir) = dir else {
            self.say(format!("[略過] {label}：找不到資料夾"));
            return;
        };
        if self.paths.is_unsafe(&dir) {
            self.say(format!("[略過] {label}：路徑不安全，未執行刪除"));
            return;
        }
        if !dir.is_dir() {
            self.say(format!("[略過] {label}：找不到資料夾"));
            return;
        }
        if self.opt.dry_run {
            let size = dir_size(&dir);
            self.total_freed += size;
            self.say(format!("[預覽] {label}：{}（{}）", dir.display(), human(size)));
        } else {
            let freed = clear_dir_contents(&dir);
            self.total_freed += freed;
            self.say(format!("[清理] {label}：清掉 {}", human(freed)));
        }
    }

    /// Chromium 系瀏覽器：掃 Default / Guest / System / Profile* 設定檔，
    /// 只清 Cache、Code Cache、GPUCache，不碰密碼與書籤（同 v4）。
    fn clean_chromium(&mut self, name: &str, user_data: Option<PathBuf>) {
        let Some(user_data) = user_data else {
            self.say(format!("[略過] {name}：找不到使用者資料"));
            return;
        };
        if !user_data.is_dir() {
            self.say(format!("[略過] {name}：找不到使用者資料"));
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
            self.say("[略過] Firefox：找不到設定檔快取".to_string());
        }
    }
}

// ---------------------------------------------------------------------------
// Windows 系統操作（非 Windows 平台編譯時自動變成空操作，方便在其他平台測試）
// ---------------------------------------------------------------------------
pub fn is_admin() -> bool {
    // 以目前程序的完整性等級判斷是否已提權（v5.2.4 修正）：
    // whoami /groups 會列出 Mandatory Label，High = S-1-16-12288、
    // System = S-1-16-16384。舊版用 fltmc 在 ARM64 上即使已提權也回報
    // 失敗，造成 GUI 自提權後仍顯示「不是系統管理員」。
    #[cfg(windows)]
    {
        let out = Command::new("whoami")
            .arg("/groups")
            .output();
        if let Ok(out) = out {
            let text = String::from_utf8_lossy(&out.stdout);
            if text.contains("S-1-16-12288") || text.contains("S-1-16-16384") {
                return true;
            }
            if text.contains("S-1-16-") {
                return false; // 有完整性標籤但非 High/System = 未提權
            }
        }
        // whoami 不可用時退回舊方法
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

// ---------------------------------------------------------------------------
// 更新檢查（v5.2.4）：查 GitHub releases/latest，免登入、只提示不下載。
// 用 Windows 內建 curl.exe（Win10 1803+ 內建），短逾時；任何失敗都回 None
// 安靜略過。呼叫端應放背景執行緒，不拖慢啟動、不擋主功能。
// ---------------------------------------------------------------------------
fn parse_version(v: &str) -> Option<(u64, u64, u64)> {
    let v = v.trim().trim_start_matches('v');
    let mut it = v.split('.');
    let major = it.next()?.parse().ok()?;
    let minor = it.next().unwrap_or("0").parse().ok()?;
    let patch = it.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

/// 有新版時回傳 (新版號, 下載頁連結)，否則 None。
pub fn check_update() -> Option<(String, String)> {
    let curl = if cfg!(windows) { "curl.exe" } else { "curl" };
    let out = Command::new(curl)
        .args([
            "-s",
            "--max-time",
            "3",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            concat!("User-Agent: system-cleaner/", env!("CARGO_PKG_VERSION")),
            "https://api.github.com/repos/tsengmo/system-cleaner/releases/latest",
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let field = |key: &str| -> Option<String> {
        let pat = format!("\"{key}\":");
        let start = text.find(&pat)? + pat.len();
        let rest = text[start..].trim_start().strip_prefix('"')?;
        let end = rest.find('"')?;
        Some(rest[..end].to_string())
    };
    let tag = field("tag_name")?;
    let url = field("html_url")
        .unwrap_or_else(|| "https://github.com/tsengmo/system-cleaner/releases/latest".to_string());
    let latest = parse_version(&tag)?;
    let current = parse_version(VERSION)?;
    if latest > current {
        Some((tag.trim_start_matches('v').to_string(), url))
    } else {
        None
    }
}

fn kill_browsers(log: Log) {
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
                log(format!("[關閉] {proc_name}.exe"));
                killed_any = true;
            }
        }
        if killed_any {
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }
    #[cfg(not(windows))]
    {
        let _ = log;
    }
}

fn empty_recycle_bin(log: Log) {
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
            log("[略過] 資源回收筒：PowerShell 執行失敗".to_string());
        }
    }
    #[cfg(not(windows))]
    {
        let _ = log;
    }
}

fn run_dism(log: Log, quiet: bool) {
    #[cfg(windows)]
    {
        log("[清理] DISM 元件清理，執行中請勿關閉視窗...".to_string());
        let mut cmd = Command::new("Dism");
        cmd.args(["/Online", "/Cleanup-Image", "/StartComponentCleanup"]);
        if quiet {
            // GUI 版沒有主控台，DISM 輸出直接丟棄，避免跳出黑窗
            cmd.stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null());
        }
        match cmd.status() {
            Ok(s) if s.success() => {}
            _ => log("[警告] DISM 未成功完成，請查看上方訊息".to_string()),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (log, quiet);
    }
}

fn show_free_space(label: &str, paths: &EnvPaths, log: Log) {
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
                    log(format!("{label} {letter}: 可用空間：{text} GB"));
                }
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (label, paths, log);
    }
}

// ---------------------------------------------------------------------------
// 主清理流程（順序與 v4 相同；標題與確認詢問由 CLI / GUI 各自處理）
// 回傳總計清掉（或預覽將清掉）的 bytes。
// ---------------------------------------------------------------------------
pub fn execute(opt: &Options, log: Log) -> u64 {
    let paths = EnvPaths::from_env();
    let admin = is_admin();

    show_free_space("清理前", &paths, log);

    // 1. 關閉會鎖定快取檔案的瀏覽器
    if opt.dry_run {
        log("[預覽] 將關閉正在執行的瀏覽器".to_string());
    } else if opt.no_kill {
        log("[略過] 依參數設定，不關閉瀏覽器；被鎖定的快取可能無法刪除".to_string());
    } else {
        kill_browsers(log);
    }

    let mut cleaner = Cleaner::new(opt, &paths, log);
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
        cleaner.say("[略過] 系統暫存檔：需要系統管理員身分".to_string());
    }

    // 3. 隱私項目（/privacy 才執行）
    if opt.privacy {
        if opt.dry_run {
            cleaner.say("[預覽] 將清理 Cookie 文字檔與最近開啟紀錄".to_string());
        } else {
            cleaner.say("[清理] Cookie 文字檔與最近開啟紀錄...".to_string());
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
            cleaner.say("[略過] Prefetch：需要系統管理員身分".to_string());
        } else if opt.dry_run {
            cleaner.say("[預覽] 將清理 Prefetch".to_string());
        } else {
            cleaner.say("[清理] Prefetch...".to_string());
            if let Some(dir) = paths.system_root.as_ref().map(|r| r.join("Prefetch")) {
                cleaner.total_freed += delete_files_with_ext(&dir, "pf");
            }
        }
    }

    // 8. 資源回收筒
    if opt.dry_run {
        cleaner.say("[預覽] 將清空資源回收筒".to_string());
    } else {
        cleaner.say("[清理] 資源回收筒...".to_string());
        empty_recycle_bin(cleaner.log);
    }

    // 9. DISM（/dism 且為管理員才執行）
    if opt.dism {
        if !admin {
            cleaner.say("[略過] DISM：需要系統管理員身分".to_string());
        } else if opt.dry_run {
            cleaner.say("[預覽] 將執行 DISM 元件清理".to_string());
        } else {
            run_dism(cleaner.log, opt.quiet_children);
        }
    }

    let total = cleaner.total_freed;
    drop(cleaner);

    log(String::new());
    show_free_space("清理後", &paths, log);
    log("============================================".to_string());
    if opt.dry_run {
        log(format!(
            "預覽完成，未刪除任何檔案（預計可清出 {}，不含資源回收筒）",
            human(total)
        ));
    } else {
        log(format!("清理完成，共清出 {}（不含資源回收筒）", human(total)));
    }
    log("============================================".to_string());

    total
}
