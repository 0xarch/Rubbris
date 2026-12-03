# 插件系统

Rubbris 的平台和模拟器扩展使用独立进程与 JSON-RPC 2.0。核心保留原生和 Wine/UMU 执行能力、游戏库、任务、进程监督、资源下载及 GTK 渲染。Steam 由官方 `org.rubbris.steam` 插件提供，注册类型 `org.rubbris.steam:steam`，显示名称为 Steam games（中文：Steam 游戏）。

## 模块与依赖

| 层 | 模块 | 职责 |
| --- | --- | --- |
| T1 | main | 初始化和组装宿主 |
| T2 | gui/preferences、config、details、library、plugin_ui | 渲染插件页面、类型、字段和动作 |
| T3 | plugin、game、service | 发现与注册、业务路由、启动、导入、资源服务 |
| T4 | plugin_io、storage | 子进程、RPC 管道与配置文件 |
| T5 | plugin_api、types、context、task | 协议结构、游戏提供者数据和任务事件 |

`src/lib.rs` 暴露宿主与官方插件共用的纯数据、工具和协议代码。GUI 不进入插件进程。插件可用任何支持 UTF-8 JSON 和标准管道的语言编写，Rust 示例位于 `plugins/steam`。

```mermaid
flowchart TD
  GUI["GTK 主线程 / 声明式扩展"] --> Manager["T3 插件管理与业务路由"]
  Manager --> IO["T4 独立 RPC 连接"]
  IO <--> Plugin["平台 / 模拟器插件进程"]
  Manager --> Services["游戏库 / 资源 / 进程监督"]
  Plugin --> Native["用户级文件 / 网络 / 外部程序"]
```

## 包与发现

插件包至少包含 `manifest.json` 和入口文件。入口必须是包内单个普通可执行文件，不能是符号链接。清单最多 512 KiB，ID 使用点分命名，类型 ID 以 `<plugin-id>:` 开头。注册前校验协议版本、入口、类型与 UI 描述。应用二进制旁的官方插件优先于数据目录中的同 ID 插件；其余重复插件 ID 使冲突项不可用，不按搜索顺序覆盖。

