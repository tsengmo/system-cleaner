fn main() {
    // 只在 Windows 目標嵌入圖示與版本資訊（CLI 與 GUI exe 都會帶圖示）
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set_language(0x0404); // 繁體中文（台灣）
        res.set("ProductName", "System Cleaner");
        res.set("FileDescription", "System Cleaner");
        if let Err(e) = res.compile() {
            eprintln!("warning: 圖示嵌入失敗：{e}");
        }
    }
    println!("cargo:rerun-if-changed=assets/icon.ico");
}
