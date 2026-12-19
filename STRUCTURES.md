# Rubbris 架构

Rubbris 使用 Rust、GTK4 和 libadwaita。模块按五层组织，只允许同层及向下依赖。

| 层 | 模块 | 职责 |
| --- | --- | --- |
| T1 | src/main | 初始化语言环境、GTK 应用及入口 |
| T2 | src/gui | 界面、交互、游戏会话和任务结果消费 |
| T3 | src/game、src/service、src/runtime、src/plugin | 游戏启动、安装、平台导入、组件协调 |
| T4 | src/net、src/process、src/storage、src/util、src/plugin_io | 网络、进程、文件与配置存储、参数和路径工具 |
| T5 | src/types、src/context、src/task、src/i18n、src/plugin_api | 公共数据、事件上下文、任务句柄、gettext 接口 |

## 线程与任务

主线程运行 GTK/GLib 事件循环，负责控件操作与事件分发。网络、阻塞 I/O、扫描、解压、启动准备和进程等待在后台执行，通过有界事件通道返回结果；游戏图标与 Banner 由 Gio 工作池读取和缩放，主线程从像素数据创建纹理；缓存限制为 64 项与 32 MiB，虚拟化条目与详情页通过请求身份拒绝过期结果。线程间只传递数据和取消标志。主循环每 50 毫秒分批消费事件，日志缓冲和事件队列限制内存使用。

`task::spawn` 创建独立任务和取消句柄，捕获后台 panic 并发送完成事件。释放句柄会请求取消。管理操作使用单一串行通道，游戏会话由 `gui/running` 独立管理，可与组件下载及配置保存并行；多个安装或导入操作不能同时执行。

每个游戏会话持有任务 Row、日志、计时起点和屏保抑制引用。同一游戏、共享规范 Wine prefix、涉及全局桌面修改的冲突会阻止并发。运行期间限制导入和删除以保持索引稳定，运行游戏的配置禁止编辑。托盘停止取消全部游戏及管理任务。托盘菜单按稳定 game_id 发送启动请求，GTK 主线程查找记录并复用游戏会话启动；运行中的条目不可用，菜单快照变化不依赖列表索引。

退出时禁用界面、取消任务并继续处理清理事件，等待游戏结束后应用有效的待保存表单，保留最终游玩时长，再完成持久化。强制终止应用不保证清理或保存。

## 配置与游戏记录

`types::AppData` 保存游戏列表、默认启动配置、平台路径、组件根目录、分类及界面设置。`game/persistence` 调度加载与保存，`storage/state` 处理 schema、摘要和原子提交。

配置位于 `$XDG_CONFIG_HOME/rubbris/state.json`；XDG_CONFIG_HOME 缺失或不是绝对路径时使用 `$HOME/.config/rubbris/state.json`。文件格式为 schema 2 的当前插件结构，不提供无插件版本和插件开发中间格式迁移，大小上限 32 MiB。损坏、未知版本或读取失败的文件拒绝覆盖。启动读取 Rubbris 配置，平台数据通过导入操作读取。

空闲时每 500 毫秒比较快照，存在修改时后台保存。文件使用私有权限的同目录临时文件，写入并同步后重命名提交，再同步父目录。保存前核对加载摘要，外部修改或删除会阻止覆盖；摘要检查不提供跨进程事务锁。

加载或保存失败显示持续错误并暂停自动保存。退出保存失败会恢复窗口；再次明确退出允许离开。游戏配置的有效编辑经 500 毫秒防抖应用，关闭配置窗口提交有效修改，无效输入保留已有记录。有效安装草稿在必填项齐全后自动创建一条记录。

## 平台导入

### Lutris

设置提供 pga.db、配置目录和 runners 路径，默认基于 `~/.local/share/lutris`。填入默认值只计算路径。显式导入通过只读 SQLite 连接读取已安装条目，按 system.yml、runner 配置、游戏配置依次合并；环境变量逐项覆盖。相对游戏路径基于数据库 directory 解析，命令参数使用 shlex 分词。

