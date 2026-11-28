# 发布流程

1. 同步版本号：`plugin.json`、`package.json`、`service/Cargo.toml`。
2. 本地验证：`npm test`、`npm run test:src`、`npm run build`、`cargo test`、`npm run smoke`、pack + verify。
3. 提交推送 main，在发行提交上打轻量标签 `v<version>` 并推送。
4. 工作流 `release-plugin.yml` 六平台构建、冒烟、打包、校验后发布 Release（tag 同名）并上架市场。
5. 一次性配置（三件套）：
   ```bash
   gh api -X PUT /repos/ootools/otools-appsign/environments/release
   gh secret set XYCLOUD_PAT --env release < config/ps-pro/pat.txt
   gh variable set OTOOLS_PUBLISH_MARKET --body true -R ootools/otools-appsign
   ```
6. 补发不要移动已发布 tag；用 `workflow_dispatch` + `release_tag=v<version>` 重跑。

注意：移动已发布 tag 会让 Release 变成 untagged 草稿，导致市场 packageUrl 失效。
