# Rubbris 架构

Rubbris 使用 Rust 和 gtk4-rs。模块按五层划分，只允许同层及向下依赖。

| 层 | 模块 | 职责 |
| --- | --- | --- |
| T1 | src/main | 初始化 GTK 应用，组装入口 |
| T2 | src/gui | 展示界面，触发操作，消费任务结果 |
| T3 | src/game、src/service、src/runtime | 游戏启动协调、平台边界、组件目录与安装协调 |
| T4 | src/net、src/process、src/storage、src/util | HTTPS 下载、进程组、SQLite/YAML 读取、归档与安装存储、路径及参数工具 |
| T5 | src/types、src/context、src/task、src/i18n | 公共数据、任务上下文、后台任务执行和 gettext 文本接口 |

## 国际化

`src/i18n` 封装系统 GNU gettext，启动入口在创建 GTK 应用及工作线程前初始化进程 locale、rubbris domain 与 UTF-8 编码。各层通过 `tr!` 翻译显示消息，命令、配置标识、文件名、游戏数据与协议键保持原值。动态消息使用命名占位符，先翻译整句再一次性替换参数，允许译文调整语序并避免参数内容被重复解释。

`po/rubbris.pot` 保存英文消息模板，`po/zh_CN.po` 保存简体中文译文。消息标识使用英文原文，C/POSIX locale、缺失目录与未翻译消息直接回退到英文。静态表格通过 mark! 标记消息并在展示点翻译。构建脚本调用 msgfmt 校验并生成 MO，程序内嵌目录以支持开发运行；安装脚本同时生成标准 share/locale 目录。后台任务只生成文本，不依赖 GTK。语言跟随 LC_ALL、LC_MESSAGES、LANG 与 GNU gettext 的 LANGUAGE 规则；运行期间不修改全局 locale。

## 线程与任务

GTK/GLib 主循环和控件操作运行在主线程。后台线程执行库读取、组件目录查询、下载、解压、启动准备、显示与性能命令组装、进程等待及日志读取，通过有界通道发送事件。GUI 每 50 毫秒分批消费事件，日志队列和显示文本设有容量限制，队列满时丢弃日志。跨线程上下文只携带数据、事件发送端和取消标志。

任务句柄发出协作式取消请求；释放句柄也请求取消。每次允许一个操作。明确退出时保持主循环运行至活动任务完成清理。强制终止应用不保证完成清理。

## 游戏库读取（0.1.1）

用户显式输入 Lutris pga.db、配置目录和可选 runners 目录。应用只读打开 SQLite，读取已安装游戏；配置按 system.yml、runners/<runner>.yml、games/<configpath>.yml 合并。system.env 逐变量覆盖，其余选项按配置层覆盖。单条配置错误保留为列表条目，其他条目继续读取。

选择条目展示游戏信息；游戏配置对话框载入可编辑启动参数。文件路径支持 ~/，相对游戏路径基于数据库 directory 解析。导入数据合并到 Rubbris 独立游戏库，Lutris 数据只读。相同名称、runner 和可执行路径的条目保留 Rubbris 本地配置，其他条目追加。数据库和配置目录由用户自行选择，包含独立目录或 Flatpak 路径的情况无需自动扫描。lutris.conf 中的目录设置不自动解析。

SQLite 通过系统 libsqlite3 的最小只读 FFI 封装访问，连接和语句由 RAII 释放。YAML 使用 serde_yaml 解析；参数使用 shlex 分词，不执行 shell 展开。

## 启动（0.2.0）

原生程序通过显式 executable、arguments、working_directory 和环境变量启动，不经过 shell。默认工作目录为可执行文件目录；Lutris 原生游戏显式继承数据库 directory。

Wine 启动由 Rust 构造命令。支持系统 Wine、显式 Wine 程序和 Lutris runners/wine/<version>/bin/wine。未指定版本时要求手工选择，不隐式切换。Wine prefix 必须显式填写，Wine 可以初始化缺失的 prefix。支持 auto、win32、win64；显式架构与既有 system.reg 不符时拒绝启动。配置加载支持 esync、fsync、FSR 环境开关和 DLL overrides。用户可以在表单编辑最终环境。

原生与 Wine/UMU 启动命令由 Rust 构造。Wine 使用 prefix 已有组件；下载 DXVK/VKD3D 与向 prefix 部署 DLL 属于独立操作，组件管理仅完成下载及版本目录安装，不修改 prefix DLL 或注册表。Proton 通过显式 UMU 模式调用；安装脚本解释不在启动入口中执行，前后置命令与命令包装由启动选项控制。未应用的 system 选项及 Wine 组件限制显示在配置提示中。复杂 Lutris 游戏不保证兼容。

每次启动建立独立进程组，主进程退出后继续等待组内存活进程。停止先发送 SIGTERM，两秒后对剩余组内进程发送 SIGKILL。/proc 扫描忽略僵尸进程。脱离原进程组的进程、已有 wineserver 和由外部服务启动的进程不属于此机制；不执行会影响共享 prefix 游戏的全局 wineserver -k。完整 Wine 生命周期管理需继续结合真实游戏验证。

## 组件与运行时（0.3.0）

组件面板显式获取官方版本目录，支持 Lutris Wine、GE-Proton、UMU Launcher、DXVK、VKD3D-Proton DLL 包，以及 Lutris API 中受支持的运行时包。VKD3D-Proton 是 DLL 组件，GE-Proton 是通过 UMU 启动的兼容工具。GE-Proton 目录按 x86_64 归档筛选，UMU 采用官方 zipapp tar 资源。GitHub 源展示最近五次发布的稳定版资源；Lutris 源展示指定运行时组件。版本目录不自动扫描或读取用户数据。

T3 runtime 协调查询、下载、解压及提交；T4 net 使用 reqwest、Tokio 和系统信任根执行 HTTPS 请求。请求可取消，连接超时 15 秒，读超时 30 秒，最多八次重定向。仅回环地址允许 HTTP 测试。目录限制 8 MiB，下载限制 8 GiB；下载失败至多尝试三次，每次从头开始，不提供跨会话断点续传。

下载流增量计算 SHA-256，有上游摘要时校验，不符则拒绝安装；没有上游摘要的资源在界面标记，并将下载摘要记录在安装清单。归档支持 tar、tar.gz、tar.xz、tar.zst，限制 64 层路径、20 万条目及 32 GiB 展开大小。拒绝路径越界、特殊设备文件、越界和无法解析的链接；权限清除特殊位。归档先展开普通文件，再建立内部链接，发布前验证链接归属。

