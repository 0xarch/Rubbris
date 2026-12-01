# Rubbris 界面设计约定

## 设计参照

| 文档 | 官方来源 | 离线正文 |
| --- | --- | --- |
| GNOME HIG Dialogs | https://developer.gnome.org/hig/patterns/feedback/dialogs.html | references/gnome-hig-dialogs.txt |
| GNOME HIG Header Bars | https://developer.gnome.org/hig/patterns/containers/header-bars.html | references/gnome-hig-header-bars.txt |
| GNOME HIG Sidebars | https://developer.gnome.org/hig/patterns/nav/sidebars.html | references/gnome-hig-sidebars.txt |
| libadwaita PreferencesDialog | https://gnome.pages.gitlab.gnome.org/libadwaita/doc/main/class.PreferencesDialog.html | references/libadwaita-preferences-dialog.txt |
| libadwaita NavigationSplitView | https://gnome.pages.gitlab.gnome.org/libadwaita/doc/main/class.NavigationSplitView.html | references/libadwaita-navigation-split-view.txt |
| libadwaita ToolbarView | https://gnome.pages.gitlab.gnome.org/libadwaita/doc/main/class.ToolbarView.html | references/libadwaita-toolbar-view.txt |

离线正文保留官方来源，供设计查阅；API 以目标系统版本为准。NavigationSplitView 用于对照导航模式，Rubbris 主窗口实际采用 OverlaySplitView。

Nautilus 本地参照位于 `nautilus/src/resources/ui/` 的 preferences-dialog、properties-window、sidebar-row、progress-indicator 和 progress-info-widget 文件，以及对应 style.css。参照范围为分组列表、标题栏、行式导航与任务入口，任务语义由 Rubbris 自身定义。

## 主窗口与导航

主窗口采用 AdwApplicationWindow、OverlaySplitView 与 ToolbarView，侧栏和主内容各有 Header。侧栏显示 Rubbris；主内容标题栏依次提供侧栏切换、添加、搜索、布局控制与主菜单。图标按钮使用主题平面样式，提供工具提示并保留窗口拖动空间，布局切换使用 linked 分组。

宽度不超过 760 逻辑像素时侧栏折叠并隐藏，按钮以覆盖方式打开。两列卡片决定最小宽度 466，最小高度 420，默认尺寸 1120×760；实际尺寸同时受主题和子控件最小请求约束。

侧栏采用 GtkListBox、navigation-sidebar 与 ListBoxRow，背景、圆角和选中状态交由 libadwaita。导航响应 row-activated，焦点恢复及窗口缩放保持当前分类。底部任务、组件与设置入口共用带外边距的容器。搜索、平台、收藏和自定义分类组合过滤，网格与列表共享选择状态。

Ctrl+F 聚焦搜索，Ctrl+N 添加游戏，Ctrl+Q 退出。快捷键服从相关控件的敏感状态。

## 图标与游戏媒体

rubbris 与 rubbris-symbolic 表达应用身份，用于桌面入口、窗口、托盘和关于信息。游戏默认图标、Banner 占位、空游戏库及游戏配置使用 applications-games-symbolic；Wine 分类使用 application-x-executable-symbolic。应用标识按语义使用，手柄外形不构成通用游戏图标的替代依据。

网格卡片采用 1:1 AspectFrame，外层透明，内部 Box 提供主题 card 阴影，Overlay 裁切圆角图片与文字。悬停阴影和选中轮廓作用于同一正方形表面，网格样式仅匹配直接单元。列表采用横向行布局。

外观面板独立编辑图标、Banner 和逐游戏全图标模式，提供保存及取消。全图标卡片以 cover 图片、底部渐变和前景文字显示，图片不可用时回退普通卡片。游戏类型默认隐藏，可在设置开启。

## 游戏详情

主页默认双击进入详情，可设置为双击启动；右键始终提供查看详情。详情页依次展示 Banner、功能栏、时长统计和预留内容区域。Banner 随滚动渐隐，功能栏到顶保持可见，其余内容继续滚动；功能栏上的滚轮和触控板事件更新同一页面调整量，占位高度在布局阶段同步。

