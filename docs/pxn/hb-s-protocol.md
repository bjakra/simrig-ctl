# PXN HB-S USB/HID Protocol Specification

> **Source Binary**: `extracted/app/Release/PXN SimRacing.exe` (SHA-256: `fdde7d2df7ec09c5f583a62c758058e15e76c5c889ae6c1987dde1e55409d928`) with matching `PXN SimRacing.pdb`  
> **Analysis Method**: Static analysis & Hex-Rays decompilation in IDA Pro (`idat`). No commands were sent to hardware.

---

## 1. USB Device Identification

| Field | Value | Status | Evidence |
| :--- | :--- | :--- | :--- |
| **Vendor ID (VID)** | `0x11FF` (4607) | **Verified** | `handbrakeDeviceList.json` @ `0x47ef26`; `HandbrakeListenThread::_queryHandBrakeVersion` (`0x14039ef10`); `DevicePageWidget::_slotHandbrakeConnectToPc` (`0x1401c0ed0`) |
| **Product ID (PID) — Normal** | `0xA701` (42753) | **Verified** | `handbrakeDeviceList.json` @ `0x47ef26`; `pxn_devices.json` |
| **Product ID (PID) — Update Mode** | `0x1000` (`handbrakeDeviceList.json`) / `0x00A7` (`pxn_devices.json`) | **Verified** | Embedded `:/config/handbrakeDeviceList.json` vs. `PXN_Extended_Support/pxn_devices.json` |
| **Device Name** | `"HB S"` | **Verified** | `handbrakeDeviceList.json` |
| **HID Transport** | `hidapi` (`hid_open(0x11FF, 0xA701, nullptr)`) | **Verified** | `HandbrakeListenThread::setDeviceID` (`0x1403a0060`) |

---

## 2. Device Initialization & Firmware Version Query

When the HB-S is opened in `HandbrakeListenThread::setDeviceID` (`0x1403a0060`):
1. Calls `hid_open(0x11FF, 0xA701, nullptr)` and `hid_set_nonblocking(dev, 1)` (**Verified**).
2. Calls `HandbrakeListenThread::_queryHandBrakeVersion` (`0x14039ef10`) (**Verified**):
   - **No HID command is sent** to read the firmware version.
   - Instead, it enumerates HID interfaces via `SetupDiGetClassDevsW` + `HidD_GetAttributes` and reads `attributes.VersionNumber`, which Windows populates from the USB Device Descriptor's **`bcdDevice`** field (**Verified**).
   - On Linux, the equivalent is `bcdDevice` from sysfs (`/sys/bus/usb/devices/.../bcdDevice`), `libusb`, or `HIDIOCGRAWINFO` (`hidraw_devinfo.version` / `lsusb`).

### Firmware Version Feature Gating
Observed in `HandbrakeSettingWidget::setVersion` (`0x1401e1b40`) and `HandbrakeListenThread::_slotQueryHandBrakeParameter` (`0x14039fac0`):

| `bcdDevice` (`m_version`) | Supported Features | Status |
| :--- | :--- | :--- |
| `< 0x0A` (< 10) | Linear analog axis only; mode switching & deadzone UI hidden | **Verified** |
| `>= 0x0A` (>= 10) | Enables Report Mode (`Linear` / `Button`) and Button Threshold (`0–100%`) | **Verified** |
| `>= 0x0B` (>= 11) | Enables Front Deadzone (`0–10%`) and Rear Deadzone (`0–10%`) | **Verified** |

---

## 3. Input Reports (Device -> Host)

`HandbrakeListenThread::run` (`0x14039fe40`) polls `hid_read(dev, data, 65)` in a loop (with `1 ms` sleep). The first byte `data[0]` is the HID Report ID:

### 3.1 Operational Sensor Report (Report ID `0x01`)

Dispatched via `HandbrakeListenThread::signalHidReadData` -> `HandbrakeSettingWidget::_slotHidData` (`0x1401e0140`):

| Byte Offset | Type | Field | Description | Status |
| :--- | :--- | :--- | :--- | :--- |
| `0` | `uint8` | `report_id` | `0x01` | **Verified** |
| `1` | `uint8` | `buttons` | Bit 0 (`data[1] & 0x01`): Button mode trigger state (`1` = pressed/triggered, `0` = released) | **Verified** |
| `2..3` | `uint16_le` | `axis_raw` | `(uint8)data[2] \| ((uint8)data[3] << 8)` — 16-bit unsigned handbrake value (`0..65535`). UI percentage: `round(axis_raw * 100.0 / 65535.0)` | **Verified** |
| `4..64` | — | *unused/padding* | Not read by `HandbrakeSettingWidget::_slotHidData` | **Verified** |

