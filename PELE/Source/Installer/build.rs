fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // Static imports are searched in System32 only (not in the folder of the .exe).
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "P.E.L.E Installer");
        res.set("FileDescription", "P.E.L.E Installer");
        res.set("CompanyName", "Jaosnake");
        res.set("LegalCopyright", "MIT License");
        res.set("OriginalFilename", "PELE-Installer.exe");
        res.set("InternalName", "PELE-Installer");
        res.set("ProductVersion", env!("CARGO_PKG_VERSION"));
        res.set("FileVersion", env!("CARGO_PKG_VERSION"));
        // Runs as the user (never asks for admin) on Windows 10 and 11.
        res.set_manifest(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity type="win32" name="Jaosnake.PELE.Installer" version="1.0.0.0"/>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
    </application>
  </compatibility>
</assembly>"#,
        );
        res.compile().expect("resource");
    }
}
