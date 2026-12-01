# INCOG
## Software Architecture Document (SAD)

**Product:** Incog — Terminal Session Isolation & Privacy Layer  
**Document:** Software Architecture Document  
**Version:** 1.0  
**Status:** Proposed  
**Architecture Style:** Modular Monolith / Layered Architecture  
**Primary Language:** Rust  
**Target Platform:** Linux  
**Initial Sandbox Backend:** Bubblewrap  
**Storage:** SQLite + Filesystem  
**Interface:** CLI  
**Date:** December 1, 2026

---

# 1. Architecture Overview

## 1.1 Architectural Vision

Incog shall be implemented as a Linux-native, terminal-independent isolation and session-management system.

The architecture shall prioritize:

- Security by default.
- Separation of concerns.
- Minimal privileged components.
- Extensibility.
- Predictable process lifecycle management.
- Low resource consumption.
- Local-first operation.
- Replaceable sandbox backends.
- Compatibility with existing terminal emulators.

The system shall not implement its own terminal emulator or container runtime.

Instead, it shall orchestrate existing Linux kernel facilities and sandbox technologies through a controlled Rust application layer.

## 1.2 Architectural Style

The initial implementation shall follow a modular monolithic architecture.

This means all primary functionality lives within one application and one release lifecycle, but internal modules have clearly defined responsibilities and interfaces.

Microservices are unnecessary because Incog is a local desktop utility, not a distributed backend service.

The architecture should allow independent testing of its modules without introducing unnecessary network communication or deployment complexity.

## 1.3 High-Level Architecture

```mermaid
flowchart TD
    U["Developer"]
    T["Existing Terminal Emulator"]
    CLI["Incog CLI"]
    APP["Application Services"]
    SM["Session Manager"]
    PE["Policy Engine"]
    EB["Environment Builder"]
    CE["Command Executor"]
    SB["Sandbox Backend"]
    OS["Linux Kernel"]
    SH["Shell / Developer Commands"]

    U --> T
    T --> CLI
    CLI --> APP
    APP --> SM
    SM --> PE
    SM --> EB
    SM --> CE
    PE --> SB
    EB --> CE
    CE --> SB
    SB --> OS
    OS --> SH
```

The terminal emulator is an external interface.

Incog owns the lifecycle and configuration of the child process, not the terminal display.

---

# 2. Core Architectural Principles

## 2.1 Terminal Agnosticism

Incog must work from standard interactive terminal environments.

It must not depend on terminal-specific APIs for its core functionality.

The application should inherit the terminal's standard input, output and error streams when launched interactively.

## 2.2 Least Privilege

The application shall operate without root privileges for normal user sessions.

No privileged daemon should be introduced merely to simplify process management.

Where the kernel or sandbox backend does not support a requested operation, Incog must report the limitation.

## 2.3 Policy Before Execution

No sandbox session shall be launched before its requested policy has been parsed, validated and compiled.

The system must never launch a partially configured restrictive session while silently ignoring failed restrictions.

## 2.4 Explicit Capability Grants

Access to filesystem paths, credentials, sockets and environment variables shall be explicitly controlled.

A profile shall not implicitly grant access to the user's entire home directory.

## 2.5 Backend Independence

The application shall separate security policy definitions from sandbox-specific command generation.

For example, the policy engine should express:

- Read access to system binaries.
- Write access to one project.
- No access to SSH credentials.
- No network access.

It should not directly construct Bubblewrap command-line arguments.

## 2.6 Local-First Architecture

All session creation, policy enforcement and cleanup shall work without a network connection.

Cloud synchronization and remote policy management are outside the initial architecture.

---

# 3. Component Architecture

## 3.1 CLI Layer — `incog-cli`

**Responsibility:** User interaction and command dispatch.

Technologies:
- Rust
- Clap
- Inquire or dialoguer for optional interactive prompts
- Ansi-term or console for terminal formatting

Responsibilities:

