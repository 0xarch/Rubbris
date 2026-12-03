# GNOME HIG 对照与验证

## 参照与范围

[官方 GNOME HIG](https://developer.gnome.org/hig/) 的离线正文、插图和来源摘要位于 [文档索引](references/gnome-hig/INDEX.md)。快照覆盖发布站点全部 55 篇正文及 143 张引用插图，不包含外部 GTK/libadwaita API 站点。

代码检查覆盖容器、表单、导航、控件语义、菜单、反馈、CSS 和键盘入口。未执行桌面自动化、截图或读屏测试；视觉效果、辅助技术和触控手感按验证清单人工检查。

## 实现对照

| 项目 | 实现约定 | 代码 |
| --- | --- | --- |
| H01 插件信息架构 | 总览按插件显示独立 SwitchRow；设置进入同一窗口的单插件 NavigationPage；共享模拟器和启动字段使用按需展开的 ExpanderRow | src/gui/preferences.rs |
| H02 核心选择 | 路径 EntryRow 保留自定义路径输入；单个后缀按钮打开可搜索核心选择，不与文件浏览按钮同时堆在同一行 | src/gui/plugin_ui.rs |
| H03 窄窗口切换 | 全局和游戏设置共用 ViewSwitcher，宽度不超过 650 时使用标题与底部 ViewSwitcherBar；插件子页使用返回导航 | src/gui/widgets.rs、preferences.rs、config.rs |
| H04 相关窗口 | 设置、组件或游戏配置进入工具时隐藏来源窗口；关闭或返回恢复来源。任务、日志和历史仍是独立窗口，但相关页面不叠放显示 | src/gui/widgets.rs、mod.rs、tasks.rs、running.rs |
| H05 删除版本 | 专用确认显示版本、路径和保留范围，使用“删除版本”按钮；取消为默认操作 | src/gui/plugin_ui.rs、mod.rs |
| H06 游戏字段 | 默认信息页呈现 ROM/镜像/机型/配置等单游戏字段；共享选项及通用启动覆盖集中在高级页；原生和 Steam 游戏隐藏整个模拟器工具 Row | src/gui/config.rs |
| H07 上下文菜单 | 右键、触控长按、菜单键和 Shift+F10 共用菜单动作，菜单挂在稳定视图上 | src/gui/library.rs |
| H08 选项语义 | 两项选择使用 ToggleGroup（libadwaita 1.7+ 原生控件，旧版兼容分段按钮）；静态多项插件选择使用 ComboRow；持续启停使用 SwitchRow；授权、收藏和分类保留复选语义 | src/gui/widgets.rs、plugin_ui.rs、wine_options.rs、preferences.rs |
| H09 表单行 | 插件和启动选项文本使用 EntryRow；文件选择作为行内后缀。通用 ActionRow 不强制所有控件使用同一最小宽度，提供可访问名称 | src/gui/widgets.rs、plugin_ui.rs、execution_options.rs、mod.rs |
| H10 结构化输入 | CPU 数量和 SDL 显示索引使用 SpinRow，默认值以说明表达；指定脚本/文件路径提供文件选择入口 | src/gui/execution_options.rs |
| H11 资源管理 | 插件入口聚焦该插件的资源；游戏入口定位对应模拟器，Atari Libretro 类型定位 RetroArch；组件入口通过 ViewSwitcher 的模拟器页浏览全部资源；本地包导入收在展开分组 | src/gui/plugin_resources.rs、config.rs、mod.rs |
| H12 下载反馈 | 进度和取消按钮贴近安装动作；模拟器页显示成功、取消和失败；组件页在标题栏镜像全局任务状态，省略底部进度条；被其他管理任务阻止的动作显示原因 | src/gui/plugin_resources.rs、mod.rs |
| H13 侧栏密度 | 动态插件类型仅在游戏库有对应内容或作为当前筛选位置时显示，添加游戏仍提供所有注册类型 | src/gui/library.rs |
| H14 详情导航 | 详情返回进入 Header；Header 以游戏标题替换库搜索和布局控件，保留侧栏切换；Alt+Left 返回游戏库 | src/gui/mod.rs、details.rs、library.rs |
| H15 键盘与帮助 | 辅助窗口支持 Esc/Ctrl+W；菜单提供助记键；主菜单包含偏好设置、快捷键和 About；卡片菜单支持键盘入口 | src/gui/widgets.rs、mod.rs、library.rs |
| H16 字体与主题 | 侧栏字号使用相对单位；高对比模式提供明确卡片边框和文字背景；布局按钮使用间距分组 | src/gui/style.css、mod.rs、library.rs |
| H17 插件启用 | 插件开关是独立原生 SwitchRow，名称为插件名；状态保存在 plugin_enabled，选项位于 plugin_settings；重启生效在行内明确说明 | src/gui/preferences.rs |
| H18 文案 | 主动作、导航和分组使用英文标题大小写；需要后续确认的删除等动作使用省略号；消息和技术字段描述使用适当句式 | src/gui/mod.rs、plugin_resources.rs、config.rs、po/zh_CN.po |
| H19 任务状态 | 取消保持中性；失败的未读状态单独确认。任务按钮与自绘指示器提供等价的状态/百分比可访问文字 | src/gui/tasks.rs、task_indicator.rs、running.rs、task/mod.rs |

## 人工验证清单

- 插件：关闭 Atari 后修改选项、退出重开，确认开关保持关闭；重新启用并重启后恢复类型。启用开关与机型/全屏等选项独立。
- 保存：展开机型字段并修改文本、开关、选择项，重开和重启检查保存；特别检查按需创建的控件及模式切换。
- 自适应：在窄窗口、1024×600 桌面与大字体下检查 Header、底部切换器、路径字段、数字输入及滚动区域。
- 导航：从设置、组件、游戏配置打开模拟器管理，进入任务/日志/历史再返回；检查 Esc、Ctrl+W、关闭按钮和任务结束时的焦点与窗口恢复。
- 卡片：检查右键、Shift+F10、菜单键与触控长按；实际执行详情、收藏和分类动作。
- 下载：测试正常下载、取消、失败、版本切换和删除；确认就近进度、取消和结果反馈；验证“全部资源”与单插件范围切换。
- 详情：检查 Header 切换、侧栏开关、返回及 Alt+Left；测鼠标、触控板和触控跨越吸顶区域。
- 辅助技术：检查读屏名称、ToggleGroup 和开关状态、自绘任务状态、键盘焦点及高对比模式；名称声明不等于读屏验证通过。

## 产品设计取舍

- 全图标卡片保留用户要求的文字叠图。HIG 的对比度建议通过文字背景与主题策略落实，不移除此模式。
- 详情页占位区保留用户要求的滚动测试用途，是否作为产品内容保留单独决定。
- 任务保留独立对话框与日志/历史入口，通过返回关系避免模态窗口叠放。
- 主菜单位置和退出入口保留既定交互；标准偏好设置、快捷键和 About 入口具备独立职责。
- 表单操作位于 Row 内；HIG 允许的列表下方独立 pill 主操作不用于推翻此项目约定。
- 自动保存设置不引入保存/取消按钮。偏好设置和需要确认的动作对话框采用不同交互。

## 终端验证

临时隔离测试使用实际 Store 保存、重读，检查关闭的 Atari 插件与启用的机型选项具有独立状态；任务指示器检查取消中性与未读失败确认。Rust 构建、Clippy、gettext 格式及补丁检查用于验证代码和资源，不能替代上述 GUI 检查。
