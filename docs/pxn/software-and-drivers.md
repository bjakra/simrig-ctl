# PXN Windows Software, Driver & Linux Kernel Compatibility Analysis

## 1. Installer & Application Inventory

Target: `PXN_SimRacing_PC_Setup_V1.6.12.exe` (466,910,134 bytes, 32-bit NSIS installer with 64-bit `zlib` datablock entries).

Extracted layout (`extracted/app/Release/`):
- **`PXN SimRacing.exe`** (262 MB, x64 Qt5 + QCefView, accompanied by 60 MB `PXN SimRacing.pdb`): Main configuration and telemetry suite. Performs all direct HID communication with the HB-S via **`hidapi.dll`**.
- **`hidapi.dll`** (159 KB): Standard open-source `hidapi` library wrapping Windows `HID.DLL` / `SETUPAPI.dll`.
- **`PXN_Extended_Support/`**:
  - `PXN_Extended_Support.exe` & `PXN_Configurator.exe`: DirectInput (`DINPUT8.dll`) -> `vJoy` virtual joystick bridge for Forza Horizon / Forza Motorsport GameInput compatibility (`bridge_config.json`). Does **not** implement the HB-S HID configuration protocol.
  - `pxn_devices.json`: Master USB VID/PID catalog.
  - `vjoy_install/`: Standard open-source **vJoy** driver (`vJoy.sys`, `hidkmdf.sys`, `vjoy.inf`, `vJoy.cat`, VID `0x1234` / PID `0xBEAD`).

---

## 2. Windows Driver Architecture

- **Proprietary PXN Kernel Drivers**: **None** (**Verified**). No `.sys` or `.inf` files belonging to PXN exist anywhere in `PXN_SimRacing_PC_Setup_V1.6.12.exe`.
- **HB-S Windows Binding**: Uses Windows inbox `hidusb.sys` (standard USB HID class driver). `PXN SimRacing.exe` accesses the device purely from user mode via `hidapi.dll` and `SetupDiGetClassDevsW` / `HidD_GetAttributes` (**Verified**).

---

## 3. Device-Side vs. Host-Side Storage

| Setting | Where Handled | Evidence | Status |
| :--- | :--- | :--- | :--- |
| **Front & Rear Deadzones (`0–10%`)** | **On-device** | Written via `[0x02, 0xA3, front, rear]`; queried back from hardware via `[0x02, 0xA4]`. `_slotHidData` displays raw `data[2..3]` without software deadzone math. | **Verified** |
| **Report Mode (`Linear` vs `Button`)** | **On-device** | Written via `[0x02, 0xA1, mode, threshold]`; queried back via `[0x02, 0xA2]`. Device itself sets `data[1] & 1` in Report `0x01`. | **Verified** |
| **Button Threshold (`0–100%`)** | **On-device** | Written via `[0x02, 0xA1, mode, threshold]`; queried back via `[0x02, 0xA2]`. | **Verified** |
| **Firmware Version (`bcdDevice`)** | **On-device** | Read from USB descriptor `HidD_GetAttributes` (`VersionNumber`). | **Verified** |
| **Calibration / Curves** | **N/A (Firmware-internal / Not exposed)** | No calibration or curve UI/protocol exists for HB-S in `PXN SimRacing.exe`. | **Verified** |
| **Flash/EEPROM Persistence across Power Loss** | **Hardware-dependent** | Requires physical HB-S unplug/replug test to confirm whether `0xA1`/`0xA3` survive power loss. | **Unknown** |

---

## 4. Standard Linux Kernel Driver Compatibility

Because the PXN HB-S uses standard USB HID on Windows (`hidusb.sys` + `hidapi.dll`) with no custom kernel driver:

1. **Input / Gameplay (`usbhid` + `hid-generic` + `evdev`)**:
   - **Inferred**: When plugged into Linux, `usbhid` binds to the HID interface and `hid-generic` exposes Report ID `0x01` (16-bit axis + 1 button) as a standard `/dev/input/event*` (and `/dev/input/js*` via `joydev`) device. Games (Steam/Proton, native Linux sims) should see the handbrake axis and button out of the box.
   - **Caveat (Unknown)**: If the HB-S HID Report Descriptor declares a non-standard Usage Page (e.g., `0xFF00` vendor-defined) or marks the axis with unusual min/max flags, `hid-generic` might not map it cleanly to `ABS_Z`/`BTN_TRIGGER` without a HID descriptor check (`lsusb -vvv` / `/sys/kernel/debug/hid/*/rdesc`). Even if so, a small upstream `hid-pxn` quirk or userspace `uhid` fallback would only be needed if `hid-generic` fails to map the axis.
2. **Configuration (`hidraw`)**:
   - **Verified/Inferred**: `usbhid` automatically creates `/dev/hidrawX` alongside `evdev` for every HID interface. Writing `[0x02, 0xA1..0xA4, ...]` and reading `[0x02, 0xA2/0xA4, ...]` over `/dev/hidrawX` works concurrently with `evdev` without detaching `usbhid`.