重复条目保留本地配置，补全空媒体路径及缺失的 Wine 平台标识和 Lutris runtime 目录，时长取已有值和导入值的较大值。媒体按 slug 查找本地 banners 与图标，只引用已有文件。Lutris 小时时长转换为秒，负数和非有限值拒绝使用。单条配置错误保留为可检查条目。

### Steam

`service::import_games` 经插件路由调用官方 Steam 插件，具体解析位于 `plugins/steam/library.rs`。用户可指定根目录，空路径使用常见原生、Flatpak、Snap 候选位置。导入读取 libraryfolders.vdf 和 appmanifest 文件，规范库路径及 App ID 去重。App ID 必须与文件名一致、安装完成位有效、安装目录存在且 installdir 为单个普通路径分量。

元数据解析支持嵌套、注释和引号转义，单文件上限 32 MiB、一百万 token、32 层嵌套；库发现配置限制 2 MiB、十万 token，库数量最多 512，每库枚举最多两万项。损坏条目记录日志并跳过。

媒体优先使用 userdata 自定义文件，再查询 appcache/librarycache，支持平铺、按 App ID 分目录及 hash 文件名。时长从最近更新的有效数字账号 localconfig.vdf 读取，分钟转换为秒，不叠加不同账号。重复导入保留本地配置及自选媒体，补全空路径，时长取较大值。导入不查询网络应用类型，清单可能包含运行时或工具。

Steam 条目按 App ID 标识，使用 `steam -applaunch <appid>` 提交启动请求，Proton 和 prefix 由 Steam 管理。任务成功表示请求已发送；Rubbris 不等待客户端退出、不停止 Steam 游戏，也不按请求进程生命周期累计时长。系统 PATH 需提供 steam 启动入口。

## 启动与进程生命周期

原生和 Wine 启动参数由 Rust 构造，命令不隐式经过 shell。默认工作目录为可执行文件目录。核心运行器为 linux 和 wine；Steam 与模拟器使用 provider 字段通过插件调度。缺失插件保留配置并报告错误。

每次启动创建独立进程组，直接进程退出后继续监控组内成员。Wine 任务通过独立环境标记识别脱离进程组的游戏和容器进程，使用 Linux pidfd 定向发送停止信号。取消、killswitch 消失或剩余进程全部被排除监控时，对进程组发送 SIGTERM，最多等待两秒后对存活成员发送 SIGKILL。扫描 `/proc` 忽略僵尸进程。前置、后置和辅助命令也清理自身进程组，即使直接子进程已回收。

进程包含名单优先于排除名单。等待式前置命令失败会阻止启动，非等待式前置命令随游戏清理；非取消结束执行后置命令。缺少会话标记的组外进程、既有 wineserver 和外部服务不属于清理范围。停止任务不执行全局 `wineserver -k`。

`ExecutionOptions` 保存命令前缀、终端、CPU、语言、音频、输入、库路径、脚本及桌面选项。包装顺序从内到外为 Sniper、显示工具、命令前缀、CPU 和终端。CPU 从可用 cpuset 选择核心并调用 taskset，终端须具有直接子进程语义。Sniper 接受显式路径，留空时搜索 UMU、Steam 和 PATH，自动发现失败则使用常规运行时。容器内使用固定脚本补充库路径，游戏参数独立传递。支持 Mesa/NVIDIA GPU 环境、PulseAudio 延迟、SDL 映射、LD_PRELOAD、系统库优先、屏保抑制和 AntiMicroX profile。

X11 桌面操作读取并尝试恢复显示、键盘和 KWin 合成器状态，命令超时五秒。Wayland 拒绝这些全局 X11 操作，可使用 Gamescope。复杂布局、非 KWin 合成器、自动 GPU 枚举和后台服务式终端存在兼容边界。

## Wine、UMU 与兼容工具

标准 Wine 支持系统命令、WineHQ、显式路径、Wine-GE 和 Lutris runner。后台扫描 PATH、Steam 库和 compatibilitytools.d、Lutris runners 与 Rubbris 组件目录，按类型和规范路径去重。版本解析优先匹配原名，再尝试架构后缀和 Wine-GE 别名。导入时读取 Lutris 配置中的运行器、运行时和 UMU 目录。已有库中的未解析版本在后台加载时匹配。

