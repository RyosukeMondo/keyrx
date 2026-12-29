//! Puts the manifest, the icon and the name into the Windows program, written by hand as
//! a `.res` file, so no other tool is needed. It asks for no more rights than
//! the user has.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

#[path = "src/picture.rs"]
#[allow(dead_code)]
mod picture;

const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
<trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges>
<requestedExecutionLevel level="asInvoker" uiAccess="false"/>
</requestedPrivileges></security></trustInfo>
<dependency><dependentAssembly>
<assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
</dependentAssembly></dependency>
<application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings>
<dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
</windowsSettings></application>
</assembly>
"#;

const SIZES: [u16; 6] = [16, 20, 24, 32, 48, 64];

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

/// Every picture, and the list that names them.
fn icon() -> Vec<u8> {
    const PICTURE: u16 = 3;
    const LIST: u16 = 14;
    let mut res = Vec::new();
    let mut list = Vec::new();
    for word in [0, 1, u16::try_from(SIZES.len()).unwrap()] {
        list.extend(word.to_le_bytes());
    }
    for (number, size) in (1u16..).zip(SIZES) {
        let data = picture::bitmap(picture::Look::On, size);
        let small = u8::try_from(size).unwrap();
        list.extend([small, small, 0, 0]);
        list.extend(1u16.to_le_bytes());
        list.extend(32u16.to_le_bytes());
        list.extend(u32::try_from(data.len()).unwrap().to_le_bytes());
        list.extend(number.to_le_bytes());
        res.extend(entry(PICTURE, number, 0x1010, &data));
    }
    res.extend(entry(LIST, 1, 0x1030, &list));
    res
}

/// One part of the version: its name, its value, and the parts in it.
fn part(key: &str, value: &[u8], text: bool, parts: &[Vec<u8>]) -> Vec<u8> {
    let mut bytes = vec![0; 6];
    let zero = |text: &str| -> Vec<u8> {
        let units = text.encode_utf16().chain([0]);
        units.flat_map(u16::to_le_bytes).collect()
    };
    bytes.extend(zero(key));
    for more in std::iter::once(value).chain(parts.iter().map(Vec::as_slice)) {
        bytes.resize(bytes.len().next_multiple_of(4), 0);
        bytes.extend(more);
    }
    let units = if text { value.len() / 2 } else { value.len() };
    let start = [bytes.len(), units, usize::from(text)];
    for (at, number) in start.into_iter().enumerate() {
        let number = u16::try_from(number).unwrap().to_le_bytes();
        bytes[at * 2..at * 2 + 2].copy_from_slice(&number);
    }
    bytes
}

/// Windows shows the description beside notices, instead of the file name.
fn version() -> Vec<u8> {
    const US_ENGLISH: u16 = 0x409;
    const UNICODE: u16 = 1200;
    let version = std::env::var("CARGO_PKG_VERSION").unwrap();
    let texts = [
        ("FileDescription", "keyrx"),
        ("ProductName", "keyrx"),
        ("FileVersion", &version),
        ("ProductVersion", &version),
    ];
    let texts = texts.map(|(key, text)| {
        let units = text.encode_utf16().chain([0]);
        let value: Vec<u8> = units.flat_map(u16::to_le_bytes).collect();
        part(key, &value, true, &[])
    });
    let table = part("040904B0", &[], true, &texts);
    let language = [US_ENGLISH, UNICODE].map(u16::to_le_bytes).concat();
    let parts = [
        part("StringFileInfo", &[], true, &[table]),
        part(
            "VarFileInfo",
            &[],
            true,
            &[part("Translation", &language, false, &[])],
        ),
    ];
    let numbers = [
        0xFEEF_04BDu32,
        0x1_0000,
        0,
        0,
        0,
        0,
        0x3F,
        0,
        0x4_0004,
        1,
        0,
        0,
        0,
    ];
    let numbers = numbers.map(u32::to_le_bytes).concat();
    part("VS_VERSION_INFO", &numbers, false, &parts)
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/picture.rs");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    const MANIFEST_KIND: u16 = 24;
    let mut res = entry(0, 0, 0, &[]);
    res.extend(entry(MANIFEST_KIND, 1, 0x1030, MANIFEST.as_bytes()));
    res.extend(icon());
    const VERSION_KIND: u16 = 16;
    res.extend(entry(VERSION_KIND, 1, 0x30, &version()));
    let path = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("keyrx-tray.res");
    std::fs::write(&path, res).unwrap();
    println!("cargo:rustc-link-arg-bins={}", path.display());
    // Libraries come from the folder of Windows only, never from the folder of
    // the program, where another program could put one.
    println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
}
