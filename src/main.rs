#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod hook;
mod ime;
mod single_instance;
mod ui;
mod window;

use single_instance::SingleInstance;

fn main() {
    env_logger::init();

    let Some(_instance) = SingleInstance::acquire().expect("failed to check for another instance")
    else {
        log::info!("ohk is already running");
        ui::notify_already_running();
        return;
    };

    ime::init().expect("failed to initialize IME control");
    hook::register_hook().expect("failed to register hook");
    let result = ui::run();
    hook::unregister_hook().expect("failed to unregister hook");
    result.expect("UI exited with an error");
}