### 3.2 Configuration Query Response Report (Report ID `0x02`)

Parsed in `HandbrakeListenThread::run` (`0x14039fe40`):

| Byte 0 (`report_id`) | Byte 1 (`cmd_id`) | Byte 2 | Byte 3 | Meaning | Status |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `0x02` | `0xA2` (`-94` i8) | `mode` (`1`=Linear, `2`=Button) | `threshold` (`0..100` %) | Response to Query Report Mode & Threshold | **Verified** |
| `0x02` | `0xA4` (`-92` i8) | `front_deadzone` (`0..10` %) | `rear_deadzone` (`0..10` %) | Response to Query Deadzones | **Verified** |

---

## 4. Configuration Commands (Host -> Device)

Sent via `hid_write(dev, buf, len)` using Report ID `0x02`. There is **no** checksum, CRC, or footer byte (**Verified**).

| Command | Length | Bytes (Hex) | Payload Details | Function | Status |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Set Report Mode & Threshold** | 4 bytes | `02 A1 <mode> <threshold>` | `mode`: `0x01` = Linear (Linkage), `0x02` = Button<br>`threshold`: `0x00..0x64` (`0–100%`) | `HandbrakeListenThread::_slotChangeHandbrakeReportMode` (`0x14039f7d0`) | **Verified** |
| **Query Report Mode & Threshold** | 2 bytes | `02 A2` | Device replies with `[0x02, 0xA2, mode, threshold]` | `HandbrakeListenThread::queryHandbrakeReportMode` (`0x14039fd90`) | **Verified** |
| **Set Deadzones** | 4 bytes | `02 A3 <front> <rear>` | `front`: `0x00..0x0A` (`0–10%`)<br>`rear`: `0x00..0x0A` (`0–10%`) | `HandbrakeListenThread::_slotChangeHandbrakeDeadzoneValue` (`0x14039f790`) | **Verified** |
| **Query Deadzones** | 2 bytes | `02 A4` | Device replies with `[0x02, 0xA4, front, rear]` | `HandbrakeListenThread::queryHandbrakeDeadzoneValue` (`0x14039fce0`) | **Verified** |

> **Note on `hid_write` / `hidraw`**: In `HandbrakeListenThread::_slotChangeHandbrakeReportMode` (`0x14039f7d0`), the 16-bit literal `-24318` (`0xA102` LE -> bytes `02 A1`) is passed directly as the first 2 bytes of `hid_write`, meaning `0x02` is the HID Report ID in byte 0.

---

## 5. Wheel-Base Passthrough Mode (`EHBConnectedToBase`)

When the HB-S is plugged into a PXN wheel base instead of directly into PC USB (`HandbrakeSettingWidget::setConnectMode(EHBConnectedToBase)`):
- `HandbrakeSettingWidget` constructs the exact same 2-byte or 4-byte `[0x02, 0xA1..0xA4, ...]` payload and passes it to `V10ProParser::forwardCommandToPeripheral(&PROTOCOLS_PERIPHERAL_HANDBRAKE, payload)` (`0x1400ba9b0`) (**Verified**).
- `forwardCommandToPeripheral` prepends `[0x01, PROTOCOLS_PERIPHERAL_HANDBRAKE]` and enqueues it on the wheel base's EP2 HID interface (`HidapiInterface::getHidDeviceEP2Instance()`) (**Verified**).

---

## 6. Calibration, Sensitivity & Response Curves

- **Manual Calibration**: **None.** Exhaustive inspection of `PXN SimRacing.pdb` symbols and `Ui_HandbrakeSettingWidget::setupUi` (`0x1401e1f30`) confirms there is no calibration button, wizard, or HID calibration command for the HB-S (**Verified**).
- **Sensitivity / Response Curves**: **None.** Unlike PXN pedals (`VDparser::changePedalCurceSetting`), the HB-S has no response curve or sensitivity multiplier in `PXN SimRacing.exe` (**Verified**).
- **Unknowns Requiring Live Hardware**:
  - Full USB HID Report Descriptor (Usage Page, Usage, Logical Min/Max, Physical Min/Max) returned by the HB-S firmware (**Unknown**).
  - Whether `[0x02, 0xA1, ...]` and `[0x02, 0xA3, ...]` persist in HB-S non-volatile memory (flash/EEPROM) across USB unplug/replug (**Unknown**).
