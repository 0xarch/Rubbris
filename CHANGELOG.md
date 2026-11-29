# Changelog

## 0.16.0-beta.2（未发布）

- 统一应用、窗口和托盘为 R 手柄图标，提供 rubbris 与 rubbris-symbolic，内嵌开发运行资源并随原生包安装。

- 添加 Arch、Debian、Ubuntu、Fedora 系统开发依赖与锁定 release/debug 构建脚本。
- 提供 cargo release、release-package 和 release-arch/debian/ubuntu/fedora 命令；Actions 复用统一打包入口。
- 添加 GitHub Actions 构建矩阵：Arch rolling、Debian 13、Ubuntu 24.04/26.04/26.10、Fedora 44。
- 添加 Arch PKGBUILD、Debian/Ubuntu debhelper 配方、Fedora RPM spec 及桌面入口。
- CI 保存原生安装包、分发行版二进制、SHA-256 与动态库清单，不执行 GUI。


- 添加入口统一导航 Row，步骤标题与返回路径随页面变化，错误提示覆盖 Wine/脚本表单。
- 统一主要安装操作样式与视图按钮分组，标题字号跟随系统字体。
- Steam/Lutris 导入采用一致的来源分组与操作 Row，安装和兼容工具操作统一嵌入 ActionRow。
- 添加 Ctrl+F 搜索、Ctrl+N 添加快捷键。


- 修复有效安装草稿被误认成已保存记录，必须修改收藏或分类后才能加入游戏库的问题。

- 添加方式选择页分离原生/本地游戏、Wine 安装、脚本安装与平台导入，兼容工具单独配置。
- 本地 EXE/MSI 安装向导支持选择 Wine/Proton/UMU，安装资源与 prefix 存于托管目录。
- 支持 Lutris JSON/YAML 安装脚本子集、官网 results 包装、资源缓存、mkdir/copy、ZIP/tar extract、chmodx、execute 与 Wine 安装任务，明确拒绝未知指令。
- 自主添加的游戏支持创建专用 Rubbris 数据目录，提供 files 与独立 Wine prefix 位置。
- “删除数据和记录”对有效托管目录启用，经确认后通过 gio 移至回收站，成功后移除记录；外部游戏文件不接管。
- 托管目录使用根目录、直接子路径与标识校验，失败保留游戏记录。


- 修复仅游戏任务运行时侧栏进度环不更新的问题；游戏与管理任务并行时使用不定进度动画。
- 支持多个游戏并发运行，每个游戏拥有独立任务 Row、日志、停止、计时和屏保抑制引用。
- 游戏与单通道后台管理操作及配置保存可并行；重复游戏、共享 Wine prefix、全局桌面修改冲突会阻止并发。
- 退出与托盘停止清理所有运行任务，运行期间限制导入、删除及当前游戏配置编辑。


- 右键菜单支持收藏和多选分类面板；游戏设置使用分类下拉多选菜单。
- 侧栏使用分类导航 Row；主菜单提供分类管理，支持空分类、新增、重命名和删除并同步游戏归属。
- 修复右键详情菜单的动作转发，使用直接菜单动作。
- 保存游戏来源；外部导入游戏仅提供删除记录，Rubbris 管理游戏另提供数据删除的禁用占位，数据删除仅对有效托管目录启用。

- 建立 Rubbris 根 Git 仓库，排除 Lutris/Nautilus 参照仓库和构建产物。
- 设置的游戏库页支持从本地 Steam 安装清单导入，支持自动发现、指定根目录和多个 Steam 库。
- Steam 条目按 App ID 去重并保留本地编辑，支持旧版/新版媒体缓存、自定义封面与 Banner，以及本地累计游玩时长。
- 通过 Steam 客户端发送游戏启动请求，Steam 管理实际游戏生命周期；Rubbris 不累计 launcher 时长或停止 Steam 客户端。
- 配置持久化 Steam 目录和 App ID，兼容已有存储。
- 游戏设置提供带确认的游戏库记录移除，不删除游戏文件或卸载平台游戏。
