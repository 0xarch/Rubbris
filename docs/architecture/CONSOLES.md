# 游戏机与模拟器插件

插件参考本地 Lutris 的运行器配置与启动逻辑，按品牌、硬件架构或通用模拟器组织。主程序只保留原生/Wine 执行与通用宿主服务。模拟器和 Libretro 核心通过插件资源目录按需下载，或导入本地安装包。游戏 ROM、需要授权的 BIOS、固件与密钥由用户提供。

## 覆盖表

| 插件程序 | 类型与执行器 | Lutris 参照 |
| --- | --- | --- |
| rubbris-plugin-atari | Atari800、Hatari；2600/7800/Lynx/Jaguar 使用可选 RetroArch 依赖 | atari800、hatari、libretro |
| rubbris-plugin-nintendo | 3DS、Wii U、GameCube/Wii、N64、SNES、Switch；Azahar、Cemu、Dolphin、Mupen64Plus、Snes9x、Ryujinx、Yuzu | 对应七个专用运行器 |
| rubbris-plugin-sony | PlayStation、PS2、PS3、PS4、Vita；DuckStation、PCSX2、RPCS3、ShadPS4、Vita3K | 对应五个专用运行器 |
| rubbris-plugin-sega | Master System/Game Gear、Dreamcast；Osmose、Redream、Reicast | osmose、redream、reicast |
| rubbris-plugin-xbox | Xbox、Xbox 360；xemu、Xenia | xemu、xenia |
| rubbris-plugin-retroarch | 通用 Libretro 游戏；Lutris 的 119 项平台选择及核心配置 | libretro |
| rubbris-plugin-mednafen | GB、GBA、Game Gear、Mega Drive、Lynx、Master System、Neo Geo Pocket、NES、PC Engine、PC-FX、PlayStation、Saturn、SNES、WonderSwan、Virtual Boy | mednafen |
| rubbris-plugin-arcade | MAME 街机及指定机器，提供存储设备、插槽、自动启动与显示选项 | mame |
| rubbris-plugin-commodore | C64/C128/VIC20/PET/Plus4/CBM II 与 Amiga/CD32/CDTV；VICE、FS-UAE | vice、fsuae |
| rubbris-plugin-msx | MSX/MSX2/MSX2+/turboR；openMSX | openmsx |
| rubbris-plugin-intellivision | Intellivision；jzIntv | jzintv |
| rubbris-plugin-odyssey | Odyssey²、Videopac、C52、Jopac；O2EM | o2em |
| rubbris-plugin-pico8 | PICO-8 原生程序，支持本地卡带、HTTPS URL 和 BBS 编号 | pico8 的原生后端 |

相同硬件存在多个独立模拟器时，配置类型保留模拟器区别。通用 RetroArch 类型通过平台和核心选择表达目标硬件；平台名称不自动推断或下载核心。RetroArch 的平台选择用于分类说明，核心选择决定实际运行能力。

DOSBox、ScummVM、EasyRPG、ZDoom 等 PC/游戏引擎运行器、Flatpak/Web 等应用入口不属于游戏机插件覆盖表。PICO-8 使用原生程序，不提供 Lutris 的浏览器播放器与 JS 引擎下载后端。

## 构建、发现与添加

```sh
cargo build --offline --locked --bins
cargo run --offline
```

官方插件与主程序一同构建，通过内置官方清单发现同目录程序，默认仅启用 Steam，模拟器插件通过设置显式启用并重启生效。系统安装放置到 share/rubbris/plugins/org.rubbris.<name>；原生包和独立发行版归档包含全部官方插件。设置中禁用插件后重启生效，已有游戏记录保留。

从“添加游戏 → 添加主机游戏”进入配置，选择运行类型并填写 ROM/镜像与平台选项；界面英文名称为 Add a console game，中文显示以翻译目录为准。游戏配置、组件窗口和插件设置均提供“模拟器与核心”入口。资源面板可搜索模拟器或核心，获取版本并安装；选中安装自动用于程序路径留空的游戏。插件设置保存同模拟器共用的程序、BIOS/核心目录、显示和启动配置；默认游戏页只呈现 ROM/镜像、机型和指定配置等单游戏字段。“高级”页使用显式开关开启模拟器或通用启动覆盖。Xenia 使用下载的 Windows 程序并要求配置 Wine/UMU 与 prefix。

资源目录包含 27 个可下载模拟器/前端和 263 个 Libretro 核心，固定二进制适用于 x86_64。来源为 Lutris 运行器 API、上游 GitHub 与官方构建站；RetroArch 使用官方稳定版本，核心使用官方 nightly，按 UTC 日区分下载缓存。停更的 Yuzu/Ryujinx 标明存档构建。PICO-8 为商业程序，使用购买后的 Linux 安装包本地导入。资源来源声明保存在各插件 manifest.json。

安装支持进度、取消、重复安装缓存、版本切换及托管版本删除；游戏运行期间禁止从界面删除模拟器。tar/ZIP 直接安全解包，7z/bzip2 需要 bsdtar（Arch 的 libarchive、Debian/Ubuntu 的 libarchive-tools、Fedora 的 bsdtar），发行版包声明相应依赖。AppImage 不要求 FUSE，程序共享库和 GPU 驱动由系统提供。未找到兼容下载时显示错误及上游网站，本地包入口适用于其他构建。

打开所选模拟器用于初始化通用配置、手柄和固件。游戏默认使用模拟器常规配置；指定自定义配置文件/目录时，“打开此游戏的模拟器”保留同一配置；ROM/镜像等准备字段须有效。无独立设置窗口的运行器通过游戏内菜单或配置文件设置。

