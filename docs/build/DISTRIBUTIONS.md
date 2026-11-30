# 发行版构建

支持矩阵为 Arch Linux rolling、Debian 13、Ubuntu 24.04/26.04/26.10、Fedora 44/45，目标为 x86_64。系统开发库至少需要 GTK 4.8、libadwaita 1.4 与 SQLite3，构建需要 GNU gettext 的 msgfmt，Rust 使用 1.97.0，依赖由 Cargo.lock 锁定。

## 本地构建

在目标发行版中以 root 显式执行 `bash scripts/build/install-deps.sh` 安装开发依赖。Arch 的安装脚本执行完整系统更新，避免滚动发行版部分升级。脚本不自动提权，也不安装 Rust；使用 rustup 或发行版工具安装 Rust 1.97.0 或更新版本。

普通用户执行 `cargo release` 构建 release，调试构建执行 `bash scripts/build/build.sh debug`。脚本检查系统库最低版本并执行 `cargo build --locked`，不启动 GUI、不安装应用。输出位于 Cargo 的 target/release/rubbris；设置 CARGO_TARGET_DIR 时使用该目录。运行时需要对应发行版的 GTK4、libadwaita、SQLite3 和解压相关动态库，图形会话、托盘宿主与 Wine/Steam 等工具依功能选择配置。

## GitHub Actions

`.github/workflows/build.yml` 在 push、pull_request 和手动调度时执行容器矩阵构建。最小容器先安装 Git 与 CA 证书，然后调用依赖脚本，通过 rustup 安装固定 Rust 版本并运行 release 构建脚本。每个发行版分别上传原生安装包、rubbris 二进制、SHA256SUMS 与 ldd 动态库清单；任务失败不阻止其他发行版完成。手动调度的 distribution 选项可选择 all 执行完整矩阵，或选择 fedora-45 单独构建 Fedora 45。

## 原生安装包

发行版配方分别在 `packaging/arch/PKGBUILD`、`packaging/debian/` 和 `packaging/fedora/rubbris.spec`。桌面文件与图标位于 `packaging/assets/`，`scripts/build/install.sh` 安装到显式指定的 DESTDIR 暂存目录，不直接写入主机 /usr。

依赖安装后，执行 `cargo release-package` 自动选择当前发行版，或使用 `cargo release-arch`、`cargo release-debian`、`cargo release-ubuntu`、`cargo release-fedora`；指定发行版必须与当前系统匹配，不提供跨发行版交叉打包。命令调用 `scripts/build/release.sh` 统一编译、打包并整理校验和及动态库清单。Git checkout 使用 Git 文件清单生成打包源码，发布源码归档使用固定项目目录清单，排除 .git、target、dist 和参考仓库。底层 `bash scripts/build/package.sh` 仅负责打包，按照 /etc/os-release 调用 makepkg、dpkg-buildpackage 或 rpmbuild，产物位于 dist/。Arch 必须使用普通用户，CI 单独创建 builder 用户；Debian/Ubuntu 需要 debhelper 与 dpkg-dev，Fedora 需要 rpm-build，依赖脚本包含这些工具。Rust 由外部 toolchain 提供，脚本不使用发行版可能较旧的 Rust。Arch PKGBUILD 消费包装脚本现场生成的源码包；不是可独立提交 AUR 的发布配方，源码校验和由正式发布流程补全。

安装包包含 /usr/bin/rubbris、桌面入口、可缩放图标、/usr/share/locale 下的 zh_CN 翻译目录及 /usr/share/licenses/rubbris/LICENSE。项目与配方使用 GPL-3.0-only 许可证。Debian/RPM 使用构建工具提取动态库依赖，Arch 显式声明 GTK/libadwaita、SQLite、XZ/Zstd 和 GLib 依赖。这些配方不代表已符合 AUR、Debian 或 Fedora 官方仓库准入规则。

产物不是静态通用 Linux 二进制，不声明跨发行版兼容。CI 不运行 GUI，不安装真实游戏；实际桌面功能由人工验证。发行版镜像标签不可用或上游依赖下载失败会使相应矩阵失败，应以 Actions 运行结果确认实际支持状态。

在产物目录内运行 `sha256sum -c SHA256SUMS` 校验安装包、二进制和动态库清单。

Cargo 别名位于 .cargo/config.toml，`cargo build-arch`、`build-debian`、`build-ubuntu` 和 `build-fedora` 是对应 release 打包命令的兼容入口；转调无外部依赖的 xtask workspace 成员，无需安装 cargo-release 等插件。默认 workspace 成员只有 Rubbris，普通 cargo build/run 行为保持应用构建语义。CI 调用 cargo release-package，Arch 的 CI root 用户切换仅在 GITHUB_ACTIONS=true 时启用，本地主机不自动提权或创建用户。
