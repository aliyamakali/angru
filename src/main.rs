#![windows_subsystem = "windows"]

mod desktop;
mod i18n;
mod icons;
mod model;
mod platform;
mod ui;
mod update;

use std::path::PathBuf;
use std::time::Instant;

use model::{sanitize_slug, DataPaths};
use platform::{enable_dpi_awareness, set_group_app_user_model_id, toggle_existing_instance, ComGuard};
use ui::window::{run_flyout, LaunchOptions};

fn parse_args() -> (String, Option<PathBuf>, bool) {
    let mut group_id = "main".to_string();
    let mut data_dir: Option<PathBuf> = None;
    let mut bench_mode = false;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--group" => {
                if let Some(val) = args.next() {
                    group_id = sanitize_slug(&val);
                }
            }
            "--data-dir" => {
                if let Some(val) = args.next() {
                    data_dir = Some(PathBuf::from(val));
                }
            }
            "--bench" => {
                bench_mode = true;
            }
            _ => {}
        }
    }
    (group_id, data_dir, bench_mode)
}

fn main() {
    let start_instant = Instant::now();
    platform::restrict_dll_search();
    let (group_id, data_dir, bench_mode) = parse_args();

    if bench_mode {
        unsafe {
            let _ = windows::Win32::System::Console::AttachConsole(
                windows::Win32::System::Console::ATTACH_PARENT_PROCESS,
            );
        }
    }

    enable_dpi_awareness();
    let _com = ComGuard::init();
    set_group_app_user_model_id(&group_id);

    // Toggle closed if same group's flyout is already open (except in --bench mode).
    if !bench_mode && toggle_existing_instance(&group_id) {
        return;
    }

    let data_paths = DataPaths::resolve(data_dir);
    let code = run_flyout(LaunchOptions {
        group_id,
        data_paths,
        bench_mode,
        start_instant,
    });
    update::cancel_before_exit();
    std::process::exit(code);
}
