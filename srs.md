# INCOG
## Software Requirements Specification (SRS)

**Product:** Incog — Terminal Session Isolation & Privacy Layer  
**Document type:** Software Requirements Specification  
**Version:** 1.0  
**Status:** Proposed — Initial Product Specification  
**Target platform:** Linux  
**Primary implementation language:** Rust  
**Product category:** Developer security and productivity tooling  
**Deployment model:** Local-first, open-source CLI package  
**Date:** December 1, 2026

---

# 1. Introduction

## 1.1 Purpose

This document defines the functional, non-functional, technical, architectural, security and operational requirements for Incog.

Incog is a Linux-native developer tool that enables users to launch isolated, temporary or persistent terminal sessions using their existing terminal emulator and preferred shell.

Rather than introducing another terminal emulator, Incog operates as an isolation and session-management layer between the user's terminal environment and the processes launched inside it.

It provides a unified interface for:

- Ephemeral terminal sessions.
- Isolated shell environments.
- Independent developer identities.
- Separate CLI authentication contexts.
- Filesystem access restrictions.
- Environment-variable isolation.
- Shell-history and temporary-data management.
- Network access policies.
- Session lifecycle management.
- Optional integration with AI coding agents.

The system must preserve the user's existing terminal workflow while introducing stronger privacy and isolation controls.

## 1.2 Product Vision

**Make every terminal capable of running private, isolated development sessions without requiring developers to change their preferred terminal emulator.**

Incog aims to make terminal isolation as convenient as opening a private browsing window.

A developer should be able to open a terminal, execute one command, and immediately enter a controlled environment that does not unintentionally share their normal shell history, credentials, application configuration or filesystem access.

## 1.3 Problem Statement

Developers regularly use multiple identities and environments on the same machine.

Examples include:

- Personal and professional GitHub accounts.
- Multiple Claude Code accounts.
- Multiple Codex CLI accounts.
- Different client projects.
- Production and development credentials.
- Temporary testing environments.
- Third-party scripts and untrusted development tools.

Most terminal emulators provide a visual interface to shell processes. They do not inherently provide comprehensive identity separation, temporary filesystem environments or security boundaries.

Existing isolation tools can provide some of these capabilities, but developers often need to understand multiple tools, configure policies manually and manage isolated environments themselves.

Incog addresses this usability gap through a unified terminal-session isolation interface.

## 1.4 Product Objectives

1. Enable isolated sessions inside existing terminal emulators.
2. Provide temporary sessions with automatic lifecycle cleanup.
3. Separate user identities, credentials and configuration.
4. Restrict access to sensitive host resources.
5. Support common shells and developer workflows.
6. Provide a simple command-line interface.
7. Avoid requiring root privileges for normal operation.
8. Provide clear security guarantees and limitations.
9. Support concurrent sessions without cross-session contamination.
10. Establish an extensible architecture for future integrations.

## 1.5 Scope

### In scope

- Linux desktop and command-line environments.
- Existing terminal emulator compatibility.
- Bash, Zsh and Fish support.
- Shell process isolation.
- Temporary and persistent profiles.
- Filesystem access policies.
- Environment isolation.
- Credential separation.
- Shell-history isolation.
- Session lifecycle management.
- Optional network restrictions.
- AI CLI identity profiles.
- Local session metadata.
- CLI and configuration interfaces.

### Out of scope for initial release

- Building a terminal emulator.
- Replacing the user's shell.
- Replacing SSH or Git.
- Providing a complete virtual machine.
- Guaranteeing forensic deletion of all data.
- Providing complete anonymity.
- Replacing enterprise endpoint security.
- Managing remote development infrastructure.
- Automatically restoring arbitrary processes after a reboot.
- Supporting Windows and macOS in the initial release.

---

# 2. Terminology and Definitions

| Term | Definition |
|---|---|
| Host environment | The user's normal operating-system environment |
| Terminal emulator | Application displaying terminal sessions, such as Kitty or GNOME Terminal |
| Shell | Command interpreter such as Zsh, Bash or Fish |
| PTY | Pseudo-terminal connecting a terminal emulator to a shell process |
| Session | An independently managed execution environment |
| Ephemeral session | Session whose temporary state is removed after termination |
| Persistent profile | Reusable configuration and identity context |
| Sandbox | Environment with enforced restrictions on host resources |
| Identity profile | Collection of isolated credentials and application configuration |
| Mount namespace | Linux namespace controlling filesystem mount visibility |
| User namespace | Linux namespace providing separate user and group identity mappings |
| PID namespace | Linux namespace isolating process identifiers and process visibility |
| Network namespace | Linux namespace providing an isolated network stack |
| Landlock | Linux Security Module providing unprivileged access restrictions |
| Seccomp | Linux syscall filtering mechanism |
| Credential boundary | Explicit separation of authentication material between environments |
| Session supervisor | Incog component responsible for session lifecycle and cleanup |

---

# 3. Overall System Description

## 3.1 Product Perspective

Incog operates as a local execution and isolation layer.

It is not a terminal emulator, shell replacement or traditional container platform.

The intended execution flow is:

User → Existing Terminal Emulator → Incog CLI → Session Manager → Sandbox Runtime → Shell → Developer Commands

The terminal emulator remains responsible for rendering text, handling keyboard input and displaying terminal output.

Incog is responsible for preparing and managing the isolated execution environment.

## 3.2 Supported Terminal Emulators

The product should work with existing terminal emulators without requiring terminal-specific modifications.

Initial compatibility targets:

- GNOME Terminal
- Kitty
- WezTerm
- Alacritty
- Konsole
- Foot
- XFCE Terminal
- Tilix
- xterm

Compatibility should be based on standard terminal and PTY behavior rather than emulator-specific APIs.

Terminal-specific integrations may be developed later for features such as:

- Session title customization.
- Visual privacy indicators.
- Scrollback restrictions.
- Session identification.
- Terminal-specific keyboard shortcuts.

The core security model must never depend on these integrations.

## 3.3 Supported Shells

Initial shell support:

- Zsh
- Bash
- Fish

The system must detect the user's default shell using operating-system account information and allow explicit shell selection.

Future shell support may include:

- Nushell
- PowerShell on Linux.
- Dash.
- Custom executable shells.

