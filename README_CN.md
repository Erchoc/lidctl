# lidctl

[![Release](https://img.shields.io/github/v/release/Erchoc/lidctl)](https://github.com/Erchoc/lidctl/releases/latest)
[![CI](https://github.com/Erchoc/lidctl/actions/workflows/ci.yml/badge.svg)](https://github.com/Erchoc/lidctl/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

[English](README.md) | [简体中文](README_CN.md) | [llms.txt](llms.txt) | [Agent Skill](skills/lidctl/SKILL.md)

零外部依赖的 macOS 命令行工具（纯 Rust 标准库编写，单二进制约 350 KB），用于：

- 检测 MacBook 当前是否处于**合盖状态**（`AppleClamshellState`）
- 查看与设置**合盖是否休眠**（`pmset disablesleep`）
- 一键设置**合盖不休眠，但保持显示器自动休眠 / 锁屏**
- 监听合盖事件，合上盖子瞬间自动**立即锁屏并熄屏**，同时后台任务持续运行
- 提供结构化 `--json`、语义化退出码与 `--non-interactive`（`sudo -n`）模式，方便脚本与 AI Agent 自动调用

## 安装

### 通过 Homebrew（推荐）

```bash
brew install erchoc/tap/lidctl
```

### 作为 AI Agent Skill 安装

```bash
npx skills add Erchoc/lidctl
```

### 从源码构建

```bash
cargo build --release
cp target/release/lidctl /usr/local/bin/lidctl
```

## 常用命令

```bash
# 1. 查看完整状态（合盖状态、合盖休眠开关、电源、显示器休眠时间、锁屏延迟）
lidctl
lidctl status --json

# 2. 仅检查是否合盖（输出 closed / open；退出码 0=合盖，1=开盖，适合脚本）
lidctl state
lidctl state --json
if lidctl state -q; then echo "已合盖"; fi

# 3. 查看 / 切换合盖休眠开关
lidctl sleep status
lidctl sleep status --json
lidctl sleep off                 # 合盖不休眠（所有电源模式）
lidctl sleep off --scope ac      # 仅插电时合盖不休眠
lidctl sleep on                  # 恢复合盖休眠

# 4. 合盖不休眠 + 保持显示器自动熄屏/锁屏
lidctl keep-awake --display-sleep 5          # 合盖不休眠，5 分钟自动熄屏
lidctl keep-awake -d 5 --scope ac --lock-now # 仅插电模式生效并立即锁屏

# 5. 监听合盖事件：合盖瞬间立即锁屏 + 关闭显示器（后台继续运行）
lidctl watch
lidctl watch --interval 500 --on-close "echo closed"

# 6. 立即锁屏（可选同时熄屏）
lidctl lock
lidctl lock --display-sleep

# 7. 恢复默认休眠行为（放进电脑包前务必执行！）
lidctl restore
```

## 脚本与 AI Agent 非交互模式

修改电源设置（`sleep on/off`、`keep-awake`、`restore`）需要通过 `pmset` 获取 root 权限。在无 TTY 的自动化或 AI Agent 环境中，请加上 `--non-interactive`（`-n`）或设置环境变量 `LIDCTL_NON_INTERACTIVE=1`，确保需要密码时快速失败而不会卡住：

```bash
LIDCTL_NON_INTERACTIVE=1 lidctl keep-awake --display-sleep 5
```

如需免密执行 `pmset`，可通过 `sudo visudo -f /etc/sudoers.d/lidctl` 按需放行（将 `<username>` 替换为你的用户名）：

```text
<username> ALL=(root) NOPASSWD: /usr/bin/pmset -a disablesleep *, /usr/bin/pmset -c disablesleep *, /usr/bin/pmset -b disablesleep *, /usr/bin/pmset -a displaysleep *, /usr/bin/pmset -c displaysleep *, /usr/bin/pmset -b displaysleep *
```

## 工作原理

- **合盖检测**：调用 `/usr/sbin/ioreg -r -k AppleClamshellState -d 4` 解析 `AppleClamshellState`。
- **合盖休眠控制**：调用 `/usr/bin/pmset <-a|-c|-b> disablesleep <0|1>` 与 `displaysleep <minutes>`（非 root 时自动走 `sudo`）。
- **锁屏策略查看**：调用 `/usr/sbin/sysadminctl -screenLock status`。
- **立即锁屏**：通过 `dlopen`/`dlsym` 直接调用系统 `login.framework` 中的 `SACLockScreenImmediate`（无需辅助功能权限，失败时自动回退至 `pmset displaysleepnow`）。

## 散热提醒

> 将 MacBook 放进电脑包或内胆包前，请务必执行 `lidctl restore` 恢复正常合盖休眠，避免在密闭空间内持续运行导致过热和耗电。

## License

[MIT](LICENSE)
