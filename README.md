# AppSign (otools-appsign)

独立 OTools 插件：给开发者的本地 IPA 重签名工具箱。基于开源 **zsign** 引擎，支持证书管理、Apple ID 账户管理、证书签名与 ad-hoc 签名。

## 功能

- **签名**：选 IPA → 选 p12 + 描述文件（或 ad-hoc）→ 本地签名 → 输出 IPA。可覆盖 Bundle ID / 名称 / 版本 / 最低系统版本，移除扩展与 Watch App，开启文件访问。
- **证书管理**：导入 `.p12`/`.pfx` 与 `.mobileprovision`，查看到期时间与 Team ID，调用 zsign 检查证书状态，删除。
- **Apple ID 管理**：账户增删改，凭据存系统钥匙串（不可用时降级到 0600 本地文件）；v0.1 提供本地凭据预检，在线 Apple 验证标记为实验性并在 v0.2 接入 isideload。
- **HBuilderX 友好**：自动扫描 `unpackage/debug` / `dist/debug` 下的 `iOS_debug*.ipa`，读取项目 `manifest.json` 显示应用名与 AppID，选基座后一键制作（默认另存 `iOS_debug_signed.ipa`，可覆盖原包）。
- **本地优先**：IPA 只在临时副本上签名，原始文件不被修改；不上传 IPA 或凭据到任何服务器。

## 开发

```bash
npm install
npm run dev          # http://127.0.0.1:6581
npm run typecheck
npm test             # 脚本单测
npm run test:src     # 前端纯逻辑单测
npm run build
```

sidecar：

```bash
cargo test --manifest-path service/Cargo.toml
node scripts/build-service.mjs windows
node scripts/fetch-zsign.mjs windows   # 下载并校验 Windows x64 zsign
npm run smoke                          # 无宿主端到端冒烟（ad-hoc 签名 fixture IPA）
npm run smoke:hbx                      # HBuilderX 基座发现 + 一键制作冒烟
```

## 打包与校验

```bash
npm run build
node scripts/pack-plugin.mjs --platforms windows --per-platform
node scripts/verify-plugin.mjs dist-pack/windows
node scripts/smoke-package.mjs windows
```

`.oplg` 是扁平 ZIP：`plugin.json`、`logo.svg`、`dist/**`、`bin/appsignd-<suffix>`、`resources/zsign/<suffix>/**`。

## 发布

tag `v<version>` 触发 `.github/workflows/release-plugin.yml`，六平台分包后发布 Release 并上架市场。需要 `release` environment、`XYCLOUD_PAT` secret 与 `OTOOLS_PUBLISH_MARKET` variable。详见 `docs/RELEASE.md`。

## 许可

GPL-3.0-or-later；zsign 与 isideload 为 MIT，声明见 `THIRD_PARTY_NOTICES.md`。