用户填写组件安装根目录。组件存放于 `<root>/<kind>/<name>/<version>`；单一顶层目录自动合并。临时下载和解压目录位于同一文件系统，通过不覆盖目标的原子重命名发布。已有匹配安装跳过下载；其他已有目录不覆盖。失败或取消清理临时工作文件。安装信息写入 `.rubbris-install.json`，包含来源、版本和摘要；更新版本与旧版本并存。

安装 Wine 后将其 bin/wine 应用到开始安装时选中的 Wine 游戏及新增游戏默认配置。组件包下载不执行归档中的安装脚本。安装 Ubuntu 库运行时后将安装路径应用到开始安装时选中的游戏及默认运行时，其他路径由用户在游戏配置中指定。启动时将直接包含共享库的目录及其中存在的 lib、lib64、usr/lib、usr/lib64 及多架构库目录加入子进程 LD_LIBRARY_PATH；主程序环境不修改。无库目录的工具或数据包不能用作库运行时。32/64 位组件组合、驱动兼容和 prefix DLL 部署需要按游戏配置验证。

## 显示与性能（0.4.0）

T5 LaunchTools 承载显示与性能配置。T2 gui/enhancements 提供配置控件；T3 game/enhancements 将配置转换为启动命令和子进程环境，T4 process 负责统一执行与停止。工具查找、参数验证和启动准备在后台任务中执行，GTK 线程只处理表单与结果。

MangoHud 单独启用时使用 `mangohud <game>`，设置 MANGOHUD=1，支持 OpenGL DLSYM 开关和 MANGOHUD_CONFIG。GameMode 使用 `gamemoderun` 包装游戏命令，由系统服务负责实际优化。

Gamescope 的最终命令为 `gamescope <flags> -- [gamemoderun] <game-or-wine> <args>`。配置包括游戏/输出分辨率、窗口/全屏/无边框模式、帧率上限、FSR 锐度、HDR、鼠标捕获和附加参数。分辨率为 1–16384 的整数宽高，帧率上限为 0–1000，FSR 锐度为 0–20。FSR 使用现代 Gamescope 的 `-F fsr` 接口，需要支持该接口的系统版本。附加参数按 shlex 分词，不执行 shell 展开，禁止包含命令分隔符 `--`。

MangoHud 与 Gamescope 同用时采用 `gamescope --mangoapp`，要求系统提供 mangoapp，不叠加普通 mangohud 包装。为避免将叠加层注入合成器，Gamescope 启动环境显式设置 MANGOHUD=0、MANGOHUD_DLSYM=0。启用 HDR 时设置 DXVK_HDR=1。显示能力和实际效果由 Gamescope、驱动及桌面环境决定。

工具使用系统已安装程序，可填写自定义程序路径。启用的工具缺失时拒绝启动并报告错误，不自动安装系统软件包。自定义 MangoApp 文件名须为 mangoapp，其父目录加入子进程 PATH。其他环境变量和运行时库路径保留；启用的工具生成的环境项优先于环境表单，其余手工配置保持传递；Rubbris 主进程环境保持独立。

Lutris 配置读取支持 system.mangohud、gamemode、gamescope 及 gamescope_game_res、gamescope_output_res、gamescope_window_mode、gamescope_fps_limiter、gamescope_fsr_sharpness、gamescope_hdr、gamescope_force_grab_cursor、gamescope_flags，遵循全局、runner、游戏层覆盖。打开游戏配置时同步载入工具表单。原生与 Wine 命令共享包装能力。

包装程序及其组内后代共享独立进程组，停止沿用 SIGTERM 与延迟 SIGKILL 机制。脱离进程组的进程不包含在组停止范围内。

## Rust 基本功能边界（0.5.0）

Rubbris 的基本功能包括只读 Lutris SQLite/YAML 游戏库加载、原生与标准 Wine 启动、日志与进程组停止、组件目录查询与下载安装、运行时库路径、MangoHud/Gamescope/GameMode 包装。这些流程由 Rust 实现，不加载 Lutris Python 模块，不调用 Python 解释器，不执行组件包内的安装脚本。

支持的 runner 由 T5 RUNNERS 统一定义为 linux 和 wine。T3 启动准备与 T4 库读取均验证该集合。其他 runner 在库中显示为不受支持的条目，游戏配置对话框清空启动类型选择并要求显式选择受支持的配置，避免沿用上一条目的类型。

应用构建使用 Cargo、Rust、C/C++ 工具链及 GTK4/SQLite3 等系统开发库。开发过程中可以使用 Python 生成临时测试数据，但生成的应用没有 Python 运行时依赖。离线构建及基本后台流程使用不含 Python 的 PATH 验证，动态链接依赖树检查覆盖 libpython；模拟 Wine 与显示工具由 Rust 测试程序提供，图形界面由用户验证。游戏本身和用户选择的外部工具可以有各自的解释器或运行时依赖；Rubbris 不代为安装或桥接这些依赖。完整 Lutris 安装脚本、其他 runner、Steam 平台集成和自动 prefix DLL 部署不属于上述基本功能范围。UMU 是可选外部兼容工具，其 zipapp 依赖系统 Python；Rubbris 自身不嵌入或桥接 Lutris Python 模块。

## 托盘与应用生命周期（0.6.0）

T2 gui/tray 使用 ksni 在独立工作线程提供 StatusNotifierItem 与 D-Bus 菜单。托盘不依赖 GTK3 AppIndicator，不加载 Python。T5 AppContext 通过有界应用事件通道和原子可用状态与 GTK 主循环通信；线程间不传递 GTK 对象。主循环保有应用运行引用，隐藏窗口时后台任务与会话配置继续存在。

托盘提供应用标题、图标、任务状态提示，以及显示窗口、停止当前任务和退出菜单。图标使用 rubbris 并提供由相同应用 SVG 导出的内置 ARGB 像素备用图标。停止菜单仅在任务活动时启用。托盘点击和显示窗口操作通过事件回到 GTK 线程；宿主提供的 Wayland 激活令牌传递给窗口，最终焦点行为由合成器决定。

设置窗口提供“关闭窗口时隐藏到托盘”开关，默认启用。设置加载完成前不创建托盘实例；禁用时不注册 D-Bus 托盘或重试连接，运行中禁用立即请求关闭实例，重新启用才创建实例。仅托盘注册成功且可用时关闭窗口才隐藏；开关关闭或托盘不可用时关闭窗口进入清理退出。界面退出按钮、托盘退出菜单和 Ctrl+Q 执行同一退出流程：禁用表单、取消当前任务、继续消费任务结果，待清理完成后销毁窗口并退出。重复激活应用呈现已有窗口，不创建额外窗口或托盘。