1. Parse CLI arguments.
2. Validate basic command syntax.
3. Resolve command intent.
4. Invoke application services.
5. Display progress and errors.
6. Return stable exit codes.

The CLI must not construct sandbox commands directly.

Proposed commands:

```bash
incog
incog --temporary
incog --profile work
incog run -- npm test
incog sessions
incog close <id>
incog profile create work
incog policy inspect restricted
incog doctor
```

## 3.2 Application Layer — `incog-core`

**Responsibility:** Coordinate application use cases.

This layer contains the application workflows.

Use cases:

- `CreateSession`
- `TerminateSession`
- `ListSessions`
- `InspectSession`
- `CreateProfile`
- `UpdateProfile`
- `DeleteProfile`
- `ValidatePolicy`
- `InspectCapabilities`
- `RecoverInterruptedSessions`

The application layer coordinates the domain, persistence and infrastructure modules.

It must not contain low-level Linux syscall implementation.

## 3.3 Domain Layer

**Responsibility:** Define the product's core concepts and business rules.

Primary entities:

- Session
- Profile
- SecurityPolicy
- EnvironmentSpec
- FilesystemRule
- NetworkPolicy
- CredentialReference
- SandboxPlan
- SessionResource

The domain layer should be independent of Bubblewrap, SQLite and terminal emulator implementations.

## 3.4 Session Manager — `incog-session`

**Responsibility:** Session lifecycle orchestration.

The session manager shall:

- Allocate unique session IDs.
- Create session records.
- Manage lifecycle transitions.
- Coordinate process execution.
- Track active sessions.
- Initiate termination.
- Coordinate cleanup.
- Report failures.

Session lifecycle:

```mermaid
stateDiagram-v2
    [*] --> Creating
    Creating --> Validating
    Validating --> Preparing
    Preparing --> Running
    Running --> Terminating
    Running --> Failed
    Terminating --> Cleaning
    Cleaning --> Completed
    Cleaning --> Failed
    Failed --> Cleaning
    Completed --> [*]
```

A session must not enter `Running` until the sandbox process has successfully started and its required setup has been verified.

## 3.5 Policy Engine — `incog-policy`

**Responsibility:** Convert user-defined security policies into validated, backend-independent execution specifications.

This is one of the most important components.

Inputs:

- Selected policy.
- Selected profile.
- Requested working directory.
- Requested command.
- Detected kernel capabilities.
- Credential references.
- User-approved overrides.

Outputs:

- Effective security policy.
- Filesystem mount specification.
- Process isolation specification.
- Network configuration.
- Environment inheritance rules.
- Required security capabilities.
- Policy validation report.

The engine shall detect contradictory rules and unsupported permissions.

Example:

A policy cannot simultaneously grant read-only and writable access to the same resolved path without a defined precedence rule.

The MVP should reject ambiguous configurations rather than guessing.

## 3.6 Sandbox Abstraction — `incog-sandbox`

**Responsibility:** Provide a backend-independent interface for enforcing a validated sandbox plan.

Initial backend:

`BubblewrapBackend`

Future backends:

- Native Landlock backend.
- Firejail backend.
- Other compatible Linux sandbox runtimes.

The abstraction should expose operations such as:

```rust
trait SandboxBackend {
    fn capabilities(&self) -> SandboxCapabilities;

    fn validate(
        &self,
        plan: &SandboxPlan
    ) -> Result<ValidationReport, SandboxError>;

    fn prepare(
        &self,
        plan: &SandboxPlan
    ) -> Result<PreparedSandbox, SandboxError>;

    fn execute(
        &self,
        prepared: PreparedSandbox,
        command: CommandSpec
    ) -> Result<ChildProcess, SandboxError>;
}
```

This is illustrative Rust interface design. Exact ownership and asynchronous behavior should be refined during implementation.

The backend shall not receive raw user configuration. It receives only validated, normalized execution specifications.

