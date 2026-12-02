# AppSign Native Plugin Implementation Plan

> **Execution note:** The migration is locally validated; the requested v0.1.1 release is gated on the six-platform workflow passing.

**Goal:** Replace the appsignd HTTP sidecar with an in-process Rust native plugin without changing the signing, certificate, account or HBuilderX workflows.

**Architecture:** Move reusable Rust business modules into native/, add the existing OTools invoke/free C ABI, and route the Vue client through the SDK-adapted official Tauri invoke API. Retain zsign as a bundled signing executable, but remove the sidecar executable, loopback listener, HTTP router, bearer sessions and CORS entirely.

**Tech Stack:** Rust 2021 cdylib/rlib, Tokio, serde_json, Vue, TypeScript, otools-plugin-sdk, Node test runner, Python ctypes for real native ABI smoke tests.

## Design and constraints

- The user selected a native dynamic library rather than either retaining HTTP or introducing a new subprocess RPC protocol.
- The host already provides invokeNative/native invocation and pluginDir/pluginDataDir context. Do not change the host or create another transport.
- Use native lifecycle shutdown negotiation and wait for signing children to terminate before reporting success. Closing a view cancels its tasks without permanently disabling the loaded plugin.
- New installs use the supplied plugin data directory; existing legacy accounts/certificates/secrets keep their original directory and keyring namespace. Do not move or overwrite credentials.
- zsign resolves from pluginDir/resources/zsign/<platform>, never the host executable directory or DLL cache.
- Keep official @tauri-apps imports in frontend code; SDK aliases provide plugin routing. Normalize native result envelopes and string errors centrally.
- Keep file selection host-native and real-path based; no browser file-input fallback.
- Use pnpm locally. Do not commit compiled libraries. Verify only this plugin and the corresponding generic publishing integration, not the full OTools workspace.
- Existing work from the earlier startup fix is retained where still relevant. HTTP-specific fixes/tests become obsolete with the removed transport.

## Review focus

- Invalid FFI input or a native panic must return a bounded error and not unwind into the host.
- Old data, non-ASCII paths and missing/mismatched package context must not corrupt storage or accidentally resolve the host's resources.
- Cancellation/shutdown during a long signing child must finish promptly; reopening the view must still work.
- Native errors and both wrapped/unwrapped SDK results must behave consistently without any fetch calls or sidecar capability.
- Six-platform packages must contain the right DLL/dylib/so and executable architecture; no old appsignd binary or HTTP runtime may remain.

## Tasks

- [x] 1. Add failing native-client and package contract tests, then migrate the Vue client/adapter/store to SDK native commands. Keep the UI unchanged and stop polling on disposal.
- [x] 2. Move Rust business modules to native/, add ABI/context/dispatch/lifecycle modules, remove HTTP/SSE modules and dependencies, and add failing/passing tests for dispatch, resource paths, ABI and shutdown. Keep signing job cancellation functional.
- [x] 3. Replace sidecar build/pack/verify/smoke scripts with native-library equivalents. Cover platform/library validation with tests. Update release workflow and check otools-publish generic native discovery/staging compatibility.
- [x] 4. Update docs and package metadata; run plugin script/source tests, vue-tsc, native Rust tests, Windows ABI signing/HBuilderX smoke tests, local pack+verify, and prepare six-platform release CI.

## Execution ledger

- Baseline: only the previous startup fixes are pending in this plugin; the host has an unrelated .workbuddy/memory/MEMORY.md modification, which must stay untouched.
- Ruling: implement directly as requested; the native-vs-sidecar approach was already explicitly chosen in the conversation.
- Ruling: retain the existing release version while implementing the architecture migration; after local verification, use patch version v0.1.1 and let the six-platform workflow gate publication.

- Ruling: publish patch release v0.1.1 because v0.1.0 is already tagged and the migration preserves user-facing workflows; the tag-triggered workflow gates publication on all six package jobs passing.
- Validation: local Windows x64 ABI, HBuilderX and package checks passed; non-Windows and cross-architecture runners remain to be validated by release CI.
