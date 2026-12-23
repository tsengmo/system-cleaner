//! v5.3 工具模組（卡片牆）：快取清理、殘留清理、系統清理、
//! 應用管理、空間分析、重複檔案。
//!
//! 安全原則（與規格一致）：先掃描報告、使用者勾選確認才刪；
//! 空間分析與應用管理為唯讀報告；殘留與重複檔案預設不勾選。
//! 只用標準函式庫（SHA-256 自行實作），CLI 與 GUI 共用。

use crate::{clear_dir_contents, dir_size, human, is_admin, EnvPaths, Log};
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ModuleKind {
    Cache,
    Residue,
    System,
    Apps,
    Storage,
    Duplicates,
}

impl ModuleKind {
    pub fn all() -> [ModuleKind; 6] {
        [
            ModuleKind::Cache,
            ModuleKind::Residue,
            ModuleKind::System,
            ModuleKind::Apps,
            ModuleKind::Storage,
            ModuleKind::Duplicates,
        ]
    }
    pub fn id(self) -> &'static str {
        match self {
            ModuleKind::Cache => "cache",
            ModuleKind::Residue => "residue",
            ModuleKind::System => "system",
            ModuleKind::Apps => "apps",
            ModuleKind::Storage => "storage",
            ModuleKind::Duplicates => "duplicates",
        }
    }
    pub fn from_id(s: &str) -> Option<ModuleKind> {
        match s.trim().to_ascii_lowercase().as_str() {
            "cache" | "appcleaner" => Some(ModuleKind::Cache),
            "residue" | "corpse" | "corpsefinder" => Some(ModuleKind::Residue),
            "system" | "systemcleaner" => Some(ModuleKind::System),
            "apps" | "appcontrol" => Some(ModuleKind::Apps),
            "storage" | "storageanalyzer" => Some(ModuleKind::Storage),
            "duplicates" | "deduplicator" | "dup" => Some(ModuleKind::Duplicates),
            _ => None,
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            ModuleKind::Cache => "快取清理",
            ModuleKind::Residue => "殘留清理",
            ModuleKind::System => "系統清理",
            ModuleKind::Apps => "應用管理",
            ModuleKind::Storage => "空間分析",
            ModuleKind::Duplicates => "重複檔案",
        }
    }
    pub fn subtitle(self) -> &'static str {
        match self {
            ModuleKind::Cache => "AppCleaner",
            ModuleKind::Residue => "CorpseFinder",
            ModuleKind::System => "SystemCleaner",
            ModuleKind::Apps => "AppControl",
            ModuleKind::Storage => "StorageAnalyzer",
            ModuleKind::Duplicates => "Deduplicator",
        }
    }
    pub fn desc(self) -> &'static str {
        match self {
            ModuleKind::Cache => "Chrome / Edge / Brave / Firefox / Opera 快取",
            ModuleKind::Residue => "已解除安裝程式留下的資料夾（預設不勾）",
            ModuleKind::System => "暫存檔、INetCache、資源回收筒",
            ModuleKind::Apps => "已安裝程式清單、大小與解除安裝入口（唯讀）",
            ModuleKind::Storage => "最大資料夾排行（唯讀）",
            ModuleKind::Duplicates => "下載資料夾 SHA-256 比對（預設不勾）",
        }
    }
    /// 卡片圖示字（微軟正黑體可顯示的單字，呼應各模組功能）。
    pub fn icon(self) -> &'static str {
        match self {
            ModuleKind::Cache => "快",
            ModuleKind::Residue => "殘",
            ModuleKind::System => "系",
            ModuleKind::Apps => "應",
            ModuleKind::Storage => "空",
            ModuleKind::Duplicates => "重",
        }
    }
    pub fn read_only(self) -> bool {
        matches!(self, ModuleKind::Apps | ModuleKind::Storage)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ItemAction {
    /// 清空資料夾內容（保留資料夾本身）。
    ClearContents,
    /// 刪除整個路徑（檔案或資料夾）。
    DeletePath,
    /// 只報告，不刪除。
    ReportOnly,
}

#[derive(Clone, Debug)]
pub struct ScanItem {
    pub label: String,
    pub detail: String,
    pub path: Option<PathBuf>,
    pub size: u64,
    pub checked: bool,
    pub action: ItemAction,
}

impl ScanItem {
    fn new(label: String, path: PathBuf, checked: bool, action: ItemAction) -> Self {
        let size = if path.is_dir() {
            dir_size(&path)
        } else {
            fs::metadata(&path).map(|m| m.len()).unwrap_or(0)
        };
        ScanItem {
            detail: path.display().to_string(),
            label,
            path: Some(path),
            size,
            checked,
            action,
        }
    }
    fn report(label: String, detail: String, size: u64) -> Self {
        ScanItem {
            label,
            detail,
            path: None,
            size,
            checked: false,
            action: ItemAction::ReportOnly,
        }
    }
}

fn join(base: &Option<PathBuf>, parts: &[&str]) -> Option<PathBuf> {
    base.as_ref()
        .map(|b| parts.iter().fold(b.clone(), |acc, p| acc.join(p)))
}

fn push_dir(items: &mut Vec<ScanItem>, label: &str, dir: Option<PathBuf>, checked: bool) {
    if let Some(dir) = dir {
        if dir.is_dir() {
            let item = ScanItem::new(label.to_string(), dir, checked, ItemAction::ClearContents);
            if item.size > 0 {
                items.push(item);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 快取清理：瀏覽器快取（與 lib.rs execute 的瀏覽器段落同一組路徑）
// ---------------------------------------------------------------------------
fn scan_cache(paths: &EnvPaths) -> Vec<ScanItem> {
    let mut items = Vec::new();
    let local = &paths.local_app_data;
    let roaming = &paths.app_data;
    for (name, user_data) in [
        ("Google Chrome", join(local, &["Google", "Chrome", "User Data"])),
        ("Microsoft Edge", join(local, &["Microsoft", "Edge", "User Data"])),
        (
            "Brave",
            join(local, &["BraveSoftware", "Brave-Browser", "User Data"]),
        ),
    ] {
        if let Some(user_data) = user_data {
            if !user_data.is_dir() {
                continue;
            }
            let mut profiles: Vec<PathBuf> = ["Default", "Guest Profile", "System Profile"]
                .iter()
                .map(|p| user_data.join(p))
                .filter(|p| p.is_dir())
                .collect();
            if let Ok(entries) = fs::read_dir(&user_data) {
                for entry in entries.flatten() {
                    let n = entry.file_name().to_string_lossy().into_owned();
                    if n.starts_with("Profile") && entry.path().is_dir() {
                        profiles.push(entry.path());
                    }
                }
            }
            for profile in profiles {
                let pname = profile
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                for cache in ["Cache", "Code Cache", "GPUCache"] {
                    push_dir(
                        &mut items,
                        &format!("{name} {pname} {cache}"),
                        Some(profile.join(cache)),
                        true,
                    );
                }
            }
        }
    }
    // Firefox
    if let Some(root) = join(local, &["Mozilla", "Firefox", "Profiles"]) {
        if let Ok(entries) = fs::read_dir(&root) {
            for entry in entries.flatten() {
                let n = entry.file_name().to_string_lossy().into_owned();
                if n.contains(".default") && entry.path().is_dir() {
                    push_dir(&mut items, "Firefox cache2", Some(entry.path().join("cache2")), true);
                    push_dir(
                        &mut items,
                        "Firefox startupCache",
                        Some(entry.path().join("startupCache")),
                        true,
                    );
                }
            }
        }
    }
    push_dir(
        &mut items,
        "Opera 快取",
        join(roaming, &["Opera Software", "Opera Stable", "Cache"]),
        true,
    );
    push_dir(
        &mut items,
        "Opera GX 快取",
        join(roaming, &["Opera Software", "Opera GX Stable", "Cache"]),
        true,
    );
    items.sort_by(|a, b| b.size.cmp(&a.size));
    items
}

// ---------------------------------------------------------------------------
// 系統清理：暫存 / INetCache（資源回收筒只報告，完整清理走 execute）
// ---------------------------------------------------------------------------
fn scan_system(paths: &EnvPaths) -> Vec<ScanItem> {
    let mut items = Vec::new();
    let local = &paths.local_app_data;
    push_dir(
        &mut items,
        "網際網路快取 INetCache",
        join(local, &["Microsoft", "Windows", "INetCache"]),
        true,
    );
    push_dir(
        &mut items,
        "舊版 Temporary Internet Files",
        join(local, &["Microsoft", "Windows", "Temporary Internet Files"]),
        true,
    );
    push_dir(&mut items, "使用者暫存檔", paths.temp.clone(), true);
    if is_admin() {
        push_dir(
            &mut items,
            "系統暫存檔",
            paths.system_root.as_ref().map(|r| r.join("Temp")),
            true,
        );
    } else {
        items.push(ScanItem::report(
            "系統暫存檔".to_string(),
            "需要系統管理員身分，未掃描".to_string(),
            0,
        ));
    }
    items.push(ScanItem::report(
        "資源回收筒".to_string(),
        "按下方「開始完整清理」一併清空（容量不計入總計）".to_string(),
        0,
    ));
    items.sort_by(|a, b| b.size.cmp(&a.size));
    items
}

// ---------------------------------------------------------------------------
// 應用管理：登錄檔 Uninstall 清單（Windows 用 PowerShell 讀，唯讀）
// ---------------------------------------------------------------------------
#[derive(Clone, Debug, PartialEq)]
pub struct InstalledApp {
    pub name: String,
    pub size_kb: u64,
    pub uninstall: String,
}

/// 解析 PowerShell 輸出的 TSV（DisplayName \t EstimatedSizeKB \t UninstallString）。
pub fn parse_apps_tsv(text: &str) -> Vec<InstalledApp> {
    let mut apps = Vec::new();
    for line in text.lines() {
        let mut parts = line.splitn(3, '\t');
        let name = parts.next().unwrap_or("").trim();
        if name.is_empty() {
            continue;
        }
        let size_kb = parts
            .next()
            .and_then(|s| s.trim().parse::<u64>().ok())
            .unwrap_or(0);
        let uninstall = parts.next().unwrap_or("").trim().to_string();
        apps.push(InstalledApp {
            name: name.to_string(),
            size_kb,
            uninstall,
        });
    }
    apps.sort_by(|a, b| b.size_kb.cmp(&a.size_kb).then(a.name.cmp(&b.name)));
    apps
}

fn installed_apps() -> Vec<InstalledApp> {
    #[cfg(windows)]
    {
        let script = "$paths=@('HKLM:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\*','HKLM:\\Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\*','HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\*'); Get-ItemProperty $paths -ErrorAction SilentlyContinue | Where-Object { $_.DisplayName } | ForEach-Object { \"$($_.DisplayName)`t$($_.EstimatedSize)`t$($_.UninstallString)\" }";
        if let Ok(out) = std::process::Command::new("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", script])
            .output()
        {
            return parse_apps_tsv(&String::from_utf8_lossy(&out.stdout));
        }
        Vec::new()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

fn scan_apps() -> Vec<ScanItem> {
    let apps = installed_apps();
    if apps.is_empty() {
        return vec![ScanItem::report(
            "找不到已安裝程式清單".to_string(),
            "此模組需在 Windows 上讀取登錄檔 Uninstall 鍵".to_string(),
            0,
        )];
    }
    apps.into_iter()
        .map(|a| {
            let detail = if a.uninstall.is_empty() {
                "（無解除安裝指令）".to_string()
            } else {
                format!("解除安裝：{}", a.uninstall)
            };
            ScanItem::report(a.name, detail, a.size_kb.saturating_mul(1024))
        })
        .collect()
}

// ---------------------------------------------------------------------------
// 殘留清理：AppData / ProgramData 頂層資料夾對照已安裝清單
// 白名單：系統與常見共用資料夾永遠不列；其餘預設不勾選，由使用者判斷。
// ---------------------------------------------------------------------------
const RESIDUE_WHITELIST: &[&str] = &[
    "microsoft",
    "windows",
    "packages",
    "temp",
    "connecteddevicesplatform",
    "comms",
    "d3dscache",
    "crashdumps",
    "elevateddiagnostics",
    "publishers",
    "start menu",
    "programs",
    "recent",
    "sendto",
    "templates",
    "appdata",
    "application data",
    "local settings",
    "history",
    "cookies",
    "cache",
    "usoshared",
    "usoprivate",
    "windowsapps",
    "wpsystem",
    "deliveryoptimization",
];

fn normalize(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

/// 資料夾名是否能對應到任一已安裝程式（正規化後互相包含）。
pub fn matches_installed(folder: &str, installed_names: &[String]) -> bool {
    let f = normalize(folder);
    if f.len() < 3 {
        return true; // 太短無法判斷，保守視為有關聯不列出
    }
    installed_names.iter().any(|name| {
        let n = normalize(name);
        n.len() >= 3 && (n.contains(&f) || f.contains(&n))
    })
}

fn scan_residue(paths: &EnvPaths) -> Vec<ScanItem> {
    let installed: Vec<String> = installed_apps().into_iter().map(|a| a.name).collect();
    let mut roots: Vec<(String, PathBuf)> = Vec::new();
    if let Some(p) = &paths.local_app_data {
        roots.push(("LocalAppData".to_string(), p.clone()));
    }
    if let Some(p) = &paths.app_data {
        roots.push(("AppData".to_string(), p.clone()));
    }
    if let Ok(pd) = std::env::var("ProgramData") {
        roots.push(("ProgramData".to_string(), PathBuf::from(pd)));
    }
    let mut items = Vec::new();
    for (root_label, root) in roots {
        if let Ok(entries) = fs::read_dir(&root) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().into_owned();
                if RESIDUE_WHITELIST.contains(&name.to_ascii_lowercase().as_str()) {
                    continue;
                }
                if matches_installed(&name, &installed) {
                    continue;
                }
                let size = dir_size(&path);
                if size < 1024 * 1024 {
                    continue; // 小於 1 MB 不列，減少誤判噪音
                }
                items.push(ScanItem {
                    label: format!("{name}（{root_label}）"),
                    detail: format!(
                        "{}｜對照不到已安裝程式，請自行確認再勾選",
                        path.display()
                    ),
                    path: Some(path),
                    size,
                    checked: false,
                    action: ItemAction::DeletePath,
                });
            }
        }
    }
    items.sort_by(|a, b| b.size.cmp(&a.size));
    items.truncate(50);
    if items.is_empty() {
        items.push(ScanItem::report(
            "未發現明顯殘留".to_string(),
            "AppData / ProgramData 頂層資料夾皆可對照已安裝程式或在白名單內".to_string(),
            0,
        ));
    }
    items
}

// ---------------------------------------------------------------------------
// 空間分析：使用者資料夾與 LocalAppData 頂層大小排行（唯讀）
// ---------------------------------------------------------------------------
pub fn scan_storage_in(roots: &[(String, PathBuf)], top: usize) -> Vec<ScanItem> {
    let mut items = Vec::new();
    for (root_label, root) in roots {
        if let Ok(entries) = fs::read_dir(root) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    let size = dir_size(&path);
                    if size > 0 {
                        items.push(ScanItem::report(
                            format!(
                                "{}（{}）",
                                entry.file_name().to_string_lossy(),
                                root_label
                            ),
                            path.display().to_string(),
                            size,
                        ));
                    }
                }
            }
        }
    }
    items.sort_by(|a, b| b.size.cmp(&a.size));
    items.truncate(top);
    items
}

fn scan_storage(paths: &EnvPaths) -> Vec<ScanItem> {
    let mut roots = Vec::new();
    if let Some(p) = &paths.user_profile {
        roots.push(("使用者資料夾".to_string(), p.clone()));
    }
    if let Some(p) = &paths.local_app_data {
        roots.push(("LocalAppData".to_string(), p.clone()));
    }
    let items = scan_storage_in(&roots, 20);
    if items.is_empty() {
        vec![ScanItem::report(
            "無法掃描".to_string(),
            "找不到使用者資料夾（USERPROFILE）".to_string(),
            0,
        )]
    } else {
        items
    }
}

// ---------------------------------------------------------------------------
// 重複檔案：大小分組 → SHA-256 比對（標準函式庫自行實作）
// ---------------------------------------------------------------------------
pub fn sha256_hex(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    h.finish_hex()
}

struct Sha256 {
    state: [u32; 8],
    buf: [u8; 64],
    buf_len: usize,
    total_len: u64,
}

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

impl Sha256 {
    fn new() -> Self {
        Sha256 {
            state: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            buf: [0; 64],
            buf_len: 0,
            total_len: 0,
        }
    }
    fn update(&mut self, mut data: &[u8]) {
        self.total_len = self.total_len.wrapping_add(data.len() as u64);
        if self.buf_len > 0 {
            let take = (64 - self.buf_len).min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                let block = self.buf;
                self.compress(&block);
                self.buf_len = 0;
            }
        }
        while data.len() >= 64 {
            let mut block = [0u8; 64];
            block.copy_from_slice(&data[..64]);
            self.compress(&block);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }
    fn compress(&mut self, block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h) = (
            self.state[0],
            self.state[1],
            self.state[2],
            self.state[3],
            self.state[4],
            self.state[5],
            self.state[6],
            self.state[7],
        );
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        self.state = [
            self.state[0].wrapping_add(a),
            self.state[1].wrapping_add(b),
            self.state[2].wrapping_add(c),
            self.state[3].wrapping_add(d),
            self.state[4].wrapping_add(e),
            self.state[5].wrapping_add(f),
            self.state[6].wrapping_add(g),
            self.state[7].wrapping_add(h),
        ];
    }
    fn finish_hex(mut self) -> String {
        let bit_len = self.total_len.wrapping_mul(8);
        self.update(&[0x80]);
        while self.buf_len != 56 {
            self.update(&[0]);
        }
        // 長度欄位不計入 total_len 的後續影響，直接塞進 buffer 尾端
        self.buf[56..64].copy_from_slice(&bit_len.to_be_bytes());
        let block = self.buf;
        self.compress(&block);
        self.state
            .iter()
            .map(|v| format!("{v:08x}"))
            .collect::<String>()
    }
}

fn hash_file(path: &Path) -> Option<String> {
    let mut file = fs::File::open(path).ok()?;
    let mut h = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        match file.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => h.update(&buf[..n]),
            Err(_) => return None,
        }
    }
    Some(h.finish_hex())
}

