# 发布流程

1. 确定发布版本后，同步 `plugin.json`、`package.json` 与 `native/Cargo.toml` 中的版本号；通过 `pnpm install --lockfile-only` 更新 `pnpm-lock.yaml`（若锁文件需要变化）。
2. 本地验证：`pnpm test`、`pnpm run test:src`、`pnpm run typecheck`、`pnpm run test:native`、原生 ABI/HBuilderX 冒烟，以及对应平台的 pack + verify。
3. 提交并推送发行提交，在发行提交上创建轻量标签 `v<version>` 并推送。
4. `.github/workflows/release-plugin.yml` 在六个平台构建原生库、运行适用的冒烟检查、打包并校验；全部成功后发布 Release 并上架市场。
5. 一次性配置（三件套）：
   ```bash
   gh api -X PUT /repos/ootools/otools-appsign/environments/release
   gh secret set XYCLOUD_PAT --env release < config/ps-pro/pat.txt
   gh variable set OTOOLS_PUBLISH_MARKET --body true -R ootools/otools-appsign
   ```
6. 补发不要移动已发布 tag；用 `workflow_dispatch` + `release_tag=v<version>` 重跑。

注意：移动已发布 tag 会让 Release 变成 untagged 草稿，导致市场 packageUrl 失效。原生库由工作流构建，`*.dll`、`*.dylib`、`*.so` 不提交到 Git。
