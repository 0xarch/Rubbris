# 发行版构建

## 环境与支持矩阵

目标架构为 x86_64，发行版矩阵包括 Arch Linux rolling、Debian 13、Ubuntu 24.04/26.04/26.10 和 Fedora 44/45。系统库至少需要 GTK 4.8、libadwaita 1.4 与 SQLite3；构建依赖 C/C++ 工具链、GNU gettext 的 msgfmt 和 glib-compile-resources。CI 使用 Rust 1.97.0，Rust 依赖由 Cargo.lock 锁定。

在目标发行版以 root 显式执行 `bash scripts/build/install-deps.sh` 安装系统开发依赖。Arch 执行完整系统更新以避免部分升级。脚本不自动提权、不安装 Rust；Rust 工具链由 rustup 或发行版提供。

## 构建命令

Cargo 别名位于 `.cargo/config.toml`，调用无外部依赖的 xtask workspace 成员。默认 workspace 成员为 Rubbris，`cargo build --bins` 构建应用和官方插件；`cargo run` 构建并运行主程序。开发测试先执行 `cargo build --offline --locked --bins`，确保同目录的全部官方插件程序可用。

| 命令 | 行为 |
| --- | --- |
| cargo release | 检查系统库并进行锁定依赖的 release 构建 |
| bash scripts/build/build.sh debug | 检查系统库并进行 debug 构建 |
| cargo release-package | 构建并按当前发行版生成原生包与校验文件 |
| cargo release-arch | 在 Arch 构建并打包 |
| cargo release-debian | 在 Debian 构建并打包 |
| cargo release-ubuntu | 在 Ubuntu 构建并打包 |
| cargo release-fedora | 在 Fedora 构建并打包 |

`cargo build-arch`、`cargo build-debian`、`cargo build-ubuntu` 和 `cargo build-fedora` 分别调用对应 release 打包入口。指定发行版必须与 /etc/os-release 匹配，命令不提供跨发行版交叉打包。

二进制通常位于 target/release/rubbris，Cargo 配置或 CARGO_TARGET_DIR 可改变输出位置。依赖已缓存时可使用 `cargo build --offline --locked`。运行需要对应发行版动态库，Wine、Steam、桌面工具和托盘宿主按功能配置。模拟器 7z/bzip2 安装包通过 bsdtar 转换，原生包依赖 Arch 的 libarchive、Debian/Ubuntu 的 libarchive-tools 或 Fedora 的 bsdtar。

## 原生打包与安装暂存

`release.sh` 统一构建、调用 package.sh、收集二进制、SHA256SUMS 与动态库清单。原生配方及工具如下：

| 发行版 | 配方 | 打包工具 |
| --- | --- | --- |
| Arch | packaging/arch/PKGBUILD | makepkg |
| Debian、Ubuntu | packaging/debian/ | dpkg-buildpackage、debhelper |
| Fedora | packaging/fedora/rubbris.spec | rpmbuild |

`bash scripts/build/package.sh` 只负责原生打包。Git checkout 使用 Git 文件清单生成源码包；无 Git 元数据的源码目录使用固定项目目录清单，排除参考仓库、.git、target 和 dist。源码包含 po 翻译目录。原生包输出到 dist/。

Arch 以普通用户打包。CI 在 GITHUB_ACTIONS=true 时创建 builder 并切换用户；本地不自动提权或创建账户。Debian/RPM 使用工具提取动态库依赖，Arch 显式声明依赖。

`install.sh` 要求显式 DESTDIR，PREFIX 默认 /usr。它暂存主程序、全部官方插件的清单和独立程序、桌面入口、彩色与符号图标、zh_CN 的 MO 翻译和许可证。桌面文件位于 packaging/assets，与应用 ID `io.github._0xarch.Rubbris` 一致；图标名为 rubbris。许可证为 GPL-3.0-only，正文安装至 share/licenses/rubbris/LICENSE。

Arch 配方消费包装脚本生成的源码包，源码校验当前使用 SKIP；提交发行仓库需提供可验证的发布源。项目配方不代表符合 AUR、Debian 或 Fedora 官方仓库准入规则。

## GitHub Actions 与产物

`.github/workflows/build.yml` 对 push、pull_request 和手动调度运行容器矩阵，docs 和 Markdown 变更按工作流规则跳过自动构建。容器先安装 Git 和 CA，再安装开发依赖、固定 Rust 工具链，执行 `cargo release-package`。各矩阵任务独立报告结果，同一引用的后续运行可取消前一次运行。

手动调度的 distribution=all 执行完整矩阵，distribution=fedora-45 单独构建 Fedora 45。每个发行版上传原生安装包、rubbris、同目录的全部 rubbris-plugin-*、SHA256SUMS 和 runtime-libraries.txt。在解压后的产物目录执行：

```sh
sha256sum -c SHA256SUMS
```

产物动态链接对应发行版系统库，不声明跨发行版兼容。镜像或上游依赖不可用会导致构建失败，实际构建结果以 Actions 为准。CI 不运行 GUI、不安装真实游戏；桌面功能通过人工验证。