## 3.7 Environment Builder — `incog-environment`

**Responsibility:** Construct the isolated process environment.

It shall handle:

- HOME.
- XDG_CONFIG_HOME.
- XDG_DATA_HOME.
- XDG_CACHE_HOME.
- XDG_STATE_HOME.
- TMPDIR.
- PATH.
- SHELL.
- TERM.
- LANG.
- LC_* variables.
- Explicitly approved environment variables.

The builder shall use an allowlist-oriented model.

The default environment must not blindly inherit the host environment.

The module shall support:

- Standard shell environments.
- Ephemeral environments.
- Persistent identity profiles.
- Project-specific environments.

## 3.8 Process Supervisor — `incog-process`

**Responsibility:** Own and monitor launched processes.

Responsibilities:

- Launch shell processes.
- Track process identifiers.
- Forward terminal signals.
- Handle process termination.
- Collect exit codes.
- Coordinate process cleanup.
- Prevent accidental orphaning.

For reliable cleanup, the implementation should investigate Linux process groups and cgroup v2 integration.

Process groups alone are not a complete guarantee of process-tree ownership. A cgroup-based approach can provide stronger lifecycle tracking when available.

The MVP should use the simplest safe mechanism supported by its target environments and document its limitations.

## 3.9 Cleanup Manager — `incog-cleanup`

**Responsibility:** Manage temporary resources.

Resources include:

- Temporary directories.
- Runtime metadata.
- Temporary credentials managed by Incog.
- Mount resources.
- Temporary configuration.
- Session-specific runtime files.

The cleanup manager shall maintain an explicit resource ownership registry.

It must never remove a directory solely because its name resembles an Incog session directory.

Cleanup operations must be idempotent.

## 3.10 Profile Manager — `incog-profile`

**Responsibility:** Manage reusable identity configurations.

A profile defines:

- Profile identity.
- Shell configuration.
- Environment configuration.
- Home directory.
- Credential references.
- Git identity.
- Default security policy.

Profile definitions and session runtime data must be separate.

---

# 4. Infrastructure Architecture

## 4.1 Linux Integration Layer

The infrastructure layer interacts with Linux kernel interfaces and system facilities.

Core capabilities:

- User namespaces.
- Mount namespaces.
- PID namespaces.
- IPC namespaces.
- Network namespaces.
- Landlock.
- Seccomp.
- Signal handling.
- Process groups.
- cgroup v2 where available.
- PTY inheritance.

The application shall detect actual runtime capabilities rather than relying exclusively on kernel version numbers.

## 4.2 Bubblewrap Integration

Bubblewrap is the initial sandbox construction mechanism.

Its responsibilities are limited to constructing the requested execution environment using supported Linux mechanisms.

Incog remains responsible for:

- Policy decisions.
- Input validation.
- Filesystem rule resolution.
- Environment construction.
- Credential access decisions.
- Process lifecycle.
- Cleanup.

Bubblewrap command generation must be centralized in its backend module.

## 4.3 Landlock Integration

Landlock provides additional filesystem access restrictions.

The Landlock adapter shall:

1. Detect available Landlock ABI support.
2. Resolve requested filesystem restrictions.
3. Apply compatible access rules.
4. Report unsupported access rights.
5. Fail the session when a mandatory restriction cannot be applied.

Landlock is supplementary and must not be treated as a substitute for a correctly constructed sandbox.

## 4.4 Seccomp Integration

Seccomp filters should be introduced through carefully tested profiles.

The first implementation should avoid excessively restrictive syscall policies that break ordinary shells and development tools.

The application must distinguish between:

- Required restrictions.
- Optional restrictions.
- Unsupported restrictions.

## 4.5 Persistence Layer

SQLite shall store persistent metadata.

It shall not store shell output or command history.

Suggested database:

`~/.local/share/incog/incog.db`

The database shall contain:

- Profiles.
- Security policies.
- Session metadata.
- Resource ownership metadata.
- Schema version.

