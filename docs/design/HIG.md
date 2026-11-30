# Rubbris 界面设计参照

## 官方文档与离线文本

| 文档 | 官方来源 | 离线正文 |
| --- | --- | --- |
| GNOME HIG Dialogs | https://developer.gnome.org/hig/patterns/feedback/dialogs.html | references/gnome-hig-dialogs.txt |
| libadwaita PreferencesDialog | https://gnome.pages.gitlab.gnome.org/libadwaita/doc/main/class.PreferencesDialog.html | references/libadwaita-preferences-dialog.txt |
| GNOME HIG Header Bars | https://developer.gnome.org/hig/patterns/containers/header-bars.html | references/gnome-hig-header-bars.txt |
| GNOME HIG Sidebars | https://developer.gnome.org/hig/patterns/nav/sidebars.html | references/gnome-hig-sidebars.txt |
| libadwaita NavigationSplitView | https://gnome.pages.gitlab.gnome.org/libadwaita/doc/main/class.NavigationSplitView.html | references/libadwaita-navigation-split-view.txt |
| libadwaita ToolbarView | https://gnome.pages.gitlab.gnome.org/libadwaita/doc/main/class.ToolbarView.html | references/libadwaita-toolbar-view.txt |

离线正文摘取官方页面的可读文本，保留来源地址，供设计查阅；API 细节以对应系统版本文档为准。

## 应用约定

主窗口使用 AdwApplicationWindow、OverlaySplitView 和 ToolbarView，主内容 Header 提供侧栏显示切换按钮。侧栏与主内容各有 Header；侧栏顶部显示 Rubbris，主内容 Header 放侧栏切换、添加、搜索、布局控制与主菜单。窄窗口使用 OverlaySplitView 的折叠模式，侧栏默认隐藏，切换按钮以覆盖方式打开侧栏；两列卡片决定主窗口宽度下限。Header 控件保持少量、提供工具提示并保留可拖动空白。图标按钮优先采用 Header 自动提供的平面样式，视图按钮通过间距分组。

侧栏窗口采用 ToolbarView 默认平面样式。分类采用与 Nautilus 相同的 GtkListBox、navigation-sidebar 和 ListBoxRow，行间距、圆角、背景与选中样式由 libadwaita 提供；侧栏底部任务、组件与设置入口共用带外边距的容器。分类切换响应 row-activated，窗口布局变化引起的焦点与选择恢复保持当前分类。侧栏背景由 OverlaySplitView 与系统主题提供，不对正文单独叠加背景，不使用隐藏 GTK titlebar 模拟内容内 Header。GTK 主题的亮暗模式和非活动窗口状态负责统一颜色。

游戏库分类与计数位于主内容区，网格与列表共享选择和筛选状态。任务状态采用侧栏图标与状态标签入口，点击打开独立任务对话框，操作行包含状态、进度和圆形停止按钮；正文通过 boxed-list 和任务 Row 展示运行任务，左侧显示标题与进度，右侧提供查看日志和终止任务图标按钮。标题栏左侧历史图标打开本次会话历史文本面板。主页不放底部游戏操作栏，操作位于详情页的悬停功能栏。

Lutris 设置默认显示 ~/.local/share/lutris、其中的 pga.db 和 runners，输入时展开 HOME。设置初始化只计算字符串，用户点击读取或选择文件后才访问对应文件。

命令菜单使用 GMenu、局部 GAction 与 PopoverMenu，包含主菜单、Wine 工具与卡片右键菜单；任务对话框以运行任务 Row 提供进度、日志与终止操作，历史日志由标题栏按钮打开；组件窗口通过任务图标打开该对话框。详情功能栏中的按钮垂直居中，保持主题提供的正常高度。

视觉样式、窗口缩放、焦点与文件选择通过用户人工验证。代码和文档审查只能确定组件与样式配置，不能代替桌面实际显示确认。

Wine 与启动选项采用分组控件列表；自动发现列表保留手工配置并要求显式选择版本。配置编辑应用后由后台保存到 Rubbris 独立配置文件；文件选择和默认路径不触发自动扫描。保存失败需要持续可见的提示，避免以成功状态误导用户。

