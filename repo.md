incog/
├── Cargo.toml
├── Cargo.lock
├── rust-toolchain.toml
├── srs.md
├── sad.md
├── crates/
│   ├── incog-cli/
│   ├── incog-core/
│   ├── incog-domain/          # SAD §13 — domain types (repo.md previously omitted)
│   ├── incog-session/
│   ├── incog-policy/
│   ├── incog-profile/
│   ├── incog-environment/
│   ├── incog-process/
│   ├── incog-credentials/
│   ├── incog-cleanup/
│   ├── incog-storage/
│   ├── incog-adapters/        # SRS §14 — tool integrations
│   └── incog-sandbox/
│       ├── bubblewrap/
│       ├── landlock/
│       └── seccomp/
├── integrations/              # shell snippets & docs (not Rust crates)
│   ├── zsh/
│   ├── bash/
│   ├── fish/
│   ├── git/
│   ├── claude-code/
│   └── codex/
├── policies/
├── docs/
│   ├── architecture/
│   ├── development/
│   └── user-guide/
├── tests/
│   ├── integration/
│   ├── security/
│   └── compatibility/
└── scripts/