use clap::{Parser, Subcommand, ValueEnum};
use simrig_core::diagnostics::DetectedDeviceDiag;
use simrig_core::{
    Deadzones, DeviceProfile, DiagnosticsReport, HandbrakeDevice, HidEnumerator, ProfileStore,
    ReportMode, ReportModeConfig, Result, SimrigError,
};
use simrig_devices::DeviceRegistry;
use simrig_hid::{HidrawEnumerator, SimFirmware, SimulatedEnumerator};
use std::io::{self, Write};
use std::thread;
use std::time::Duration;

#[derive(Debug, Parser)]
#[command(
    name = "simrig-ctl",
    version,
    about = "Native Linux sim-racing configuration utility (userspace hidraw)"
)]
struct Cli {
    /// Use a simulated PXN HB-S device instead of physical hardware (v9, v10, v11).
    #[arg(long, global = true, value_name = "FW")]
    simulate: Option<String>,

    /// Select a specific device path when multiple supported devices are attached.
    #[arg(long, global = true)]
    device: Option<String>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// List detected supported devices.
    List,
    /// Query device info, firmware capabilities, and current configuration.
    Info,
    /// Stream live handbrake axis and button state.
    Monitor {
        /// Number of samples to print (omit for continuous until Ctrl+C).
        #[arg(long)]
        samples: Option<usize>,
    },
    /// Set report mode (Linear or Button) and trigger threshold (0..=100%).
    SetMode {
        #[arg(long, value_enum)]
        mode: CliReportMode,
        #[arg(long)]
        threshold: Option<u8>,
    },
    /// Set front and rear deadzones (0..=10% each, requires firmware >= 0x0B).
    SetDeadzone {
        #[arg(long)]
        front: u8,
        #[arg(long)]
        rear: u8,
    },
    /// Manage saved configuration profiles.
    Profile {
        #[command(subcommand)]
        action: ProfileAction,
    },
    /// Run system/HIDRAW diagnostics.
    Diagnostics {
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliReportMode {
    Linear,
    Button,
}

impl From<CliReportMode> for ReportMode {
    fn from(v: CliReportMode) -> Self {
        match v {
            CliReportMode::Linear => Self::Linear,
            CliReportMode::Button => Self::Button,
        }
    }
}

#[derive(Debug, Subcommand)]
enum ProfileAction {
    List,
    Save { name: String },
    Load { name: String },
    Delete { name: String },
}

fn make_enumerator(simulate: Option<&str>) -> Result<Box<dyn HidEnumerator>> {
    if let Some(fw_str) = simulate {
        let fw =
            SimFirmware::from_str_opt(fw_str).ok_or_else(|| SimrigError::InvalidParameter {
                name: "simulate",
                value: fw_str.to_string(),
                expected: "v9, v10, or v11",
            })?;
        Ok(Box::new(SimulatedEnumerator::new(fw)))
    } else {
        Ok(Box::new(HidrawEnumerator::new()))
    }
}

fn open_target(
    enumerator: &dyn HidEnumerator,
    device_path: Option<&str>,
) -> Result<Box<dyn HandbrakeDevice>> {
    let devices = DeviceRegistry::enumerate_supported(enumerator)?;
    if devices.is_empty() {
        return Err(SimrigError::DeviceNotFound(
            "no supported sim-racing devices found (try --simulate v11)".into(),
        ));
    }
    let chosen = if let Some(path) = device_path {
        devices
            .into_iter()
            .find(|d| d.path == path)
            .ok_or_else(|| SimrigError::DeviceNotFound(path.to_string()))?
    } else {
        devices.into_iter().next().expect("non-empty")
    };
    DeviceRegistry::open(enumerator, &chosen)
}

fn main() {
    if let Err(err) = run() {
        eprintln!("error: {err}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    let enumerator = make_enumerator(cli.simulate.as_deref())?;

    match cli.command {
        Commands::List => {
            let devices = DeviceRegistry::enumerate_supported(enumerator.as_ref())?;
            if devices.is_empty() {
                println!("No supported devices found.");
            } else {
                for d in devices {
                    println!(
                        "{}  [{}]  fw=0x{:04X}  path={}  simulated={}",
                        d.name, d.id, d.bcd_device, d.path, d.simulated
                    );
                }
            }
        }
        Commands::Info => {
            let mut dev = open_target(enumerator.as_ref(), cli.device.as_deref())?;
            let info = dev.info().clone();
            let caps = dev.capabilities().clone();
            println!("Device:       {}", info.name);
            println!("VID:PID:      {}", info.id);
            println!(
                "Firmware:     0x{:04X} ({})",
                info.bcd_device, info.bcd_device
            );
            println!("Path:         {}", info.path);
            println!("Simulated:    {}", info.simulated);
            println!("Capabilities:");
            println!("  live_input:        {}", caps.live_input);
            println!("  report_mode:       {}", caps.report_mode);
            println!("  trigger_threshold: {}", caps.trigger_threshold);
            println!("  deadzones:         {}", caps.deadzones);
            println!("  manual_calibration:{}", caps.manual_calibration);

            if caps.report_mode {
                let rm = dev.get_report_mode()?;
                println!("Report Mode:  {} (threshold={}%)", rm.mode, rm.threshold);
            }
            if caps.deadzones {
                let dz = dev.get_deadzones()?;
                println!("Deadzones:    front={}%, rear={}%", dz.front, dz.rear);
            }
        }
        Commands::Monitor { samples } => {
            let mut dev = open_target(enumerator.as_ref(), cli.device.as_deref())?;
            let mut count = 0usize;
            loop {
                if let Some(state) = dev.poll_input(20)? {
                    let filled = ((state.axis_percent / 100.0) * 24.0).round() as usize;
                    let bar = format!("{}{}", "#".repeat(filled), "-".repeat(24 - filled));
                    println!(
                        "[{bar}] {:5.1}% (raw={:5}) btn={}",
                        state.axis_percent,
                        state.axis_raw,
                        if state.button_pressed {
                            "PRESSED"
                        } else {
                            "idle"
                        }
                    );
                    let _ = io::stdout().flush();
                    count += 1;
                    if let Some(max) = samples {
                        if count >= max {
                            break;
                        }
                    }
                }
                thread::sleep(Duration::from_millis(16));
            }
        }
        Commands::SetMode { mode, threshold } => {
            let mut dev = open_target(enumerator.as_ref(), cli.device.as_deref())?;
            let current = dev.get_report_mode()?;
            let cfg = ReportModeConfig {
                mode: mode.into(),
                threshold: threshold.unwrap_or(current.threshold),
            };
            dev.set_report_mode(cfg)?;
            let verify = dev.get_report_mode()?;
            println!(
                "Updated report mode: {} (threshold={}%)",
                verify.mode, verify.threshold
            );
        }
        Commands::SetDeadzone { front, rear } => {
            let mut dev = open_target(enumerator.as_ref(), cli.device.as_deref())?;
            let dz = Deadzones { front, rear };
            dev.set_deadzones(dz)?;
            let verify = dev.get_deadzones()?;
            println!(
                "Updated deadzones: front={}%, rear={}%",
                verify.front, verify.rear
            );
        }
        Commands::Profile { action } => {
            let store = ProfileStore::default_store()?;
            match action {
                ProfileAction::List => {
                    let list = store.list()?;
                    if list.is_empty() {
                        println!("No saved profiles in {}", store.dir().display());
                    } else {
                        for p in list {
                            println!("{} (device={})", p.name, p.device_id);
                        }
                    }
                }
                ProfileAction::Save { name } => {
                    let mut dev = open_target(enumerator.as_ref(), cli.device.as_deref())?;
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
                        name,
                        device_id: info.id,
                        report_mode,
                        deadzones,
                    };
                    let path = store.save(&prof)?;
                    println!("Saved profile '{}' to {}", prof.name, path.display());
                }
                ProfileAction::Load { name } => {
                    let mut dev = open_target(enumerator.as_ref(), cli.device.as_deref())?;
                    let prof = store.load(&name)?;
                    prof.apply_to(dev.as_mut())?;
                    println!("Applied profile '{}' to {}", prof.name, dev.info().name);
                }
                ProfileAction::Delete { name } => {
                    store.delete(&name)?;
                    println!("Deleted profile '{name}'");
                }
            }
        }
        Commands::Diagnostics { json } => {
            let devices = DeviceRegistry::enumerate_supported(enumerator.as_ref())?;
            let mut diags = Vec::new();
            for info in devices {
                let caps = DeviceRegistry::open(enumerator.as_ref(), &info)
                    .ok()
                    .map(|d| d.capabilities().clone());
                diags.push(DetectedDeviceDiag {
                    info,
                    capabilities: caps,
                });
            }
            let report = DiagnosticsReport::collect(diags);
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&report).unwrap_or_default()
                );
            } else {
                print!("{}", report.format_human());
            }
        }
    }

    Ok(())
}
