# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Fixed
- Profile usage keeps the latest completed session time even when sessions arrive out of order or are still running (#10).

### Changed
- The repository moved to github.com/tokenshore/ringlet (#1).
- crates.io, npm, PyPI and RubyGems releases are published with trusted publishing (OIDC) instead of long-lived tokens.
- Package registry metadata now links to the documentation and repository.

### Added
- Expanded documentation site and package READMEs for each registry.

## [0.1.0] - 2026-05-07

### Added
- First release of the `ringlet` CLI: one tool to manage Claude Code, Codex, Grok, Droid and OpenCode.
- Isolated profiles, each with its own credentials, configuration and history.
- Provider switching between Anthropic, MiniMax, OpenRouter or a custom gateway per profile.
- Token and cost tracking across sessions, with JSON/CSV export.
- Background daemon with a web dashboard, a browser-based remote terminal (sandboxed with bwrap or sandbox-exec) and workspaces in the desktop app.
- Event hooks that run commands or webhooks on agent events.
- Install script and packages for Cargo, npm, PyPI, RubyGems, Homebrew and Chocolatey.

[Unreleased]: https://github.com/tokenshore/ringlet/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/tokenshore/ringlet/releases/tag/v0.1.0