没有托盘宿主、会话 D-Bus 不可用或注册失败时，界面显示不可用状态并允许正常使用。托盘线程每三秒重试失败连接，监视宿主消失与恢复；窗口隐藏时宿主离线会自动呈现窗口。托盘宿主支持由桌面环境提供，部分桌面需要安装 StatusNotifierItem 扩展。应用退出时请求托盘服务关闭。

## 游戏库界面（0.7.0）

T2 按主窗口协调、游戏库视图、游戏配置、组件管理、设置、显示与性能和托盘拆分，遵守既有五层依赖。主窗口基于 AdwApplicationWindow，使用 libadwaita OverlaySplitView 划分侧栏与主内容，两栏通过 ToolbarView 配置独立 Header；宽屏下两栏并排显示，窗口宽度不超过 760 逻辑像素时侧栏折叠并隐藏，可通过标题栏按钮以覆盖方式展开。主窗口显式请求的最小宽度为人工验证可完整显示两列卡片的 466 逻辑像素，显式最小高度为 420；GTK 将该请求与标题栏、子控件和主题装饰的最小尺寸取最大值；默认尺寸为 1120×760。游戏网格/列表与游戏详情通过主内容页的 Stack 导航。侧栏 Header 显示 Rubbris，主内容 Header 放搜索与布局控制；侧栏不显示应用版本文字。侧栏背景与 navigation-sidebar 行样式由 libadwaita 提供，遵循 ToolbarView 默认平面样式。分类导航仅响应 row-activated，焦点恢复引起的 row-selected 保持已有分类，缩放窗口与侧栏折叠不触发分类切换。顶部提供侧栏切换、添加游戏、搜索、布局切换及包含日志和退出的主菜单；Lutris 导入位于设置的游戏库页；侧栏提供全部游戏、原生游戏、Wine 游戏分类及组件管理、设置入口。

游戏库使用 GIO ListStore、FilterListModel、SingleSelection 和 GTK4 GridView/ListView。网格与列表共享选择模型，控件由工厂按可见条目创建。网格单元采用最小 190×190 的 AspectFrame，比例为 1:1，AspectFrame 本身保持透明，其比例约束内的 Box 使用 libadwaita card 阴影样式，Box 内的 Overlay 统一裁切圆角，阴影表面与内容共享正方形边界；列表行保持横向布局。搜索按游戏名称和运行方式匹配，忽略大小写，多个关键词同时匹配；分类与搜索组合过滤。空库与无匹配结果分别提示，计数显示过滤结果与总数。双击条目触发启动，主页不设置底部操作区。默认双击进入游戏详情，设置可选择双击直接启动；卡片和列表行右键提供“查看游戏详情”。游戏图标来自明确选择或 Lutris 导入路径，缺失/无法解码时使用通用占位图。

游戏配置对话框通过 ViewSwitcher 分为游戏信息、Wine、启动选项、显示与性能、环境变量；Wine 分类仅对 Wine 游戏可见，库运行时目录位于游戏信息，文件和目录输入支持原生选择器。标题栏 ViewSwitcher 与全局设置保持一致。有效编辑经 500 毫秒防抖后更新游戏记录并触发后台自动保存，关闭窗口提交待保存的有效编辑，无效输入显示错误并保留已有记录；添加游戏在必填项有效后创建独立启动项，后续编辑更新同一记录。重新读取 Lutris 合并到本地库，不覆盖已有本地配置。

组件管理、设置和日志窗口独立于主游戏库。下载目标与开始安装时选择的游戏关联，安装过程中切换选择不改变关联目标。任务活动时禁用添加、编辑、启动和重新读取等冲突操作，停止仍可用；侧栏底部的任务按钮参考 Nautilus 侧栏操作入口，采用图标与状态标签，打开独立任务对话框。空闲时显示任务图标，执行时显示圆圈进度，点击打开任务对话框，以 boxed-list 的 Row 展示当前运行任务，左侧显示任务标题与进度，右侧为日志和终止图标按钮；空闲时隐藏运行 Row。任务标题栏左侧的历史图标打开会话历史文本面板，Row 日志图标打开当前任务独立日志缓冲。历史包括编号、时间、启动消息、任务输出与完成状态，文本达到一百万字符时保留最近八十万字符；关闭对话框和清空运行日志不清空历史，应用退出释放记录。组件窗口提供查看任务按钮，停止操作集中在任务对话框。进度已知时圆环显示比例，未知时显示旋转弧；成功后显示绿色圆圈对钩，五秒后恢复无染色任务图标；失败后显示红色圆圈叹号，十五秒后恢复任务图标但保留红色，用户打开任务面板后清除红色。按钮使用平面样式，普通状态背景透明。主窗口不设置底部状态栏，完整消息写入日志。设置提供游戏库位置、双击启动/详情行为与托盘关闭行为。默认配置目录为 ~/.local/share/lutris，数据库为 ~/.local/share/lutris/pga.db，runner 目录为 ~/.local/share/lutris/runners；填入默认值时只展开 HOME，不读取用户数据。设计参照及官方文档离线正文位于 docs/design/HIG.md 与 references。主题样式遵循系统颜色，游戏卡片和操作栏使用局部 CSS。

隐藏到托盘时同时隐藏辅助窗口，后台任务继续；明确退出时禁用主窗口与辅助窗口并等待任务清理。搜索与分类匹配在 /tmp 中使用纯 Rust 验证大小写、多关键词、中文、分类组合、空查询和无结果情况；验证不初始化 GTK。实际布局、缩放、文件选择和窗口交互由用户人工验证。

## 独立配置与游戏保存（Beta 0.8.0）

T5 AppData 定义游戏列表、全部 GameSettings/LaunchTools、默认运行配置、Lutris 数据库/配置/runner 位置、组件安装根目录和托盘关闭行为。T3 game/persistence 协调后台加载与保存；T4 storage/state 负责版本格式、文件权限和原子提交。

默认位置为 `$XDG_CONFIG_HOME/rubbris/state.json`；XDG_CONFIG_HOME 未设置或不是绝对路径时使用 `$HOME/.config/rubbris/state.json`。应用启动时后台加载 Rubbris 文件，首次运行采用界面默认值，不自动扫描或读取 Lutris 库。格式包含 schema=1；损坏、过大或未知版本配置拒绝加载与覆盖。文件限制 32 MiB。