功能栏包含启动、停止、仅 Wine 游戏可见的工具菜单、圆形外观和设置图标按钮。按钮垂直居中并采用主题高度。统计区显示时长和实际配置错误，预留区域用于长页面布局检查。

## 设置、表单与添加流程

辅助窗口使用 AdwWindow、ToolbarView、HeaderBar，关联主窗口并绑定同一 GtkApplication。Escape 关闭窗口并保留实例；隐藏到托盘与退出统一处理主辅窗口。

全局设置和游戏配置采用标题栏 ViewSwitcher、ViewStack 与系统关闭按钮。表单使用 PreferencesPage、PreferencesGroup 和 ActionRow，长内容在正文滚动。游戏配置按信息、Wine、启动、显示与性能、环境分组；Wine 页仅对 Wine 游戏可见，共享库运行时位于游戏信息。

有效编辑经 500 毫秒防抖应用并后台保存，关闭窗口提交有效修改；无效输入页内提示并保留已有配置。新增游戏必填项有效后创建一次，后续编辑更新同一条目。保存失败使用持续可见错误提示。

表单操作嵌入 ActionRow 后缀区域，通过 activatable_widget 支持整行激活，不在 Row 下独立放置普通按钮。该约定覆盖平台导入、组件、安装器、脚本及兼容工具选择；标题栏和详情功能栏按各自容器设计。

Steam/Lutris 导入统一采用来源分组、路径 Row、导入 Row 与右侧导入按钮。Lutris 路径默认基于 ~/.local/share/lutris，填入路径只计算字符串，读取由导入操作触发。兼容工具列表保留手工配置，刷新不替换已选版本。

添加入口通过 Row 选择本地配置、Wine 安装、脚本安装或平台导入。子页面标题反映流程，兼容工具页返回来源页面，错误提示位于公共内容区。主要安装操作使用 suggested-action，Stack 切换服从系统动画设置。

## 分类与命令菜单

分类使用与游戏库一致的侧栏导航行。右键“添加至分类”打开多选 ActionRow 列表，末尾提供新增分类；游戏配置以相同复选行组成下拉多选菜单。独立注册表保存空分类，删除分类只解除归属。

分类管理每行默认显示名称，右侧提供重命名和删除图标。重命名切换输入框及确认图标，Enter 或再次点击确认，Esc 或失焦取消；确认按钮使用主题普通颜色。

主菜单、Wine 工具和卡片右键菜单使用 GMenu、局部 GAction 与 PopoverMenu。上下文菜单及动作组挂在稳定的 GridView/ListView，关闭后延迟解除挂载与执行模型更新，避免条目回收中断操作。

## 任务、日志与反馈

侧栏任务按钮打开独立对话框，boxed-list 中每个运行任务占一行，左侧显示标题和进度，右侧提供日志与终止图标按钮。标题栏历史按钮打开本次会话历史文本面板，组件窗口提供同一任务入口。主窗口不设置底部状态栏。

任务按钮空闲显示任务图标，运行显示圆环：进度已知时显示比例，否则旋转。成功显示绿色圆圈对钩，五秒后恢复普通任务图标；失败显示红色圆圈叹号，十五秒后恢复任务图标并保留红色，打开任务面板清除未读失败染色。普通状态背景透明。

历史包含任务编号、时间、消息及完成结果，关闭任务面板和清空当前日志保留历史，应用退出释放。历史达到一百万字符时保留最近八十万；独立游戏日志另有限制。日志窗口提供复制与清空。

## 主题与验证

颜色、字体、亮暗模式和非活动状态服从系统主题，标题采用相对字号。CSS 限定游戏卡片、侧栏及功能栏的局部样式，避免覆盖整个控件树。

实际尺寸、英文长文本、字体缩放、焦点、文件选择、触控板滚动、托盘及辅助技术行为由人工验证。代码检查只能确认组件和样式配置，不等同完整 HIG 一致性验证。
