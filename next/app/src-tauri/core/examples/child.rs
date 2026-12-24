//! The program that reads one script, as the window does it, for the tests.

fn main() {
    let _ = keyrx_app_core::script::answer_if_child(std::env::args_os().skip(1));
}
