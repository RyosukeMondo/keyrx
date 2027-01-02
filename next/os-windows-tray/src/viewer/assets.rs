//! The files of the page, produced together by next/os-windows-tray/tools/daily.sh
//! or scripts/release/inside.sh.

pub static ASSETS: &[(&str, &str, &[u8])] = &[
    (
        "/",
        "text/html; charset=utf-8",
        include_bytes!("../../../app/dist-view/view.html"),
    ),
    (
        "/view.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../app/dist-view/view.js"),
    ),
    (
        "/view.css",
        "text/css; charset=utf-8",
        include_bytes!("../../../app/dist-view/view.css"),
    ),
    (
        "/keyrx_web_bg.wasm",
        "application/wasm",
        include_bytes!("../../../app/dist-view/keyrx_web_bg.wasm"),
    ),
];
