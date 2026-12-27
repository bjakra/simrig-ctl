mod window;
mod worker;

use adw::prelude::*;
use libadwaita as adw;

fn main() {
    let app = adw::Application::builder()
        .application_id("io.github.bjakra.SimrigCtl")
        .build();

    app.connect_activate(window::build_window);
    app.run();
}
