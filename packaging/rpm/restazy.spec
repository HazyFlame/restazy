# Upstream binary packages. scripts/build-rpm.sh injects restazy_version from
# Cargo.toml. Do not hard-code a version here.

# brp-strip and brp-strip-comment-note rewrite packaged ELF files. Leave the
# prebuilt release binaries byte-identical to the tarball binaries.
%global __os_install_post %{nil}

Name:           restazy-cli
Version:        %{restazy_version}
Release:        1
Summary:        Fast, native, local-first API client
License:        Apache-2.0
URL:            https://github.com/crizant/restazy

%description
restazy is a fast, native, local-first API client.

This package provides the restazy command-line interface.

%package        desktop
Summary:        Native desktop client for restazy
Requires:       hicolor-icon-theme
Recommends:     %{name}%{?_isa} = %{version}-%{release}

%description    desktop
restazy Desktop is the native interface for interactive API work.
This package installs independently and includes its own license.
The command-line package is recommended alongside it.

%prep
cp -a "%{restazy_readme}" README.md

%build
:

%install
install -D -p -m 0755 "%{restazy_cli}" "%{buildroot}%{_bindir}/restazy-cli"
install -D -p -m 0755 "%{restazy_desktop}" "%{buildroot}%{_bindir}/restazy"
install -D -p -m 0644 "%{restazy_license}" "%{buildroot}%{_datadir}/licenses/restazy-cli/LICENSE"
install -D -p -m 0644 "%{restazy_license}" \
    "%{buildroot}%{_datadir}/licenses/restazy-desktop/LICENSE"
install -D -p -m 0644 "%{restazy_desktop_file}" \
    "%{buildroot}%{_datadir}/applications/dev.restazy.desktop.desktop"
for size in 16 24 32 48 64 128 256 512; do
    src="%{restazy_icon_root}/${size}x${size}/apps/dev.restazy.desktop.png"
    test -f "${src}"
    install -D -p -m 0644 "${src}" \
        "%{buildroot}%{_datadir}/icons/hicolor/${size}x${size}/apps/dev.restazy.desktop.png"
done

%check
desktop-file-validate %{buildroot}%{_datadir}/applications/dev.restazy.desktop.desktop

%files
%license %{_datadir}/licenses/restazy-cli/LICENSE
%doc README.md
%{_bindir}/restazy-cli

%files desktop
%license %{_datadir}/licenses/restazy-desktop/LICENSE
%{_bindir}/restazy
%{_datadir}/applications/dev.restazy.desktop.desktop
%{_datadir}/icons/hicolor/*/apps/dev.restazy.desktop.png

%changelog
* %{restazy_changelog_date} restazy Contributors - %{restazy_version}-1
- Upstream binary packages for the restazy CLI and desktop app.