空闲时每 500 毫秒检查配置快照变更，通过任务管理保存。任务活动时延后保存，明确退出时补存待保存变更并等待完成。新文件使用 tempfile 默认私有权限，先写临时文件并 sync，再同目录重命名提交并同步父目录。保存前比较加载时的摘要，检测外部修改或删除时拒绝覆盖。该检查不提供跨进程事务锁，外部写入者应避免同时编辑；GTK 单实例约束应用自身的并行启动。

配置加载或保存失败时，主界面显示持久错误提示，保留原文件，并暂停自动保存以免反复重试。退出过程保存失败会取消退出并恢复窗口，用户可查看错误、保留所需配置并处理文件后重启；再次明确退出允许离开。游戏配置中的环境变量按原值存储，配置文件应作为私有数据保护。

保存范围包括新增/编辑游戏、只读 Lutris 导入结果、工具配置、安装后应用的 Wine/运行时路径与应用设置。不包含游戏目录删除、存档管理、Lutris 写回、完整 Wine/启动选项兼容；0.9.0、0.9.5、0.10.0 分别继续处理启动选项、Wine/UMU/Proton 和界面优化。

/tmp 临时样本验证首次运行、保存/重载、中文与带空格路径、工具与设置、私有权限、外部修改和删除、损坏文件及未来格式保护。验证不访问用户实际配置，持久化界面行为由用户人工验证。

## 启动选项扩展（0.9.0 开发阶段）

ExecutionOptions 保存命令前缀、终端、CPU 限制、locale、PulseAudio 延迟、SDL 映射/全屏显示、原生 LD_PRELOAD/LD_LIBRARY_PATH、前后置命令、进程包含/排除、killswitch 与禁用库运行时。Lutris 分层配置导入对应字段，游戏配置“启动选项”页按命令与脚本、CPU 与运行时、语言/音频/输入、进程管理、X11 桌面分组提供控件列表。配置随游戏自动持久化。

T3 execution 组装环境和包装参数。CPU 限制从 /proc/self/status 的可用 cpuset 选择指定数量核心，以 taskset 执行；终端支持具有直接子进程语义的程序，以 -e 传递参数，Konsole 添加 --separate。后台服务式终端明确拒绝，避免错误报告游戏生命周期。命令前缀在显示工具外侧，CPU 包装在命令前缀外侧，Sniper 在 CPU 外侧，终端在最外侧。

前后置命令按 shlex 分词且不隐式执行 shell，复杂脚本可显式使用 /bin/sh -c。T4 process/hooks 负责独立进程组、日志转发和取消清理。等待式前置命令失败时阻止游戏启动；非等待式前置命令随游戏退出清理。后置命令在非取消结束时执行。进程过滤对组内名称生效，包含名单优先于排除名单；killswitch 消失会停止游戏组。

扩展选项支持系统库优先、Sniper（显式 run-in-sniper 路径）、GPU（Mesa DRI_PRIME 值或 nvidia offload）、屏保抑制与 AntiMicroX。manual_command 保留配置兼容字段，详情功能栏不提供手动执行入口。屏保抑制使用 GTK Application IDLE inhibit，任务结束释放。AntiMicroX 使用独立 profile，退出时清理启动的进程。自动 GPU 枚举和终端后台服务适配仍需补齐。

X11 的 display、resolution、reset_desktop、use_us_layout 和 disable_compositor 在 T4 process/desktop 中作用于受控游戏生命周期。修改前读取显示器与键盘配置，退出或异常时尝试恢复；命令有五秒超时。合成器切换仅支持 KWin D-Bus suspend/resume。Wayland 明确拒绝 X11 全局显示/键盘/合成器操作，建议使用 Gamescope。显示恢复只覆盖当前实现解析的模式、位置及主屏，不宣称完整恢复旋转、缩放、刷新率与任意布局。桌面操作未在主机执行，仅用模拟命令验证。

0.9.0 仍处于兼容性完善阶段：后台服务终端、GPU 标识自动解析、X11 复杂布局和非 KWin 合成器尚未完成。cloud_save_sync 随被排除的平台功能不实现。不能将“配置项可导入”视为所有桌面环境行为均已兼容。

## Wine 与 UMU/Proton（0.9.5 开发阶段）

WineOptions 由 T5 定义，T3 game/wine 构造 Wine/UMU 命令，游戏配置 Wine 页提供本机版本列表、模式、程序路径、Proton verb、同步开关、Wayland/HDR、DLL overrides 与反作弊运行时目录控件，并持久化对应选项。mode=wine 使用 Wine 程序栏；mode=umu 使用 umu_program（缺省 umu-run）与 proton_path（Proton 安装目录或 GE-Proton 自动选择器），不直接运行 Proton 内部 wine。prefix 必须显式设置。GAMEID 缺省 umu-default，STORE 可选；PROTON_VERB 支持 waitforexitandrun、run、runinprefix。首次初始化优先使用 waitforexitandrun，用户可显式调整。

UMU 拒绝 win32 prefix。既有普通 Wine prefix 若含 user.reg 且无 Proton 标识文件，须显式 allow_prefix_conversion=true 才能转换。Lutris ge-proton 哨兵映射到 GE-Proton 自动选择；具体版本标签要求用户补充实际安装目录，避免静默切换版本。UMU 自定义可执行路径可由用户配置，GE-Proton/UMU 组件安装后更新所选游戏与默认配置的路径。

支持 WINEDEBUG、esync/fsync/FSR、大地址感知、DLL overrides、Proton Wayland/HDR、BattleEye/EAC 运行时目录、LC_ALL 到 HOST_LC_ALL 传递，以及相反语义的 PROTON_NO_ESYNC/FSYNC。MSI 启动自动使用 msiexec /i。Wine 工具菜单提供 winecfg、regedit、wineconsole、control、taskmgr 和系统 Winetricks；UMU 模式的工具通过相同 Proton 环境调用，UMU Winetricks 尚不自动调用。

Wine 环境与工具使用显式 prefix，进程管理沿用独立进程组。实际 UMU 的容器、后台服务与 wineserver 可能脱离进程组，完整停止需要真实游戏验证；不执行影响共享 prefix 的全局 wineserver -k。