辅助窗口使用 AdwWindow、ToolbarView 和 HeaderBar，关联主窗口并绑定同一 GtkApplication、以模态方式呈现，Escape 关闭并保留窗口实例。设置采用 ViewStack 与带图标的 ViewSwitcher 展示常规与游戏库分页，游戏配置采用带图标的 ViewSwitcher、ViewStack 与 PreferencesPage，相关选项通过 PreferencesGroup 和 ActionRow 分组。详情栏的圆形设置按钮直接打开游戏配置。Wine 分类仅对 Wine 游戏可见，共享库运行时目录位于游戏信息。全局设置和游戏配置的 ViewSwitcher 均位于标题栏，使用系统关闭按钮。游戏配置的有效修改经 500 毫秒防抖后应用并进入后台持久化，关闭窗口提交待保存的有效修改；无效输入在页内提示并保留上一次有效配置。新增游戏在名称和可执行文件有效后创建，后续修改更新同一条目。组件窗口提供查看任务入口，日志标题栏提供复制与清空。长表单在内容区滚动，标题栏保持可见。

## Nautilus 本地参照

设置与属性参照 nautilus/src/resources/ui/nautilus-preferences-dialog.blp 和 nautilus-properties-window.blp 的分组列表、紧凑标题栏与关闭交互。参照 nautilus/src/resources/ui/nautilus-sidebar-row.blp、nautilus-progress-indicator.blp、nautilus-progress-info-widget.blp 和 nautilus/src/resources/style.css 的行式导航、侧栏任务入口与操作面板布局。Rubbris 保留自己的任务状态语义与实现。 应用图标 rubbris 与 rubbris-symbolic 仅用于表达 Rubbris 应用身份，如桌面入口、窗口、托盘和关于信息。游戏内容、默认封面、空游戏库及游戏配置使用主题通用游戏图标 applications-games-symbolic；Wine 分类使用 application-x-executable-symbolic 表达兼容程序。图标按控件语义选择，手柄外形不作为复用应用标识的依据。游戏外观由独立面板设置图标、Banner 与逐游戏全图标卡片模式，详情功能栏的眼睛按钮打开面板。网格卡片通过 AspectFrame 保持正方形，使用 libadwaita 的 card 阴影表面，AspectFrame 保持透明，由其约束为正方形的子容器提供阴影表面，内部 Overlay 统一裁切图片与文字；网格样式仅匹配直接单元，外层单元背景透明，悬停与选中效果作用于卡片表面；全图标卡片使用图片背景和渐变前景以保证文字可读；游戏类型默认隐藏，可在设置中开启。游戏详情采用 Banner、功能栏、统计与预留内容，功能栏到顶固定，正文持续滚动；功能栏上的滚轮和触控板事件转交同一页面滚动调整量，占位高度在布局阶段同步。


分类交互采用统一的 Row：侧栏使用 navigation-sidebar 分类导航列表，游戏右键的“添加至分类”打开带复选控件的 ActionRow 对话框，末尾为新建分类 Row。主菜单提供管理分类入口，对话框每行右侧放重命名与删除图标，末尾为新增 Row。游戏设置使用相同复选 Row 的下拉多选菜单。空分类保存在独立注册表中，分类删除仅解除归属，不删除游戏。

分类管理的名称默认显示文本，点击重命名图标进入输入状态并显示确认图标。Enter 或确认按钮提交，Esc 或输入框失焦恢复原名称。卡片上下文菜单与动作组挂在稳定的 GridView/ListView 上，关闭菜单后延迟解除挂载，在空闲回调中执行导航或模型更新，保留菜单项激活时的动作解析链路。重命名确认图标使用普通平面图标按钮的主题颜色。


## 0.15.0 初步检查范围

添加方式采用整行可激活的 ActionRow，右侧统一前进图标，副标题解释结果。添加子页面标题反映当前步骤；首页隐藏返回按钮，兼容工具页返回来源表单，切换采用 Stack 动画并服从 GTK 动画设置。表单错误位于公共内容区域，Wine 与脚本页均可见；主要安装操作使用 suggested-action。视图切换使用 linked 图标按钮组；标题使用相对字号响应系统字体大小。Ctrl+F 聚焦搜索，Ctrl+N 打开添加入口，Ctrl+Q 退出；可见控件状态限制快捷操作。

此轮按已有离线 HIG 文档进行代码层检查，窗口尺寸、缩放、对比度、键盘焦点和辅助技术体验由人工验证，不视为完整 HIG 一致性认证。


设置中的 Lutris 与 Steam 导入采用相同的布局：来源分组、路径 ActionRow、导入 ActionRow 和右侧“导入”按钮。表单分组中的操作放在 ActionRow 的后缀区域，通过 activatable_widget 支持整行激活；不在 Row 下方单独摆放普通按钮。该约定适用于导入、组件安装、安装程序、脚本执行与兼容工具选择。标题栏操作、详情功能栏与导航控件按各自容器设计。
