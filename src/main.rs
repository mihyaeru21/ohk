#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod hook;
mod ui;

fn main() {
    env_logger::init();
    hook::register_hook().expect("failed to register hook");
    ui::run();
    hook::unregister_hook().expect("failed to unregister hook");
}