0.9.5 尚未达到“所有 Lutris Wine 功能”的目标。DXVK/VKD3D/NVAPI/D3D extras 的 prefix 部署及回滚、虚拟桌面/DPI/注册表选项、桌面集成与路径大小写兼容、完整版本能力探测和工具语义仍需实现与验证。本阶段不自动部署 DLL 或修改 Wine 注册表。

临时模拟程序覆盖 Wine/UMU 参数与环境、Proton verb、prefix 转换保护、win32 拒绝、DLL override、GPU/音频、Sniper/终端链、Lutris 导入及存储；模拟 X11 工具验证显示、键盘和 KWin 修改/恢复，不连接实际桌面。官方 GE-Proton 与 UMU 发布资源命名已通过元数据接口核实，真实兼容工具执行等待用户测试。

## 本机兼容工具发现与选项列表

T4 storage/discovery 根据 HOME/XDG_DATA_HOME 构造候选位置，只扫描指定目录的直接子项及已知标志文件；T3 scan_runners 通过任务管理执行，T2 WineControls 展示结果。打开新增/游戏配置对话框时自动扫描，也提供“扫描本机版本”按钮。应用启动本身不扫描，扫描任务不执行 wine、proton 或 umu-run。

候选位置包括原生 Steam 的 ~/.steam/root、steam、debian-installation、~/.local/share/Steam 等别名，Flatpak 与 Snap Steam 的常见目录。读取 Steam steamapps/libraryfolders.vdf 与 config/libraryfolders.vdf，支持现代嵌套 path 与旧式数字键路径。额外库扫描 steamapps/common 和 steamapps，Steam 根扫描 compatibilitytools.d。VDF 限制 2 MiB、10 万 token 和 32 层嵌套；损坏或不可读配置记录日志并跳过，库数量限制 512。

同时扫描 Lutris 默认/Flatpak 及用户设置的 runners/wine，Rubbris 组件根目录的 proton/proton、wine/wine、umu/umu，PATH 中 wine/wine64/umu-run。Proton 以目录中的 proton 文件识别，Wine 以 bin/wine 识别；普通程序要求执行权限。每个目录最多 1 万直接条目，取消标志逐条检查。发现结果按类型与规范路径去重，目录别名不会产生重复入口。

版本列表展示类型、名称和来源，保留手动路径选项。选择 Wine 填写程序路径并切换标准模式；选择 Proton 填写目录并切换 UMU 模式；选择 UMU 填写启动器。刷新列表不会切换已选版本，空 UMU 路径可填入发现的入口。具体 Proton 必须由用户选择，扫描不改变 prefix，也不解除转换保护。路径在“应用”后随游戏保存；发现列表本身不持久化，重新打开时刷新。

WineOptions 与 ExecutionOptions 使用普通控件表达全部已定义字段，默认/启用/禁用三态保留 Option<bool> 语义。DLL overrides 按行编辑。运行参数验证与实际兼容性边界保持独立，控件存在不意味着未完成的兼容功能已实现。

/tmp 临时目录覆盖原生及自定义库结构、现代/旧式 VDF、带空格库路径、符号链接去重、损坏 VDF、取消与不执行发现程序。验证不读取实际 Steam/Lutris 数据，列表选取及 UI 状态由用户人工验证。

## 游戏详情、媒体与游玩时长

主页与详情通过 T2 library 的 Stack 导航，详情页由 gui/details 管理。主页默认双击进入详情；设置中可切换为双击启动，右键行或卡片始终提供查看详情。返回按钮恢复游戏库视图与原搜索分类；左侧分类点击也可回到库。

详情内容竖向排列为 Banner、功能栏占位、游戏时长统计与其他预留区域。统计区只展示时长及实际配置错误，导入兼容性备注保留在数据中，不显示为详情描述。Banner 使用 cover 裁剪，缺少图片时提供主题渐变与通用图标。功能栏置于滚动区域的 Overlay 中，偏移取 max(Banner 高度 - 滚动值, 0)，因此到顶后保留；功能栏捕获滚轮及触控板滚动并更新正文滚动调整量，功能栏占位高度在帧布局阶段更新，滚动回调仅更新淡出与位置；Banner 不透明度随滚动从一降至零。功能栏包含启动/停止、Wine 工具（仅 Wine）、圆形眼睛图标的外观按钮和直接打开游戏配置的圆形设置按钮。外观面板独立编辑图标、Banner 与全图标卡片模式，提供保存和取消。主页底部功能区移除。其他区域的占位组件用于检查长页面滚动。

GameSettings 保存 icon_path、banner_path、full_icon_card 和 playtime_seconds，缺省值兼容既有 Rubbris 存储。外观面板可通过文件选择器或文本输入选择图标/Banner。全图标卡片使用 cover 图片背景、底部渐变与前景文字，图片无法加载时使用普通图标卡片。游戏库默认隐藏运行类型，设置中的 show_game_type 控制网格与列表的类型文字，配置错误提示保持可见。Lutris 导入按 slug 查询数据目录下 banners/<slug>.jpg/png 及相邻 icons/hicolor/128x128/apps/lutris_<slug>.png，媒体只引用已存在文件，不复制、不上传或自动下载。再次导入只为已有条目补全空图片路径，保留用户自选路径。无媒体元数据的旧 SQLite schema 回退为空图和零时长。

Lutris playtime 按小时转换为秒，拒绝负数与非有限值。Rubbris 通过进程实际启动/停止事件记录运行区间，包含正常退出与停止清理；前置/后置脚本、工具与扫描不累计。详情显示实时累计，任务结束更新游戏记录并由独立存储自动保存；进程被强制终止或应用崩溃时未提交的本次时长可能丢失。重新导入取本地和 Lutris 已有时长的较大值，避免重复累计。

侧栏与任务布局参考 nautilus/src/resources/ui/nautilus-sidebar-row.blp、nautilus-progress-indicator.blp、nautilus-progress-info-widget.blp 及其样式。导航与工具入口采用图标/标签行，任务入口位于侧栏底部，面板采用状态/进度与右侧圆形停止按钮，保留已确认的五秒成功和十五秒失败图标规则。

临时样本验证图片路径导入、危险 slug 隔离、旧 schema、时长转换与持久化、进程启动事件、Banner 淡出/悬停边界。实际媒体显示、右键、双击导航和长页滚动由用户人工验证。

## 构建与验证