Proton、GE-Proton 和通过 files/bin 或 dist/bin 指定的 Proton 内部 Wine 由 umu-run 执行。Lutris 未指定 Wine 版本或选择 ge-proton 时由 UMU 管理 GE-Proton。固定版本须匹配本地安装，缺失时可通过组件管理器获取。PROTON_VERB 支持 waitforexitandrun、run、runinprefix。显式环境变量优先于自动生成的 UMU 参数。GAMEID 可来自 UMU_ID、游戏设置或已安装的 umu-games 数据库，缺省为 umu-default。平台与应用标识来自 Lutris 的 service 和 service_id。重定向 HOME 或数据目录时通过 UMU_FOLDERS_PATH 复用运行时。任务行显示 UMU 的下载、解压和更新进度。

prefix 取自游戏配置、WINEPREFIX 或游戏路径附近已有的 Wine 目录，无法确定时要求填写。架构支持 auto、win32 和 win64，与 system.reg 冲突时拒绝启动。UMU 拒绝 win32，普通 Wine prefix 需显式允许转换。后台在准备阶段锁定目录，检查新 prefix 的所有权、权限和符号链接能力，通过 wineboot 或 UMU createprefix 初始化。准备工作不计入游戏时长。

游戏路径兼容反斜杠和唯一的大小写匹配。MSI 使用 msiexec /i，BAT 和 CMD 使用 cmd /C，LNK 使用 start /unix。可配置客户端预启动。工具菜单提供 winecfg、regedit、wineconsole、control、taskmgr、Winetricks 和 Wine 终端。运行同一游戏的工具跳过重复准备，UMU 使用 runinprefix。不同游戏共用 prefix 时互斥。

启动环境支持调试等级、esync/fsync、FSR、大地址感知、DLL overrides、Wayland、Proton HDR、BattlEye 和 EAC 运行时。根据系统能力和已安装组件选择图形配置。注册表设置覆盖图形与音频驱动、虚拟桌面、DPI、鼠标捕获和崩溃对话框。用户目录链接保留已有非空目录和独立存档。

`game/prefix` 在启动准备时从已安装目录部署 DXVK、VKD3D、DXVK-NVAPI、D3D Extras 和 dgVoodoo2。Wine 内置 DLL 备份在 .rubbris-dlls，关闭组件时恢复由 Rubbris 管理的链接，保留无法识别的本地 DLL。Proton 自行管理核心图形 DLL。清理 Proton 失效链接仅处理 tracked_files 记录中指向已移除构建的链接，并保留备份。

## 显示与性能

`game/enhancements` 将 `LaunchTools` 转换为命令和子进程环境。MangoHud 使用 mangohud 包装并设置相应环境，GameMode 使用 gamemoderun。Gamescope 支持游戏/输出分辨率、窗口模式、帧率、FSR、HDR、鼠标捕获和附加参数。

Gamescope 与 MangoHud 同用时采用 mangoapp，不叠加普通 MangoHud 包装；启动合成器时禁用普通 MangoHud 注入。工具必须由系统或自定义路径提供，缺失时报告错误。环境修改只作用于子进程，实际效果取决于工具、驱动及桌面。

## 组件下载与安装

`runtime` 协调官方版本目录查询、下载、解压和提交。支持 Lutris Wine 目录、Wine-GE、GE-Proton、UMU Launcher、DXVK、VKD3D-Proton，以及 Lutris 共享库、图形组件、反作弊运行时、Winetricks 和 umu-games。版本目录需显式获取。GitHub 源从最近 30 条发布记录筛选稳定版，并按所选游戏的固定 GE-Proton 标签补查版本。

`net` 使用 reqwest、Tokio 和系统信任根。连接超时 15 秒，读超时 30 秒，最多八次重定向；仅回环测试允许 HTTP。目录上限 8 MiB、下载上限 8 GiB，失败最多尝试三次，每次重新下载。取消逐步检查。

