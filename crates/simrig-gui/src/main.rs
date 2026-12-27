mod window;
mod worker;

use adw::prelude::*;
use libadwaita as adw;
use simrig_hid::SimFirmware;
use worker::BackendMode;

#[derive(Debug, Clone)]
pub struct LaunchOptions {
    pub initial_backend: BackendMode,
    pub color_scheme: adw::ColorScheme,
    pub screenshot_path: Option<String>,
}

fn parse_launch_options() -> LaunchOptions {
    let mut initial_backend = BackendMode::Hardware;
    let mut color_scheme = adw::ColorScheme::Default;
    let mut screenshot_path = None;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--simulate" => {
                if let Some(val) = args.next() {
                    if let Some(fw) = SimFirmware::from_str_opt(&val) {
                        initial_backend = BackendMode::Sim(fw);
                    }
                }
            }
            "--color-scheme" => {
                if let Some(val) = args.next() {
                    color_scheme = match val.trim().to_ascii_lowercase().as_str() {
                        "dark" => adw::ColorScheme::ForceDark,
                        "light" => adw::ColorScheme::ForceLight,
                        _ => adw::ColorScheme::Default,
                    };
                }
            }
            "--screenshot" => {
                screenshot_path = args.next();
            }
            _ => {}
        }
    }

    LaunchOptions {
        initial_backend,
        color_scheme,
        screenshot_path,
    }
}

fn main() {
    let opts = parse_launch_options();
    let app = adw::Application::builder()
        .application_id("io.github.bjakra.SimrigCtl")
        .build();

    app.connect_activate(move |app| {
        adw::StyleManager::default().set_color_scheme(opts.color_scheme);
        window::build_window(app, opts.initial_backend, opts.screenshot_path.clone());
    });

    app.run_with_args(&[] as &[&str]);
}
