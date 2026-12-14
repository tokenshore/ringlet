# AGENTS.md

ringlet is one CLI for all your coding agents: it manages agent profiles, credentials, providers, a routing proxy and usage/cost tracking through a local daemon, with an embedded web UI.

## Commands

Rust edition 2024, so Rust 1.85 or newer. These are the commands CI runs (`.github/workflows/ci.yml`):

```
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace --release
```

Known breakage: clippy fails on current stable because of `result_large_err` in `crates/ringlet/src/daemon/handlers/profiles.rs` (#2). Until that is fixed, make sure your change adds no new clippy warnings.

Other useful commands:

- `cargo xtask api-types`: regenerate `ringlet-ui/src/api/generated.ts` from `crates/ringlet-core/typescript/api-types.ts`; `cargo xtask api-types --check` verifies it
- `./scripts/generate-registry.sh`: regenerate `manifests/registry.json` after editing anything in `manifests/`
- Web UI: `cd ringlet-ui && npm ci && npm run type-check && npm run build` (not run in CI yet)
- Desktop GUI: the `gui` Cargo feature of `crates/ringlet` builds the Tauri app (`crates/ringlet/tauri.conf.json`)

## Project layout

- `crates/ringlet/`: the `ringlet` binary: CLI (`src/main.rs`, `src/commands/`), daemon (`src/daemon/`: HTTP API, proxy, usage, registry client, terminal sessions), table output (`src/output.rs`), optional Tauri GUI (`src/gui/`)
- `crates/ringlet-core/`: shared types for agents, profiles, providers, proxy, usage and RPC, plus the canonical TypeScript API contract (`typescript/api-types.ts`)
- `crates/ringlet-scripting/`: Rhai scripting engine used to configure agents
- `crates/xtask/`: dev and release tasks (`cargo xtask ...`)
- `ringlet-ui/`: Vue 3 + TypeScript web UI
- `manifests/`: agent and provider manifests, Rhai scripts and `registry.json` served to the daemon's registry sync
- `crates/ringlet/manifests/`: built-in copies of the agent and provider manifests, embedded with `include_str!`; keep them identical to `manifests/`
- `docs/`: design docs; `documentation/`: MkDocs user site
- `packaging/`, `scripts/release/`, `release.sh`, `release.toml`, `install.sh`: packaging and release tooling

## Conventions

- Global `--json` flag: results are printed as JSON; on error the CLI prints `{"error": "<message>"}` to stdout and exits `1` (`crates/ringlet/src/main.rs`, end of `main`). Without `--json`, errors go to stderr as `Error: ...`.
- The UI and daemon share types through `ringlet-core`. Change `crates/ringlet-core/typescript/api-types.ts`, then run `cargo xtask api-types`; never edit `generated.ts` by hand.
- When you edit a manifest or script, update both manifest copies and regenerate `registry.json`.
- Tests live in `#[cfg(test)]` modules next to the code.
- Commit messages: a short type prefix and summary (`feat: add MiniMax provider support`), a body, and `Closes #N`, as in the example in `documentation/docs/contributing.md`.

## What not to touch

- `Cargo.lock` and `ringlet-ui/package-lock.json`, except when you add or change a dependency on purpose.
- Generated or built files: `ringlet-ui/src/api/generated.ts` (use `cargo xtask api-types`), `crates/ringlet/gen/` (Tauri schemas), `crates/ringlet/ui-dist/` and `ringlet-ui/dist/` (built UI bundles).
- Release and publishing: `release.sh`, `release.toml`, `scripts/release/`, `scripts/bump-version.sh`, `packaging/`, `crates/xtask` release commands, and the `release.yml`, `build-binaries.yml` and `publish-*.yml` workflows. These need maintainer credentials.
- README claims: open an issue instead.

## Picking work

- Start with issues labelled `agent-ready`: https://github.com/tokenshore/ringlet/issues?q=is%3Aissue+is%3Aopen+label%3Aagent-ready
- Project board: https://github.com/orgs/tokenshore/projects/1
- Comment on the issue to claim it before you start. One issue per PR, and link the issue in the PR.
- Run `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` before opening a PR.
