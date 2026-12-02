# 验证记录

## 本机 Windows x64（2026-12-02）

- `pnpm install --frozen-lockfile`：通过，pnpm-lock.yaml 与 package.json 一致。
- `pnpm test`：43 passed。
- `pnpm run test:src`：11 passed。
- `pnpm exec vue-tsc --noEmit --pretty false`：通过。
- `pnpm run build`：通过，Vite 生成生产前端资源。
- `cargo test --locked --manifest-path native/Cargo.toml`：14 passed，1 ignored（子进程 fixture 由取消测试调用）。
- `node scripts/build-native.mjs windows`：构建 Windows DLL，1,111,040 bytes。
- `node scripts/smoke-native.mjs windows`：经真实 invoke/free ABI 检查状态、读取 fixture IPA、执行 ad-hoc 签名并验证输出 ZIP，全部通过。
- `pnpm run smoke:hbx`：发现 3 个基座并完成 HBuilderX 一键 ad-hoc 签名冒烟。
- `node scripts/pack-plugin.mjs --platforms windows --per-platform`、`verify-plugin.mjs`、`smoke-package.mjs`：11 个 ZIP 条目通过 CRC、SHA256、清单、原生库与 zsign 运行时校验；support 标志只声明 Windows。
- Release 工作流静态回归测试：确认使用冻结 pnpm 锁文件、原生 Cargo crate、ABI/HBuilderX 冒烟及六平台包校验，不再调用旧 HTTP 服务构建脚本。

## 跨平台

本机只运行 Windows x64 原生库与打包冒烟。macOS arm64/x86_64、Windows ARM64、Linux x64/ARM64 的原生构建和实际运行仍需由 `.github/workflows/release-plugin.yml` 对应 CI runner 验证；跨架构目标只执行可用的构建及包校验步骤。

## 接口

Rust 命令分发与 FFI 入口见 `native/src/commands.rs`、`native/src/ffi.rs` 和 `native/src/lib.rs`。前端通过宿主适配的 `invoke` 调用，不使用 HTTP 或单独服务进程。

## 已知限制

- Apple ID 在线验证未接入 GSA SRP（v0.1 仅本地凭据预检，返回 `unsupported`）；完整自动签名留 v0.2。
- Windows ARM 继续使用 x64 zsign 进行模拟执行。
- 非 zh-CN/en-US 语种目前与 en-US 同文案，待补翻译。