构建：`cargo build --offline`。运行：`cargo run --offline`。依赖系统 GTK4（至少 4.8）、libadwaita（至少 1.4）与 SQLite3 开发库。终端行为使用 /tmp 临时样本验证，包括回环下载、重试、取消、校验失败、不覆盖已有数据和归档边界。官方目录及 DXVK、VKD3D、Ubuntu 运行时的实际下载安装使用临时目录验证。显示与性能流程使用模拟包装程序验证命令顺序、参数、Wine 与运行时环境、Lutris 配置继承、错误处理和组内后代停止；测试不运行真实图形工具。托盘协议使用 /tmp 内独立会话 D-Bus 和模拟宿主验证，覆盖注册、菜单事件、任务状态、离线恢复、进程取消和服务关闭，不连接主机桌面会话。GUI、托盘实际显示、叠加层与实际 Wine 游戏由用户人工验证。

辅助窗口由 T2 gui/widgets 的 WindowShell 统一管理 AdwWindow、ToolbarView、HeaderBar、父窗口关联与 Escape 关闭。主内容标题栏提供侧栏显示切换；设置通过 ViewSwitcher 与 ViewStack 切换功能。辅助窗口绑定主窗口所属 GtkApplication。设置、组件和游戏配置使用 PreferencesPage、PreferencesGroup 与 ActionRow 分组；游戏配置与全局设置由会话自动保存，日志提供复制和清空操作。窗口实例由主界面统一参与托盘隐藏及退出清理。

命令型弹出菜单由 T2 widgets 使用 GMenu、局部 SimpleActionGroup 与 PopoverMenu 构建，复用已有命令按钮的回调和敏感状态。任务对话框通过 WindowShell 展示进度、停止操作与会话历史。

service 管理平台导入调度。界面布局和交互细节通过用户反馈调整。


## Beta 2 与本地 Steam 导入（0.11.0）

根目录 Git 仓库保存 Rubbris 源码和设计文档，main 的基线提交记录 Beta 1 开发状态。lutris、nautilus 参照仓库和 target 构建目录通过 .gitignore 排除，不加入根仓库版本历史。未配置远端。

T2 设置的游戏库页提供 Steam 根目录和导入按钮；空路径由 T4 discovery 构造常见原生、Flatpak、Snap Steam 候选目录，指定路径要求是包含 steamapps 的绝对目录。路径设置随 AppData.steam_root 保存。应用启动和设置初始化不读取 Steam 库；显式导入由 T3 service::import_steam 通过现有任务调度调用 T4 storage::steam，结果通过 TaskEvent::Library 返回主线程。

导入读取根目录及 libraryfolders.vdf 指向的库，在 steamapps 中枚举 appmanifest_<appid>.acf。Valve KeyValues 解析保留嵌套，支持引号转义与注释；Steam 元数据单文件最多 32 MiB、一百万 token、32 层嵌套（库目录发现保留 2 MiB、十万 token 限制），库数量最多 512，每库最多两万直接目录项。损坏清单记录原因并跳过；取消逐项检查。App ID 要与文件名一致且为非零 u32，StateFlags 要包含安装完成位，installdir 只允许单个普通路径分量且安装目录存在。规范库路径与 App ID 分别去重。清单只提供已安装条目，可能包含 Steam 运行时和工具；不读取登录凭据或联网查询应用类型；游玩时长与自定义媒体读取本地 userdata 配置。

GameSettings.steam_app_id 标识平台归属，旧配置缺省为空。重复导入按 App ID 合并，保留已有本地设置，补全空图片；图标和 Banner 优先引用 userdata/<account>/config/grid 的自定义媒体，再查询 appcache/librarycache 的旧式平铺文件、按 App ID 分目录的语义文件名和带 hash 的文件名；支持 PNG/JPEG/WebP/ICO，使用封面和 header 作为缺少图标/hero 时的回退，不下载媒体。userdata 中按 localconfig.vdf 修改时间选择最近更新的一个有效数字账号目录，时长读取 UserLocalConfigStore/Software/Valve/Steam/apps/<id>/Playtime，分钟转换为秒，不叠加不同账号；本地配置缺失或损坏时记录日志并保持零时长。重复导入取已有与导入时长的较大值，保留自选媒体路径。Steam 条目在全部游戏中显示，开启类型显示时标记 Steam，提供独立 Steam 筛选，不计入原生/Wine 筛选。配置编辑保留 App ID，启动方式、可执行程序和参数为平台入口只读项。

启动通过 PATH 中 steam -applaunch <appid> 向客户端提交请求，不将安装目录中的程序直接作为原生或 Wine 游戏执行。Proton、prefix 和平台选项由 Steam 管理。请求进程使用独立进程组，后台回收 launcher；Rubbris 任务在请求创建后完成，不等待 Steam 客户端退出，也不终止客户端。任务成功仅表示启动请求已发送，不能确认游戏实际启动。平台游戏的停止和实时计时由 Steam 管理，Rubbris 仅在导入时读取本地累计时长，不以 launcher 生命周期累计游玩时长。当前调用要求系统 PATH 可找到 Steam 启动器，只有 Flatpak 客户端时需要可用的 steam 包装入口。

/tmp 临时样本验证多库、中文与空格路径、重复目录和 App ID、缺失或未安装完成目录、路径越界、损坏与 App ID 不匹配清单及取消。验证不读取用户 Steam 数据，不执行真实 Steam 客户端。图形导入、持久化与实际启动交由用户人工验证。

0.13.0 的多任务调度与 0.14.0 的自主游戏数据管理属于后续目标；游戏任务可并发，管理任务使用独立串行通道。


## 游戏库记录移除

游戏设置的游戏信息页提供游戏库管理分组，通过“删除记录”按钮打开带游戏名称的确认对话框。GameSettings.source 区分 steam、lutris、rubbris 与 unknown；外部导入和未知来源只提供删除记录，rubbris 来源提供“删除数据和记录”，仅对具有有效托管目录的条目启用。旧记录缺失来源时，Steam App ID 可识别的平台映射到 steam，其余标记 unknown；再次导入可补全来源。确认后移除当前 Rubbris 游戏记录并进入自动持久化，恢复游戏库视图；取消不修改记录。确认期间暂停表单自动保存，操作前后验证编辑索引与游戏身份，主库模型刷新前释放可变借用。任务活动期间禁用移除。移除不执行文件删除或平台卸载，不修改 Steam/Lutris 记录，后续显式导入可重新加入。新增游戏在有效条目创建后提供移除。


## 收藏与分类（0.12.0）

