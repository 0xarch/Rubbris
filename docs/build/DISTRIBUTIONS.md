# 发行版构建

支持矩阵为 Arch Linux rolling、Debian 13、Ubuntu 24.04/26.04/26.10、Fedora 44，目标为 x86_64。系统开发库至少需要 GTK 4.8、libadwaita 1.4 与 SQLite3，Rust 使用 1.97.0，依赖由 Cargo.lock 锁定。

## 本地构建

在目标发行版中以 root 显式执行 `bash scripts/build/install-deps.sh` 安装开发依赖。Arch 的安装脚本执行完整系统更新，避免滚动发行版部分升级。脚本不自动提权，也不安装 Rust；使用 rustup 或发行版工具安装 Rust 1.97.0 或更新版本。

普通用户执行 `bash scripts/build/build.sh release`，调试构建使用 `debug`。脚本检查系统库最低版本并执行 `cargo build --locked`，不启动 GUI、不安装应用。输出位于 Cargo 的 target/release/rubbris；设置 CARGO_TARGET_DIR 时使用该目录。运行时需要对应发行版的 GTK4、libadwaita、SQLite3 和解压相关动态库，图形会话、托盘宿主与 Wine/Steam 等工具依功能选择配置。

## GitHub Actions

`.github/workflows/build.yml` 在 push、pull_request 和手动调度时执行容器矩阵构建。最小容器先安装 Git 与 CA 证书，然后调用依赖脚本，通过 rustup 安装固定 Rust 版本并运行 release 构建脚本。每个发行版分别上传 rubbris 二进制、SHA256SUMS 与 ldd 动态库清单；任务失败不阻止其他发行版完成。

产物不是静态通用 Linux 二进制，不是 deb/rpm/Arch 安装包，也不声明跨发行版兼容。CI 不运行 GUI，不安装真实游戏；实际桌面功能由人工验证。发行版镜像标签不可用或上游依赖下载失败会使相应矩阵失败，应以 Actions 运行结果确认实际支持状态。
