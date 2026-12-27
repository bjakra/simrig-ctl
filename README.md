# simrig-ctl

A native, open-source Linux sim-racing configuration utility built with **Rust**, **GTK4**, **libadwaita**, and **hidapi (`hidraw`)**.

- Pure userspace (`hidraw` + `udev` `TAG+="uaccess"`): works on **Fedora**, **Wayland**, and **Secure Boot** without custom kernel modules or root privileges.
- Modular architecture separating HID transport, vendor/device protocols, CLI, and GTK4/libadwaita UI.
- Initial hardware support: **PXN HB-S Handbrake** (`11ff:a701`), with extension points for future **Logitech RS** and other sim-racing peripherals.

See [`docs/README.md`](docs/README.md) for the reverse-engineering documentation.