## 3.4 User Classes

### Individual developers

Developers who want to separate personal, professional and temporary development environments.

### AI-assisted developers

Developers using multiple AI coding agents or CLI identities simultaneously.

### Security-conscious developers

Users who need restricted execution environments for scripts, dependencies and third-party tools.

### Open-source contributors

Developers working across unrelated repositories and organizations.

### Advanced Linux users

Users who want granular control over namespace, filesystem and process restrictions.

---

# 4. Functional Requirements

Requirements use the following priority levels:

- **P0:** Required for MVP.
- **P1:** Important for the first stable release.
- **P2:** Future enhancement.

## 4.1 Core CLI Interface

### FR-001 — CLI Entry Point [P0]

The system shall provide a primary executable named `incog`.

### FR-002 — Session Creation [P0]

The system shall create a new isolated session through a single command.

Example:

`incog`

### FR-003 — Session Type Selection [P0]

The system shall support at least three session types:

1. Ephemeral session.
2. Persistent isolated session.
3. Restricted sandbox session.

### FR-004 — Shell Selection [P0]

The user shall be able to select a shell executable.

Example:

`incog --shell zsh`

### FR-005 — Default Shell Detection [P0]

The system shall automatically detect the user's default shell when no shell is explicitly supplied.

### FR-006 — Command Execution [P0]

The system shall support launching commands directly without requiring an interactive shell.

Example:

`incog run -- npm install`

### FR-007 — Help and Documentation [P0]

The CLI shall provide contextual help for all commands and options.

### FR-008 — Version Information [P0]

The CLI shall expose application and sandbox-backend version information.

Example:

`incog version`

### FR-009 — Capability Detection [P0]

The application shall detect the availability of required kernel features and external dependencies before launching a session.

### FR-010 — Diagnostic Command [P1]

The CLI shall provide a diagnostic command identifying unsupported or misconfigured security capabilities.

Example:

`incog doctor`

## 4.2 Session Management

### FR-011 — Session Creation [P0]

The system shall generate a unique identifier for every session.

### FR-012 — Concurrent Sessions [P0]

The system shall support multiple simultaneous isolated sessions.

### FR-013 — Session Listing [P0]

The system shall list active sessions with:

- Session ID.
- Session name.
- Profile.
- Shell.
- Session type.
- Creation time.
- Working directory.
- Current lifecycle status.

### FR-014 — Session Termination [P0]

The user shall be able to terminate an individual session.

Example:

`incog close <session-id>`

### FR-015 — Session Cleanup [P0]

The system shall clean up session-specific temporary resources after termination.

### FR-016 — Session Status [P0]

The system shall expose the lifecycle status of each managed session.

Possible states:

- Creating.
- Initializing.
- Running.
- Terminating.
- Cleaning.
- Completed.
- Failed.
- Interrupted.

### FR-017 — Session Naming [P1]

The user shall be able to assign a descriptive name to a session.

### FR-018 — Session Metadata [P1]

The system shall maintain local metadata required to manage active and historical sessions.

### FR-019 — Session Termination Policies [P1]

The system shall support automatic cleanup policies for temporary sessions.

### FR-020 — Orphan Detection [P1]

The system shall detect abandoned session directories and resources left behind after unexpected termination.

### FR-021 — Safe Cleanup [P0]

Cleanup operations shall only remove resources owned by the relevant Incog session.

The application must never recursively delete an arbitrary user-provided directory without explicit confirmation and ownership validation.

## 4.3 Ephemeral / Incognito Mode

### FR-022 — Ephemeral Session Creation [P0]

The system shall create temporary sessions with an isolated filesystem and configuration environment.

Example:

`incog --temporary`

### FR-023 — Temporary Home Directory [P0]

The system shall provide an isolated home directory for ephemeral sessions.

### FR-024 — Temporary Storage [P0]

The system shall support temporary storage using an appropriate temporary filesystem or managed temporary directory.

### FR-025 — Shell History Isolation [P0]

The system shall prevent ephemeral shell sessions from writing command history into the user's normal shell-history files.

### FR-026 — Scrollback Persistence Policy [P1]

The system shall document that terminal emulator scrollback is outside the default control of a shell-level wrapper.

Where supported, optional terminal-specific integrations may disable or limit scrollback persistence.

### FR-027 — Temporary Configuration [P0]

The system shall isolate application configuration written within the session.

### FR-028 — Temporary Environment Variables [P0]

The system shall construct an explicit environment-variable allowlist or denylist.

Sensitive host variables shall not be inherited automatically.

### FR-029 — Automatic Session Expiration [P1]

The system shall support expiration policies based on inactivity or elapsed time.

### FR-030 — Automatic Cleanup on Exit [P0]

Temporary session data shall be removed after the session process tree terminates.

### FR-031 — Cleanup Verification [P1]

The system shall verify that managed temporary resources have been removed.

### FR-032 — Interrupted Session Handling [P1]

The system shall detect incomplete cleanup after abnormal termination and offer safe recovery or cleanup.

### FR-033 — Ephemeral Persistence Exclusion [P0]

Ephemeral session data shall not be included in persistent Incog profile backups or session history by default.

### FR-034 — Privacy Disclosure [P0]

The application shall explain that ephemeral mode does not guarantee forensic erasure from swap, filesystem journals, terminal recordings, external logs, backups or other unmanaged systems.

## 4.4 Identity and Account Isolation

### FR-035 — Identity Profile Creation [P0]

The system shall allow users to create independent identity profiles.

Example:

`incog profile create work`

### FR-036 — Identity Profile Management [P0]

The user shall be able to list, inspect, update and delete identity profiles.

### FR-037 — Profile-Specific Configuration [P0]

Each identity profile shall have an isolated configuration directory.

### FR-038 — Profile-Specific Home Directory [P0]

Persistent profiles shall use separate home-directory roots.

### FR-039 — Credential Isolation [P0]

Credentials belonging to one profile shall not automatically be exposed to another profile.

### FR-040 — Concurrent Identity Sessions [P0]

The application shall support simultaneous sessions using different identities.

### FR-041 — Identity Selection [P0]

The user shall be able to select an identity during session creation.

Example:

`incog --profile personal`

### FR-042 — Profile-Specific Environment Variables [P0]

