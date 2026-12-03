Name:           rubbris
Version:        0.18.0
Release:        1%{?dist}
Summary:        GTK4 game library and launcher
License:        GPL-3.0-only
URL:            https://github.com/0xarch/Rubbris
Source0:        rubbris-0.18.0.tar.gz
BuildRequires:  gcc
BuildRequires:  gcc-c++
BuildRequires:  make
BuildRequires:  gettext
BuildRequires:  pkgconfig(gtk4) >= 4.8
BuildRequires:  pkgconfig(libadwaita-1) >= 1.4
BuildRequires:  pkgconfig(sqlite3)
BuildRequires:  pkgconfig(liblzma)
BuildRequires:  pkgconfig(libzstd)
Requires:       glib2
Requires:       bsdtar

%description
Manage native and Wine games with a GTK4 interface and optional platform and console plugins.

%prep
%setup -q -n rubbris-0.18.0

%build
bash scripts/build/build.sh release

%install
DESTDIR=%{buildroot} bash scripts/build/install.sh

%files
%license %{_datadir}/licenses/rubbris/LICENSE
%{_bindir}/rubbris
%{_datadir}/applications/io.github._0xarch.Rubbris.desktop
%{_datadir}/icons/hicolor/scalable/apps/rubbris.svg
%{_datadir}/icons/hicolor/symbolic/apps/rubbris-symbolic.svg
%{_datadir}/locale/zh_CN/LC_MESSAGES/rubbris.mo
%{_datadir}/rubbris/plugins/
