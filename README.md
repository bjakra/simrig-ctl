# simrig-ctl

A native, open-source Linux sim-racing configuration utility built with **Rust**, **GTK4**, **libadwaita**, and **hidapi (`hidraw` backend)**.

- **Pure Userspace & Secure Boot Safe**: Communicates directly over `/dev/hidraw*` using `udev` `TAG+="uaccess"` rules. No custom kernel modules, no DKMS, no MOK enrollment, and no root execution required.
- **Wayland Native**: Built with `gtk4-rs` and `libadwaita` (`adw::NavigationSplitView`, `adw::PreferencesPage`, `adw::ToastOverlay`).
- **Modular Multi-Vendor Architecture**: Cleanly separates HID transport, device protocol drivers, CLI, and GUI—ready for **PXN HB-S** today and **Logitech RS** devices in the future.
- **Hardware-Free Development**: Built-in simulated PXN HB-S (`v9`, `v10`, `v11` firmware variants) for testing capability gating, live input, and protocol round-trips without physical hardware.

---

## Supported Hardware

| Device | USB VID:PID | Status | Verified Capabilities |
| :--- | :--- | :--- | :--- |
| **PXN HB-S Handbrake** | `11ff:a701` | **Supported** | Live 16-bit axis & button input; firmware-gated Report Mode (`Linear`/`Button`), Trigger Threshold (`0–100%`, `bcdDevice >= 0x0A`), and Front/Rear Deadzones (`0–10%`, `bcdDevice >= 0x0B`). |
| **Logitech RS Series** | `046d:*` | **Planned** | Modular placeholder in [`crates/simrig-devices/src/logitech/`](crates/simrig-devices/src/logitech/rs.rs). |

> **Safety & Protocol Fidelity**: `simrig-ctl` only implements commands verified via static reverse engineering of the official PXN Windows software ([`docs/pxn/hb-s-protocol.md`](docs/pxn/hb-s-protocol.md)). It does **not** invent undocumented commands or perform unverified firmware flashing.

---

## Architecture

```text
simrig-ctl/
├── crates/
│   ├── simrig-core/     # Vendor-agnostic traits (HandbrakeDevice, HidTransport),
│   │                    # DeviceCapabilities, ProfileStore, DiagnosticsReport
│   ├── simrig-hid/      # Linux hidapi (hidraw) backend, HotplugMonitor,
│   │                    # SimulatedPxnHbsTransport (v9/v10/v11)
│   ├── simrig-devices/  # PXN HB-S protocol driver, DeviceRegistry,
│   │                    # Logitech RS extension placeholder
│   ├── simrig-cli/      # `simrig-ctl` CLI (clap)
│   └── simrig-gui/      # `simrig-ctl-gui` GTK4 + libadwaita app
├── data/
│   ├── udev/70-simrig-ctl.rules
│   ├── io.github.bjakra.SimrigCtl.desktop
│   └── io.github.bjakra.SimrigCtl.metainfo.xml
├── packaging/
│   ├── rpm/simrig-ctl.spec
│   └── flatpak/io.github.bjakra.SimrigCtl.yml
└── docs/                # Reverse-engineering & architecture documentation
```

---

## Fedora Installation & Setup

### 1. Install `udev` Rules (Non-Root Access)
```bash
sudo install -Dm644 data/udev/70-simrig-ctl.rules /etc/udev/rules.d/70-simrig-ctl.rules
sudo udevadm control --reload-rules
sudo udevadm trigger
```
Unplug and replug your device if it was already connected. `TAG+="uaccess"` grants read/write access to your active desktop user session without `sudo` or custom kernel modules.

### 2. Build from Source (Fedora)
```bash
sudo dnf install rust cargo gcc pkgconf-pkg-config gtk4-devel libadwaita-devel hidapi-devel systemd-devel
cargo build --workspace --release
```
Binaries are produced at `target/release/simrig-ctl` (CLI) and `target/release/simrig-ctl-gui` (GUI).

---

## Usage

### GUI
```bash
./target/release/simrig-ctl-gui
```
Use the header bar dropdown to switch between real `Hardware (hidraw)` and `Sim: PXN HB-S v11 / v10 / v9` to test dynamic firmware capability gating.

### CLI
```bash
# List connected (or simulated) devices
simrig-ctl list
simrig-ctl --simulate v11 list

# Inspect device info, firmware capabilities, and current settings
simrig-ctl --simulate v11 info

# Monitor live 16-bit axis & button state
simrig-ctl --simulate v11 monitor --samples 20

# Set output mode and trigger threshold (0-100%)
simrig-ctl --simulate v11 set-mode --mode button --threshold 65

# Set on-device front/rear deadzones (0-10%, firmware >= 0x0B)
simrig-ctl --simulate v11 set-deadzone --front 2 --rear 4

# Save / apply configuration profiles (~/.config/simrig-ctl/profiles/)
simrig-ctl --simulate v11 profile save rally
simrig-ctl --simulate v11 profile load rally

# Run system & hidraw permission diagnostics
simrig-ctl diagnostics
```

---

## License

Licensed under the **GNU General Public License v3.0 or later** ([`LICENSE`](LICENSE)).