Environment variables shall be configured independently for each profile.

### FR-043 — Profile-Specific Shell Configuration [P0]

The system shall allow profile-specific shell startup files.

### FR-044 — Credential Reference Management [P1]

The system shall support references to externally managed secrets rather than requiring credentials to be stored directly in Incog configuration.

### FR-045 — Credential Import [P1]

The application may support explicit credential import into a profile after user approval.

### FR-046 — Credential Cleanup [P1]

The application shall remove managed temporary credentials when their associated ephemeral session ends.

### FR-047 — Identity Visibility [P1]

The application shall expose the active identity in the shell prompt or session metadata.

### FR-048 — Identity Collision Prevention [P0]

The system shall prevent two active sessions from accidentally sharing a writable profile directory unless explicitly configured.

## 4.5 Filesystem Isolation

### FR-049 — Filesystem Namespace [P0]

The system shall create an isolated filesystem view for supported sandbox sessions.

### FR-050 — Read-Only Host Mounts [P0]

The system shall support read-only access to selected host directories.

### FR-051 — Writable Directory Mounts [P0]

The user shall be able to grant writable access to explicitly selected directories.

### FR-052 — Denied Path Rules [P0]

The system shall support explicit filesystem access denial rules.

### FR-053 — Project Directory Access [P0]

The user shall be able to grant access to a selected project directory.

### FR-054 — Sensitive Directory Protection [P0]

The default restrictive profile shall prevent unintended access to common sensitive locations, including:

- `~/.ssh`
- `~/.gnupg`
- `~/.aws`
- `~/.config`
- `~/.local/share`
- Host credential stores.
- Other configured sensitive paths.

### FR-055 — Path Validation [P0]

The system shall canonicalize and validate configured filesystem paths before applying mount rules.

### FR-056 — Symlink Handling [P0]

The system shall account for symbolic links when evaluating filesystem access policies.

### FR-057 — Mount Policy Inspection [P1]

The user shall be able to inspect effective filesystem permissions before launching a session.

### FR-058 — Host Filesystem Protection [P0]

The system shall prevent sandboxed processes from accessing host paths that have not been explicitly made available under the effective policy.

## 4.6 Process and Namespace Isolation

### FR-059 — User Namespace Support [P0]

The system shall use unprivileged user namespaces where supported.

### FR-060 — Mount Namespace Support [P0]

The system shall use mount namespaces to construct isolated filesystem views.

### FR-061 — PID Namespace Support [P1]

The system shall support process namespace isolation.

### FR-062 — IPC Namespace Support [P1]

The system shall support IPC namespace isolation where required.

### FR-063 — Network Namespace Support [P1]

The system shall support isolated network namespaces.

### FR-064 — Process Tree Management [P0]

The system shall track the process tree associated with every session.

### FR-065 — Process Termination [P0]

The application shall terminate all processes owned by a session when the session is explicitly closed, subject to defined graceful-shutdown behavior.

### FR-066 — Process Escape Prevention [P0]

The system shall configure session boundaries to prevent unintended process interaction with host processes.

### FR-067 — Privilege Escalation Mitigation [P0]

The system shall apply appropriate privilege-reduction mechanisms, including `no_new_privs`, where supported.

### FR-068 — Resource Limits [P2]

The system may support configurable CPU, memory, process-count and file-descriptor limits.

## 4.7 Environment Isolation

### FR-069 — Environment Allowlisting [P0]

The system shall support explicit environment-variable inheritance policies.

### FR-070 — Sensitive Variable Filtering [P0]

The system shall prevent accidental inheritance of sensitive variables such as:

- API keys.
- Cloud access tokens.
- Database credentials.
- Private registry tokens.
- Host-specific authentication variables.

### FR-071 — Profile-Specific Environment [P0]

Users shall be able to define environment variables for individual profiles.

### FR-072 — Environment Inspection [P1]

The application shall provide a safe way to inspect effective environment configuration without exposing secret values.

### FR-073 — Environment Variable Validation [P1]

The application shall validate environment configuration and reject malformed entries.

## 4.8 Shell Integration

### FR-074 — Shell Detection [P0]

The application shall detect installed supported shells.

### FR-075 — Shell Startup Isolation [P0]

The application shall prevent normal host shell startup configuration from being loaded unless explicitly permitted.

### FR-076 — Custom Shell Initialization [P1]

The user shall be able to configure isolated shell initialization files.

### FR-077 — Shell History Separation [P0]

Each persistent profile shall maintain a separate shell-history location.

### FR-078 — Ephemeral History Suppression [P0]

Ephemeral sessions shall suppress persistent shell-history writes.

### FR-079 — Shell Exit Handling [P0]

The system shall correctly detect shell exit and initiate the appropriate session lifecycle operation.

### FR-080 — Shell Compatibility [P0]

The system shall test and document compatibility with supported shells and common interactive shell features.

## 4.9 Network Isolation

### FR-081 — Network Policy Configuration [P1]

The user shall be able to choose the network policy for a session.

Supported policy levels:

- Host networking.
- Network disabled.
- Restricted network.
- Custom network policy.

### FR-082 — Network Namespace Isolation [P1]

The application shall support a dedicated network namespace for sessions where supported.

### FR-083 — Network Access Restrictions [P1]

The application shall support restricting selected network operations.

### FR-084 — DNS Configuration [P1]

The system shall handle DNS configuration explicitly when using an isolated network environment.

### FR-085 — Network Policy Visibility [P1]

The user shall be able to inspect the effective network policy.

## 4.10 AI Coding-Agent Integration

### FR-086 — Generic CLI Integration [P1]

The system shall support application-specific configuration for command-line developer tools.

### FR-087 — Claude Code Profile Integration [P1]

The system shall support isolated configuration and authentication contexts for Claude Code where supported by its authentication mechanism.

### FR-088 — Codex CLI Profile Integration [P1]

The system shall support isolated configuration and authentication contexts for Codex CLI.

### FR-089 — Git Identity Integration [P1]

The system shall support profile-specific Git configuration, including name, email and signing configuration.

### FR-090 — SSH Agent Integration [P1]

The system shall support explicit SSH agent forwarding or credential references where permitted by the session policy.

### FR-091 — Integration Capability Detection [P1]

