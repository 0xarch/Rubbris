# Rubbris 界面设计约定

## 设计参照

完整官方正文及插图见 [GNOME HIG 离线快照](references/gnome-hig/INDEX.md)，与代码的设计对照及人工验证清单见 [HIG 审查](HIG_AUDIT.md)。产品交互的明确约定优先于通用设计建议。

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

主窗口采用 AdwApplicationWindow、OverlaySplitView 与 ToolbarView，侧栏和主内容各有 Header。侧栏显示 Rubbris；主内容标题栏依次提供侧栏切换、添加、搜索、布局控制与主菜单。图标按钮使用主题平面样式，提供工具提示并保留窗口拖动空间，布局切换使用间距分组。

宽度不超过 760 逻辑像素时侧栏折叠并隐藏，按钮以覆盖方式打开。两列卡片决定最小宽度 466，最小高度 420，默认尺寸 1120×760；实际尺寸同时受主题和子控件最小请求约束。

侧栏采用 GtkListBox、navigation-sidebar 与 ListBoxRow，背景、圆角和选中状态交由 libadwaita。导航响应 row-activated，焦点恢复及窗口缩放保持当前分类。游戏库标题、类型与自定义分类放在独立纵向滚动区；底部任务、组件与设置入口位于滚动区外，共用带外边距的固定容器。标签单行省略并提供完整文本提示，避免长名称扩大侧栏最小宽度。侧栏最大宽度按窗口计算：并排模式不超过窗口的 30%、主内容两列卡片预留后的剩余宽度及 320 逻辑像素；覆盖模式不超过窗口的 70% 及 320，侧栏最低宽度为 200。搜索、平台、收藏和自定义分类组合过滤，网格与列表共享选择状态。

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

全局设置和游戏配置采用标题栏 ViewSwitcher、ViewStack 与系统关闭按钮。表单使用 PreferencesPage、PreferencesGroup 和 ActionRow，长内容在正文滚动。游戏配置分为信息、Wine 和高级页；Wine 页仅对核心 Wine 游戏可见。高级页集中呈现插件共享配置覆盖、运行时、启动、显示工具和环境变量，插件游戏默认遵循全局设置。

有效编辑经 500 毫秒防抖应用并后台保存，关闭窗口提交有效修改；无效输入页内提示并保留已有配置。新增游戏必填项有效后创建一次，后续编辑更新同一条目。保存失败使用持续可见错误提示。

持续启用/禁用的偏好、功能和插件状态使用原生 SwitchRow，分类多选、收藏归属及风险授权确认使用 CheckButton。默认/启用/禁用的三态配置使用下拉选择，保留未指定语义。插件声明式字段通过 switch 和 checkbox 区分开关与复选，JSON 值保持布尔类型。

表单操作嵌入 ActionRow 后缀区域，通过 activatable_widget 支持整行激活，不在 Row 下独立放置普通按钮。该约定覆盖平台导入、组件、安装器、脚本及兼容工具选择；标题栏和详情功能栏按各自容器设计。

Steam/Lutris 导入统一采用来源分组、路径 Row、导入 Row 与右侧导入按钮。Lutris 路径默认基于 ~/.local/share/lutris，填入路径只计算字符串，读取由导入操作触发。兼容工具列表保留手工配置，刷新不替换已选版本。

添加入口通过 Row 选择本地配置、Wine 安装、脚本安装或平台导入。子页面标题反映流程，兼容工具页返回来源页面，错误提示位于公共内容区。主要安装操作使用 suggested-action，Stack 切换服从系统动画设置。

## 分类与命令菜单

分类使用与游戏库一致的侧栏导航行。右键“添加至分类”打开多选 ActionRow 列表，末尾提供新增分类；游戏配置以相同复选行组成下拉多选菜单。独立注册表保存空分类，删除分类只解除归属。

分类管理每行默认显示名称，右侧提供重命名和删除图标。重命名切换输入框及确认图标，Enter 或再次点击确认，Esc 或失焦取消；确认按钮使用主题普通颜色。

主菜单、Wine 工具和卡片右键菜单使用 GMenu、局部 GAction 与 PopoverMenu。上下文菜单及动作组挂在稳定的 GridView/ListView，关闭后延迟解除挂载与执行模型更新，避免条目回收中断操作。

## 任务、日志与反馈

侧栏任务按钮打开独立对话框，boxed-list 中每个运行任务占一行，左侧显示标题和进度，右侧提供日志与终止图标按钮。标题栏历史按钮打开本次会话历史文本面板，组件窗口提供同一任务入口，并镜像侧栏的进度、完成、失败和确认状态。主窗口不设置底部状态栏。

任务按钮空闲显示任务图标，运行显示圆环：进度已知时显示比例，否则旋转。成功显示绿色圆圈对钩，五秒后恢复普通任务图标；失败显示红色圆圈叹号，十五秒后恢复任务图标并保留红色，打开任务面板清除未读失败染色。普通状态背景透明。

