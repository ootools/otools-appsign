# 平台与运行时说明

| 后缀 | Rust 原生目标 | zsign 来源 | 说明 |
|---|---|---|---|
| `macos` | aarch64-apple-darwin | 官方 `zsign-macos-arm64.tar.gz` | SHA 固定，CI 校验 |
| `macos-intel` | x86_64-apple-darwin | CI 从锁定源码用 `arch -x86_64 make` 自编译 | 官方发布包没有 x86_64 |
| `windows` | x86_64-pc-windows-msvc | 官方 `zsign-windows-x64.zip` | 本机已实测 |
| `windows-arm` | aarch64-pc-windows-msvc | 复用 Windows x64 二进制 | Windows 11 ARM 的 x64 模拟执行 |
| `linux` | x86_64-unknown-linux-gnu | 官方 `zsign-linux-x86_64.tar.gz` | CI 验证 |
| `linux-arm` | aarch64-unknown-linux-gnu | 官方 `zsign-linux-aarch64.tar.gz` | CI 交叉编译原生库 |

Rust 原生库由 OTools 宿主进程加载，不启动独立网络服务。`resources/zsign/<suffix>/runtime.json` 记录源码 URL、版本、资产名、SHA256 与许可；`scripts/verify-zsign.mjs` 校验二进制格式与摘要。`meta.json` 的 support 标志按实际打包平台生成，不虚报。

本机验证仅覆盖 Windows x64；其余平台由 CI 验证。
