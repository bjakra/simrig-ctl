Name:           simrig-ctl
Version:        0.1.0
Release:        1%{?dist}
Summary:        Native Linux sim-racing configuration utility (GTK4 / libadwaita / hidraw)

License:        GPL-3.0-or-later
URL:            https://github.com/bjakra/simrig-ctl
Source0:        %{name}-%{version}.tar.gz

BuildRequires:  cargo
BuildRequires:  rust
BuildRequires:  gcc
BuildRequires:  pkgconf-pkg-config
BuildRequires:  gtk4-devel
BuildRequires:  libadwaita-devel
BuildRequires:  hidapi-devel
BuildRequires:  systemd-devel
BuildRequires:  systemd-rpm-macros

Requires:       gtk4
Requires:       libadwaita
Requires:       hidapi

%description
simrig-ctl is a native Linux configuration utility for sim-racing peripherals
built with Rust, GTK4, libadwaita, and hidapi (hidraw backend). It operates
entirely in userspace without custom kernel modules, ensuring compatibility
with Fedora, Wayland, and Secure Boot.

%prep
%autosetup

%build
cargo build --workspace --release --locked

%check
cargo test --workspace --locked

%install
install -Dm755 target/release/simrig-ctl %{buildroot}%{_bindir}/simrig-ctl
install -Dm755 target/release/simrig-ctl-gui %{buildroot}%{_bindir}/simrig-ctl-gui
install -Dm644 data/udev/70-simrig-ctl.rules %{buildroot}%{_udevrulesdir}/70-simrig-ctl.rules
install -Dm644 data/io.github.bjakra.SimrigCtl.desktop %{buildroot}%{_datadir}/applications/io.github.bjakra.SimrigCtl.desktop
install -Dm644 data/io.github.bjakra.SimrigCtl.metainfo.xml %{buildroot}%{_metainfodir}/io.github.bjakra.SimrigCtl.metainfo.xml

%post
%udev_rules_update

%postun
%udev_rules_update

%files
%license LICENSE
%doc README.md docs/
%{_bindir}/simrig-ctl
%{_bindir}/simrig-ctl-gui
%{_udevrulesdir}/70-simrig-ctl.rules
%{_datadir}/applications/io.github.bjakra.SimrigCtl.desktop
%{_metainfodir}/io.github.bjakra.SimrigCtl.metainfo.xml

%changelog
* Sun Dec 27 2026 bjakra <87858321+bjakra@users.noreply.github.com> - 0.1.0-1
- Initial release with PXN HB-S support, CLI, GTK4/libadwaita GUI, and udev rules