The application shall detect whether an integration is installed and whether its authentication isolation method is supported.

### FR-092 — Integration Configuration Separation [P1]

The system shall prevent one AI CLI integration from unintentionally reading another profile's configuration.

### FR-093 — Generic Profile Adapter [P2]

The system shall provide an extensible adapter model for additional CLI tools.

## 4.11 Security Policy Management

### FR-094 — Named Security Policies [P0]

The system shall provide named policy presets.

Initial presets:

- Standard.
- Private.
- Restricted.
- Ephemeral.
- Project Sandbox.
- AI Agent Sandbox.

### FR-095 — Policy Customization [P1]

Users shall be able to customize policy permissions.

### FR-096 — Policy Validation [P0]

The application shall validate policy configuration before creating a sandbox.

### FR-097 — Policy Preview [P1]

The application shall display effective permissions before session execution.

### FR-098 — Policy Versioning [P2]

The application may version policy definitions to support safe migrations.

### FR-099 — Policy Enforcement [P0]

The system shall fail closed when a required security restriction cannot be applied.

### FR-100 — Security Degradation Warning [P0]

The application shall clearly communicate when an optional security feature is unavailable or a requested policy cannot be enforced.

## 4.12 Logging and Diagnostics

### FR-101 — Structured Diagnostics [P0]

The application shall provide structured diagnostic events.

### FR-102 — Secret Redaction [P0]

Diagnostic output shall redact secret values and sensitive environment variables.

### FR-103 — Session Audit Metadata [P1]

The application may record local session metadata such as creation time, profile, policy and termination status.

### FR-104 — Privacy-Aware Logging [P0]

The application shall not persist shell input or command output in normal operation.

### FR-105 — Debug Mode [P1]

The user shall be able to enable temporary diagnostic logging with explicit disclosure of what may be collected.

---

# 5. Non-Functional Requirements

## 5.1 Performance

### NFR-001

A basic isolated session should start within 500 milliseconds on a typical supported Linux development machine, excluding slow shell initialization and filesystem setup.

### NFR-002

The CLI should remain responsive while creating and terminating sessions.

### NFR-003

The application should add minimal CPU and memory overhead to interactive shell usage.

### NFR-004

Session creation should avoid unnecessary copying of the user's entire home directory.

### NFR-005

Concurrent sessions should not cause disproportionate resource consumption.

## 5.2 Reliability

### NFR-006

The application shall maintain consistent session state during normal creation and termination.

### NFR-007

A failed session initialization shall not leave uncontrolled processes or unmanaged temporary directories.

### NFR-008

Cleanup operations shall be idempotent.

### NFR-009

The application shall handle unexpected termination of the CLI process.

### NFR-010

Session management shall not depend on a permanent cloud connection.

## 5.3 Security

### NFR-011

The default installation shall not require root privileges for ordinary user sessions.

### NFR-012

The application shall not silently weaken a requested security policy.

### NFR-013

The system shall use operating-system enforcement mechanisms rather than relying solely on environment variables or shell scripts.

### NFR-014

Security-sensitive operations shall use validated inputs and explicit argument construction.

### NFR-015

The application shall not use unsafe shell-string interpolation to construct sandbox commands.

### NFR-016

The system shall minimize the attack surface of its privileged and unprivileged components.

### NFR-017

The system shall use least-privilege access principles.

### NFR-018

The application shall never claim complete protection against all kernel vulnerabilities, malicious host processes or forensic recovery.

### NFR-019

Credential references shall be protected from accidental logging and cross-profile exposure.

### NFR-020

Security policies shall be tested against adversarial filesystem and process scenarios.

## 5.4 Privacy

### NFR-021

The core application shall operate without telemetry by default.

### NFR-022

No shell command history or terminal output shall be uploaded to an external service.

### NFR-023

Ephemeral session data shall be excluded from persistent application records by default.

### NFR-024

The application shall clearly distinguish logical deletion from guaranteed physical or forensic erasure.

## 5.5 Compatibility

### NFR-025

The initial target shall be modern Linux distributions with required kernel features.

### NFR-026

The system shall support common glibc-based Linux distributions.

### NFR-027

The application shall detect kernel feature availability at runtime rather than assuming all distributions enable identical features.

### NFR-028

The core shall remain terminal-emulator agnostic.

### NFR-029

The application shall document supported shells and terminal compatibility.

## 5.6 Maintainability

### NFR-030

The codebase shall use modular architecture with clear separation between CLI, policy management and sandbox execution.

### NFR-031

Sandbox backends shall be replaceable through a defined abstraction.

### NFR-032

The project shall include automated unit, integration and security tests.

### NFR-033

Public configuration formats shall be versioned.

### NFR-034

The system shall provide stable CLI behavior and documented exit codes.

---

# 6. Recommended Technology Stack

The product should use a Linux-native, security-oriented architecture.

The most important decision is to avoid building unnecessary infrastructure. Incog should orchestrate existing kernel and sandbox capabilities rather than reimplementing them.

## 6.1 Core Stack

| Layer | Technology | Responsibility |
|---|---|---|
| Core runtime | Rust | Session orchestration and security-sensitive logic |
| CLI framework | Clap | Argument parsing and command structure |
| Serialization | Serde | Typed configuration and metadata |
| Configuration | TOML | Human-readable profiles and policies |
| Primary sandbox backend | Bubblewrap | Filesystem and namespace isolation |
| Additional filesystem controls | Landlock | Kernel-enforced filesystem restrictions |
| Syscall restrictions | Seccomp-BPF | Restrict selected system calls |
| Namespace support | Linux namespaces | Process, mount, user, IPC and network isolation |
| Process control | Rust standard library / nix | Process lifecycle and signal handling |
| PTY support | nix PTY APIs | Pseudo-terminal support when needed |
| Async runtime | Tokio | Asynchronous process and session orchestration |
| Local metadata | SQLite | Profiles, session records and configuration metadata |
| Serialization format | JSON | Machine-readable output and adapter communication |
| Logging | tracing | Structured, privacy-conscious diagnostics |
| Testing | cargo test / integration tests | Unit and end-to-end validation |
| Packaging | Cargo, Debian packages, RPM | Distribution |

## 6.2 Important Architectural Choice: Bubblewrap

