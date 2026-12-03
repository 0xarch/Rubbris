# Atari 插件

`rubbris-plugin-atari` 是用户权限下运行的独立插件，ID 为 org.rubbris.atari。它参考 Lutris 的 `runners/atari800.py` 和 `runners/hatari.py` 构造启动计划，通过宿主 managed 会话提供日志、停止和游玩计时。

## 类型与环境

| 类型 ID | 显示类型 | 模拟器 |
| --- | --- | --- |
| org.rubbris.atari:atari800 | Atari 8-bit / 5200 games | atari800 |
| org.rubbris.atari:hatari | Atari ST games | hatari |

Atari800 与 Hatari 可在“模拟器与核心”中下载并选择版本，程序由全局插件设置及所选安装决定，空程序路径最后查找 PATH；也可指定系统或 Lutris 中的程序路径。ROM 与 BIOS 由用户提供。2600、7800、Lynx 和 Jaguar 类型通过可选 RetroArch 插件提供，使用 Stella、ProSystem、Handy、Virtual Jaguar 核心。相关类型仅在依赖插件可用时注册，缺少依赖不影响 Atari800 和 Hatari；核心为单游戏选择，前端、核心搜索目录及 BIOS/system 目录使用 RetroArch 插件的全局设置。

开发运行先执行 `cargo build --offline --locked --bins`，再运行 `cargo run --offline`。官方插件随应用构建，Atari 与 RetroArch 通过设置显式启用并重启生效；原生包将程序与 manifest 安装到 share/rubbris/plugins/org.rubbris.atari，独立分发在主程序旁提供插件二进制。

## Atari800

配置包含 ROM、BIOS 目录、机型、全屏及分辨率。机型包括 Atari 800、800 XL、320 XE Compy Shop、320 XE Rambo 和 5200。ROM 路径作为单独 argv 参数传递，支持空格；格式支持由所用 Atari800 版本决定。

BIOS 目录按 Lutris 的已知 MD5 识别 XL/XE、BASIC、OS-B 文件，目录扫描最多 1024 项，每个候选文件最多 1 MiB。各 ROM 字段可显式覆盖自动识别，OS-A 和 5200 BIOS 使用显式文件。启动前要求机型对应的 OS BIOS，缺失时报告错误；插件不以不匹配的 BIOS 继续启动。

分辨率支持 desktop 或 WIDTHxHEIGHT，整数范围 1–16384。desktop 保留模拟器自身的显示模式选择，不查询或修改宿主桌面；显式分辨率生成 -fs-width 与 -fs-height。

## Hatari

配置包含软盘 A、可选软盘 B、TOS BIOS、全屏、双倍窗口、边框、状态栏和两路手柄模式。手柄使用 none、keys、real；默认分别为 none 和 real。双倍窗口默认开启，其余显示开关默认关闭。

启动生成 --tos、--disk-a、可选 --disk-b 及对应显示、手柄选项。两路软盘和 BIOS 均验证为现有绝对文件路径。磁盘格式和额外格式库由 Hatari 提供。

## 协议与验证

插件使用 plugin.initialize、games.validate 和 launch.prepare，返回可停止、可跟踪的 managed LaunchPlan；不在控制进程中直接启动模拟器。游戏字段由 manifest 描述，选择项通过 select，布尔项通过 switch，缺少字段采用与模拟器配置一致的默认值。

终端临时样本覆盖握手、五种 Atari800 机型、Hatari 默认参数和双软盘、缺失文件/BIOS、无效分辨率、带空格路径及安装暂存。实际模拟器图形、ROM 启动、声音、输入和停止由人工验证。