GameSettings.favorite 与 categories 保存收藏状态及多个分类名称，缺省为空。游戏信息中的收藏与分类分组自动保存，分类使用复选 Row 构成的下拉多选菜单。分类注册表由 AppData.categories 保存，空分类独立于游戏存在；名称修剪首尾空白，按小写键去重并排序。再次导入保留本地收藏与分类。

侧栏提供全部、原生、Wine、Steam 和收藏导航，以及与游戏库相同的 navigation-sidebar 自定义分类 Row 列表。分类注册表与已有游戏中的分类合并，支持空分类。右键菜单提供收藏/取消收藏和添加至分类，分类对话框采用多选 Row 列表，末尾提供添加新分类 Row；主菜单的管理分类打开 Row 对话框，每行默认显示名称文本，右侧为重命名和删除图标；重命名时切换输入框及确认图标，Enter 或再次点击确认，Esc 或失焦取消，末尾提供新增 Row。重命名和删除更新所有游戏归属，删除分类不移除游戏。自定义分类与平台/收藏导航、搜索采用交集筛选。分类切换及窗口宽度变化保持既有选择保护，刷新保留仍存在的分类。右键详情使用局部 SimpleActionGroup 直接调用条目导航，不通过未显示的代理按钮转发。上下文菜单挂在稳定的网格/列表视图，坐标从卡片转换；菜单关闭后以空闲回调执行操作，避免回收卡片和菜单生命周期冲突。

/tmp 临时验证分类分隔符、空白与大小写去重、中文、Steam/收藏/分类交集和多关键词搜索；GUI 菜单激活、分类导航、移除确认与持久化由用户人工验证。


## 多游戏与后台任务（0.13.0）

T2 running 管理并发游戏会话，每个会话持有独立的 T5 TaskHandle、取消标志、事件接收器、任务 Row、日志缓冲、计时起点和屏保抑制引用。任务列表可同时显示多个游戏及一个管理任务；每行日志和停止只作用于对应游戏，详情停止作用于当前所选游戏。游戏轮询每次最多消费 64 条事件，日志缓冲有界，完成后释放 Row 和屏保抑制引用，输出按游戏名称写入会话历史。关闭单独日志窗口不取消游戏。日志窗口在游戏完成后销毁，历史继续保留。

不同游戏可并行运行，并与组件下载、扫描、导入之外的管理任务和配置持久化并行。管理操作仍通过原有单任务通道串行执行；不支持同时进行多个安装或导入。相同游戏阻止重复启动，共享规范 Wine prefix 的游戏阻止并行；涉及全局 X11 桌面修改的游戏不与其他游戏并行。运行中的游戏配置禁止编辑，导入与删除记录在任何游戏运行时禁用以保持索引稳定；新增记录只追加，不改变运行索引。Steam 请求仍由平台管理实际游戏生命周期。

每个游戏的 ProcessStarted/ProcessStopped 事件独立累计时长，主页面显示所选游戏的实时累计值。后台保存可在游戏运行时执行。托盘停止请求取消所有游戏及当前管理任务；退出先取消所有任务并继续消费清理事件，全部结束且配置提交完成后退出。该阶段不提供任务队列优先级、任意管理操作并发或任务恢复。


## Rubbris 托管游戏数据（0.14.0）

自主添加沿用原生/Wine 启动配置与自动保存。source=rubbris 表示手动管理的条目，不代表其可执行文件所在目录可被删除。GameSettings.managed_directory 仅记录由 Rubbris 创建的专用目录，旧配置缺省为空。游戏信息的管理分组提供创建目录按钮：T3 game/managed 通过任务调度调用 T4 storage/managed，建立 $XDG_DATA_HOME/rubbris/games/game-<timestamp>-<pid>（XDG_DATA_HOME 缺省使用 ~/.local/share），含 files 子目录和固定内容的 .rubbris-managed 标识。空工作目录自动指向 files，空 Wine prefix 指向托管目录的 prefix；可执行程序仍由用户选择，游戏文件需自行放入 files。支持本地 Windows 安装程序向导；不提供安装脚本、归档导入、自动复制现有游戏或存档迁移。

删除记录保留所有文件。删除数据和记录需要额外确认，明确显示路径并提示目录内 prefix 与存档一并移动；只针对 source=rubbris 的托管目录。后台验证路径不是符号链接、规范路径为托管根的直接子目录、名称有 game- 前缀、标识非符号链接且内容匹配，然后调用 gio trash -- <path>。不递归删除文件，不处理托管目录外部的可执行程序、prefix、媒体或存档。缺少 gio、标识失效或回收失败时保留记录。数据成功移至回收站后才发送 ManagedRemoved 事件移除记录并自动持久化；回收站数据恢复由桌面工具处理。创建目录后未形成有效游戏记录的空目录保留在托管根，可由用户后续管理。

目录创建与回收在后台运行，主线程只处理 ManagedCreated/ManagedRemoved 事件。删除期间关闭配置并暂停待提交编辑，游戏运行期间禁用记录与数据移除。/tmp 样本验证目录创建、标识、外部路径与符号链接拒绝，以及模拟 gio 参数；不连接实际桌面回收站、不删除用户数据。实际创建、自动保存和回收站行为由用户人工验证。


## Lutris 本地创建流程参照

参照 lutris/lutris/gui/addgameswindow.py、gui/config/add_game_dialog.py、edit_game.py、game_common.py、gui/installerwindow.py 和 game.py。Lutris 以添加方式选择作为入口，区分已有游戏配置和安装程序；安装向导选择名称、运行器、目标目录并执行安装，生成游戏配置。Game.save 持久化元数据与运行配置，Game.uninstall 处理卸载和配置清理，Game.delete 删除库记录；移动目录先完成文件移动再写回路径。

Rubbris 使用既有 T2/T3/T4/T5 分层实现相应本地流程。主窗口添加按钮打开添加方式对话框：手动添加已安装的原生/Wine 游戏、打开平台导入设置、从本地 Windows .exe/.msi 安装。后者要求名称、有效安装程序绝对路径和可执行 Wine，T3 managed::install 在验证输入后创建独立托管目录和 prefix，通过 T3 prepare 与 T4 process 执行安装程序。MSI 使用 msiexec /i。安装任务沿用取消、日志和进程组清理，安装过程不计入游戏时长。

安装程序退出后 GameDraft 事件传回不含启动目标的配置草稿，主线程打开游戏设置，要求用户选择真正的游戏可执行程序；必填项有效后按自动保存逻辑创建库记录。安装失败或取消后也传回目录草稿供检查与后续处理，托管目录保留，避免删除可能已安装的数据。安装程序无论是否成功都不能自动成为游戏的启动目标。标准 Wine 安装使用独立 prefix，不自动转换 Proton 环境，也不自动猜测应启动的 EXE。