Ephemeral session contents must remain outside persistent application storage.

---

# 5. Session Execution Architecture

## 5.1 Session Creation Workflow

```mermaid
sequenceDiagram
    actor User
    participant CLI
    participant App as Application Service
    participant Policy as Policy Engine
    participant Env as Environment Builder
    participant SB as Sandbox Backend
    participant OS as Linux Kernel

    User->>CLI: incog --temporary
    CLI->>App: CreateSession
    App->>Policy: Validate requested policy
    Policy-->>App: Effective SandboxPlan
    App->>Env: Build isolated environment
    Env-->>App: EnvironmentSpec
    App->>SB: Prepare sandbox
    SB->>OS: Construct isolation environment
    OS-->>SB: Sandbox prepared
    SB-->>App: Prepared execution
    App->>SB: Launch shell
    SB-->>App: Process started
    App-->>CLI: Session active
    CLI-->>User: Interactive shell
```

## 5.2 Session Initialization Sequence

The system shall perform these steps:

1. Parse command arguments.
2. Resolve session type.
3. Load selected profile.
4. Load security policy.
5. Detect kernel capabilities.
6. Resolve filesystem paths.
7. Validate policy conflicts.
8. Prepare temporary or persistent storage.
9. Construct isolated environment.
10. Resolve approved credential references.
11. Generate backend execution plan.
12. Validate backend compatibility.
13. Launch the sandboxed process.
14. Verify successful startup.
15. Register process and resource metadata.
16. Report successful session initialization.

Any mandatory failure shall abort session creation and trigger safe cleanup.

## 5.3 Session Termination Sequence

```mermaid
sequenceDiagram
    participant CLI
    participant SM as Session Manager
    participant PS as Process Supervisor
    participant CM as Cleanup Manager
    participant DB as Metadata Store

    CLI->>SM: Close session
    SM->>PS: Request graceful termination
    PS->>PS: Wait for process shutdown
    PS->>PS: Force terminate if timeout expires
    PS-->>SM: Process tree terminated
    SM->>CM: Release session resources
    CM->>CM: Cleanup temporary data
    CM-->>SM: Cleanup result
    SM->>DB: Update lifecycle metadata
    SM-->>CLI: Termination result
```

## 5.4 Abnormal Termination

The application must account for:

- Terminal emulator closure.
- Shell crash.
- Incog process termination.
- System shutdown.
- Kernel crash.
- Power loss.

Not every failure can be handled immediately by the running process.

A startup recovery routine shall inspect managed session resources and determine whether abandoned temporary directories or stale metadata exist.

Cleanup must be ownership-validated before execution.

---

# 6. Process and PTY Architecture

## 6.1 PTY Model

Incog shall initially use inherited standard terminal streams when possible.

When launched interactively:

- stdin remains connected to the existing terminal.
- stdout remains connected to the existing terminal.
- stderr remains connected to the existing terminal.

This preserves the terminal emulator's existing input and output behavior.

A separate PTY allocation is not required merely to execute an isolated shell.

## 6.2 PTY Mediation

If future features require Incog to mediate terminal behavior, a dedicated PTY layer may be introduced.

It must support:

- Terminal size propagation.
- Resize signals.
- Input forwarding.
- Output forwarding.
- Signal handling.
- Job control.
- Terminal mode restoration.

This functionality should not be included in the MVP unless a demonstrated use case requires it.

## 6.3 Process Ownership

The application shall distinguish between:

- Incog CLI process.
- Sandbox launcher process.
- Shell process.
- Descendant developer processes.

The process supervisor shall maintain enough ownership information to terminate the complete managed session safely.

---

# 7. Security Policy Compilation

## 7.1 Policy Lifecycle

User Configuration
↓
Configuration Parser
↓
Policy Normalizer
↓
Path Resolver
↓
Conflict Validator
↓
Capability Validator
↓
Effective Policy
↓
Sandbox Plan Compiler
↓
Sandbox Backend