历史包含任务编号、时间、消息及完成结果，关闭任务面板和清空当前日志保留历史，应用退出释放。历史达到一百万字符时保留最近八十万；独立游戏日志另有限制。日志窗口提供复制与清空。

## 主题与验证

颜色、字体、亮暗模式和非活动状态服从系统主题，标题采用相对字号。CSS 限定游戏卡片、侧栏及功能栏的局部样式，避免覆盖整个控件树。

实际尺寸、英文长文本、字体缩放、焦点、文件选择、触控板滚动、托盘及辅助技术行为由人工验证。代码检查只能确认组件和样式配置，不等同完整 HIG 一致性验证。

## 插件设置与自适应表单

插件总览只显示独立的原生启用 SwitchRow 与设置入口，启用状态按插件 ID 存储并明确提示重启生效。单插件设置使用同窗口导航，共享设置按模拟器键分组、按需展开，启动设置提供该模拟器统一运行时、显示工具和环境；启用与选项使用独立容器和数据命名空间。禁用插件的设置内容不可编辑，启用行保持可操作。

插件游戏字段由独立 PreferencesGroup 直接管理，避免通过普通 Box 嵌套 Row 丢失列表样式。插件文本使用 EntryRow，多项静态选择使用 ComboRow，两项互斥选项使用 ToggleGroup；授权确认保留复选框。字段 Row 的宽度取决于内容和容器，不统一指定固定后缀宽度。文件路径使用行内选择按钮，核心路径与可搜索选择使用单个后缀入口。

全局与游戏设置在窄宽度把 ViewSwitcher 放在底部。详情页 Header 展示返回与游戏标题，搜索和布局切换只属于游戏库。组件与模拟器管理在同一窗口中使用 ViewSwitcher 分页，组件来源及版本使用原生 ComboRow，刷新为行内平面图标按钮。组件页不显示独立底部进度条。相关工具窗口隐藏来源并支持返回，任务、日志和历史保持独立入口。

## 任务反馈与辅助技术

模拟器进度和取消就近显示，面板保留完成、取消和错误反馈。删除版本确认明确目标、目录和保留范围。取消不产生新的失败标记，已有未读失败仍需确认。任务按钮和自绘进度提供等价可访问文字。

键盘菜单键、Shift+F10、右键和触控长按调用相同卡片菜单；辅助窗口使用 Esc/Ctrl+W，详情支持 Alt+Left。菜单提供助记键和快捷键帮助。字号使用相对值，高对比模式采用明确边框与文字背景；实际读屏、主题和触控效果由人工验证。

## 托盘与简洁反馈

托盘 tooltip 仅显示 Rubbris。菜单直接列出游戏，点击后通过稳定 game_id 向主线程提交启动请求；运行中的条目不可用。主线程复用进程监督、重复运行与共享 prefix 检查，菜单顺序变化不改变启动目标。游戏列表及可用状态以轻量快照更新，禁用托盘不创建 StatusNotifierItem 实例。

全局设置省略托盘连接状态常驻文字，Wine 设置省略兼容工具扫描数量及说明行。启动模式与双击行为使用 ToggleGroup，配置仍保存原有稳定值。libadwaita 1.7 及以上通过 GtkBuilder 创建原生 AdwToggleGroup，旧版使用主题感知的分段按钮兼容实现，保留 GTK 4.8/libadwaita 1.4 构建基线。

## 游戏与共享配置的边界

ROM、镜像、机型和明确指定的配置文件属于游戏默认信息页。模拟器程序、固件目录、显示偏好及通用运行时从全局插件设置读取；相同模拟器的多个硬件类型共用同一设置键。游戏“高级”页保留覆盖能力，以独立开关区分模拟器共享选项覆盖与通用启动覆盖，未开启时禁用相应控件。

原生模拟器使用自身常规目录，独立目录属于显式单游戏配置。中间开发存储结构不提供适配，按当前插件字段声明解释数据。

## 不可用游戏与手动排序

游戏记录在插件禁用或缺失时保持可见，卡片右上角使用带背景的红色叹号警告，悬停和详情页给出具体原因；类型名保留已发现插件清单中的名称。不可启动的游戏禁用启动按钮与托盘入口，恢复插件支持后正常使用。

网格和列表条目可拖放移动到目标条目位置，使用稳定 game_id 定位；游戏库数组顺序直接保存。过滤只决定可见拖放端点，隐藏条目的相对顺序保持。上下文菜单的上移/下移提供键盘替代入口。运行会话、安装等管理任务进行时拒绝重排，避免基于索引的计时和结果应用指向其他记录；选择和打开的编辑记录按 ID 恢复。

插件首次配置仅启用 Steam，用户明确保存的启用/禁用状态优先。模拟器需要显式启用相应插件与依赖并重启。
