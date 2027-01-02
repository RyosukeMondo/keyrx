//! The settings page of Linux on the pretend service and keyboard of
//! `next/os-windows-tray/examples/viewer.rs`, to compare the pages of the three
//! systems: `next/os-macos/tools/menu/parity.mjs`. Prints the address.
#[cfg(all(target_os = "linux", feature = "viewer"))]
fn main() -> Result<(), String> {
    use keyrx_os_linux_tray::page;
    use keyrx_os_windows_tray::viewer::{Boards, Collect};

    struct Sample;
    impl Boards for Sample {
        fn devices(&self) -> serde_json::Value {
            serde_json::json!([{"id":"sample","label":"仮想 JIS","handle":"test"}])
        }
        fn collect(&self) -> Option<Collect> {
            None
        }
    }
    let print = |url: &str| {
        println!("{url}");
        true
    };
    page::serve_to(print, Sample)
}

#[cfg(not(all(target_os = "linux", feature = "viewer")))]
fn main() {
    eprintln!("For Linux, with --features viewer.");
}
