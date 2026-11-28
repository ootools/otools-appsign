# Upstream references

This plugin is a clean-room implementation for the OTools desktop runtime. It
references, but does not vendor, the following projects:

- **zsign** (MIT) — cross-platform IPA re-signing engine. Its released binaries
  are downloaded and verified by `scripts/fetch-zsign.mjs`.
- **geekIpa** / **Feather** — UI pattern references only (apps / certificates /
  accounts layout, temporary-copy principle, expiry badges, staged dangerous
  actions). No source copied.
- **AltSign / SideStore / isideload** — Apple ID authentication protocol
  references for the future v0.2 auto-signing feature. v0.1 only uses
  best-effort login validation.

Licenses and exact source URLs/hashes are tracked in `runtime-source-lock.json`.
