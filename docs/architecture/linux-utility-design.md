# Standalone Linux Utility & Modular Multi-Vendor Architecture

## 1. Feasibility on Fedora with Secure Boot Enabled

**Verdict: Fully feasible in pure userspace — zero custom kernel modules required.**

| Requirement | Solution | Secure Boot Impact |
| :--- | :--- | :--- |
| **USB/HID Config I/O** | Linux `hidraw` (`/dev/hidraw*`) via `hidapi` (e.g., Rust `hidapi` crate or C/C++ `libhidapi-hidraw`) | **None** (uses in-tree `usbhid` + `hidraw`) |
| **Non-root Permissions** | `udev` rule using `TAG+="uaccess"` (systemd-logind grants active desktop user ACL) | **None** |
| **Firmware Version (`bcdDevice`)** | `HIDIOCGRAWINFO` / sysfs `bcdDevice` attribute | **None** |
| **Gameplay Input** | In-tree `usbhid` + `hid-generic` + `evdev` | **None** |
| **Custom `.ko` / DKMS / MOK** | **Not needed** | **100% Secure Boot compatible out of the box** |

### Recommended `udev` Rule (`/etc/udev/rules.d/70-simracing-hid.rules`)
```udev
# PXN HB-S Handbrake (Normal Mode)
SUBSYSTEM=="hidraw", ATTRS{idVendor}=="11ff", ATTRS{idProduct}=="a701", TAG+="uaccess"
# Future: Logitech RS devices (VID 0x046d, specific RS PIDs to be added)
```

---

## 2. Modular Architecture (PXN HB-S + Future Logitech RS Support)

To support **PXN HB-S** immediately and **Logitech RS** devices (e.g., RS Shifter & Handbrake, RS Wheel/Pedals) later without rewriting UI or transport code, structure the utility into four decoupled layers:

```text
simrig-ctl/
├── transport/          # Pure OS/HID I/O (hidraw / hidapi / sysfs bcdDevice)
│   ├── mod.rs          # HidTransport trait: open, read_timeout, write, info()
│   └── hidraw.rs       # Linux hidraw implementation (Secure Boot safe)
├── core/               # Vendor-agnostic device model & capability traits
│   ├── device.rs       # DeviceDescriptor (vid, pid, bcd_device, serial)
│   ├── capabilities.rs # Traits: HandbrakeMonitor, DeadzoneConfig, ModeConfig,
│   │                   #         CalibrationControl, CurveConfig, FirmwareInfo
│   └── registry.rs     # VID/PID -> Driver factory matching
├── devices/            # Vendor-specific protocol implementations
│   ├── pxn/
│   │   ├── mod.rs
│   │   └── hb_s.rs     # Implements HandbrakeMonitor, DeadzoneConfig, ModeConfig, FirmwareInfo
│   └── logitech/       # Future extension point
│       ├── mod.rs
│       └── rs_handbrake.rs  # Future Logitech RS protocol (HID++ / native reports)
└── frontend/           # Decoupled CLI & GUI (queries capability traits dynamically)
    ├── cli/            # e.g. `simrig-ctl info`, `simrig-ctl deadzone --front 2 --rear 5`
    └── gui/            # GTK4 / Iced / Slint UI rendering only supported capabilities
```

### Key Design Contracts for Multi-Vendor Extensibility
1. **Capability-Based UI/CLI**: The frontend never hardcodes vendor quirks. It queries which capability traits a connected device implements:
   - `PXN HB-S (bcdDevice >= 0x0B)` exposes `HandbrakeMonitor` + `ModeConfig` + `DeadzoneConfig` + `FirmwareInfo`.
   - `PXN HB-S (bcdDevice == 0x0A)` exposes `HandbrakeMonitor` + `ModeConfig` + `FirmwareInfo`.
   - Future **Logitech RS** devices can additionally implement `CalibrationControl` or `CurveConfig` (e.g., HID++ 2.0 or Logitech gaming reports) and the same CLI/GUI will render those controls automatically.
2. **Safe Protocol Framing**: Every device module owns its report IDs, byte layouts, and value bounds validation (e.g., clamping PXN HB-S deadzones to `0..=10` and threshold to `0..=100` before `hid_write`).
3. **Optional Persistence Daemon (Only If Needed)**: If live hardware testing reveals that PXN HB-S resets `0xA1`/`0xA3` settings on unplug, a lightweight `udev`-triggered oneshot CLI invocation (`RUN+="/usr/bin/simrig-ctl apply-profile ..."`) can restore settings automatically on hotplug without a background service.