搜索位置为 `$XDG_DATA_HOME/rubbris/plugins` 和 `$XDG_DATA_DIRS` 中各目录的 `rubbris/plugins`；XDG 缺省路径遵循用户与系统数据目录约定。安装前缀下的 share/rubbris/plugins 也参与搜索。开发构建通过内置官方清单发现应用二进制旁的 rubbris-plugin-*。清单由 build.rs 从 plugins/*/manifest.json 生成，安装与打包遍历相同目录。

发现不执行禁用插件。默认仅启用随包 Steam 插件，模拟器与第三方插件通过设置中的插件分组显式启用；开关修改自动保存，重启后生效。启用插件通过握手后才向 GUI 暴露类型和页面。清单或握手错误写入任务日志，可识别的启动失败在插件设置中显示。

插件按操作创建控制进程并握手，操作结束释放连接和控制组；导入分页复用同一连接及快照。管理任务沿用宿主串行通道，多个游戏的启动准备可使用各自连接。更新代码或清单前应退出应用，插件数据独立保留。

## 清单结构

实际 Rust 类型定义见 `src/plugin_api/mod.rs`，官方完整示例见 `plugins/steam/manifest.json`。主要字段：

| 字段 | 内容 |
| --- | --- |
| id、name、version | 插件身份、显示名称和包版本 |
| protocol_major、protocol_minor | 协议版本，主版本为 1 |
| entry | 包内入口文件名 |
| dependencies、services | 插件依赖、SemVer 约束与公开服务 |
| capabilities | games、imports、launch、resources 等能力声明 |
| access | local-files、network、processes 等用途说明 |
| game_types | 命名空间类型、名称、主题图标、配置字段及详情动作 |
| imports | 导入入口、说明、输入字段；action 为 imports.scan |
| pages | 插件设置分组、字段及操作按钮 |
| resources | 模拟器与核心的来源、版本过滤、可执行文件候选、适用类型和字段 |

字段包含 id、title、kind、scope 和可选 placeholder。scope 为 game 或 shared；game 表示单游戏内容，shared 表示同模拟器共用配置。GameType.settings_key 指定共享设置键，多个硬件类型可使用同一键。kind 支持 text、file、directory、switch、checkbox 和 select。default 提供缺失字段的默认值，select 的 choices 包含稳定 id 和显示 title，保存选中项字符串。文本与路径保存字符串，switch 与 checkbox 保存 JSON 布尔值；external_id 使用 text。持续启用/禁用的设置使用 switch，多选项或明确授权确认使用 checkbox，文件和目录由宿主选择器填写。动作包含 id、title 和 destructive，危险动作通过宿主确认对话框执行。

每个插件最多提供 32 个类型、导入入口或设置分组、512 项资源，每个分组最多 32 个字段或动作。此接口不传递 GTK 指针或任意全局 CSS。

## 传输与请求

stdin/stdout 使用 `Content-Length: <UTF-8字节数>\r\n\r\n` 后接 JSON。stdout 专用于协议，stderr 限流转发到任务日志。单帧上限 8 MiB、头上限 4 KiB，宿主读写队列有界。二进制内容通过文件路径传递。

消息使用 jsonrpc=2.0。宿主请求 ID 为连接内递增整数，插件回调有独立方向的 ID，可使用字符串。响应必须匹配请求 ID，并提供 result 或 error；错误至少包含 code 和 message。非法帧、断链和不符响应终止该操作。

首个请求为 `plugin.initialize`，参数包括协议版本、host_version、language，以及插件专用 config/data/cache 目录。插件返回自身完整清单，规范化后必须与包清单一致。初始化默认超时十秒，长操作默认十分钟；资源网络操作具有自身超时和取消机制。

| 方法 | 参数 | 结果 |
| --- | --- | --- |
| plugin.initialize | protocol_major、protocol_minor、host_version、language、directories | 完整 Manifest |
| imports.scan | settings、offset（首次为 0） | games 数组、next_offset 或 null |
| games.validate | game，其中含 settings/provider | valid=true，或 error |
| launch.prepare | provider | LaunchPlan |
| ui.event | view_id、action_id、settings、可选 game | message、可选 log |
| host.resources.download | url、可选 sha256 | 已校验文件 path 和 sha256 |

长操作可发送 `tasks.log` 或 `tasks.progress` 通知，params 包含原请求的 task_id。日志参数为 message；进度参数为 label、current、可选 total。宿主为用户操作建立任务，最终 RPC 结果映射为唯一完成事件。

取消时宿主发送 `tasks.cancel` 通知及 task_id，给予最多 300 毫秒协作窗口，再终止控制进程组。控制进程与游戏组分开，取消导入不会终止 Steam 客户端。官方插件在扫描期间接收取消，循环检查取消标志。

## 游戏记录与导入

`GameSettings` 保存稳定 game_id 和可选 provider。provider 包含 plugin_id、type_id、external_id、schema、对象类型 data，以及 override_shared/override_launch 两个显式覆盖开关。核心字段继续保存名称、收藏、分类、媒体和时长，插件字段随游戏配置自动保存。配置界面根据注册类型创建字段；缺失插件时保留原类型和数据，不转换成原生游戏。已有游戏的插件缺失、禁用、初始化失败、依赖不可用或类型未注册时，卡片显示红色警告遮罩，详情说明原因，启动按钮与托盘项不可用；恢复支持后提示随注册表重新加载消失。

导入以 plugin_id 与 external_id 去重。宿主检查类型归属、分页单调性、单页最多 256 条与总量最多十万条，清空导入者声称的宿主管理目录并分配 game_id。重复导入保留本地设置，补全空媒体，时长取较大值。移除外部记录不删除平台文件。

游戏类型字段保存在 provider.data，字段 id=external_id 绑定外部标识。配置的语义验证由启动前的 games.validate 执行；有效基础表单可保存，插件验证失败以任务错误呈现。游戏详情动作经 ui.event 执行，宿主只允许清单中声明的动作，不接受插件直接覆写 state.json 的请求。

存储使用 schema 2 的当前结构，不提供无插件版本及插件开发中间格式的迁移适配。未知插件记录保留原始 provider 数据，缺失插件不改写游戏类型；不支持的存储 schema 拒绝覆盖原文件。

## 启动与停止

LaunchPlan 包含 executable、arguments 数组、working_directory、environment、mode、can_stop 和 tracking_available。不隐式解析 shell。

managed 模式要求可停止和可跟踪，宿主应用游戏环境、运行时及显示工具包装，通过核心进程组监督启动。停止、日志、脚本、时长和互斥规则沿用核心会话。插件返回计划后退出，不影响宿主已启动游戏的监督。

delegated 模式由外部客户端管理生命周期，基础接口要求 can_stop=false、tracking_available=false。宿主只提交命令并独立回收请求进程，不把请求结束当作游戏结束、不计算请求进程时长、不以终止客户端代替停止游戏。Steam 采用此模式，执行 steam -applaunch <appid>。

## GUI 与资源

侧栏类型、运行类型列表和类型文字取自注册表。imports 描述在游戏库设置中生成路径 Row 与导入 Row；pages 在插件设置中生成字段及动作；game_types.fields 进入游戏配置，game_types.actions 进入详情页。所有 GTK 控件在主线程创建，RPC 在后台任务执行。

插件可直接访问用户可访问的本机文件、网络、库和程序；独立进程用于故障隔离，不提供系统沙箱。access 是用途说明，不能承诺拦截原生代码访问。启用第三方插件意味着信任其用户级代码。

资源贡献使用 resources 数组：id/title 标识资源，source 为 lutris、github、direct 或 manual；runner/repository/url/version 描述来源，asset_filters 限定资产名称，architectures 限定宿主架构。executables 声明包内入口候选，支持 basename 中的单个星号；types 指定本插件类型后缀，field 指定 emulator 或 core 等写入字段。website 与 description 提供上游说明。目录解析通过共享 SDK 执行，网络、安装和任务由宿主处理。

模拟器管理从组件窗口、插件设置及游戏配置进入，提供可搜索资源、版本获取、下载、本地包导入、已安装版本切换、删除和打开模拟器。资源位于 `$XDG_DATA_HOME/rubbris/plugins/<id>/resources/<resource>/versions/<digest>`，选中版本由原子更新的 selected.json 记录；显式本地程序也复制到托管目录。安装保留旧版本，失败或取消保持旧选中版本。删除操作只处理带有有效安装记录的托管版本。

下载复用 HTTPS、大小限制、可选 SHA-256 和取消规则。tar/ZIP 安全解包拒绝越界路径和特殊节点；7z 与 bzip2 经 bsdtar 转换为 tar 后使用同一检查。AppImage 使用保留原文件名的启动包装并设置 APPIMAGE_EXTRACT_AND_RUN，以避免 FUSE 依赖；模拟器本身的共享库及图形驱动仍由系统提供。上游未提供摘要时记录实际下载摘要，HTTPS 不能替代上游签名验证。

共享插件设置按 `plugin_settings[plugin_id].type_<settings_key>` 保存，类型键缺省为类型后缀。程序、BIOS/核心目录和统一显示选项从共享设置或声明默认值取值；游戏 data 中的同名值仅在 override_shared=true 时使用。ROM、镜像、机型、核心选择及指定配置文件属于 game 字段。运行时、显示工具、执行选项和环境变量位于 `launch_<settings_key>`，override_launch=true 才采用游戏本地覆盖。同一模拟器支持多个硬件类型时共用 settings_key。空程序路径使用选中安装，最后查找 PATH。

游戏配置默认页呈现 game 字段，“高级”页集中提供 shared 字段覆盖和通用启动覆盖。共享选项关闭覆盖时不写入游戏 data；禁用的覆盖不影响全局设置。RetroArch 核心标识解析及跨插件服务调用遵循同一共享配置规则。

模拟器默认使用自身常规配置与数据目录。只有显式选择配置目录时才设置独立 HOME、root-data-dir、MEDNAFEN_HOME 或输出目录。RetroArch 保留原配置、手柄与资源目录，仅在用户提供 BIOS/输出目录时追加独立 override 文件，不把每个 ROM 变成完整环境。游戏配置中的打开模拟器操作保留显式配置路径并移除游戏启动参数；只有游戏内菜单的模拟器返回操作指引。

resources 能力也允许插件回调 host.resources.download，下载写入插件缓存的独立暂存目录，成功后返回路径；失败清理暂存。插件可自行联网或管理本机资源。

第三方翻译域为 `rubbris-plugin.<id>`，目录为包内 locale；宿主按该域翻译声明式字段。官方插件与核心共用随包 gettext 目录，后台插件继承语言环境。外部程序输出保留原文。

## 扩展边界与验证

基础接口提供静态声明式页面和异步动作；任意控件树 patch、自定义绘图、任意 GTK 控件、delegated 真实会话跟踪、插件商店、热更新、自动包迁移与 Secret Service 服务需要独立接口。Lutris 导入保持核心适配器，其他平台和模拟器通过相同提供者模型扩展。

临时协议测试使用隔离的 HOME/XDG 和本地样本，覆盖真实 Steam 插件分页、媒体、时长、启动计划、错误和帧限制；独立 Python 插件验证 managed 启动、资源回调及挂起取消。存储验证覆盖稳定 ID、全局配置、显式覆盖与缺失插件。GUI 及真实 Steam 客户端由人工验证。

Atari800 与 Hatari 配置、依赖和范围见 [Atari 插件](ATARI.md)。

插件依赖解析、类型门控与服务调用见 [插件依赖](PLUGIN_DEPENDENCIES.md)。

模拟器分组、配置与支持范围见 [游戏机与模拟器插件](CONSOLES.md)。
