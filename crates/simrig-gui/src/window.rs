use crate::worker::{spawn_worker, ActiveDeviceSnapshot, BackendMode, UiEvent, WorkerCommand};
use adw::prelude::*;
use gtk4 as gtk;
use libadwaita as adw;
use simrig_core::{Deadzones, DeviceInfo, DeviceProfile, ReportMode, ReportModeConfig};
use simrig_hid::SimFirmware;
use std::cell::Cell;
use std::rc::Rc;

pub fn build_window(
    app: &adw::Application,
    initial_backend: BackendMode,
    screenshot_path: Option<String>,
) {
    install_css();
    let (ui_tx, ui_rx) = async_channel::unbounded::<UiEvent>();
    let cmd_tx = spawn_worker(ui_tx);

    let toast_overlay = adw::ToastOverlay::new();
    let split_view = adw::NavigationSplitView::new();
    split_view.set_min_sidebar_width(250.0);
    split_view.set_max_sidebar_width(320.0);

    // --- Sidebar ---
    let sidebar_toolbar = adw::ToolbarView::new();
    let sidebar_header = adw::HeaderBar::new();
    let refresh_btn = gtk::Button::from_icon_name("view-refresh-symbolic");
    refresh_btn.set_tooltip_text(Some("Refresh devices"));
    {
        let tx = cmd_tx.clone();
        refresh_btn.connect_clicked(move |_| {
            let _ = tx.send(WorkerCommand::Refresh);
        });
    }
    sidebar_header.pack_end(&refresh_btn);
    sidebar_toolbar.add_top_bar(&sidebar_header);

    let device_list = gtk::ListBox::new();
    device_list.add_css_class("navigation-sidebar");
    device_list.set_selection_mode(gtk::SelectionMode::Single);
    sidebar_toolbar.set_content(Some(&device_list));

    let sidebar_page = adw::NavigationPage::new(&sidebar_toolbar, "Devices");
    split_view.set_sidebar(Some(&sidebar_page));

    // --- Main Content ---
    let content_toolbar = adw::ToolbarView::new();
    let content_header = adw::HeaderBar::new();

    // Backend / Simulator selector
    let sim_options = gtk::StringList::new(&[
        "Hardware (hidraw)",
        "Sim: PXN HB-S v11",
        "Sim: PXN HB-S v10",
        "Sim: PXN HB-S v9",
    ]);
    let sim_dropdown = gtk::DropDown::new(Some(sim_options), None::<gtk::Expression>);
    sim_dropdown.set_tooltip_text(Some("Select real hidraw hardware or simulated firmware"));
    {
        let tx = cmd_tx.clone();
        sim_dropdown.connect_selected_notify(move |dd| {
            let mode = match dd.selected() {
                1 => BackendMode::Sim(SimFirmware::V11),
                2 => BackendMode::Sim(SimFirmware::V10),
                3 => BackendMode::Sim(SimFirmware::V9),
                _ => BackendMode::Hardware,
            };
            let _ = tx.send(WorkerCommand::SetBackend(mode));
        });
    }
    content_header.pack_start(&sim_dropdown);

    let initial_idx = match initial_backend {
        BackendMode::Hardware => 0,
        BackendMode::Sim(SimFirmware::V11) => 1,
        BackendMode::Sim(SimFirmware::V10) => 2,
        BackendMode::Sim(SimFirmware::V9) => 3,
    };
    if initial_idx != 0 {
        sim_dropdown.set_selected(initial_idx);
        let _ = cmd_tx.send(WorkerCommand::SetBackend(initial_backend));
    }

    let diag_btn = gtk::Button::with_label("Diagnostics");
    diag_btn.set_tooltip_text(Some("Inspect hidraw permissions and device info"));
    {
        let tx = cmd_tx.clone();
        diag_btn.connect_clicked(move |_| {
            let _ = tx.send(WorkerCommand::RunDiagnostics);
        });
    }
    content_header.pack_end(&diag_btn);
    content_toolbar.add_top_bar(&content_header);

    // Content stack: empty state vs active device page
    let content_stack = gtk::Stack::new();
    content_stack.set_transition_type(gtk::StackTransitionType::Crossfade);

    // Empty State
    let empty_page = adw::StatusPage::new();
    empty_page.set_icon_name(Some("input-gaming-symbolic"));
    empty_page.set_title("No Sim-Racing Device Connected");
    empty_page.set_description(Some(
        "Connect a supported USB HID device (such as the PXN HB-S Handbrake) \
         or switch to Simulator mode in the header bar.",
    ));
    let sim_cta = gtk::Button::with_label("Launch Simulated PXN HB-S (v11)");
    sim_cta.add_css_class("pill");
    sim_cta.add_css_class("suggested-action");
    {
        let dd = sim_dropdown.clone();
        sim_cta.connect_clicked(move |_| {
            dd.set_selected(1);
        });
    }
    empty_page.set_child(Some(&sim_cta));
    content_stack.add_named(&empty_page, Some("empty"));

    // Active Device PreferencesPage
    let prefs_page = adw::PreferencesPage::new();

    let fw_banner = adw::Banner::new("");
    fw_banner.set_revealed(false);

    // 1. Live Input Group
    let live_group = adw::PreferencesGroup::builder()
        .title("Live Input")
        .description("Real-time 16-bit sensor readout and digital trigger state")
        .build();

    let axis_bar = gtk::ProgressBar::new();
    axis_bar.set_show_text(false);
    axis_bar.set_hexpand(true);
    axis_bar.set_margin_top(8);
    axis_bar.set_margin_bottom(8);

    let axis_row = adw::ActionRow::builder().title("Handbrake Axis").build();
    axis_row.add_suffix(&axis_bar);

    let raw_value_label = gtk::Label::new(Some("0.0% (0)"));
    raw_value_label.add_css_class("monospace");
    let raw_row = adw::ActionRow::builder().title("Raw Reading").build();
    raw_row.add_suffix(&raw_value_label);

    let trigger_badge = gtk::Label::new(Some("Idle"));
    trigger_badge.add_css_class("caption");
    let trigger_row = adw::ActionRow::builder()
        .title("Button Trigger State")
        .subtitle("Active when pulled past threshold in Button mode")
        .build();
    trigger_row.add_suffix(&trigger_badge);

    live_group.add(&axis_row);
    live_group.add(&raw_row);
    live_group.add(&trigger_row);

    // 2. Device & Firmware Group
    let info_group = adw::PreferencesGroup::builder()
        .title("Device &amp; Firmware")
        .build();
    let model_row = adw::ActionRow::builder().title("Model").build();
    let ids_row = adw::ActionRow::builder().title("USB VID:PID").build();
    let fw_row = adw::ActionRow::builder()
        .title("Firmware (bcdDevice)")
        .build();
    let transport_row = adw::ActionRow::builder().title("Transport").build();
    info_group.add(&model_row);
    info_group.add(&ids_row);
    info_group.add(&fw_row);
    info_group.add(&transport_row);

    // 3. Report Mode & Trigger Group (capability-gated)
    let mode_group = adw::PreferencesGroup::builder()
        .title("Report Mode &amp; Trigger")
        .description("Stored directly on the device")
        .build();
    let mode_names = gtk::StringList::new(&["Linear (Analog)", "Button (Digital)"]);
    let mode_row = adw::ComboRow::builder()
        .title("Output Mode")
        .model(&mode_names)
        .build();
    let threshold_adj = gtk::Adjustment::new(50.0, 0.0, 100.0, 1.0, 5.0, 0.0);
    let threshold_row = adw::SpinRow::builder()
        .title("Trigger Threshold (%)")
        .subtitle("Used when Output Mode is Button")
        .adjustment(&threshold_adj)
        .digits(0)
        .build();
    mode_group.add(&mode_row);
    mode_group.add(&threshold_row);

    // 4. Deadzones Group (capability-gated)
    let dz_group = adw::PreferencesGroup::builder()
        .title("Deadzones")
        .description("On-device start and end deadzones (0–10%)")
        .build();
    let front_adj = gtk::Adjustment::new(0.0, 0.0, 10.0, 1.0, 2.0, 0.0);
    let front_row = adw::SpinRow::builder()
        .title("Front Deadzone (%)")
        .adjustment(&front_adj)
        .digits(0)
        .build();
    let rear_adj = gtk::Adjustment::new(0.0, 0.0, 10.0, 1.0, 2.0, 0.0);
    let rear_row = adw::SpinRow::builder()
        .title("Rear Deadzone (%)")
        .adjustment(&rear_adj)
        .digits(0)
        .build();
    dz_group.add(&front_row);
    dz_group.add(&rear_row);

    // 5. Profiles Group
    let profiles_group = adw::PreferencesGroup::builder()
        .title("Configuration Profiles")
        .description("Save and restore device configurations")
        .build();
    let profile_entry = adw::EntryRow::builder().title("New Profile Name").build();
    let save_profile_btn = gtk::Button::with_label("Save");
    save_profile_btn.set_valign(gtk::Align::Center);
    save_profile_btn.add_css_class("suggested-action");
    profile_entry.add_suffix(&save_profile_btn);
    {
        let tx = cmd_tx.clone();
        let entry = profile_entry.clone();
        save_profile_btn.connect_clicked(move |_| {
            let name = entry.text().to_string();
            if !name.trim().is_empty() {
                let _ = tx.send(WorkerCommand::SaveProfile(name));
                entry.set_text("");
            }
        });
    }
    profiles_group.add(&profile_entry);

    let saved_profiles_box = gtk::ListBox::new();
    saved_profiles_box.add_css_class("boxed-list");
    saved_profiles_box.set_selection_mode(gtk::SelectionMode::None);
    profiles_group.add(&saved_profiles_box);

    prefs_page.add(&live_group);
    prefs_page.add(&info_group);
    prefs_page.add(&mode_group);
    prefs_page.add(&dz_group);
    prefs_page.add(&profiles_group);

    let active_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
    active_box.append(&fw_banner);
    active_box.append(&prefs_page);
    prefs_page.set_vexpand(true);

    content_stack.add_named(&active_box, Some("active"));
    content_stack.set_visible_child_name("empty");

    content_toolbar.set_content(Some(&content_stack));
    let content_page = adw::NavigationPage::new(&content_toolbar, "Configuration");
    split_view.set_content(Some(&content_page));

    toast_overlay.set_child(Some(&split_view));

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("simrig-ctl")
        .default_width(920)
        .default_height(680)
        .content(&toast_overlay)
        .build();

    // Guard against feedback loops when syncing widgets from device readbacks.
    let syncing = Rc::new(Cell::new(false));

    // Wire mode & threshold writes.
    {
        let tx = cmd_tx.clone();
        let sync = syncing.clone();
        let m_row = mode_row.clone();
        let t_row = threshold_row.clone();
        mode_row.connect_selected_notify(move |_| {
            if sync.get() {
                return;
            }
            let mode = if m_row.selected() == 1 {
                ReportMode::Button
            } else {
                ReportMode::Linear
            };
            let threshold = t_row.value().round() as u8;
            let _ = tx.send(WorkerCommand::SetReportMode(ReportModeConfig {
                mode,
                threshold,
            }));
        });
    }
    {
        let tx = cmd_tx.clone();
        let sync = syncing.clone();
        let m_row = mode_row.clone();
        threshold_row.connect_value_notify(move |t_row| {
            if sync.get() {
                return;
            }
            let mode = if m_row.selected() == 1 {
                ReportMode::Button
            } else {
                ReportMode::Linear
            };
            let threshold = t_row.value().round() as u8;
            let _ = tx.send(WorkerCommand::SetReportMode(ReportModeConfig {
                mode,
                threshold,
            }));
        });
    }

    // Wire deadzone writes.
    {
        let tx = cmd_tx.clone();
        let sync = syncing.clone();
        let f_row = front_row.clone();
        let r_row = rear_row.clone();
        front_row.connect_value_notify(move |_| {
            if sync.get() {
                return;
            }
            let _ = tx.send(WorkerCommand::SetDeadzones(Deadzones {
                front: f_row.value().round() as u8,
                rear: r_row.value().round() as u8,
            }));
        });
    }
    {
        let tx = cmd_tx.clone();
        let sync = syncing.clone();
        let f_row = front_row.clone();
        let r_row = rear_row.clone();
        rear_row.connect_value_notify(move |_| {
            if sync.get() {
                return;
            }
            let _ = tx.send(WorkerCommand::SetDeadzones(Deadzones {
                front: f_row.value().round() as u8,
                rear: r_row.value().round() as u8,
            }));
        });
    }

    // Sidebar device selection.
    let current_devices: Rc<std::cell::RefCell<Vec<DeviceInfo>>> =
        Rc::new(std::cell::RefCell::new(Vec::new()));
    {
        let tx = cmd_tx.clone();
        let devs_ref = current_devices.clone();
        device_list.connect_row_selected(move |_, row| {
            if let Some(row) = row {
                let idx = row.index() as usize;
                if let Some(info) = devs_ref.borrow().get(idx) {
                    let _ = tx.send(WorkerCommand::SelectDevice(info.path.clone()));
                }
            }
        });
    }

    // Main UI event loop receiver.
    let win_ref = window.clone();
    let cmd_for_profiles = cmd_tx.clone();
    gtk::glib::MainContext::default().spawn_local(async move {
        while let Ok(ev) = ui_rx.recv().await {
            match ev {
                UiEvent::DevicesUpdated(list) => {
                    while let Some(child) = device_list.first_child() {
                        device_list.remove(&child);
                    }
                    *current_devices.borrow_mut() = list.clone();
                    for dev in &list {
                        let row = build_sidebar_device_row(dev);
                        device_list.append(&row);
                    }
                    if let Some(first) = device_list.row_at_index(0) {
                        device_list.select_row(Some(&first));
                    }
                }
                UiEvent::ActiveDevice(None) => {
                    content_stack.set_visible_child_name("empty");
                }
                UiEvent::ActiveDevice(Some(snap)) => {
                    apply_snapshot(
                        &snap,
                        &syncing,
                        &fw_banner,
                        &model_row,
                        &ids_row,
                        &fw_row,
                        &transport_row,
                        &mode_group,
                        &mode_row,
                        &threshold_row,
                        &dz_group,
                        &front_row,
                        &rear_row,
                    );
                    content_stack.set_visible_child_name("active");
                }
                UiEvent::InputSample(sample) => {
                    axis_bar.set_fraction(f64::from(sample.axis_percent / 100.0).clamp(0.0, 1.0));
                    raw_value_label.set_text(&format!(
                        "{:5.1}% ({})",
                        sample.axis_percent, sample.axis_raw
                    ));
                    if sample.button_pressed {
                        trigger_badge.set_text("TRIGGERED");
                        trigger_badge.add_css_class("accent");
                    } else {
                        trigger_badge.set_text("Idle");
                        trigger_badge.remove_css_class("accent");
                    }
                }
                UiEvent::ProfilesUpdated(profiles) => {
                    rebuild_profiles_list(&saved_profiles_box, &profiles, &cmd_for_profiles);
                }
                UiEvent::DiagnosticsReady(text) => {
                    show_diagnostics_dialog(&win_ref, &text);
                }
                UiEvent::Toast(msg) => {
                    toast_overlay.add_toast(adw::Toast::new(&msg));
                }
            }
        }
    });

    window.present();

    if let Some(out_path) = screenshot_path {
        let win_clone = window.clone();
        let app_clone = app.clone();
        gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(1200), move || {
            let width = win_clone.width().max(920);
            let height = win_clone.height().max(680);
            let paintable = gtk::WidgetPaintable::new(Some(&win_clone));
            let snapshot = gtk::Snapshot::new();
            paintable.snapshot(&snapshot, f64::from(width), f64::from(height));
            if let Some(node) = snapshot.to_node() {
                if let Some(renderer) = win_clone.renderer() {
                    let texture = renderer.render_texture(&node, None);
                    let _ = texture.save_to_png(&out_path);
                }
            }
            app_clone.quit();
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_snapshot(
    snap: &ActiveDeviceSnapshot,
    syncing: &Cell<bool>,
    fw_banner: &adw::Banner,
    model_row: &adw::ActionRow,
    ids_row: &adw::ActionRow,
    fw_row: &adw::ActionRow,
    transport_row: &adw::ActionRow,
    mode_group: &adw::PreferencesGroup,
    mode_row: &adw::ComboRow,
    threshold_row: &adw::SpinRow,
    dz_group: &adw::PreferencesGroup,
    front_row: &adw::SpinRow,
    rear_row: &adw::SpinRow,
) {
    syncing.set(true);

    model_row.set_subtitle(&snap.info.name);
    ids_row.set_subtitle(&snap.info.id.to_string());
    fw_row.set_subtitle(&format!(
        "0x{:04X} (rev {})",
        snap.info.bcd_device, snap.info.bcd_device
    ));
    transport_row.set_subtitle(if snap.info.simulated {
        "Simulated HID"
    } else {
        "Linux hidraw (userspace)"
    });

    if !snap.capabilities.report_mode {
        fw_banner.set_title(
            "Firmware < 0x0A detected: Report mode, threshold, and deadzones are not supported by this firmware.",
        );
        fw_banner.set_revealed(true);
    } else if !snap.capabilities.deadzones {
        fw_banner
            .set_title("Firmware 0x0A detected: On-device deadzones require firmware >= 0x0B.");
        fw_banner.set_revealed(true);
    } else {
        fw_banner.set_revealed(false);
    }

    mode_group.set_visible(snap.capabilities.report_mode);
    if let Some(rm) = snap.report_mode {
        mode_row.set_selected(match rm.mode {
            ReportMode::Linear => 0,
            ReportMode::Button => 1,
        });
        threshold_row.set_value(f64::from(rm.threshold));
    }

    dz_group.set_visible(snap.capabilities.deadzones);
    if let Some(dz) = snap.deadzones {
        front_row.set_value(f64::from(dz.front));
        rear_row.set_value(f64::from(dz.rear));
    }

    syncing.set(false);
}

fn rebuild_profiles_list(
    list_box: &gtk::ListBox,
    profiles: &[DeviceProfile],
    cmd_tx: &std::sync::mpsc::Sender<WorkerCommand>,
) {
    while let Some(child) = list_box.first_child() {
        list_box.remove(&child);
    }
    if profiles.is_empty() {
        let row = adw::ActionRow::builder()
            .title("No saved profiles yet")
            .subtitle("Enter a name above and click Save to store current device settings")
            .build();
        list_box.append(&row);
        return;
    }

    for prof in profiles {
        let row = adw::ActionRow::builder()
            .title(&prof.name)
            .subtitle(format!("Device {}", prof.device_id))
            .build();

        let apply_btn = gtk::Button::with_label("Apply");
        apply_btn.set_valign(gtk::Align::Center);
        {
            let tx = cmd_tx.clone();
            let name = prof.name.clone();
            apply_btn.connect_clicked(move |_| {
                let _ = tx.send(WorkerCommand::ApplyProfile(name.clone()));
            });
        }

        let del_btn = gtk::Button::from_icon_name("user-trash-symbolic");
        del_btn.set_valign(gtk::Align::Center);
        del_btn.add_css_class("flat");
        del_btn.set_tooltip_text(Some("Delete profile"));
        {
            let tx = cmd_tx.clone();
            let name = prof.name.clone();
            del_btn.connect_clicked(move |_| {
                let _ = tx.send(WorkerCommand::DeleteProfile(name.clone()));
            });
        }

        row.add_suffix(&apply_btn);
        row.add_suffix(&del_btn);
        list_box.append(&row);
    }
}

fn show_diagnostics_dialog(parent: &adw::ApplicationWindow, text: &str) {
    let dialog = adw::Dialog::builder()
        .title("HIDRAW & Device Diagnostics")
        .content_width(600)
        .content_height(420)
        .build();

    let toolbar = adw::ToolbarView::new();
    let header = adw::HeaderBar::new();
    let copy_btn = gtk::Button::with_label("Copy");
    let text_owned = text.to_string();
    copy_btn.connect_clicked(move |btn| {
        btn.clipboard().set_text(&text_owned);
    });
    header.pack_end(&copy_btn);
    toolbar.add_top_bar(&header);

    let buffer = gtk::TextBuffer::new(None);
    buffer.set_text(text);
    let view = gtk::TextView::with_buffer(&buffer);
    view.set_editable(false);
    view.set_monospace(true);
    view.set_margin_top(12);
    view.set_margin_bottom(12);
    view.set_margin_start(12);
    view.set_margin_end(12);

    let scroller = gtk::ScrolledWindow::builder()
        .child(&view)
        .vexpand(true)
        .hexpand(true)
        .build();
    toolbar.set_content(Some(&scroller));
    dialog.set_child(Some(&toolbar));
    dialog.present(Some(parent));
}

fn install_css() {
    let provider = gtk::CssProvider::new();
    provider.load_from_string(
        "
        .sidebar-device-title {
            font-weight: 600;
            color: @window_fg_color;
        }
        .sidebar-device-subtitle {
            font-size: 0.85em;
            color: alpha(currentColor, 0.82);
        }
        .navigation-sidebar row:selected .sidebar-device-title,
        .navigation-sidebar row:selected .sidebar-device-subtitle {
            color: currentColor;
        }
        .navigation-sidebar row:selected .sidebar-device-subtitle {
            opacity: 0.88;
        }
        ",
    );
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

fn build_sidebar_device_row(dev: &DeviceInfo) -> gtk::ListBoxRow {
    let vbox = gtk::Box::new(gtk::Orientation::Vertical, 3);
    vbox.set_margin_top(8);
    vbox.set_margin_bottom(8);
    vbox.set_margin_start(10);
    vbox.set_margin_end(10);

    let title = gtk::Label::new(Some(&dev.name));
    title.set_xalign(0.0);
    title.set_ellipsize(gtk::pango::EllipsizeMode::End);
    title.add_css_class("sidebar-device-title");

    let subtitle_text = format!("{}  •  fw 0x{:04X}", dev.id, dev.bcd_device);
    let subtitle = gtk::Label::new(Some(&subtitle_text));
    subtitle.set_xalign(0.0);
    subtitle.set_ellipsize(gtk::pango::EllipsizeMode::End);
    subtitle.add_css_class("caption");
    subtitle.add_css_class("monospace");
    subtitle.add_css_class("sidebar-device-subtitle");

    vbox.append(&title);
    vbox.append(&subtitle);

    let row = gtk::ListBoxRow::new();
    row.set_child(Some(&vbox));
    row
}