下载增量计算 SHA-256，有上游摘要时验证。缺少 GitHub 摘要的 GE-Proton 包使用上游 .sha512sum 校验。其他无摘要资源标记来源并记录本地摘要。归档支持 tar、tar.gz、tar.xz、tar.zst 和 ZIP，路径最多 64 层、条目最多二十万、展开最多 32 GiB。拒绝越界、特殊文件及不支持的链接；普通文件先展开，链接随后建立。

安装目录为 `<root>/<kind>/<name>/<version>`。临时目录位于同一文件系统，通过不覆盖目标的原子重命名提交。匹配的已安装版本跳过下载，其他已有目录拒绝覆盖。`.rubbris-install.json` 记录来源、版本和摘要，失败或取消清理临时文件。

安装结果关联开始操作时的目标游戏并更新相应默认配置。组件下载不运行包内脚本、不部署 prefix DLL。共享库运行时通过 LD_LIBRARY_PATH 注入子进程，主程序环境保持独立。

## 托管游戏与安装脚本

手动条目的 source=rubbris 与可删除的数据归属分开记录。`storage/managed` 在 `$XDG_DATA_HOME/rubbris/games`（缺省 `~/.local/share/rubbris/games`）创建 `game-<timestamp>-<pid>`，包含 files 和 `.rubbris-managed` 标识；managed_directory 记录专用目录，空工作目录和 prefix 可据此填入。

删除记录保留文件。删除数据和记录需确认，后台验证非符号链接、托管根直接子目录、game- 名称及标识内容，再调用 gio trash。成功后才删除记录，失败保留记录；外部游戏、prefix 和媒体不接管。无有效记录的安装目录保留供用户处理。

添加向导区分本地配置、Wine 安装、脚本安装和平台导入。EXE/MSI 安装器复制到托管目录，使用选定 Wine/Proton/UMU 执行。结束、失败或取消均返回配置草稿并保留数据；安装器不自动成为游戏启动目标，用户需核对实际程序。

`game/script` 使用 serde_yaml 解析 Lutris JSON/YAML、script 包装和官网 results，要求单一安装版本，文件最多 8 MiB、步骤最多一千。支持 files 资源、URL/本地缓存、可选摘要、资源 ID、GAMEDIR/CACHE 变量及 game 配置。

指令包括 mkdir、单文件 copy、extract、chmodx、execute、Wine 的 create_prefix、wineexec、winecfg 和 winetricks。Wine 任务复用游戏的运行器解析、环境和 prefix 准备流程。extract 使用暂存区，可展开单一顶层目录，目标存在时拒绝覆盖；移动前验证链接在最终位置仍受托管边界约束，复制追加文件名后重新校验目标。execute 不隐式使用 shell，支持参数、环境、工作目录及成功码 0。未知指令在创建目录和下载前拒绝。

Scoped 表示资源、脚本、文件与 prefix 由 Rubbris 管理；外部安装进程拥有普通用户权限，不构成系统沙箱。nested extract、终端 execute、非零成功码、交互资源提示和完整 Lutris 指令集不在支持范围内。

## 游戏库、媒体与分类

`gui/library` 使用 GIO ListStore、FilterListModel、SingleSelection 和 GridView/ListView，两个布局共享选择及筛选。名称、运行方式、多关键词、平台、收藏与自定义分类组合过滤。收藏和分类随游戏保存，独立分类注册表保留空分类，名称修剪、按小写去重并排序。

分类重命名或删除同步游戏归属，删除分类不删除游戏。右键菜单的局部动作组挂在稳定视图上，菜单操作延迟至空闲回调，避免条目回收造成动作失效。

图标、Banner、逐游戏全图标卡片模式和累计时长保存在 GameSettings。导入媒体引用本地文件，不自动下载。双击默认打开详情，可设置为启动；右键保留详情入口。运行时长按 ProcessStarted/ProcessStopped 计入游戏，不包含安装、扫描和前后置脚本。进程崩溃或强制退出可能丢失未提交区间。

界面组件、交互与图标语义见 [界面设计约定](docs/design/HIG.md)。

## 托盘与窗口生命周期

