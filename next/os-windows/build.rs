//! Puts the manifest into the Windows program: it asks for no more rights than
//! the user has. Written by hand as a `.res` file, so
//! no other tool is needed.
#![allow(clippy::unwrap_used)]

const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
<trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges>
<requestedExecutionLevel level="asInvoker" uiAccess="false"/>
</requestedPrivileges></security></trustInfo>
<application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings>
<dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true</dpiAware>
</windowsSettings></application>
</assembly>
"#;

/// One entry of a `.res` file: type and name are numbers.
fn entry(kind: u16, name: u16, flags: u16, data: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend(u32::try_from(data.len()).unwrap().to_le_bytes());
    bytes.extend(32u32.to_le_bytes());
    for word in [0xffff, kind, 0xffff, name, 0, 0, flags, 0] {
        bytes.extend(word.to_le_bytes());
    }
    bytes.extend([0; 8]);
    bytes.extend(data);
    bytes.resize(bytes.len().next_multiple_of(4), 0);
    bytes
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    const MANIFEST_KIND: u16 = 24;
    let mut res = entry(0, 0, 0, &[]);
    res.extend(entry(MANIFEST_KIND, 1, 0x1030, MANIFEST.as_bytes()));
    let path = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("keyrx.res");
    std::fs::write(&path, res).unwrap();
    println!("cargo:rustc-link-arg-bins={}", path.display());
    // Libraries come from the folder of Windows only, never from the folder of
    // the program, where another program could put one.
    println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
}
