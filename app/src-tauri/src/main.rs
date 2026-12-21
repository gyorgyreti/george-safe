// Windowson ne nyíljon konzolablak a kiadott változatban.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    george_safe_lib::run()
}