Bubblewrap should be the primary sandbox construction backend.

It provides a mechanism for creating isolated mount environments and can use Linux namespaces without requiring a conventional privileged container daemon.

However, Bubblewrap is a low-level sandbox construction tool, not a complete security policy. Incog must define and validate the policy itself.

The application must construct the sandbox explicitly and avoid exposing dangerous host resources by default.

## 6.3 Landlock

Landlock should be used as an additional access-control layer where the running kernel supports the required ABI.

It can restrict filesystem access for a process and its future children.

The implementation must detect the available Landlock ABI and only apply supported restrictions.

It must not assume that every Linux kernel has identical Landlock support.

## 6.4 Seccomp

Seccomp-BPF should provide syscall filtering for selected restricted profiles.

The system should begin with a conservative, tested policy rather than blocking broad syscall categories without compatibility testing.

## 6.5 Rust

Rust is recommended for the security-sensitive core because it provides memory-safety guarantees and a strong systems-programming ecosystem.

Recommended crates:

- `clap` — CLI interface.
- `serde` — serialization.
- `toml` — configuration parsing.
- `tokio` — asynchronous runtime.
- `nix` — Unix and Linux system interfaces.
- `rusqlite` or `sqlx` — SQLite access.
- `tracing` — structured instrumentation.
- `thiserror` — error definitions.
- `uuid` — session identifiers.
- `tempfile` — temporary directory management.
- `zeroize` — memory zeroization for selected sensitive buffers.
- `libc` — low-level system calls where necessary.

The implementation should minimize unsafe Rust and isolate unavoidable unsafe code behind small, reviewed interfaces.

## 6.6 Frontend Decision

A desktop graphical interface is not required for the MVP.

The first release should be CLI-first.

A future desktop interface could use:

- Tauri 2.
- React.
- TypeScript.
- Tailwind CSS.

The desktop interface would be an optional management surface, not a replacement for terminal usage.

---

# 7. System Architecture

## 7.1 Architectural Style

The application shall follow a modular, layered architecture.

The core should remain a local-first command-line application with a small number of clearly defined subsystems.

### Logical Architecture

User
↓
CLI Interface
↓
Application Services
↓
Session Manager
↓
Policy Engine
↓
Sandbox Backend
↓
Linux Kernel Isolation Mechanisms
↓
Shell / Developer Process

Supporting modules:

- Profile Repository.
- Session Registry.
- Credential Resolver.
- Environment Builder.
- Process Supervisor.
- Cleanup Manager.
- Diagnostics.
- Integration Adapters.

## 7.2 Core Modules

### A. CLI Module

Responsible for:

- Command parsing.
- Argument validation.
- User-facing output.
- Exit codes.
- Help and documentation.

It must not contain sandbox policy logic.

### B. Application Service Layer

Coordinates use cases:

- Create session.
- Close session.
- List sessions.
- Create profile.
- Validate policy.
- Inspect session.
- Run command.

### C. Session Manager

Responsible for:

- Session identifiers.
- Lifecycle state transitions.
- Process ownership.
- Session metadata.
- Concurrent session tracking.

### D. Policy Engine

Responsible for:

- Policy parsing.
- Policy validation.
- Permission resolution.
- Default-deny decisions.
- Conflict detection.
- Effective policy generation.

### E. Sandbox Backend

Defines a common interface for sandbox execution.

Initial backend:

`BubblewrapBackend`

Possible future backends:

- Native Landlock backend.
- Firejail compatibility backend.
- Other Linux sandbox implementations.

### F. Environment Builder

Responsible for:

- Environment-variable construction.
- Isolated home-directory selection.
- XDG path configuration.
- Shell initialization.
- Credential reference resolution.

### G. Process Supervisor

Responsible for:

- Child process creation.
- Signal forwarding.
- Process-tree tracking.
- Exit status collection.
- Graceful termination.
- Forced termination after timeout.

### H. Cleanup Manager

Responsible for:

- Temporary directory cleanup.
- Session resource ownership checks.
- Interrupted-session recovery.
- Cleanup verification.

### I. Integration Adapter Layer

Provides optional integrations with developer tools.

Initial adapters:

- Git.
- Claude Code.
- Codex CLI.
- SSH agent.

Adapters must never bypass the central policy engine.

---

# 8. Execution Model

## 8.1 Standard Session

A standard session should retain the normal user environment.

It may inherit the normal home directory and configuration, subject to user settings.

No additional security isolation should be implied unless a restrictive policy is enabled.

## 8.2 Persistent Isolated Session

A persistent isolated session should have:

- Its own managed home directory.
- Separate configuration.
- Separate shell history.
- Separate environment variables.
- Optional credential references.
- A reusable profile definition.

It should remain isolated from unrelated profiles.

## 8.3 Ephemeral Session

An ephemeral session should:

1. Generate a unique session identifier.
2. Create an isolated temporary storage location.
3. Construct the effective filesystem policy.
4. Build a clean environment.
5. Launch the sandbox backend.
6. Start the requested shell.
7. Track the process lifecycle.
8. Detect shell termination.
9. Terminate remaining owned processes.
10. Remove managed temporary resources.
11. Verify cleanup.

## 8.4 Restricted Sandbox Session

A restricted session should provide explicit access permissions.

For example:

- Project directory: read/write.
- System binaries: read/execute.
- User SSH directory: denied.
- Personal documents: denied.
- Network: disabled.
- Temporary directory: writable.

The effective policy must be validated before launch.

---

# 9. CLI Specification

The following commands define the proposed public interface.

## 9.1 Session Commands

### Start a default isolated session

`incog`

### Start a temporary session

`incog --temporary`

### Start a persistent profile

`incog --profile work`

### Start a selected shell

`incog --shell zsh`

### Run a command

`incog run -- npm test`

### Start a restricted project session

`incog --project ~/projects/example --policy restricted`

### List active sessions

`incog sessions`

### Inspect a session

`incog inspect <session-id>`

### Close a session

`incog close <session-id>`

### Close all Incog sessions

`incog close --all`

The application shall require confirmation for destructive bulk operations unless a non-interactive flag is explicitly supplied.

## 9.2 Profile Commands

`incog profile create work`

`incog profile list`

`incog profile show work`