fn collect_files(dir: &Path, depth: usize, out: &mut Vec<(PathBuf, u64)>) {
    if depth > 4 || out.len() >= 5000 {
        return;
    }
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            match entry.file_type() {
                Ok(t) if t.is_dir() => collect_files(&path, depth + 1, out),
                Ok(t) if t.is_file() => {
                    if let Ok(meta) = entry.metadata() {
                        let len = meta.len();
                        if (1024..=500 * 1024 * 1024).contains(&len) {
                            out.push((path, len));
                        }
                    }
                }
                _ => {}
            }
            if out.len() >= 5000 {
                return;
            }
        }
    }
}

/// 掃描指定資料夾的重複檔案。每組第一份標「保留」，其餘預設不勾選。
pub fn scan_duplicates_in(dir: &Path) -> Vec<ScanItem> {
    let mut files = Vec::new();
    collect_files(dir, 0, &mut files);
    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    for (path, size) in files {
        by_size.entry(size).or_default().push(path);
    }
    let mut groups: Vec<(u64, Vec<PathBuf>)> = Vec::new();
    for (size, paths) in by_size {
        if paths.len() < 2 {
            continue;
        }
        let mut by_hash: HashMap<String, Vec<PathBuf>> = HashMap::new();
        for path in paths {
            if let Some(hash) = hash_file(&path) {
                by_hash.entry(hash).or_default().push(path);
            }
        }
        for (_, mut group) in by_hash {
            if group.len() > 1 {
                group.sort();
                groups.push((size, group));
            }
        }
    }
    groups.sort_by(|a, b| (b.0 * (b.1.len() as u64 - 1)).cmp(&(a.0 * (a.1.len() as u64 - 1))));
    let mut items = Vec::new();
    for (size, group) in groups {
        for (i, path) in group.into_iter().enumerate() {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if i == 0 {
                items.push(ScanItem {
                    label: format!("保留：{name}"),
                    detail: path.display().to_string(),
                    path: Some(path),
                    size,
                    checked: false,
                    action: ItemAction::ReportOnly,
                });
            } else {
                items.push(ScanItem {
                    label: format!("重複：{name}"),
                    detail: path.display().to_string(),
                    path: Some(path),
                    size,
                    checked: false,
                    action: ItemAction::DeletePath,
                });
            }
        }
    }
    if items.is_empty() {
        items.push(ScanItem::report(
            "未發現重複檔案".to_string(),
            format!("已掃描 {}（1 KB～500 MB、深度 4 層內）", dir.display()),
            0,
        ));
    }
    items
}