## 7.2 Policy Normalization

The engine shall normalize:

- Relative paths.
- Environment-variable references.
- Filesystem access modes.
- Network settings.
- Process restrictions.
- Credential references.

Relative paths must resolve against a defined trusted base directory.

## 7.3 Path Resolution

The implementation must account for:

- Symbolic links.
- Nonexistent paths.
- Mount boundaries.
- Bind mounts.
- Path traversal.
- Race conditions.

Path validation at configuration time alone is not sufficient to eliminate filesystem race conditions.

The implementation should use appropriate filesystem APIs and safe mount construction to avoid time-of-check/time-of-use vulnerabilities.

## 7.4 Policy Compilation

The compiler shall produce a typed intermediate representation.

Example:

```rust
struct SandboxPlan {
    filesystem: FilesystemPlan,
    namespaces: NamespacePlan,
    network: NetworkPlan,
    environment: EnvironmentSpec,
    process: ProcessPolicy,
    required_capabilities: Vec<Capability>,
}
```

The plan shall be backend-independent.

---

# 8. Credential Isolation Architecture

## 8.1 Design Objective

Incog must prevent unrelated identities from sharing authentication material unintentionally.

Changing HOME alone is insufficient.

Different applications may use:

- Environment variables.
- XDG configuration directories.
- Shared credential stores.
- Unix sockets.
- Browser-based authentication.
- Hardcoded file paths.

## 8.2 Credential Resolver

A credential resolver shall handle approved credential references.

Possible credential sources:

- User-provided environment variables.
- Linux Secret Service.
- Secret-service-compatible keyrings.
- SSH agent sockets.
- Application-specific authentication directories.

The resolver shall never automatically copy every host credential into a profile.

## 8.3 AI CLI Profiles

For Claude Code and Codex CLI:

- Separate configuration roots where supported.
- Separate authentication state.
- Separate environment variables.
- Explicit profile selection.
- Application-specific compatibility checks.

The implementation must verify the actual authentication mechanism used by each supported CLI version.

## 8.4 Credential Exposure Rules

Credential access must be granted explicitly.

A restricted session must not receive host-wide SSH agent access, cloud credentials or API keys by default.

---

# 9. Storage Architecture

## 9.1 Directory Layout

```text
~/.config/incog/
├── config.toml
├── profiles/
│   ├── work.toml
│   └── personal.toml
└── policies/
    ├── private.toml
    └── restricted.toml

~/.local/share/incog/
├── incog.db
├── profiles/
│   ├── work/
│   └── personal/
└── resources/

/run/user/<uid>/incog/
├── sessions/
└── runtime/
```

Actual runtime paths should be resolved using XDG conventions rather than hardcoding a username or UID.

## 9.2 Storage Separation

| Data | Storage |
|---|---|
| Global settings | TOML |
| Profiles | TOML |
| Security policies | TOML |
| Persistent session metadata | SQLite |
| Persistent profile configuration | Managed directories |
| Temporary session data | Runtime directory or temporary filesystem |
| Secrets | External credential provider where possible |
| Command history | Profile-specific location, if enabled |

## 9.3 Database Principles

- Transactions for metadata updates.
- Versioned schema migrations.
- No raw secret storage.
- No terminal-output persistence.
- No persistent command history for ephemeral sessions.

---

# 10. Internal API Contracts

The initial architecture shall use in-process Rust interfaces.

A network API or permanent local daemon is not required for the MVP.

Suggested application service contracts:

```rust
trait SessionService {
    fn create(
        &self,
        request: CreateSessionRequest
    ) -> Result<SessionHandle, SessionError>;

    fn list(
        &self
    ) -> Result<Vec<SessionSummary>, SessionError>;

    fn inspect(
        &self,
        id: SessionId
    ) -> Result<SessionDetails, SessionError>;

    fn terminate(
        &self,
        id: SessionId
    ) -> Result<TerminationReport, SessionError>;
}
```

