# CLI exit codes

Stable exit codes for the `incog` binary (NFR-034). Defined in `incog_domain::exit::ExitCode`.

| Code | Name | When |
|------|------|------|
| 0 | Success | Command completed successfully, or a sandboxed command exited 0. |
| 1 | General | Unexpected failure not covered below. |
| 2 | Usage | Invalid flags or arguments (e.g. `--profile` with `--temporary`). |
| 3 | Sandbox | Bubblewrap/sandbox unavailable, `incog doctor` failures, or sandbox execution errors. |
| 4 | Policy | Policy load, compile, or validation failed. |
| 5 | Session | Session lifecycle conflict (e.g. profile lock, stale session state). |
| 6 | Config | Profile, credential, or local storage errors. |

When you run a command inside a session (`incog run -- …`), the process exit code is the **sandboxed command’s** exit status on success (0–255), not an Incog failure code.

Errors printed to stderr are passed through **`redact_text`** (FR-102) so known secrets and sensitive env values are masked.