大部分模拟器使用 managed 会话，日志、停止、计时与显示工具由核心处理。插件准备阶段退出不结束游戏。启动前的配置校验不保证实际模拟器能够读取固件或运行特定游戏。

## 平台配置

### Nintendo

Azahar 提供全屏；Cemu 支持游戏目录或压缩 WUA、MLC 路径和启动选项；Dolphin 提供批处理与显式用户目录；Mupen64Plus 提供全屏与 OSD。Snes9x 控制全屏、宽高比和音频驱动。

Snes9x、Ryujinx 和 Yuzu 默认使用模拟器常规配置、固件、密钥、控制器和存档位置。显式填写“自定义配置目录”可为特殊游戏建立独立配置：Ryujinx 使用 --root-data-dir，Yuzu 与 Snes9x 使用指定 HOME/XDG。Snes9x 显式设置的全屏、比例和音频选项写入已有常规 XML；未设置时保留模拟器自身配置，常规配置不存在时提示先打开模拟器初始化。自定义目录单独保存配置。Rubbris 不自动复制固件或密钥。

### Sony、Sega 与 Xbox

PCSX2 提供全屏、完整启动与无 GUI；RPCS3 提供无 GUI；ShadPS4 选择捆绑、默认或显式 SDL 后端；Vita3K 按已安装 title ID 启动，可指定配置文件。固件、安装内容及模拟器系统盘由模拟器管理。

Osmose 提供全屏与滤镜；Redream 配置宽高比、地区、语言、广播制式、同步及内部分辨率；Reicast 以命令行覆盖镜像、全屏和四路输入设备，不重写全局 emu.cfg。设备号由用户填写，不自动枚举实际手柄；Reicast 输入映射文件和 Redream 许可证不自动部署。

xemu 指定 DVD 镜像及全屏；Xenia 使用标准 Wine 或 UMU/Proton，复用核心 prefix 架构检查和显式转换保护。固件、BIOS、系统盘和 prefix 需配置，模拟器初始化通过所选模拟器的界面完成。

### RetroArch、Mednafen 与 MAME

RetroArch 支持绝对核心库或核心 basename；核心选择器可搜索下载目录中的核心，已安装标识自动解析为托管库路径，其他 basename 在指定目录及常见 Libretro 目录查找。配置可引用已有文件；默认使用模拟器常规存档、状态和截图目录，显式选择自定义目录时才覆盖输出路径。BIOS/system 目录可显式指定。公开服务 services.libretro.prepare 接收同一配置并返回 LaunchPlan，Atari 2600 等通过宿主依赖调用复用。

Mednafen 按游戏机模块传递 force_module，支持显示、声音、固件目录及配置文件，各机型共用一个模拟器及启动设置。默认使用常规 MEDNAFEN_HOME，仅显式指定配置目录时覆盖，可填写游戏 controller_config。

MAME 提供街机 ROM 名称模式和 machine/device 模式，支持 41 种存储设备、插槽参数、自动启动、同步、视频和 CRT shader。机器 ID 由用户提供，不自动生成 listxml 数据库；shader 文件需预先安装。

RetroArch、Mednafen 和 MAME 默认保留模拟器常规目录。显式指定目录时才调整输出位置；配置目录拒绝符号链接或非目录。RetroArch 使用 --appendconfig 补充显式 BIOS/输出路径，保留原配置、资源和手柄设置；覆盖文件位于 `$XDG_CACHE_HOME/rubbris/retroarch-overrides`，不包含按 ROM 自动分配的环境。MAME 保留读取常规配置的行为。

### 经典硬件与 PICO-8

VICE 提供六种 Commodore 机型、显示和手柄选项，修正 Lutris 中 CBM II 映射不一致；FS-UAE 提供九种 Amiga 机型、启动与附加磁盘、CD-ROM、Kickstart、CPU、内存、显卡、JIT、网络及驱动器选项。Kickstart 可显式选择，不提供自动校验扫描安装流程。全屏保留模拟器的显示模式选择，不修改宿主桌面分辨率。

jzIntv 验证 exec.bin/grom.bin 并按 ROM 目录启动；O2EM 提供 BIOS 类型与目录、两路控制器、全屏和扫描线；openMSX 将 ROM 作为独立参数传递。模拟器依赖与 BIOS 目录布局由用户配置。

PICO-8 原生后端提供全屏、窗口尺寸、Splore 和附加参数。远程卡带通过宿主资源下载与缓存，BBS 编号转换为 Lexaloffle HTTPS 地址；卡带缓存使用 .p8.png 扩展名并限制 32 MiB。联网错误由任务日志报告。

## 验证与边界

临时测试在隔离 HOME/XDG 中执行真实协议，覆盖 14 个官方插件握手、47 个模拟器游戏类型的校验和启动计划、Atari 至 RetroArch 的跨插件服务调用；加上 Steam 共注册 48 类型。宿主发现与安装暂存验证全部官方程序和清单。实际在线目录解析覆盖所有声明资源；隔离测试验证真实 O2EM 与 Stella 核心下载、缓存、切换删除、AppImage 参数、归档转换和 Atari 至已安装 RetroArch 的完整路径解析。分模块测试覆盖选项、配置保留、无效参数和路径边界。

模拟器和游戏未在桌面自动运行。实际 ROM 兼容、固件、声音、手柄、控制器映射、画面、窗口模式及退出清理由用户人工验证。参数构造与协议测试通过不能替代真实模拟器测试；不声明与完整 Lutris 安装器、固件下载或模拟器商店功能等价。
