# AppSign (otools-appsign)

独立 OTools 插件：给开发者的本地 IPA 重签名工具箱。基于开源 **zsign** 引擎，支持证书管理、Apple ID 账户管理、证书签名与 ad-hoc 签名。Rust 业务逻辑由 OTools 宿主进程内加载的原生插件提供，不启动独立 HTTP 服务。

## 功能

- **签名**：选 IPA → 选 p12 + 描述文件（或 ad-hoc）→ 本地签名 → 输出 IPA。可覆盖 Bundle ID / 名称 / 版本 / 最低系统版本，移除扩展与 Watch App，开启文件访问。
- **证书管理**：导入 `.p12`/`.pfx` 与 `.mobileprovision`，查看到期时间与 Team ID，调用 zsign 检查证书状态，删除。
- **Apple ID 管理**：账户增删改，凭据存系统钥匙串（不可用时降级到 0600 本地文件）；v0.1 提供本地凭据预检，在线 Apple 验证标记为实验性并在 v0.2 接入 isideload。
- **HBuilderX 友好**：自动扫描 `unpackage/debug` / `dist/debug` 下的 `iOS_debug*.ipa`，读取项目 `manifest.json` 显示应用名与 AppID，选基座后一键制作（默认另存 `iOS_debug_signed.ipa`，可覆盖原包）。
- **本地优先**：IPA 只在临时副本上签名，原始文件不被修改；不上传 IPA 或凭据到任何服务器。zsign 仍作为本机工具随插件打包。

## 开发

```bash
pnpm install
pnpm run dev          # http://127.0.0.1:6581
pnpm run typecheck
pnpm test             # 脚本单测
pnpm run test:src     # 前端纯逻辑单测
pnpm run test:native  # Rust 原生插件单测
pnpm run build
```

编译当前平台原生库并执行本地 ABI 冒烟：

```bash
node scripts/fetch-zsign.mjs windows
pnpm run build:native
pnpm run smoke         # 原生 invoke/free ABI 与 ad-hoc 签名
pnpm run smoke:hbx     # HBuilderX 基座发现与一键制作
```

## 打包与校验

```bash
pnpm run build
node scripts/pack-plugin.mjs --platforms windows --per-platform
node scripts/verify-plugin.mjs dist-pack/windows
node scripts/smoke-package.mjs windows
```

`.oplg` 是扁平 ZIP，包含 `plugin.json`、`logo.svg`、`dist/**`、对应平台的 `lib/<Windows.dll|macOS.dylib|Linux.so>` 与 `resources/zsign/<platform>/**`；不包含 `appsignd` 可执行文件或 HTTP 服务。

## 发布

tag `v<version>` 触发 `.github/workflows/release-plugin.yml`，六平台分包后发布 Release 并上架市场。需要 `release` environment、`XYCLOUD_PAT` secret 与 `OTOOLS_PUBLISH_MARKET` variable。详见 `docs/RELEASE.md`。

## 许可

GPL-3.0-or-later；zsign 与 isideload 为 MIT，声明见 `THIRD_PARTY_NOTICES.md`。