/tmp 模拟 Wine 程序通过实际后台任务和进程层验证 MSI 参数、独立 prefix、托管目录标识、安装后草稿和无效安装程序拒绝；测试不运行真实 Wine 或访问桌面。安装向导与游戏配置的 GUI、真实 Windows 安装程序由用户验证。

与完整 Lutris 系统的差距包含社区 YAML 安装脚本解释器、安装资源下载链、卸载后保留未安装条目、游戏移动/重新定位、桌面快捷方式、配置导入导出与安装器 EXE 自动发现。这些功能不由本地安装向导代替，当前库记录与配置仍存于 Rubbris 独立 JSON。


## 安装兼容工具与 Lutris JSON/YAML 子集

安装向导复用 WineControls，支持扫描已安装 Wine、Proton、UMU，选择版本或手工填写程序及 Proton 路径；Proton 经 UMU 启动，不直接调用其内部 Wine。选择的 WineOptions 保存在安装草稿中。普通 EXE/MSI 先复制到托管目录 installer 子目录后执行，游戏文件和 prefix 使用同一托管目录。

Lutris 的 installer/__init__.py::read_script 统一使用 yaml.safe_load 读取 JSON/YAML，接受单对象、安装版本列表和官网 results 列表；两种格式使用同一解释逻辑。Rubbris T3 game/script 使用 serde_yaml 解析相同结构，接受顶层安装定义与 script 包装，要求列表只有一个版本；多版本文件要求用户拆分。脚本最多 8 MiB、1000 个步骤。

支持 files 资源列表的字符串 URL 或 url/filename/sha256 对象，HTTP(S) 使用可取消下载并校验可选 SHA-256，本地源只读取并复制到 cache。解释器操作支持 mkdir、单文件 copy、task wineexec/wine.wineexec、create_prefix/wine.create_prefix。支持资源 ID 与 $GAMEDIR/$CACHE 路径变量，game.exe/prefix/arch/args 配置；Proton 由 UMU 首次 wineexec 初始化，独立 create_prefix 不支持 UMU。支持 extract 的 file/src、dst、format、nomerge，解压至暂存区，默认展开单一顶层目录，目标存在时拒绝覆盖；支持 tar、tar.gz/xz/zst 与 ZIP，ZIP 拒绝越界和符号链接。支持 chmodx 与 execute 文件/命令、分词参数、环境变量、工作目录及成功退出码 0；不隐式启用 shell，显式 /bin/sh -c 可执行 shell 语法。未知指令在创建目录和下载前拒绝。资源、原始脚本、文件和 prefix 均保存在 Rubbris 托管目录，执行失败保留草稿及目录。脚本路径禁止越界与经过符号链接，copy 仅支持单文件。

Scoped 表示数据归属 Rubbris，解释器自身的写入受托管目录限制；安装程序拥有普通用户进程权限，不构成操作系统沙箱。兼容工具程序本身可以来自系统或用户组件目录。尚未支持 extract nested、非零成功码、终端 execute、winetricks/注册表任务、交互输入、资源提示 N/A、任意变量和脚本全部字段，不宣称完整 Lutris 安装器兼容。

/tmp 实际后台任务验证 YAML 与官网 results JSON 的等价安装、本地资源缓存、文件复制、脚本保留、最终启动目标和未知指令预检；不访问用户数据或实际桌面。


添加界面使用方式选择页，分别进入原生/本地游戏配置、Wine 安装、脚本安装或平台导入；兼容工具位于独立选择页，Wine 和脚本表单引用同一工具配置。ZIP 解压使用 Rust zip crate，归档条目与展开体积限制沿用归档层。临时脚本通过实际后台任务验证 ZIP 解压、单目录展开、chmodx、文件与系统命令 execute，测试资源位于 /tmp。


## 界面初步优化（0.15.0）

依据 docs/design/HIG.md 的离线 HIG 参照检查导航、标题栏、表单错误、主要操作和键盘入口。添加选择页采用带副标题的 ActionRow，子页面标题明确当前流程，兼容工具页保存来源返回路径；错误提示在公共内容区可见。视图按钮采用 linked 组，字体使用相对单位，应用动作提供搜索与添加快捷键。实际尺寸、主题、缩放和辅助技术行为交由人工验证。


## 发行版构建（0.16.0）

scripts/build/install-deps.sh 按 /etc/os-release 选择 Arch、Debian/Ubuntu、Fedora 的系统开发依赖，要求显式 root，不自动提权。build.sh 检查 GTK/libadwaita 最低版本，使用 cargo build --locked 构建 release 或 debug。GitHub Actions 在发行版容器矩阵运行相同脚本，以 Rust 1.97.0 构建 x86_64 产物并上传二进制、校验和与动态库清单。Ubuntu 目标为 24.04、26.04、26.10，另包括 Arch rolling、Debian 13 和 Fedora 44。原生打包配方位于 packaging/arch、packaging/debian、packaging/fedora；package.sh 使用发行版工具生成 pkg.tar.zst、deb、rpm，install.sh 在 DESTDIR 暂存程序、桌面入口和图标。构建产物依赖发行版动态库，不是跨发行版静态分发。详细操作见 docs/build/DISTRIBUTIONS.md；支持状态以实际 CI 运行结果为准。


应用图标源位于 packaging/assets/rubbris.svg，单色版为 rubbris-symbolic.svg。build.rs 使用 glib-compile-resources 编译内嵌图标，T2 初始化时注册 IconTheme resource path，开发运行无需系统安装图标。窗口和托盘引用 rubbris，界面游戏占位使用 rubbris-symbolic；托盘回退读取同源 32×32 ARGB 数据。安装脚本分别安装到 hicolor/scalable/apps 和 hicolor/symbolic/apps，桌面文件 Icon=rubbris，应用 ID 保持 io.github._0xarch.Rubbris。修改彩色 SVG 时需用 resvg 导出 32×32 PNG 并按 A,R,G,B 顺序更新 rubbris-tray.argb。

Cargo 发布命令通过 .cargo/config.toml 转调独立 xtask workspace 成员；cargo release 编译应用，cargo release-package 自动选择当前发行版，release-arch/debian/ubuntu/fedora 校验平台后执行 release.sh。统一入口负责构建、原生包、校验和与动态库清单，Actions 复用相同命令。