Additional interfaces:

- `ProfileRepository`
- `PolicyRepository`
- `SessionRepository`
- `CredentialResolver`
- `SandboxBackend`
- `ProcessSupervisor`
- `ResourceCleanup`
- `CapabilityDetector`

The interfaces should use explicit error types rather than generic strings.

---

# 11. Error Architecture

The system shall define domain-specific error categories.

Examples:

- `ConfigurationError`
- `PolicyValidationError`
- `CapabilityError`
- `SandboxInitializationError`
- `CredentialResolutionError`
- `ProcessExecutionError`
- `SessionLifecycleError`
- `CleanupError`
- `StorageError`

Every error should have:

- Stable error code.
- Human-readable message.
- Relevant diagnostic context.
- Recovery guidance where appropriate.

Secrets must never be included in error context.

---

# 12. Testing Architecture

## 12.1 Unit Tests

Test independent domain and application logic.

Modules:

- Policy engine.
- Configuration parser.
- Path normalization.
- Environment builder.
- Session state transitions.
- Profile repository.
- Cleanup ownership validation.

## 12.2 Backend Integration Tests

Test actual Linux sandbox behavior.

Examples:

- Mount namespace construction.
- User namespace creation.
- Filesystem restrictions.
- Network isolation.
- Landlock enforcement.
- Seccomp restrictions.
- Process termination.

These tests must run against real kernel mechanisms, not just mocked interfaces.

## 12.3 Security Regression Tests

Each security requirement should have a corresponding test where practical.

Example:

A restricted session must fail to read a host SSH private key when access to the SSH directory has not been granted.

## 12.4 Compatibility Tests

Run automated tests on supported distribution and kernel combinations.

## 12.5 Test Isolation

Tests involving real filesystem and process restrictions should run in dedicated test environments.

The test suite must never apply destructive policies to the developer's real home directory.

---

# 13. Repository Architecture

Recommended Rust workspace:

```text
incog/
├── Cargo.toml
├── Cargo.lock
├── rust-toolchain.toml
├── crates/
│   ├── incog-cli/
│   ├── incog-core/
│   ├── incog-domain/
│   ├── incog-session/
│   ├── incog-policy/
│   ├── incog-profile/
│   ├── incog-environment/
│   ├── incog-process/
│   ├── incog-credentials/
│   ├── incog-cleanup/
│   ├── incog-storage/
│   └── incog-sandbox/
│       ├── Cargo.toml
│       └── src/
│           ├── lib.rs
│           ├── traits.rs
│           ├── bubblewrap/
│           ├── landlock/
│           └── seccomp/
├── integrations/
│   ├── zsh/
│   ├── bash/
│   ├── fish/
│   ├── git/
│   ├── claude-code/
│   └── codex/
├── policies/
├── docs/
│   ├── architecture/
│   ├── security/
│   ├── development/
│   └── user-guide/
├── tests/
│   ├── integration/
│   ├── security/
│   └── compatibility/
└── scripts/
```

The exact crate boundaries should be adjusted if they create unnecessary dependency complexity.

Do not create a separate crate for every small struct or utility.

---

# 14. Dependency Direction

The project shall follow this dependency direction:

CLI → Application Core → Domain

Infrastructure implements interfaces defined by the application or domain layer.

Examples:

- SQLite implements profile and session repositories.
- Bubblewrap implements the sandbox backend.
- Linux APIs implement process supervision.
- Secret Service implements credential resolution.

The domain layer must never import Bubblewrap or SQLite directly.

This keeps security policy logic testable independently from its infrastructure.

---

# 15. Deployment Architecture

## 15.1 MVP Deployment

Incog shall be distributed as a single Rust CLI executable with external runtime dependencies documented.

Initial installation methods:

- Cargo.
- Debian package.
- Ubuntu package.

