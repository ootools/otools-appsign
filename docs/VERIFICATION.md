# 验证记录

## 本机（Windows x64，2026-11-28）

- `cargo test --manifest-path service/Cargo.toml`：5 passed。
- `npm test`：25 passed（含重复 JSON 键、大小写别名、release-policy、booleanInput 等加固校验）。
- `npm run test:src`：8 passed。
- `npm run typecheck` / `npm run build`：通过。
- `node scripts/fetch-zsign.mjs windows`：下载并按上游 SHA256SUMS 校验 `zsign-windows-x64.zip`。
- `node scripts/build-service.mjs windows`：生成 `bin/appsignd-windows.exe`（约 2.4 MB）。
- `node scripts/smoke-appsignd.mjs windows`：握手 → status → settings → certs/accounts → inspect（fixture bundleId=`com.example.fixture`）→ ad-hoc 签名 → 轮询任务到 done → 校验输出 IPA 结构 → close，全部通过。
- `node scripts/pack-plugin.mjs --platforms windows --per-platform` + `verify-plugin.mjs` + `smoke-package.mjs`：11 个 ZIP 条目，CRC 与 SHA256SUMS 全部通过，support 标志如实。

fixture 使用 `resources/zsign/macos/zsign`（合法 arm64 Mach-O）作为待签可执行文件，由 `scripts/fetch-zsign.mjs macos` 获取；本机未验证 macOS / Linux sidecar 运行，由 CI 覆盖。

`node scripts/smoke-hbuilderx.mjs windows`：构造 DemoApp(unpackage/debug) 与 CliApp(dist/debug) 两个项目，扫描得到 3 个基座（custom / sdk / standard_copy），manifest.json 的 appid/appname 读取正确；对 custom 一键 ad-hoc 签名到 `iOS_debug_signed.ipa`，任务 done，产物 ZIP 校验通过。

## 接口

见 `service/src/api.rs` 路由表；所有请求需 Bearer token + 精确 Origin，GET/SSE 支持 `?access_token=`。

## 已知限制

- Apple ID 在线验证未接入 GSA SRP（v0.1 仅本地凭据预检，返回 `unsupported`）；完整自动签名留 v0.2。
- windows-arm 使用 x64 zsign 走系统模拟。
- 非 zh-CN/en-US 语种目前与 en-US 同文案，待补翻译。

