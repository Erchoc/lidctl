# lidctl

零外部依赖的 macOS 命令行工具（纯 Rust 标准库编写），用于：

- 检测 MacBook 当前是否处于**合盖状态**（`AppleClamshellState`）
- 查看与设置**合盖是否休眠**（`pmset disablesleep`）
- 一键设置**合盖不休眠，但保持显示器自动休眠 / 锁屏**
- 监听合盖事件，合上盖子瞬间自动**立即锁屏并熄屏**，同时后台任务持续运行

## 安装

### 通过 Homebrew（推荐）

```bash
brew install erchoc/tap/lidctl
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
if lidctl state -q; then echo "已合盖"; fi

# 3. 查看 / 切换合盖休眠开关
lidctl sleep status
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

## 工作原理

- **合盖检测**：调用 `/usr/sbin/ioreg -r -k AppleClamshellState -d 4` 解析 `AppleClamshellState`。
- **合盖休眠控制**：调用 `/usr/bin/pmset <-a|-c|-b> disablesleep <0|1>` 与 `displaysleep <minutes>`（非 root 时自动走 `sudo`）。
- **锁屏策略查看**：调用 `/usr/sbin/sysadminctl -screenLock status`。
- **立即锁屏**：通过 `dlopen`/`dlsym` 直接调用系统 `login.framework` 中的 `SACLockScreenImmediate`（无需辅助功能权限，失败时自动回退至 `pmset displaysleepnow`）。

## 发布新版本

1. 更新 `Cargo.toml` 中的 `version`
2. 推送 Git tag：
   ```bash
   git tag v0.1.0
   git push origin v0.1.0
   ```
3. GitHub Actions 会自动编译 `lidctl-macos-universal` 并创建 Release；`erchoc/homebrew-tap` 的 `bump-formulae` 工作流会自动同步版本号与 SHA256。