fn scan_duplicates(paths: &EnvPaths) -> Vec<ScanItem> {
    match join(&paths.user_profile, &["Downloads"]) {
        Some(dir) if dir.is_dir() => scan_duplicates_in(&dir),
        _ => vec![ScanItem::report(
            "找不到下載資料夾".to_string(),
            "CLI 可用 --module duplicates <資料夾路徑> 指定".to_string(),
            0,
        )],
    }
}

// ---------------------------------------------------------------------------
// 對外介面
// ---------------------------------------------------------------------------
pub fn scan_module(kind: ModuleKind) -> Vec<ScanItem> {
    let paths = EnvPaths::from_env();
    match kind {
        ModuleKind::Cache => scan_cache(&paths),
        ModuleKind::Residue => scan_residue(&paths),
        ModuleKind::System => scan_system(&paths),
        ModuleKind::Apps => scan_apps(),
        ModuleKind::Storage => scan_storage(&paths),
        ModuleKind::Duplicates => scan_duplicates(&paths),
    }
}

/// 勾選項目的預計釋放容量。
pub fn checked_size(items: &[ScanItem]) -> u64 {
    items
        .iter()
        .filter(|i| i.checked && i.action != ItemAction::ReportOnly)
        .map(|i| i.size)
        .sum()
}

