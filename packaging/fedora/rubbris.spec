Name:           rubbris
Version:        0.16.0~beta2
Release:        1%{?dist}
Summary:        GTK4 game library and launcher
# Pending an upstream license declaration; local/CI packaging only.
License:        LicenseRef-Unknown
URL:            https://github.com/0xarch/Rubbris
Source0:        rubbris-0.16.0beta2.tar.gz
BuildRequires:  gcc
BuildRequires:  gcc-c++
BuildRequires:  make
BuildRequires:  pkgconfig(gtk4) >= 4.8
BuildRequires:  pkgconfig(libadwaita-1) >= 1.4
BuildRequires:  pkgconfig(sqlite3)
BuildRequires:  pkgconfig(liblzma)
BuildRequires:  pkgconfig(libzstd)
Requires:       glib2

%description
Manage native, Wine and Steam game entries with a GTK4 interface.

%prep
%setup -q -n rubbris-0.16.0beta2

%build
bash scripts/build/build.sh release

%install
DESTDIR=%{buildroot} bash scripts/build/install.sh

%files
%{_bindir}/rubbris
%{_datadir}/applications/io.github.rubbris.Rubbris.desktop
%{_datadir}/icons/hicolor/scalable/apps/rubbris.svg
%{_datadir}/icons/hicolor/symbolic/apps/rubbris-symbolic.svg