`incog profile edit work`

`incog profile delete work`

## 9.3 Policy Commands

`incog policy list`

`incog policy show restricted`

`incog policy validate`

`incog policy inspect`

## 9.4 Diagnostic Commands

`incog doctor`

`incog version`

`incog completion zsh`

The command interface must remain consistent and versioned.

---

# 10. Configuration Specification

## 10.1 Configuration Location

Global configuration:

`~/.config/incog/config.toml`

Profile configuration:

`~/.config/incog/profiles/`

Policy definitions:

`~/.config/incog/policies/`

Managed persistent profile data:

`~/.local/share/incog/profiles/`

Temporary runtime data:

`$XDG_RUNTIME_DIR/incog/`

Temporary storage must use an appropriate private directory with restrictive permissions.

## 10.2 Example Configuration

```toml
[general]
default_shell = "zsh"
default_policy = "private"
cleanup_on_exit = true

[privacy]
telemetry = false
persist_command_output = false
persist_ephemeral_metadata = false

[defaults]
history = "isolated"
environment = "allowlist"
network = "host"
```

## 10.3 Example Profile

```toml
name = "work"
description = "Professional development identity"

[identity]
git_name = "Developer"
git_email = "developer@example.com"

[shell]
executable = "/usr/bin/zsh"
history = "isolated"

[filesystem]
home = "managed"
project_access = "explicit"

[network]
mode = "host"

[credentials]
mode = "external-reference"
```

These examples are illustrative schemas. Actual secret values must not be embedded in ordinary TOML configuration.

## 10.4 Example Security Policy

```toml
name = "restricted"

[filesystem]
default = "deny"

[[filesystem.rules]]
path = "/usr"
access = "read"

[[filesystem.rules]]
path = "/lib"
access = "read"

[[filesystem.rules]]
path = "/home/user/projects/example"
access = "read-write"

[[filesystem.rules]]
path = "/home/user/.ssh"
access = "deny"

[network]
mode = "disabled"

[process]
new_privileges = false
```

The final policy schema must define path precedence, symlink handling, mount behavior and unsupported permissions precisely.

---

# 11. Data Model

Incog shall use a small local data model.

## 11.1 Profile

Fields:

- `id`
- `name`
- `description`
- `shell`
- `home_directory`
- `environment_config`
- `credential_references`
- `policy_id`
- `created_at`
- `updated_at`

## 11.2 Session

Fields:

- `id`
- `profile_id`
- `session_type`
- `shell`
- `working_directory`
- `process_id`
- `lifecycle_state`
- `created_at`
- `started_at`
- `ended_at`
- `cleanup_state`
- `policy_snapshot`

## 11.3 Security Policy

Fields:

- `id`
- `name`
- `version`
- `filesystem_rules`
- `network_rules`
- `process_rules`
- `environment_rules`
- `created_at`
- `updated_at`

## 11.4 Credential Reference

Fields:

- `id`
- `profile_id`
- `provider`
- `reference_type`
- `external_reference`
- `created_at`

Credentials themselves should be stored in an appropriate external secret manager or operating-system credential store wherever possible.

## 11.5 Session Resource

Fields:

- `id`
- `session_id`
- `resource_type`
- `resource_path`
- `ownership_marker`
- `cleanup_status`

## 11.6 Storage Principles

- SQLite stores metadata, not terminal output.
- Ephemeral secrets must not be persisted in the database.
- Profile data must have restrictive filesystem permissions.
- Session identifiers must be unpredictable.
- Cleanup must validate resource ownership.
- Database migrations must be versioned.

---

# 12. Security Architecture

Security is a foundational product requirement, not an optional enhancement.

## 12.1 Threat Model

The application should primarily protect against:

- Accidental credential leakage between accounts.
- Unintentional access to sensitive host directories.
- Accidental persistence of shell history.
- Untrusted scripts accessing unrelated user files.
- AI coding agents modifying unrelated host resources.
- Cross-profile configuration contamination.
- Uncontrolled processes surviving session termination.

The application must document that it is not designed to defeat:

- A compromised host kernel.
- A malicious process with equivalent host-user privileges outside the sandbox.
- Hardware attacks.
- All side-channel attacks.
- Malicious terminal emulator behavior.
- Compromised external credential providers.
- Every possible sandbox escape vulnerability.

## 12.2 Defense-in-Depth Model

The security architecture should combine several independent mechanisms.

### Layer 1 — Filesystem isolation

Use mount namespaces and explicit mount policies.

### Layer 2 — Process isolation

Use PID namespaces where appropriate.

### Layer 3 — User isolation

Use user namespaces where supported.

### Layer 4 — Access-control restrictions

Use Landlock where available.

### Layer 5 — Syscall restrictions

Use seccomp-BPF for selected restricted policies.

### Layer 6 — Environment isolation

Use a clean, explicitly constructed environment.

### Layer 7 — Credential separation

Keep identity-specific credentials separate and expose them only when authorized.

### Layer 8 — Lifecycle management

Terminate owned processes and clean up managed temporary resources.

## 12.3 Default-Deny Principle

The restrictive policy should deny access by default and explicitly grant required permissions.

A policy must never silently grant access to the entire host home directory merely to make a tool work.

## 12.4 Credential Security

The system must not assume that changing `$HOME` alone isolates all credentials.

Applications may use:

- Hardcoded configuration paths.
- XDG directories.
- Shared credential stores.
- SSH agents.
- Browser authentication.
- Unix sockets.
- Environment variables.
- System services.

Application-specific adapters must identify these mechanisms and apply explicit policies.

## 12.5 D-Bus and Unix Socket Security

The system shall treat host Unix sockets and D-Bus access as sensitive capabilities.

Host sockets shall not be exposed to restricted sessions without explicit policy approval.

## 12.6 Terminal Privacy Limitations

The shell process does not control all terminal emulator behavior.

A terminal emulator may retain:

- Scrollback.
- Session logs.
- Recordings.
- Clipboard data.
- Search history.

Incog must not promise that it can remove all such data without terminal-specific support.

## 12.7 Cleanup and Data Erasure

The system shall distinguish between:

- Removing managed temporary files.
- Removing filesystem references.
- Securely overwriting storage.
- Preventing forensic recovery.