/// 執行勾選項目的清理，回傳實際清掉的 bytes。
/// 路徑安全檢查：根目錄級路徑（磁碟根、使用者資料夾、AppData 本身）永遠不刪。
pub fn clean_items(items: &[ScanItem], log: Log) -> u64 {
    let paths = EnvPaths::from_env();
    let mut total = 0u64;
    for item in items {
        if !item.checked || item.action == ItemAction::ReportOnly {
            continue;
        }
        let Some(path) = &item.path else { continue };
        if paths.is_unsafe(path) || path.parent().is_none() {
            log(format!("[略過] {}：路徑不安全，未執行刪除", item.label));
            continue;
        }
        let freed = match item.action {
            ItemAction::ClearContents => clear_dir_contents(path),
            ItemAction::DeletePath => {
                let size = if path.is_dir() {
                    dir_size(path)
                } else {
                    fs::metadata(path).map(|m| m.len()).unwrap_or(0)
                };
                let ok = if path.is_dir() {
                    fs::remove_dir_all(path).is_ok()
                } else {
                    fs::remove_file(path).is_ok()
                };
                if ok {
                    size
                } else {
                    0
                }
            }
            ItemAction::ReportOnly => 0,
        };
        total += freed;
        log(format!("[清理] {}：清掉 {}", item.label, human(freed)));
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_vectors() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        // 跨 block（>64 bytes）與 padding 邊界（56 bytes）
        assert_eq!(
            sha256_hex(&[b'a'; 1000]),
            "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3"
        );
        assert_eq!(
            sha256_hex(&[b'a'; 56]),
            "b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a"
        );
    }

    #[test]
    fn parse_apps() {
        let apps = parse_apps_tsv("Chrome\t500000\tC:\\uninstall.exe\n小工具\t\t\n\n");
        assert_eq!(apps.len(), 2);
        assert_eq!(apps[0].name, "Chrome");
        assert_eq!(apps[0].size_kb, 500000);
    }

    #[test]
    fn residue_matching() {
        let installed = vec!["Google Chrome".to_string(), "7-Zip 24.09".to_string()];
        assert!(matches_installed("Google", &installed));
        assert!(matches_installed("7-Zip", &installed));
        assert!(!matches_installed("SomeOldApp", &installed));
    }

    #[test]
    fn duplicates_and_clean() {
        let dir = std::env::temp_dir().join(format!("sc-dup-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let data = vec![b'x'; 4096];
        fs::write(dir.join("a.bin"), &data).unwrap();
        fs::write(dir.join("b.bin"), &data).unwrap();
        fs::write(dir.join("c.bin"), vec![b'y'; 4096]).unwrap();
        let items = scan_duplicates_in(&dir);
        let dups: Vec<_> = items
            .iter()
            .filter(|i| i.action == ItemAction::DeletePath)
            .collect();
        assert_eq!(dups.len(), 1);
        assert!(!dups[0].checked, "重複檔案預設不勾選");
        let mut items = items;
        for item in &mut items {
            if item.action == ItemAction::DeletePath {
                item.checked = true;
            }
        }
        let freed = clean_items(&items, &mut |_| {});
        assert_eq!(freed, 4096);
        assert!(dir.join("a.bin").exists() || dir.join("b.bin").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
