# PXN HB-S Handbrake Reverse Engineering & Linux Support Research

This repository documents the static reverse engineering of the official PXN Windows software (`PXN_SimRacing_PC_Setup_V1.6.12.exe`) with a focus on the **PXN HB-S Handbrake**, evaluating full Linux compatibility and designing a modular, open-source Linux configuration utility (extensible to **Logitech RS** devices).

## Executive Summary

| Question | Finding | Confidence |
| :--- | :--- | :--- |
| **USB VID / PID (Direct PC)** | `0x11FF` / `0xA701` (Normal); `0x1000` or `0x00A7` (Firmware Update) | **Verified** (`handbrakeDeviceList.json`, `pxn_devices.json`, `PXN SimRacing.exe`) |
| **Proprietary Windows Driver?** | **No.** The installer ships no PXN kernel driver; only open-source `vJoy` (`vJoy.sys` / `hidkmdf.sys`) is included for Forza GameInput axis bridging. | **Verified** (Full installer inventory) |
| **HID Transport** | Standard USB HID via `hidapi.dll` (`hid_open`, `hid_read`, `hid_write`). Report ID `0x01` (input), Report ID `0x02` (config). | **Verified** (`HandbrakeListenThread`, `HandbrakeParser`) |
| **Settings Storage** | **On-device.** Report mode (`Linear`/`Button`), button threshold (`0–100%`), and front/rear deadzones (`0–10%`) are written to and read back from the HB-S over HID. | **Verified** (`HandbrakeListenThread` + `HandbrakeSettingWidget`) |
| **Non-Volatile Persistence** | Whether `0xA1`/`0xA3` settings survive a USB power cycle in device flash/EEPROM | **Unknown** (Requires live hardware test) |
| **Manual Calibration / Curves** | **None exposed** in `PXN SimRacing.exe` for HB-S (auto/factory-calibrated). | **Verified** (`Ui_HandbrakeSettingWidget`, `PXN SimRacing.pdb`) |
| **Standard Linux Kernel Support** | Works via in-tree `usbhid` + `hid-generic` + `evdev` + `hidraw` without custom kernel modules. | **Inferred** (Standard HID I/O; exact HID Report Descriptor requires live capture) |
| **Fedora + Secure Boot Utility** | **Fully feasible** in pure userspace (`hidraw` + `udev` `TAG+="uaccess"`), zero kernel modules or MOK signing needed. | **Verified** (Architecture & protocol) |

## Documentation Index

- [PXN HB-S USB/HID Protocol Specification](pxn/hb-s-protocol.md) — Device IDs, initialization/version check, input report format, configuration commands, wheel-base passthrough, and calibration findings.
- [Windows Software & Driver Analysis](pxn/software-and-drivers.md) — Installer unpacking, component inventory, `vJoy` role, on-device vs. host-side storage proof, and Linux kernel driver assessment.
- [Linux Utility & Modular Architecture Design](architecture/linux-utility-design.md) — Fedora + Secure Boot feasibility, `udev` rules, and a vendor-agnostic modular architecture ready for PXN HB-S and future Logitech RS devices.

## Evidence & Verification Standards

Every technical claim in these documents is tagged with its verification status:
- **Verified**: Directly observed in decompiled Hex-Rays pseudocode of `PXN SimRacing.exe` (with `PXN SimRacing.pdb` symbols), extracted JSON/INF files, or PE import tables.
- **Inferred**: Reasoned directly from observed Windows API usage (e.g., `hidapi.dll` + `HidD_GetAttributes`) and Linux kernel HID behavior.
- **Unknown**: Cannot be determined statically without physical hardware connected (e.g., exact USB HID Report Descriptor bytes, flash persistence across power cycles).
