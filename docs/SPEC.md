# otools-appsign 规格

## 一句话
给开发者的本地 IPA 重签名插件：证书管理、Apple ID 账户管理、ad-hoc 与证书签名。

## 目标 / 非目标
- 目标：选 IPA → 选证书与描述文件（或 ad-hoc）→ 本地签名 → 输出 IPA；证书导入/检查/删除；Apple ID 账户安全存储与尽力登录验证。
- 非目标（v0.1）：设备注册、证书/描述文件自动创建、安装到设备、后台续签。这些进入 v0.2（isideload 路线）。
- 反目标：不上传 IPA 或凭据到任何第三方服务；不修改用户原始 IPA。

## 已拍板方案
- 签名引擎：zsign（MIT），本地 sidecar 调用，平台二进制随包。
- 后端：Rust/axum sidecar `appsignd`，stdio 握手 + loopback HTTP + Bearer token。
- 前端：Vue 3 + Vite + TS，自持主题令牌，9 语言 i18n。
- 六平台分包；macOS x86_64 由 CI 自编译 zsign，windows-arm 复用 x64（Windows ARM 模拟）。

## 接口契约
见 `docs/VERIFICATION.md` 与 `service/src/api.rs`。

## 架构
`plugin.json` → `src/`（Vue UI + host 适配）→ `service/`（Rust sidecar）→ `resources/zsign/<platform>/`。

## 打包与发布
`packageMode=1`，Release 标签 `v<version>`，market 三件套见 `docs/RELEASE.md`。

## 开放问题
v0.2 自动签名的 anisette 提供方与设备 UDID 获取方式。

## 实测记录
见 `docs/VERIFICATION.md`。
