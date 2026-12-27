use simrig_core::diagnostics::DetectedDeviceDiag;
use simrig_core::{
    Deadzones, DeviceCapabilities, DeviceInfo, DeviceProfile, DiagnosticsReport, HandbrakeDevice,
    HandbrakeInputState, HidEnumerator, ProfileStore, ReportModeConfig,
};
use simrig_devices::DeviceRegistry;
use simrig_hid::{HidrawEnumerator, HotplugMonitor, SimFirmware, SimulatedEnumerator};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendMode {
    Hardware,
    Sim(SimFirmware),
}

#[derive(Debug, Clone)]
pub enum WorkerCommand {
    SetBackend(BackendMode),
    Refresh,
    SelectDevice(String),
    SetReportMode(ReportModeConfig),
    SetDeadzones(Deadzones),
    SaveProfile(String),
    ApplyProfile(String),
    DeleteProfile(String),
    RunDiagnostics,
}

#[derive(Debug, Clone)]
pub struct ActiveDeviceSnapshot {
    pub info: DeviceInfo,
    pub capabilities: DeviceCapabilities,
    pub report_mode: Option<ReportModeConfig>,
    pub deadzones: Option<Deadzones>,
}

#[derive(Debug, Clone)]
pub enum UiEvent {
    DevicesUpdated(Vec<DeviceInfo>),
    ActiveDevice(Option<ActiveDeviceSnapshot>),
    InputSample(HandbrakeInputState),
    ProfilesUpdated(Vec<DeviceProfile>),
    DiagnosticsReady(String),
    Toast(String),
}