`gui/tray` 使用 ksni，在独立线程提供 StatusNotifierItem 与 D-Bus 菜单；`AppContext` 将操作送回 GTK 主循环。标题为 Rubbris，图标提供同源 ARGB 回退，tooltip 仅为 Rubbris，菜单直接列出游戏，并支持显示窗口、停止任务及退出。

设置加载完成后按开关创建托盘，禁用时关闭实例，启用时注册。托盘可用且关闭隐藏开关开启时，关闭窗口隐藏主辅窗口；其他情况进入退出清理。宿主离线时恢复隐藏窗口，连接失败按三秒间隔重试。Wayland 激活令牌交给合成器处理。

辅助窗口通过 WindowShell 绑定同一 GtkApplication；应用 ID 为 `io.github._0xarch.Rubbris`。重复激活呈现已有主窗口。

## 国际化、资源与构建

`i18n` 在 GTK 和工作线程创建前初始化系统 GNU gettext、rubbris domain 和 UTF-8。英文 msgid 是默认及缺失译文回退，中文目录为 zh_CN；tr! 负责显示翻译，mark! 标记延迟翻译的静态标签，命名参数只替换一次。协议键、命令和用户内容保持原值。目录经 msgfmt 校验、内嵌，安装时生成标准 locale 文件。维护流程见 [国际化](docs/design/I18N.md)。

build.rs 通过 glib-compile-resources 内嵌应用 SVG，GUI 注册 IconTheme 资源路径。彩色与符号图标位于 packaging/assets，托盘回退为同源 32×32 ARGB；调整 SVG 后用 resvg 渲染并按 A,R,G,B 更新备用数据。

发行版脚本、原生包与 GitHub Actions 共用 Cargo/xtask 入口，支持矩阵与操作见 [发行版构建](docs/build/DISTRIBUTIONS.md)。Rust 基本流程不桥接 Lutris Python；可选 UMU 工具及用户外部程序可有自身运行时依赖。

## 插件扩展

[插件系统](docs/architecture/PLUGINS.md) 定义独立进程、版本化 JSON-RPC、声明式 GUI 与游戏提供者。核心保留原生/Wine，Steam 与模拟器按官方插件注册类型；Nintendo、Sony、Sega、Xbox、Atari 及经典硬件分组与通用 RetroArch/Mednafen/MAME 提供配置和启动计划。覆盖范围见 [游戏机插件](docs/architecture/CONSOLES.md)。T3 plugin 负责发现、注册和路由，T4 plugin_io 负责管道与控制进程，T5 plugin_api 保存协议数据。

插件依赖以 SemVer 与服务声明解析，必需依赖按拓扑顺序加载，可选依赖按类型 requires 控制注册；跨插件调用由宿主检查和转发。

插件资源声明来源、适用类型和入口候选，由宿主后台下载、校验、解包和原子安装；托管版本选择与删除使用安装记录。共享配置按模拟器 settings_key 保存，默认读取全局设置与选中安装；单游戏显式开启 override_shared/override_launch 才采用相应高级覆盖；RetroArch 服务调用复用同一解析。插件设置按命名空间保存，游戏持有稳定 game_id 与 provider 私有数据。缺失或禁用插件保留游戏记录并通过卡片遮罩/详情标注不可用原因，启动与托盘入口禁用；默认仅启用 Steam，显式状态优先。导入按提供者与外部 ID 去重。GUI 从清单生成导入表单、设置分组、类型字段和详情动作；插件偏好字段按机型展开时创建，官方插件身份缓存，类型查询只读取所需类型。插件拥有用户级本机访问，独立进程不构成系统沙箱。

## 验证与功能边界

终端验证使用临时样本，覆盖导入、存储、命令环境、回环下载、归档边界、取消和进程组清理。翻译检查覆盖目录格式、占位符及语言回退。GUI、托盘显示、主题缩放、真实游戏和桌面工具效果由人工验证，编译或模拟命令通过不代表实际桌面兼容。

平台范围为本地 Lutris 和 Steam 导入，不包括 Lutris 账号、Discord 及其他游戏平台。游戏迁移、完整安装器语义和云存档不属于已实现能力。