The product shall guarantee only the cleanup behavior it can verify.

It shall not claim guaranteed forensic erasure from SSDs, journaling filesystems, swap or external storage.

---

# 13. Terminal Compatibility Architecture

## 13.1 No Terminal Emulator Ownership

Incog shall not render terminal output or replace the user's preferred emulator.

## 13.2 PTY Compatibility

When invoked from an interactive terminal, Incog shall preserve the terminal's interactive behavior through standard process and PTY inheritance.

If the application must mediate a PTY, it shall use a proper PTY implementation and correctly handle:

- Terminal dimensions.
- Resize events.
- Signal delivery.
- Input forwarding.
- Output forwarding.
- Job control.
- Exit status.
- Terminal mode restoration.

## 13.3 Terminal-Agnostic Core

The core security functionality shall not depend on Kitty, GNOME Terminal, WezTerm or another specific emulator.

## 13.4 Optional Emulator Integrations

Future integrations may provide:

- Session labels.
- Custom title formats.
- Privacy indicators.
- Scrollback configuration.
- Session-specific keyboard shortcuts.

Failure of a terminal integration must not disable the core sandbox.

---

# 14. Application Adapter Framework

## 14.1 Purpose

Adapters provide controlled integration with developer applications.

## 14.2 Adapter Responsibilities

Each adapter shall define:

- Application identity.
- Supported versions.
- Configuration paths.
- Authentication mechanisms.
- Credential references.
- Required environment variables.
- Persistent-state behavior.
- Cleanup behavior.
- Known limitations.

## 14.3 Initial Adapter Priorities

1. Git.
2. SSH.
3. Claude Code.
4. Codex CLI.
5. npm and pnpm configuration.
6. Docker CLI.

## 14.4 Adapter Isolation

Adapters shall never independently grant filesystem or network access.

All requested permissions must pass through the central policy engine.

---

# 15. Error Handling

The system shall provide clear errors for:

- Missing Bubblewrap dependency.
- Unsupported namespace features.
- Insufficient permissions.
- Invalid security policy.
- Invalid filesystem paths.
- Profile corruption.
- Credential resolution failure.
- Session initialization failure.
- Process launch failure.
- Cleanup failure.
- Unsupported shell.
- Conflicting session configuration.

Errors should provide:

1. A human-readable explanation.
2. The failed operation.
3. The relevant diagnostic identifier.
4. A safe suggested action.

The application must never print secret values in error messages.

---

# 16. Testing Requirements

## 16.1 Unit Testing

Test:

- CLI argument parsing.
- Configuration validation.
- Policy resolution.
- Profile management.
- Environment construction.
- Session state transitions.
- Resource ownership validation.
- Cleanup logic.

## 16.2 Integration Testing

Test:

- Bubblewrap session creation.
- Zsh, Bash and Fish execution.
- Concurrent sessions.
- Temporary filesystem behavior.
- Filesystem access restrictions.
- Environment separation.
- Process termination.
- Profile isolation.
- Network policy enforcement.
- Landlock support detection.

## 16.3 Security Testing

Test scenarios must include:

- Attempted access to `~/.ssh`.
- Attempted access to host credential stores.
- Symlink traversal.
- Path traversal.
- Process visibility.
- Host PID signaling.
- Unix socket exposure.
- Environment-variable leakage.
- SSH agent exposure.
- Cross-profile file access.
- Sandbox process escape attempts.
- Malformed policy configuration.
- Cleanup ownership violations.

## 16.4 Compatibility Testing

Test on:

- Ubuntu LTS.
- Debian stable.
- Fedora.
- Arch Linux.

Test terminal emulators:

- GNOME Terminal.
- Kitty.
- WezTerm.
- Alacritty.
- Konsole.

Test shells:

- Bash.
- Zsh.
- Fish.

## 16.5 Performance Testing

Measure:

- Session initialization time.
- Memory overhead.
- Process startup overhead.
- Cleanup duration.
- Concurrent session resource usage.

## 16.6 Security Acceptance

A feature shall not be considered complete merely because a sandbox launches successfully.

The test suite must verify that forbidden operations actually fail.

---

# 17. User Experience Requirements

## 17.1 CLI Experience

The default workflow must be simple.

A user should be able to execute:

`incog`

and enter a private session without reading a lengthy configuration guide.

## 17.2 Session Feedback

The application should display:

- Active profile.
- Session type.
- Security policy.
- Network access status.
- Temporary or persistent storage status.

## 17.3 Error Clarity

Security failures must explain what restriction was unavailable and whether the session was prevented from launching.

## 17.4 Configuration Complexity

Advanced security controls may be exposed through configuration files, but common use cases must have sensible presets.

---

# 18. MVP Definition

The first release should prove that Incog can make existing terminal emulators support practical isolated sessions.

## MVP Features

### Core

- Rust CLI.
- Bubblewrap integration.
- Zsh and Bash support.
- Session lifecycle management.
- Process supervision.
- Linux capability detection.

### Privacy

- Temporary home directory.
- Shell-history isolation.
- Environment sanitization.
- Temporary configuration.
- Cleanup on exit.
- Cleanup after abnormal termination.

### Identity

- Named persistent profiles.
- Separate profile directories.
- Concurrent isolated profiles.
- Git identity separation.

### Security

- Mount namespace isolation.
- User namespace support.
- Explicit filesystem allowlists.
- Restricted access to sensitive directories.
- `no_new_privs`.
- Basic tested seccomp policy.

### Distribution

- Cargo installation.
- Debian/Ubuntu package.
- Documentation.
- Automated test suite.

## MVP Exclusions

- Desktop GUI.
- Windows support.
- macOS support.
- Full AI-agent orchestration.
- Advanced network proxy.
- Encrypted persistent profiles.
- Cloud synchronization.
- Enterprise management.

---

# 19. Development Roadmap

## Phase 1 — Technical Foundation

**Goal:** Prove that Incog can launch a shell in an isolated environment.

Deliverables:

- Rust project.
- CLI structure.
- Bubblewrap backend.
- Shell detection.
- PTY inheritance.
- Basic mount namespace isolation.
- Initial security tests.

Exit criteria: A user can execute `incog` from an existing terminal and enter a functioning isolated shell.