pub fn spawn_worker(ui_tx: async_channel::Sender<UiEvent>) -> Sender<WorkerCommand> {
    let (cmd_tx, cmd_rx): (Sender<WorkerCommand>, Receiver<WorkerCommand>) = mpsc::channel();

    thread::spawn(move || {
        let mut backend = BackendMode::Hardware;
        let mut monitor = HotplugMonitor::new();
        let mut active_path: Option<String> = None;
        let mut active_dev: Option<Box<dyn HandbrakeDevice>> = None;
        let mut last_poll = Instant::now() - Duration::from_secs(10);

        // Emit initial profile list.
        emit_profiles(&ui_tx);

        loop {
            // Drain all pending UI commands without blocking.
            while let Ok(cmd) = cmd_rx.try_recv() {
                match cmd {
                    WorkerCommand::SetBackend(new_backend) => {
                        if backend != new_backend {
                            backend = new_backend;
                            monitor = HotplugMonitor::new();
                            active_path = None;
                            active_dev = None;
                            let _ = ui_tx.send_blocking(UiEvent::ActiveDevice(None));
                            last_poll = Instant::now() - Duration::from_secs(10);
                        }
                    }
                    WorkerCommand::Refresh => {
                        last_poll = Instant::now() - Duration::from_secs(10);
                    }
                    WorkerCommand::SelectDevice(path) => {
                        active_path = Some(path.clone());
                        let enumerator = make_enumerator(backend);
                        open_and_emit(enumerator.as_ref(), &path, &mut active_dev, &ui_tx);
                    }
                    WorkerCommand::SetReportMode(cfg) => {
                        if let Some(dev) = active_dev.as_mut() {
                            match dev.set_report_mode(cfg) {
                                Ok(()) => {
                                    let _ = ui_tx.send_blocking(UiEvent::Toast(format!(
                                        "Report mode set to {} ({}%)",
                                        cfg.mode, cfg.threshold
                                    )));
                                    emit_snapshot(dev.as_mut(), &ui_tx);
                                }
                                Err(e) => {
                                    let _ = ui_tx.send_blocking(UiEvent::Toast(format!(
                                        "Failed to set mode: {e}"
                                    )));
                                }
                            }
                        }
                    }
                    WorkerCommand::SetDeadzones(dz) => {
                        if let Some(dev) = active_dev.as_mut() {
                            match dev.set_deadzones(dz) {
                                Ok(()) => {
                                    let _ = ui_tx.send_blocking(UiEvent::Toast(format!(
                                        "Deadzones set to front {}%, rear {}%",
                                        dz.front, dz.rear
                                    )));
                                    emit_snapshot(dev.as_mut(), &ui_tx);
                                }
                                Err(e) => {
                                    let _ = ui_tx.send_blocking(UiEvent::Toast(format!(
                                        "Failed to set deadzones: {e}"
                                    )));
                                }
                            }
                        }
                    }
                    WorkerCommand::SaveProfile(name) => {
                        if let Some(dev) = active_dev.as_mut() {
                            match save_profile(dev.as_mut(), &name) {
                                Ok(msg) => {
                                    let _ = ui_tx.send_blocking(UiEvent::Toast(msg));
                                    emit_profiles(&ui_tx);
                                }
                                Err(e) => {
                                    let _ = ui_tx
                                        .send_blocking(UiEvent::Toast(format!("Save failed: {e}")));
                                }
                            }
                        }
                    }
                    WorkerCommand::ApplyProfile(name) => {
                        if let Some(dev) = active_dev.as_mut() {
                            match apply_profile(dev.as_mut(), &name) {
                                Ok(()) => {
                                    let _ = ui_tx.send_blocking(UiEvent::Toast(format!(
                                        "Applied profile '{name}'"
                                    )));
                                    emit_snapshot(dev.as_mut(), &ui_tx);
                                }
                                Err(e) => {
                                    let _ = ui_tx.send_blocking(UiEvent::Toast(format!(
                                        "Apply failed: {e}"
                                    )));
                                }
                            }
                        }
                    }
                    WorkerCommand::DeleteProfile(name) => {
                        if let Ok(store) = ProfileStore::default_store() {
                            match store.delete(&name) {
                                Ok(()) => {
                                    let _ = ui_tx.send_blocking(UiEvent::Toast(format!(
                                        "Deleted profile '{name}'"
                                    )));
                                    emit_profiles(&ui_tx);
                                }
                                Err(e) => {
                                    let _ = ui_tx.send_blocking(UiEvent::Toast(format!(
                                        "Delete failed: {e}"
                                    )));
                                }
                            }
                        }
                    }
                    WorkerCommand::RunDiagnostics => {
                        let enumerator = make_enumerator(backend);
                        let devs = DeviceRegistry::enumerate_supported(enumerator.as_ref())
                            .unwrap_or_default();
                        let diags = devs
                            .into_iter()
                            .map(|info| {
                                let caps = DeviceRegistry::open(enumerator.as_ref(), &info)
                                    .ok()
                                    .map(|d| d.capabilities().clone());
                                DetectedDeviceDiag {
                                    info,
                                    capabilities: caps,
                                }
                            })
                            .collect();
                        let report = DiagnosticsReport::collect(diags).format_human();
                        let _ = ui_tx.send_blocking(UiEvent::DiagnosticsReady(report));
                    }
                }
            }

            // Periodic hotplug poll every 500 ms.
            if last_poll.elapsed() >= Duration::from_millis(500) {
                last_poll = Instant::now();
                let enumerator = make_enumerator(backend);
                if let Ok(events) = monitor.poll(enumerator.as_ref()) {
                    if !events.is_empty() {
                        let supported: Vec<DeviceInfo> = monitor
                            .devices()
                            .into_iter()
                            .filter(|d| DeviceRegistry::is_supported(d.id))
                            .collect();
                        let _ = ui_tx.send_blocking(UiEvent::DevicesUpdated(supported.clone()));

                        if let Some(cur) = &active_path {
                            if !supported.iter().any(|d| &d.path == cur) {
                                active_path = None;
                                active_dev = None;
                                let _ = ui_tx.send_blocking(UiEvent::ActiveDevice(None));
                            }
                        }
                        if active_path.is_none() {
                            if let Some(first) = supported.first() {
                                active_path = Some(first.path.clone());
                                open_and_emit(
                                    enumerator.as_ref(),
                                    &first.path,
                                    &mut active_dev,
                                    &ui_tx,
                                );
                            }
                        }
                    }
                }
            }

            // Live input polling at ~60 Hz when a device is active.
            if let Some(dev) = active_dev.as_mut() {
                if dev.capabilities().live_input {
                    match dev.poll_input(4) {
                        Ok(Some(sample)) => {
                            let _ = ui_tx.send_blocking(UiEvent::InputSample(sample));
                        }
                        Ok(None) => {}
                        Err(_) => {
                            // Device may have been unplugged; next hotplug poll will reconcile.
                        }
                    }
                }
            }

            thread::sleep(Duration::from_millis(16));
        }
    });

    cmd_tx
}

