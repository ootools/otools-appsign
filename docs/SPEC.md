# otools-appsign 规格

## 一句话

给开发者的本地 IPA 重签名插件：证书管理、Apple ID 账户管理、ad-hoc 与证书签名。

## 目标 / 非目标

- 目标：选 IPA → 选证书与描述文件（或 ad-hoc）→ 本地签名 → 输出 IPA；证书导入/检查/删除；Apple ID 账户安全存储与尽力登录验证。
- 非目标（v0.1）：设备注册、证书/描述文件自动创建、安装到设备、后台续签。这些进入 v0.2（isideload 路线）。
- 反目标：不上传 IPA 或凭据到任何第三方服务；不修改用户原始 IPA。

## 架构

- 前端：Vue 3 + Vite + TypeScript；通过官方 Tauri `invoke` API 和 `otools-plugin-sdk` 适配访问宿主插件运行时。
- Rust 后端：`native/` 编译为 `cdylib`，由宿主加载；使用 `invoke/free` ABI 处理命令，不启动 `appsignd` 子进程、HTTP 监听器、Bearer 会话或 CORS 服务。
- 签名引擎：zsign（MIT）作为平台工具随包提供，由原生后端直接启动；IPA 和凭据不会上传。
- 数据目录：新安装优先使用宿主注入的插件数据目录；若发现旧数据则保留旧目录与钥匙串命名空间，避免迁移时覆盖凭据。
- 资源解析：zsign 从插件目录下的 `resources/zsign/<platform>` 定位，不依赖宿主可执行文件目录。
- 六平台分包；macOS x86_64 由 CI 交叉编译 zsign，Windows ARM 使用 x64 zsign 模拟执行。

## 接口契约

原生命令和 ABI 见 `native/src/commands.rs` 与 `native/src/lib.rs`；打包验证见 `docs/VERIFICATION.md`。

## 打包与发布

`plugin.json` 声明 `native.enabled`；平台原生库随 `.oplg` 一同打包。Release 标签为 `v<version>`，market 发布配置见 `docs/RELEASE.md`。

## 开放问题

v0.2 自动签名的 anisette 提供方与设备 UDID 获取方式。

## 实测记录

见 `docs/VERIFICATION.md`。