## Phase 2 — Incognito Mode

**Goal:** Implement temporary sessions.

Deliverables:

- Temporary home directory.
- Shell-history suppression.
- Environment sanitization.
- Temporary storage.
- Session lifecycle tracking.
- Cleanup manager.
- Interrupted-session cleanup.

Exit criteria: Temporary sessions do not write normal shell history or persist managed temporary files after successful cleanup.

## Phase 3 — Identity Profiles

**Goal:** Enable multiple independent developer identities.

Deliverables:

- Profile management.
- Separate home directories.
- Profile-specific shell configuration.
- Git identity integration.
- Credential reference model.
- Concurrent sessions.

Exit criteria: Two simultaneous sessions can use separate profiles without unintended credential or configuration sharing.

## Phase 4 — Security Hardening

**Goal:** Establish robust, testable isolation policies.

Deliverables:

- Landlock integration.
- Seccomp policy.
- Network restrictions.
- D-Bus and Unix socket policy.
- Filesystem policy inspection.
- Security test suite.
- Threat model documentation.

Exit criteria: Restriction tests demonstrate that unauthorized access is denied under supported configurations.

## Phase 5 — Developer Integrations

**Goal:** Make Incog valuable to modern AI-assisted development workflows.

Deliverables:

- Claude Code integration.
- Codex CLI integration.
- SSH integration.
- Package-manager configuration isolation.
- Generic application adapter interface.

Exit criteria: Supported developer CLI tools can operate with separate profiles and independently configured permissions.

## Phase 6 — Public Release

**Goal:** Deliver a stable open-source developer tool.

Deliverables:

- Documentation website.
- Installation packages.
- Security documentation.
- Example policies.
- Compatibility matrix.
- Release automation.
- Contribution guidelines.
- Public issue tracker.

---

# 20. Acceptance Criteria

The MVP shall be accepted when the following criteria are satisfied.

### AC-001

A user can start Incog from an existing supported terminal emulator without switching to a different terminal application.

### AC-002

The user can launch an isolated Zsh or Bash session.

### AC-003

The temporary session does not write to the user's normal shell-history file.

### AC-004

The temporary session uses a separate managed home directory.

### AC-005

The temporary session is cleaned up after normal termination.

### AC-006

The application detects and reports incomplete cleanup after abnormal termination.

### AC-007

Two different persistent profiles can run simultaneously.

### AC-008

The two profiles have independent configuration and shell history.

### AC-009

A restrictive session cannot read explicitly denied host directories under the tested supported configuration.

### AC-010

A session cannot access a host SSH agent unless explicitly authorized.

### AC-011

A session cannot inherit arbitrary sensitive environment variables by default.

### AC-012

The application correctly forwards terminal input, output, signals and resize events.

### AC-013

The application reports unsupported security features instead of silently ignoring requested restrictions.

### AC-014

The system does not persist terminal output or shell commands in ordinary operation.

### AC-015

The system provides automated integration tests for core isolation behavior.

### AC-016

The application documents all known limitations of temporary data deletion and terminal emulator persistence.

---

# 21. Risks and Technical Challenges

## 21.1 Linux Distribution Differences

Namespace availability, kernel configuration and security policies may differ between distributions.

Mitigation: Runtime capability detection and a documented compatibility matrix.

## 21.2 Credential Leakage

Some applications use global credential stores or host-level sockets.

Mitigation: Explicit credential adapters, environment sanitization and restrictive socket policies.

## 21.3 Terminal Emulator Persistence

The terminal emulator may retain output independently of Incog.

Mitigation: Optional emulator-specific integrations and clear user disclosure.

## 21.4 Sandbox Compatibility

Restrictive policies may break legitimate developer workflows.

Mitigation: Preset policies, permission inspection and explicit policy customization.

## 21.5 Security Misconfiguration

Incorrect Bubblewrap arguments may create a false sense of isolation.

Mitigation: Centralized policy construction, fail-closed behavior, security reviews and adversarial testing.

## 21.6 Cleanup Reliability

Processes may survive unexpectedly or resources may remain after a crash.

Mitigation: Process-tree tracking, ownership markers, lifecycle supervision and startup cleanup.

## 21.7 Scope Expansion

Supporting every CLI tool and every Linux distribution from the beginning would make the MVP unnecessarily complex.

Mitigation: Start with Ubuntu/Debian, Zsh/Bash and a small number of tested profiles.

---

# 22. Distribution and Open-Source Strategy

## 22.1 Distribution

Initial distribution channels:

- GitHub releases.
- Cargo installation.
- Debian packages.
- Ubuntu packages.
- Fedora RPM packages.

## 22.2 Licensing

Recommended initial license: Apache-2.0 or MIT.

The final choice should consider dependencies, contribution policy and commercial distribution goals.

## 22.3 Documentation

The project shall include:

- Quick start.
- Installation guide.
- Architecture documentation.
- Security model.
- Threat model.
- Configuration reference.
- CLI reference.
- Troubleshooting.
- Compatibility matrix.
- Developer contribution guide.

## 22.4 Community Strategy

The project should target:

- Linux developers.
- AI coding-agent users.
- Security-conscious developers.
- Open-source maintainers.
- Developers managing multiple client identities.

---

# 23. Definition of Done

A feature is complete only when:

1. Functional requirements are implemented.
2. Security requirements are tested.
3. Errors are handled.
4. Documentation is updated.
5. Automated tests pass.
6. Compatibility limitations are documented.
7. No secret values are exposed in logs.
8. The feature does not weaken existing isolation policies.
9. The implementation has been reviewed for unsafe process and filesystem handling.

---

# 24. Final Product Definition

Incog is a Linux-native terminal session isolation package that allows developers to create private, temporary and persistent execution environments within their existing terminal emulators.

It provides an abstraction over Linux sandboxing technologies, shell configuration, filesystem restrictions, environment management and developer identity isolation.

Its central product promise is:

**Your terminal. Your workflow. Your isolated environment.**

Incog does not ask developers to change terminals. It gives the terminals they already trust a new capability: running private and controlled sessions.

The initial product should prioritize three things above everything else:

1. Reliable ephemeral sessions.
2. Independent developer identities.
3. Strong, verifiable isolation.

Everything else should build on those foundations.
