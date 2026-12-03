# 插件依赖

插件依赖描述可调用的另一个插件，外部程序和运行资源由对应提供者管理。RetroArch 插件、retroarch 程序与 Libretro 核心是三个独立对象：平台插件依赖 RetroArch 插件提供的服务，RetroArch 插件负责检查程序和核心文件。

## 清单

插件 manifest 的 dependencies 数组包含 id、version、optional 和 services，version 使用 SemVer 约束。被依赖者在顶层 services 数组声明可供其他插件调用的方法，方法名以 services. 开头。

Atari 通过以下依赖复用 RetroArch 的 Libretro 服务：

```json
{
  "dependencies": [
    {
      "id": "org.rubbris.retroarch",
      "version": "^1.0",
      "optional": true,
      "services": ["services.libretro.prepare"]
    }
  ]
}
```

Atari 2600/7800/Lynx/Jaguar 类型在 game_types 的 requires 中列出 org.rubbris.retroarch，使该类型仅在依赖可用时注册。Atari800 与 Hatari 不声明这一 requires，独立运行。依赖 ID 必须已在 dependencies 中声明。

必需依赖缺失、禁用、握手失败、版本不符或缺少声明服务会使整个依赖者不可用。可选依赖问题显示在插件设置中，依赖者自身保持可用，关联类型不注册。已有相关游戏记录保留，启动和类型动作不可绕过依赖检查。

## 解析与生命周期

发现时解析清单并校验版本，必需依赖按拓扑顺序握手，循环依赖拒绝执行。一个插件 ID 只有一个选定版本；重复安装沿用冲突处理，不自动选择“最高版本”。依赖者只接受版本范围及所需服务同时匹配的目标。

启用不自动启用依赖，安装不自动联网下载依赖。启用和禁用按现有设置在重启后生效；重启重新解析整个依赖图，必需依赖的不可用状态传播至依赖者。插件代码的更新仍要求退出应用。

## 服务调用

插件通过宿主回调访问已声明的依赖，不能借此调用目标的任意内部方法：

```json
{
  "jsonrpc": "2.0",
  "id": "prepare-retroarch",
  "method": "host.plugins.call",
  "params": {
    "plugin_id": "org.rubbris.retroarch",
    "method": "services.libretro.prepare",
    "params": {"core": "stella", "content": "/games/example.a26"}
  }
}
```

宿主验证依赖声明、版本、目标可用状态和双向服务声明，再为目标建立独立控制连接并握手。服务响应以原回调 ID 返回；依赖者可把得到的计划转换为自己的 launch.prepare 响应，最终游戏由宿主管理一次启动和计时。游戏记录仍归属 Atari，不复制成 RetroArch 游戏。

服务请求默认超时六十秒，沿用原任务取消标志和有界 RPC 队列。调用链最多八层，重复插件 ID 立即拒绝，避免可选依赖组成运行期调用环。每条调用链结束释放连接，游戏进程由宿主独立监督。

services.libretro.prepare 接受 core、content、emulator、core_directory、config、config_directory、fullscreen、verbose 和 system_directory，返回 LaunchPlan；也接受 data 对象包装。core 可为绝对库路径或搜索目录中的 basename。插件包版本与服务参数语义共同维护，破坏性接口调整需要不兼容的版本或新服务名称。

## 权限与验证

依赖声明限制宿主转发接口，不隔离具有用户级文件和程序权限的插件。插件仍属于可信本机代码。

终端临时样本覆盖必需与可选依赖、版本范围、服务缺失、禁用与失败传播、拓扑顺序、循环拒绝、类型门控，以及实际独立进程服务回调。GUI 的提示及重启行为由人工验证。
