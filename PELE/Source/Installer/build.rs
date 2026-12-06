fn main() {
    // Static imports are searched in System32 only (not in the folder of the .exe).
    println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "P.E.L.E Installer");
        res.set("FileDescription", "P.E.L.E Installer");
        res.set("CompanyName", "Jaosnake");
        res.set("LegalCopyright", "MIT License");
        res.compile().expect("resource");
    }
}
