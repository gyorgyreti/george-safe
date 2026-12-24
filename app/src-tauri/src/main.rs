// No console window on Windows in the released version.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    george_safe_lib::run()
}