## 15.2 Runtime Dependencies

The system shall detect:

- Bubblewrap.
- Required Linux kernel features.
- Supported shell executables.
- Optional security backends.

## 15.3 Privilege Model

Normal execution must not require `sudo`.

The installation process must not silently introduce a privileged background daemon.

If a future feature requires elevated privileges, it must be separated into a minimal, independently reviewed component.

---

# 16. Architectural Decisions

| ID | Decision | Rationale |
|---|---|---|
| ADR-001 | Rust for core runtime | Systems programming and memory safety |
| ADR-002 | Modular monolith | Simpler local deployment and testing |
| ADR-003 | CLI-first interface | Preserves existing developer workflows |
| ADR-004 | Bubblewrap initial backend | Reuses established Linux sandbox construction |
| ADR-005 | Backend-independent policy engine | Allows future backend replacement |
| ADR-006 | SQLite for metadata | Local transactional storage |
| ADR-007 | TOML for configuration | Human-readable and editable |
| ADR-008 | No cloud dependency | Local-first privacy |
| ADR-009 | No terminal emulator | Avoids competing with existing terminal products |
| ADR-010 | Explicit credential references | Reduces accidental identity leakage |
| ADR-011 | No permanent daemon in MVP | Minimizes attack surface and complexity |
| ADR-012 | Fail-closed mandatory restrictions | Prevents silent security degradation |

---

# 17. Implementation Milestones

## Milestone 1 — CLI and Execution Prototype

Deliverables:

- Rust workspace.
- Clap CLI.
- Shell detection.
- Bubblewrap invocation.
- Basic interactive shell execution.
- Terminal stream inheritance.

## Milestone 2 — Policy Engine

Deliverables:

- Typed policy models.
- TOML configuration.
- Policy validation.
- Filesystem rules.
- Sandbox plan compiler.

## Milestone 3 — Ephemeral Session Lifecycle

Deliverables:

- Temporary home.
- Temporary storage.
- Shell-history isolation.
- Process supervision.
- Cleanup manager.

## Milestone 4 — Identity Profiles

Deliverables:

- Profile management.
- Independent configuration.
- Separate Git identities.
- Concurrent sessions.
- Credential reference model.

## Milestone 5 — Security Hardening

Deliverables:

- Landlock integration.
- Seccomp policies.
- Network isolation.
- Security regression tests.
- Threat-model review.

## Milestone 6 — Public Beta

Deliverables:

- Installation packages.
- Documentation.
- Compatibility matrix.
- Security limitations.
- Release automation.

---

# 18. Architecture Acceptance Criteria

The architecture is accepted when:

1. The CLI is independent of the sandbox backend.
2. Security policies are represented independently of Bubblewrap arguments.
3. The domain layer does not depend on SQLite or Linux-specific implementation details.
4. Session lifecycle transitions are explicitly defined.
5. Temporary resources have validated ownership metadata.
6. Process termination is managed centrally.
7. Environment construction uses explicit inheritance rules.
8. Credentials are not automatically shared across profiles.
9. Mandatory restrictions fail closed.
10. The application works without a cloud connection.
11. Existing terminal emulators can launch Incog without modifications.
12. Security enforcement is validated through integration tests.

---

# 19. Final Architectural Recommendation

Incog should be built as a small, focused Rust application that orchestrates Linux isolation primitives.

Its long-term value should not depend on inventing another sandbox implementation.

The defensible engineering value lies in:

- A coherent isolation policy model.
- Reliable session lifecycle management.
- Developer identity separation.
- Credential-aware environment construction.
- Excellent terminal integration.
- Verifiable temporary-session cleanup.
- Simple, consistent developer experience.

The MVP should prove one thing exceptionally well:

**A developer can launch an isolated, temporary shell from their existing terminal, work normally, exit, and trust that Incog has correctly cleaned up the temporary resources it owns.**

That is the foundation on which every other feature should be built.