fn make_enumerator(mode: BackendMode) -> Box<dyn HidEnumerator> {
    match mode {
        BackendMode::Hardware => Box::new(HidrawEnumerator::new()),
        BackendMode::Sim(fw) => Box::new(SimulatedEnumerator::new(fw)),
    }
}

fn open_and_emit(
    enumerator: &dyn HidEnumerator,
    path: &str,
    active_dev: &mut Option<Box<dyn HandbrakeDevice>>,
    ui_tx: &async_channel::Sender<UiEvent>,
) {
    let Ok(list) = enumerator.enumerate() else {
        return;
    };
    let Some(info) = list.into_iter().find(|d| d.path == path) else {
        return;
    };
    match DeviceRegistry::open(enumerator, &info) {
        Ok(mut dev) => {
            emit_snapshot(dev.as_mut(), ui_tx);
            *active_dev = Some(dev);
        }
        Err(e) => {
            *active_dev = None;
            let _ = ui_tx.send_blocking(UiEvent::ActiveDevice(None));
            let _ = ui_tx.send_blocking(UiEvent::Toast(format!("Open failed: {e}")));
        }
    }
}

fn emit_snapshot(dev: &mut dyn HandbrakeDevice, ui_tx: &async_channel::Sender<UiEvent>) {
    let info = dev.info().clone();
    let caps = dev.capabilities().clone();
    let report_mode = if caps.report_mode {
        dev.get_report_mode().ok()
    } else {
        None
    };
    let deadzones = if caps.deadzones {
        dev.get_deadzones().ok()
    } else {
        None
    };
    let _ = ui_tx.send_blocking(UiEvent::ActiveDevice(Some(ActiveDeviceSnapshot {
        info,
        capabilities: caps,
        report_mode,
        deadzones,
    })));
}

fn emit_profiles(ui_tx: &async_channel::Sender<UiEvent>) {
    if let Ok(store) = ProfileStore::default_store() {
        if let Ok(list) = store.list() {
            let _ = ui_tx.send_blocking(UiEvent::ProfilesUpdated(list));
        }
    }
}

fn save_profile(dev: &mut dyn HandbrakeDevice, name: &str) -> simrig_core::Result<String> {
    let store = ProfileStore::default_store()?;
    let caps = dev.capabilities().clone();
    let info = dev.info().clone();
    let report_mode = if caps.report_mode {
        Some(dev.get_report_mode()?)
    } else {
        None
    };
    let deadzones = if caps.deadzones {
        Some(dev.get_deadzones()?)
    } else {
        None
    };
    let prof = DeviceProfile {
        name: name.to_string(),
        device_id: info.id,
        report_mode,
        deadzones,
    };
    let path = store.save(&prof)?;
    Ok(format!(
        "Saved profile '{}' ({})",
        prof.name,
        path.display()
    ))
}

fn apply_profile(dev: &mut dyn HandbrakeDevice, name: &str) -> simrig_core::Result<()> {
    let store = ProfileStore::default_store()?;
    let prof = store.load(name)?;
    prof.apply_to(dev)
}
