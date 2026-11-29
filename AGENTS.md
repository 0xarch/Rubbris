# Lutris Rebuild

我们需要考虑将 Lutris (./lutris) 使用 Rust 重写。

重写的项目名为 Rubbris 。

技术选型:
- Python (仅用于开发中间过程、开发版本对 Lutris 兼容、极难重写的 Lutris 功能)
- GTK4 （`gtk4-rs`）
- ... （待实际开发中抉择）

架构（实际应以实现中 STRUCTURES.md 为准）:
T1 (运行部分):
- `src/main`: 主程序
T2 (触发部分):
- `src/gui`: GUI 部分
T3 (调度部分):
- `src/game`: 游戏管理
- `src/service`: 平台管理
- `src/runtime`: 运行时、组件管理
T4 (底层部分):
- `src/net`: 网络任务
- `src/process`: 进程管理
- `src/storage`: 本地数据、配置等
- `src/util`: 其他工具函数
T5 (抽象部分):
- `src/types`: 公共结构
- `src/context`: 事件上下文
- `src/task`: 任务管理

实现中应避免向上依赖，如 T2 只能依赖 T2、T3、T4、T5, T3 只能依赖 T3、T4、T5。
主线程运行 GTK/GLib 事件循环，负责 GUI 操作与事件分发。网络、阻塞 I/O 和耗时工作在后台执行，通过任务管理发送进度和结果，由主线程更新 GUI。数据通过上下文传递。

Alpha Milestone:
0.1.0: 基础界面，可执行原生游戏，可桥接 Python
0.1.1: 支持读取 Lutris 中的游戏或导入 Lutris 中的游戏
0.2.0: 支持 Wine、可执行 Wine 游戏，启动功能不再桥接 Python
0.3.0: 提供自动下载组件和运行时功能
0.4.0: 提供 Mangohud 、Gamescope 等功能的支持
0.5.0: 基本功能完全脱离 Python
0.6.0: 支持托盘图标
0.7.0: 界面优化（与用户协作）

Beta Milestone:
0.8.0: 支持自实现的配置存储、游戏保存等
0.9.0: 支持所有 Lutris 支持的启动选项
0.9.5: 支持所有 Lutris 支持的 Wine 功能，如 UMU Proton 等
0.10.0: 界面优化（与用户协作）

Beta 2 Milestone:
Beta 2 Setup: 建立 Git 仓库
0.11.0: 支持直接从本地 Steam 导入游戏
0.12.0: 支持收藏、分类等功能
0.13.0: 支持异步任务、多任务运行

暂时不需要考虑的功能：
- Lutris 账号
- Discord 相关功能
- 除 Steam 外其他的游戏平台相关功能
