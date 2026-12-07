mod desktop;
mod diagnostics;
mod kitty;
mod osc_tint;
mod picker;
mod term_ui;
#[cfg(feature = "tray")]
mod tray;
mod views;
mod window;

use std::ffi::OsString;

use clap::{Parser, Subcommand};
use incog_core::policy::{
    compile_policy, list_policy_names, load_config, load_policy_by_name, policy_text,
    validate_deny_vs_mounts,
};
use incog_core::tools::list_import_block_reason;
use incog_core::tools::IntegrationAvailability;
use incog_core::{
    add_profile_command_credential, add_profile_credential, close_session,
    create_profile_with_options, delete_profile, die_error, import_claude_workspace_to_profile,
    import_profile_shell_config, inspect_tool, list_active_sessions, list_host_integrations,
    list_profile_credentials, list_profile_integrations, list_profiles, print_doctor,
    recover_interrupted_sessions, remove_profile_credential, run_doctor, show_profile,
    update_profile, CoreError, CreateSessionRequest, ProfileUpdate, SessionService,
};
use incog_domain::policy::{FilesystemDefault, SecurityPolicy};
use incog_domain::{is_sensitive_env_key, redact::redact_text, ExitCode};

const VERSION: &str = env!("CARGO_PKG_VERSION");

const EPHEMERAL_DISCLAIMER: &str =
    "Privacy: ephemeral mode removes Incog-managed temp files only. \
Terminal scrollback, swap, backups, and other host logs are outside Incog's control.";

#[derive(Parser)]
#[command(
    name = "incog",
    version = VERSION,
    about = "Terminal session isolation and privacy",
    after_help = "Full reference: `man incog`, `man incog-<command>`, or https://incog-cli.vercel.app/cli.html\nGuide: https://incog-cli.vercel.app/docs.html · Security model: https://incog-cli.vercel.app/security.html"
)]
struct Cli {
    /// Open in a new terminal window that shows the Incog icon in the dock
    #[arg(long)]
    window: bool,

    /// Ephemeral / incognito session
    #[arg(long)]
    temporary: bool,

    /// Identity profile name
    #[arg(long)]
    profile: Option<String>,

    /// Shell executable
    #[arg(long)]
    shell: Option<OsString>,

    /// Security policy preset name
    #[arg(long, default_value = "private")]
    policy: String,

    /// Start the session in this project directory (it is the writable working directory)
    #[arg(long, value_name = "DIR")]
    project: Option<std::path::PathBuf>,

    /// Descriptive session name, shown by `incog sessions` and usable with `close`/`inspect`
    #[arg(long)]
    name: Option<String>,

    /// Show what the session would be allowed to do, then exit without starting it
    #[arg(long)]
    preview: bool,

    /// Debug logging to stderr for this run (secrets redacted, nothing saved)
    #[arg(long, global = true)]
    debug: bool,

    /// Close the session after this long (90s, 30m, 2h, 1d)
    #[arg(long, value_name = "DURATION", value_parser = incog_domain::sandbox::parse_duration_secs)]
    max_age: Option<u64>,

    /// Close the session after this long without keyboard input (30m, 2h)
    #[arg(long, value_name = "DURATION", value_parser = incog_domain::sandbox::parse_idle_timeout_secs)]
    idle_timeout: Option<u64>,

    #[command(subcommand)]
    command: Option<Commands>,
}

/// Session options accepted after `run` as well as before it
/// (`incog run --profile work -- cmd` and `incog --profile work run -- cmd`).
#[derive(clap::Args, Clone, Default)]
struct RunOpts {
    /// Open in a new terminal window that shows the Incog icon in the dock
    #[arg(long = "window", id = "run_window")]
    window: bool,
    /// Ephemeral / incognito session
    #[arg(long = "temporary", id = "run_temporary")]
    temporary: bool,
    /// Identity profile name
    #[arg(long = "profile", id = "run_profile")]
    profile: Option<String>,
    /// Shell executable
    #[arg(long = "shell", id = "run_shell")]
    shell: Option<OsString>,
    /// Security policy preset name [default: private]
    #[arg(long = "policy", id = "run_policy")]
    policy: Option<String>,
    /// Start the session in this project directory (it is the writable working directory)
    #[arg(long = "project", id = "run_project", value_name = "DIR")]
    project: Option<std::path::PathBuf>,
    /// Descriptive session name, shown by `incog sessions` and usable with `close`/`inspect`
    #[arg(long = "name", id = "run_name")]
    name: Option<String>,
    /// Show what the session would be allowed to do, then exit without starting it
    #[arg(long = "preview", id = "run_preview")]
    preview: bool,
    /// Close the session after this long (90s, 30m, 2h, 1d)
    #[arg(long = "max-age", id = "run_max_age", value_name = "DURATION", value_parser = incog_domain::sandbox::parse_duration_secs)]
    max_age: Option<u64>,
    /// Close the session after this long without keyboard input (30m, 2h)
    #[arg(long = "idle-timeout", id = "run_idle_timeout", value_name = "DURATION", value_parser = incog_domain::sandbox::parse_idle_timeout_secs)]
    idle_timeout: Option<u64>,
}

impl Cli {
    /// Options given after `run` win over the same options given before it.
    fn merge_run_opts(&mut self) {
        let Some(Commands::Run { opts, .. }) = &self.command else {
            return;
        };
        let o = opts.clone();
        self.window |= o.window;
        self.temporary |= o.temporary;
        self.preview |= o.preview;
        if o.profile.is_some() {
            self.profile = o.profile;
        }
        if o.shell.is_some() {
            self.shell = o.shell;
        }
        if let Some(p) = o.policy {
            self.policy = p;
        }
        if o.project.is_some() {
            self.project = o.project;
        }
        if o.name.is_some() {
            self.name = o.name;
        }
        if o.max_age.is_some() {
            self.max_age = o.max_age;
        }
        if o.idle_timeout.is_some() {
            self.idle_timeout = o.idle_timeout;
        }
    }
}

#[derive(Subcommand)]
enum Commands {
    /// List sessions (default: active only)
    Sessions {
        /// Include ended sessions (incognito sessions leave no record)
        #[arg(long)]
        all: bool,
    },
    /// Close a session by id, id prefix or name (or all running sessions with `--all`)
    Close {
        session_id: Option<String>,
        /// Close every running session
        #[arg(long)]
        all: bool,
        /// Do not ask for confirmation with `--all`
        #[arg(long, short = 'y')]
        yes: bool,
    },
    /// Show details of one session (id, id prefix or name)
    Inspect { session: String },
    /// Print a shell completion script (bash, zsh, fish, elvish, powershell)
    Completion {
        #[arg(value_name = "SHELL")]
        target: clap_complete::Shell,
    },
    /// Diagnostics for kernel and sandbox dependencies
    Doctor,
    /// App launcher entry with the Incog icon and one action per profile
    Desktop {
        #[command(subcommand)]
        command: DesktopCommands,
    },
    /// Panel icon: running sessions, new Incog windows, start at login
    Tray,
    /// Choose a session from a menu (bound to Ctrl+Alt+I by the shell helpers)
    Pick {
        /// Print the chosen command line instead of running it (for shell widgets)
        #[arg(long)]
        print: bool,
    },
    /// Show version information
    Version,
    /// Write man pages (incog.1, incog-profile.1, ...) into DIR
    #[command(hide = true)]
    Man {
        #[arg(value_name = "DIR")]
        dir: std::path::PathBuf,
    },
    /// Run a command in an isolated session
    Run {
        #[command(flatten)]
        opts: RunOpts,
        #[arg(trailing_var_arg = true, allow_hyphen_values = true, required = true)]
        command: Vec<String>,
    },
    /// Profile management
    Profile {
        #[command(subcommand)]
        command: ProfileCommands,
    },
    /// Policy inspection
    Policy {
        #[command(subcommand)]
        command: PolicyCommands,
    },
    /// Recover stale session metadata and temporary directories
    Recover,
    /// Developer tool integrations (Git, SSH, Claude Code, Codex)
    Integrations {
        #[command(subcommand)]
        command: IntegrationCommands,
    },
}

#[derive(Subcommand)]
enum DesktopCommands {
    /// Add "Incog" to the desktop app launcher (kept in sync with your profiles)
    Install,
    /// Remove the launcher entry and icons
    Remove,
}

#[derive(Subcommand)]
enum IntegrationCommands {
    /// Detect developer tools installed on this machine
    List,
    /// Show where a profile keeps each tool's config
    Profile { name: String },
    /// Resolved binary, mounts, and sandbox env for one tool
    Inspect {
        tool: String,
        #[arg(long)]
        profile: Option<String>,
    },
    /// Copy Claude Code conversations into a profile, from the host or another profile
    ///
    /// Merges: files already in the profile are kept, unchanged ones are
    /// skipped, nothing is deleted. Never runs on its own.
    #[command(after_help = "Examples:
  incog integrations import claude --profile work --project . --dry-run
  incog integrations import claude --profile work --full
  incog integrations import claude --profile client --from work --project ~/src/app")]
    Import {
        /// Tool to import (only `claude` for now)
        #[arg(value_name = "TOOL")]
        tool: String,
        /// Profile to copy into
        #[arg(long)]
        profile: String,
        /// Only this project's conversations and prompt history (repeatable)
        #[arg(long = "project", value_name = "DIR")]
        projects: Vec<std::path::PathBuf>,
        /// `host` or another profile name
        #[arg(long, default_value = "host")]
        from: String,
        #[arg(
            long,
            help = "Also copy .credentials.json and .claude.json (OAuth / identity)"
        )]
        with_auth: bool,
        #[arg(long, help = "Merge settings.json from source")]
        settings: bool,
        #[arg(
            long,
            help = "Merge plugins, agents, themes (settings.json), IDE/session helpers, CLAUDE.md"
        )]
        full: bool,
        /// Show what would be copied without copying
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Subcommand)]
enum ProfileCommands {
    /// Create a profile: its own home, shell history, git identity and logins
    Create {
        name: String,
        #[arg(long)]
        description: Option<String>,
        /// Copy host shell rc into the profile (zsh/bash/fish); see integrations/shell/README.md
        #[arg(long)]
        copy_shell_config: bool,
        /// Forward the host SSH agent into this profile's sessions (not under restricted policies)
        #[arg(long)]
        ssh_agent: bool,
        /// Forward the host gpg-agent (signing only) into this profile's sessions
        #[arg(long)]
        gpg_agent: bool,
    },
    /// Import or refresh shell startup from the host into a profile home
    ImportShellConfig { name: String },
    /// List profiles
    List,
    /// Show one profile's settings
    Show { name: String },
    /// Delete a profile and its home (logins, history, files). Asks first.
    Delete {
        name: String,
        /// Do not ask for confirmation
        #[arg(long, short = 'y')]
        yes: bool,
    },
    /// Open the profile file in $VISUAL/$EDITOR and validate it on save
    Edit { name: String },
    /// Environment a session of this profile gets (secret values hidden)
    Env { name: String },
    /// Keep a CLI tool's config inside the profile: VAR=path-in-profile-home
    Tool {
        #[command(subcommand)]
        command: ProfileToolCommands,
    },
    /// Change a profile: policy, shell, git identity, environment, agents
    Update {
        name: String,
        #[arg(long)]
        description: Option<String>,
        #[arg(long)]
        policy: Option<String>,
        #[arg(long)]
        shell: Option<String>,
        #[arg(long)]
        git_name: Option<String>,
        #[arg(long)]
        git_email: Option<String>,
        /// Git signing key: a GPG key id, or `key::ssh-ed25519 AAAA...` (works with the forwarded agent)
        #[arg(long)]
        git_signing_key: Option<String>,
        /// Git signing format: openpgp, ssh or x509
        #[arg(long, value_parser = ["openpgp", "ssh", "x509"])]
        git_signing_format: Option<String>,
        /// Sign commits and tags
        #[arg(long, conflicts_with = "no_sign_commits")]
        sign_commits: bool,
        #[arg(long, conflicts_with = "sign_commits")]
        no_sign_commits: bool,
        #[arg(long, value_parser = parse_kv)]
        set_env: Vec<(String, String)>,
        #[arg(long)]
        unset_env: Vec<String>,
        #[arg(long, conflicts_with = "no_claude")]
        claude: bool,
        #[arg(long, conflicts_with = "claude")]
        no_claude: bool,
        #[arg(long, conflicts_with = "no_codex")]
        codex: bool,
        #[arg(long, conflicts_with = "codex")]
        no_codex: bool,
        /// Forward the host SSH agent into this profile's sessions
        #[arg(long, conflicts_with = "no_ssh_agent")]
        ssh_agent: bool,
        #[arg(long, conflicts_with = "ssh_agent")]
        no_ssh_agent: bool,
        /// Forward the host gpg-agent (signing only) into this profile's sessions
        #[arg(long, conflicts_with = "no_gpg_agent")]
        gpg_agent: bool,
        #[arg(long, conflicts_with = "gpg_agent")]
        no_gpg_agent: bool,
        /// Re-copy host shell rc into the profile home
        #[arg(long)]
        copy_shell_config: bool,
    },
    /// Secrets a profile's sessions get: files and password-manager commands
    Credential {
        #[command(subcommand)]
        command: ProfileCredentialCommands,
    },
}

#[derive(Subcommand)]
enum ProfileCredentialCommands {
    /// List a profile's secret references
    List { profile: String },
    /// Reference a secret: a host file (`--file`, mounted read-only) or a
    /// secret manager command (`--env VAR -- pass show work/token`), run on
    /// the host at session start; the secret only lives in that session's
    /// environment.
    Add {
        profile: String,
        name: String,
        #[arg(long, conflicts_with_all = ["env", "command"], required_unless_present = "env")]
        file: Option<String>,
        #[arg(long, requires = "file")]
        target: Option<String>,
        #[arg(long, requires = "file")]
        import: bool,
        /// Session environment variable that receives the secret.
        #[arg(long, requires = "command")]
        env: Option<String>,
        /// Secret manager command, after `--` (no shell).
        #[arg(last = true)]
        command: Vec<String>,
    },
    /// Remove a secret reference from a profile
    Remove { profile: String, name: String },
}

fn print_integration_inspect(report: &incog_core::tools::IntegrationInspectReport) {
    println!("integration: {}", report.name);
    if let Some(ref p) = report.profile {
        println!("profile: {p}");
    }
    if let Some(ref b) = report.resolved_binary {
        println!("binary: {}", b.display());
    }
    if let Some(ref v) = report.version_line {
        println!("version: {v}");
    }
    if let Some(ref root) = report.profile_config_root {
        println!("profile config root: {root}");
    }
    let spec = incog_core::tools::adapter_spec(report.id);
    for (label, value) in [
        ("supported versions", spec.supported_versions),
        ("config paths", spec.config_paths),
        ("authentication", spec.authentication),
        ("credential references", spec.credential_references),
        ("environment", spec.environment),
        ("persistent state", spec.persistent_state),
        ("cleanup", spec.cleanup),
        ("limitations", spec.limitations),
    ] {
        println!("{label}: {value}");
    }
    if !report.execution_mounts.is_empty() {
        println!("execution mounts (host → sandbox, read-only):");
        for m in &report.execution_mounts {
            println!("  [{}] {} → {}", m.access, m.host, m.target);
        }
    }
    if !report.sandbox_environment.is_empty() {
        println!("sandbox environment:");
        for (k, v) in &report.sandbox_environment {
            let shown = if is_sensitive_env_key(k) {
                "[set]".to_string()
            } else {
                v.clone()
            };
            println!("  {k}={shown}");
        }
    }
    for note in &report.notes {
        println!("note: {note}");
    }
}

fn integration_id_label(id: incog_core::tools::IntegrationId) -> &'static str {
    use incog_core::tools::IntegrationId;
    match id {
        IntegrationId::Git => "Git",
        IntegrationId::SshAgent => "SSH agent",
        IntegrationId::ClaudeCode => "Claude Code",
        IntegrationId::Codex => "Codex",
        IntegrationId::Npm => "npm",
        IntegrationId::Docker => "Docker",
    }
}

fn parse_kv(arg: &str) -> Result<(String, String), String> {
    let (k, v) = arg
        .split_once('=')
        .ok_or_else(|| "expected KEY=VALUE".to_string())?;
    incog_domain::redact::validate_env_entry(k, v)?;
    Ok((k.to_string(), v.to_string()))
}

#[derive(Subcommand)]
enum ProfileToolCommands {
    /// e.g. `incog profile tool add work gh GH_CONFIG_DIR=.config/gh`
    Add {
        profile: String,
        tool: String,
        #[arg(required = true, value_parser = parse_tool_env)]
        env: Vec<(String, String)>,
    },
    /// Stop keeping a tool's config in the profile
    Remove { profile: String, tool: String },
    /// List the tools whose config is kept in the profile
    List { profile: String },
}

fn parse_tool_env(arg: &str) -> Result<(String, String), String> {
    let (k, v) = parse_kv(arg)?;
    incog_core::profile::validate_home_relative(&v)?;
    Ok((k, v))
}

#[derive(Subcommand)]
enum PolicyCommands {
    /// List policies
    List,
    /// Print a policy file
    Show { name: String },
    /// Check a policy (all policies when no name is given)
    Validate { name: Option<String> },
    /// Effective permissions of a policy (the one a bare `incog` would use when no name is given)
    Inspect { name: Option<String> },
}

fn die_core(err: CoreError) -> ! {
    die_error(err);
}

fn die_usage(msg: &str) -> ! {
    die_usage_hint(msg, "`incog --help`")
}

/// A usage error with a hint that says what to do about this one.
fn die_usage_hint(msg: &str, hint: &str) -> ! {
    eprintln!("error[E-USAGE]: {}", redact_text(msg));
    eprintln!("  try: {hint}");
    std::process::exit(ExitCode::Usage.as_i32());
}

fn die_policy(msg: &str) -> ! {
    eprintln!("error[E-POLICY-INVALID]: {}", redact_text(msg));
    eprintln!("  try: `incog policy list`, then `incog policy validate <name>`");
    std::process::exit(ExitCode::Policy.as_i32());
}

const DEBUG_DISCLOSURE: &str = "incog: debug logging on (stderr only, nothing is written to disk). \
It shows commands, paths, policy and sandbox decisions; values that look like secrets are redacted.";

/// FR-101/105: `INCOG_LOG_FORMAT=json` emits structured events; `--debug` or
/// `RUST_LOG` raise the level. Every line goes through the redacting writer.
fn init_logging(debug: bool) {
    let filter = if debug {
        tracing_subscriber::EnvFilter::new("debug")
    } else {
        let json = std::env::var("INCOG_LOG_FORMAT").as_deref() == Ok("json");
        tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
            tracing_subscriber::EnvFilter::new(if json { "info" } else { "error" })
        })
    };
    if debug {
        eprintln!("{DEBUG_DISCLOSURE}");
    }
    let builder = tracing_subscriber::fmt()
        .with_writer(diagnostics::RedactingStderr)
        .with_ansi(std::io::IsTerminal::is_terminal(&std::io::stderr()))
        .with_env_filter(filter);
    if std::env::var("INCOG_LOG_FORMAT").as_deref() == Ok("json") {
        builder.json().with_current_span(false).init();
    } else {
        builder.init();
    }
}

fn operation_name(cmd: Option<&Commands>) -> &'static str {
    match cmd {
        None => "start session",
        Some(Commands::Run { .. }) => "run command in session",
        Some(Commands::Sessions { .. }) => "list sessions",
        Some(Commands::Close { .. }) => "close session",
        Some(Commands::Inspect { .. }) => "inspect session",
        Some(Commands::Profile { .. }) => "manage profile",
        Some(Commands::Policy { .. }) => "inspect policy",
        Some(Commands::Recover) => "recover sessions",
        Some(Commands::Doctor) => "diagnose system",
        Some(Commands::Integrations { .. }) => "manage integrations",
        Some(_) => "incog",
    }
}

fn main() {
    let mut cli = Cli::parse();
    cli.merge_run_opts();
    init_logging(cli.debug);
    incog_core::set_operation(operation_name(cli.command.as_ref()));
    if cli.window {
        open_in_window();
    }
    if let Some(dir) = &cli.project {
        enter_project(dir);
    }
    if let Some(name) = &cli.name {
        if let Err(msg) = validate_session_name(name) {
            die_usage(&msg);
        }
    }
    wire_incog_exec_env();
    if matches!(
        cli.command,
        None | Some(
            Commands::Run { .. }
                | Commands::Doctor
                | Commands::Recover
                | Commands::Sessions { .. }
                | Commands::Close { .. }
        )
    ) && !matches!(cli.command, Some(Commands::Doctor | Commands::Recover))
    {
        if let Err(err) = recover_interrupted_sessions() {
            die_core(err);
        }
    }

    if let Some(ref cmd) = cli.command {
        // Rust ignores SIGPIPE, so printing to a closed pipe (`incog sessions |
        // head -1`) panics. Commands that only print take the default action
        // and end quietly; `run` and `tray` keep ignoring it, so a session
        // whose terminal goes away still cleans up.
        if !matches!(cmd, Commands::Run { .. } | Commands::Tray) {
            unsafe {
                libc::signal(libc::SIGPIPE, libc::SIG_DFL);
            }
        }
        dispatch_subcommand(&cli, cmd);
        return;
    }

    run_interactive_session(&cli);
}

fn dispatch_subcommand(cli: &Cli, cmd: &Commands) {
    match cmd {
        Commands::Sessions { all } => match SessionService::new().list(*all) {
            Ok(rows) if rows.is_empty() && views::fancy() => views::no_sessions(*all),
            Ok(rows) if rows.is_empty() => println!("no sessions recorded yet"),
            Ok(rows) if views::fancy() => {
                let view: Vec<views::SessionView> = rows
                    .iter()
                    .map(|r| views::SessionView {
                        id: &r.id,
                        name: r.name.as_deref(),
                        profile: r.profile_name.as_deref(),
                        policy: &r.policy_name,
                        shell: &r.shell,
                        state: &r.lifecycle_state,
                        created_at: &r.created_at,
                        cwd: r.working_dir.as_deref(),
                    })
                    .collect();
                views::sessions(&view, *all);
            }
            Ok(rows) => {
                for row in rows {
                    let opt = |key: &str, v: &Option<String>| {
                        v.as_ref()
                            .map(|v| format!("  {key}={v}"))
                            .unwrap_or_default()
                    };
                    println!(
                        "{}  {}  {}  policy={}  state={}  started={}{}{}{}",
                        row.id,
                        row.session_type,
                        row.shell,
                        row.policy_name,
                        row.lifecycle_state,
                        format_time(&row.created_at),
                        opt("name", &row.name),
                        opt("profile", &row.profile_name),
                        opt("cwd", &row.working_dir),
                    );
                }
            }
            Err(err) => die_core(err),
        },
        Commands::Inspect { session } => inspect_session(session),
        Commands::Completion { target } => {
            use clap::CommandFactory;
            use std::io::Write;
            let mut script = Vec::new();
            clap_complete::generate(*target, &mut Cli::command(), "incog", &mut script);
            // Ignore a closed pipe (`incog completion zsh | head`).
            let _ = std::io::stdout().write_all(&script);
        }
        Commands::Close {
            session_id,
            all,
            yes,
        } => {
            if *all {
                confirm_close_all(*yes);
                match incog_core::close_all_sessions() {
                    Ok(0) => println!("no sessions were running"),
                    Ok(1) => println!("closed 1 session"),
                    Ok(n) => println!("closed {n} sessions"),
                    Err(err) => die_core(err),
                }
            } else {
                let Some(session_id) = session_id else {
                    die_usage_hint(
                        "which session? give its ID or name, or --all",
                        "`incog sessions` lists running sessions",
                    );
                };
                match close_session(session_id) {
                    Ok(()) => println!("session {session_id} closed"),
                    Err(err) => die_core(err),
                }
            }
        }
        Commands::Integrations { command } => match command {
            IntegrationCommands::List if views::fancy() => {
                views::integrations(&list_host_integrations());
            }
            IntegrationCommands::List => {
                for probe in list_host_integrations() {
                    let state = match &probe.availability {
                        IntegrationAvailability::Installed => "installed",
                        IntegrationAvailability::NotFound => "missing",
                        IntegrationAvailability::Optional { .. } => "optional",
                    };
                    let bin = probe
                        .binary
                        .as_ref()
                        .map(|p| format!("  bin={}", p.display()))
                        .unwrap_or_default();
                    let note = match &probe.availability {
                        IntegrationAvailability::Optional { note } => format!("  ({note})"),
                        _ => String::new(),
                    };
                    println!("{:<14} {:<10}{}{}", probe.name, state, bin, note);
                    println!("  {}", probe.isolation_summary);
                }
            }
            IntegrationCommands::Profile { name } => match list_profile_integrations(name) {
                Ok(rows) if views::fancy() => {
                    let view: Vec<(&str, bool, String)> = rows
                        .iter()
                        .map(|r| (integration_id_label(r.id), r.configured, r.path.clone()))
                        .collect();
                    views::profile_integrations(name, &view);
                }
                Ok(rows) => {
                    println!("profile `{name}` integration paths:");
                    for row in rows {
                        let mark = if row.configured { "ok" } else { "missing" };
                        let label = integration_id_label(row.id);
                        println!("  {label:<14} [{mark}] {}", row.path);
                    }
                }
                Err(err) => die_core(err),
            },
            IntegrationCommands::Inspect { tool, profile } => {
                match inspect_tool(tool, profile.as_deref()) {
                    Ok(report) => print_integration_inspect(&report),
                    Err(err) => die_core(err),
                }
            }
            IntegrationCommands::Import {
                tool,
                profile,
                projects,
                from,
                with_auth,
                settings,
                full,
                dry_run,
            } => {
                if tool != "claude" {
                    die_usage_hint(
                        &format!("`{tool}` cannot be imported yet; only `claude` can"),
                        "`incog integrations import claude --profile NAME --dry-run`",
                    );
                }
                use incog_core::tools::ClaudeImportOptions;
                let projects: Vec<std::path::PathBuf> = projects
                    .iter()
                    .map(|p| {
                        std::fs::canonicalize(p)
                            .unwrap_or_else(|_| std::env::current_dir().unwrap_or_default().join(p))
                    })
                    .collect();
                let opts = ClaudeImportOptions {
                    with_auth: *with_auth,
                    with_settings: *settings || *full,
                    full: *full,
                    dry_run: *dry_run,
                    projects,
                };
                match import_claude_workspace_to_profile(profile, from, opts) {
                    Ok(report) if views::fancy() => {
                        views::claude_import(profile, from, &report, *dry_run, *with_auth);
                    }
                    Ok(report) => {
                        println!(
                            "claude import: {} → {}",
                            report.source.display(),
                            report.dest.display()
                        );
                        println!(
                            "files={} bytes={}{}",
                            report.files_copied,
                            report.bytes_copied,
                            if *dry_run { " (dry run)" } else { "" }
                        );
                        if !report.skipped.is_empty() {
                            println!("skipped:");
                            for line in &report.skipped {
                                println!("  {line}");
                            }
                        }
                        if !with_auth {
                            eprintln!(
                                "note: auth not copied; run claude in the profile to sign in, or pass --with-auth"
                            );
                        }
                    }
                    Err(err) => die_core(err),
                }
            }
        },
        Commands::Recover => match recover_interrupted_sessions() {
            Ok(report) => {
                let n = |count: usize, one: &str, many: &str| {
                    (count > 0).then(|| format!("{count} {}", if count == 1 { one } else { many }))
                };
                let done: Vec<String> = [
                    n(
                        report.stale_marked,
                        "dead session marked as ended",
                        "dead sessions marked as ended",
                    ),
                    n(
                        report.processes_terminated,
                        "leftover process stopped",
                        "leftover processes stopped",
                    ),
                    n(
                        report.directories_removed + report.orphan_tmp_removed,
                        "leftover temporary home removed",
                        "leftover temporary homes removed",
                    ),
                ]
                .into_iter()
                .flatten()
                .collect();
                if done.is_empty() {
                    println!("recover: nothing to clean up");
                } else {
                    println!("recover: {}", done.join(", "));
                }
            }
            Err(err) => die_core(err),
        },
        Commands::Pick { print } => pick_session(*print),
        Commands::Tray => {
            #[cfg(feature = "tray")]
            if let Err(err) = tray::run() {
                eprintln!("error: {err}");
                std::process::exit(1);
            }
            #[cfg(not(feature = "tray"))]
            {
                eprintln!("error: this build of incog has no panel icon (built without the `tray` feature)");
                std::process::exit(1);
            }
        }
        Commands::Desktop { command } => match command {
            DesktopCommands::Install => match desktop::install(&profile_names()) {
                Ok(path) => {
                    println!("installed launcher: {}", path.display());
                    println!("find \"Incog\" in your app grid; right-click it for profiles");
                }
                Err(err) => {
                    eprintln!("error: {err}");
                    std::process::exit(1);
                }
            },
            DesktopCommands::Remove => match desktop::remove() {
                Ok(paths) if paths.is_empty() => println!("launcher was not installed"),
                Ok(paths) => {
                    for p in paths {
                        println!("removed {}", p.display());
                    }
                }
                Err(err) => {
                    eprintln!("error: {err}");
                    std::process::exit(1);
                }
            },
        },
        Commands::Doctor => {
            let report = run_doctor();
            if views::fancy() {
                views::doctor(&report);
            } else {
                print_doctor(&report);
            }
            if let Ok(recovery) = recover_interrupted_sessions() {
                if recovery.stale_marked > 0 || recovery.orphan_tmp_removed > 0 {
                    println!(
                        "recover: marked={} orphan_tmp={}",
                        recovery.stale_marked, recovery.orphan_tmp_removed
                    );
                }
            }
            if report.has_failures() {
                std::process::exit(ExitCode::Sandbox.as_i32());
            }
        }
        Commands::Man { dir } => match write_man_pages(dir) {
            Ok(n) => println!("wrote {n} man pages to {}", dir.display()),
            Err(e) => {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
        },
        Commands::Version => {
            println!("incog {}", VERSION);
            println!("sandbox backend: bubblewrap");
            if let Some(path) = incog_core::sandbox_backend_path() {
                println!("bubblewrap: {}", path.display());
            }
        }
        Commands::Run { command, .. } => {
            run_session(cli, Some(command.clone()));
        }
        Commands::Profile { command } => match command {
            ProfileCommands::Create {
                name,
                description,
                copy_shell_config,
                ssh_agent,
                gpg_agent,
            } => {
                match create_profile_with_options(name, description.as_deref(), *copy_shell_config)
                {
                    Ok(doc) => {
                        let home = incog_core::profile::home_path(&doc.name);
                        println!("created profile `{}`", doc.name);
                        desktop::refresh_if_installed(&profile_names());
                        println!("  home    {}", views::tilde(&home.display().to_string()));
                        println!(
                            "  config  {}",
                            views::tilde(
                                &incog_core::profile::profile_config_path(&doc.name)
                                    .display()
                                    .to_string()
                            )
                        );
                        if doc.shell_bootstrap.mode
                            == incog_core::profile::ShellBootstrapMode::CopyHost
                        {
                            println!("  shell   a copy of your shell config");
                        } else {
                            let has_omz = std::env::var_os("HOME").is_some_and(|h| {
                                std::path::Path::new(&h)
                                    .join(".oh-my-zsh/oh-my-zsh.sh")
                                    .is_file()
                            });
                            if has_omz {
                                println!("  shell   your Oh My Zsh theme and plugins, read-only (not your .zshrc)");
                            } else {
                                println!("  shell   a starter zsh/bash/fish config you can edit in the profile");
                            }
                        }
                        if *ssh_agent || *gpg_agent {
                            let patch = ProfileUpdate {
                                ssh_agent: ssh_agent.then_some(true),
                                gpg_agent: gpg_agent.then_some(true),
                                ..ProfileUpdate::default()
                            };
                            match update_profile(name, patch) {
                                Ok(_) => {
                                    if *ssh_agent {
                                        println!("  ssh     agent forwarded (not under restricted policies)");
                                    }
                                    if *gpg_agent {
                                        println!("  gpg     agent forwarded, signing only (not under restricted policies)");
                                    }
                                }
                                Err(err) => die_core(err),
                            }
                        }
                        println!();
                        println!("Open it:       incog --profile {name}");
                        println!("Its settings:  incog profile show {name}");
                        println!(
                            "Git identity:  incog profile update {name} --git-name \"Your Name\" --git-email you@example.com"
                        );
                    }
                    Err(err) => die_core(err),
                }
            }
            ProfileCommands::ImportShellConfig { name } => {
                match import_profile_shell_config(name) {
                    Ok(doc) => println!(
                        "imported host shell config into profile `{}` ({})",
                        doc.name,
                        incog_core::profile::home_path(&doc.name).display()
                    ),
                    Err(err) => die_core(err),
                }
            }
            ProfileCommands::List => match list_profiles() {
                Ok(rows) if rows.is_empty() && views::fancy() => views::no_profiles(),
                Ok(rows) if rows.is_empty() => println!("no profiles yet"),
                Ok(rows) if views::fancy() => {
                    let view: Vec<views::ProfileView> = rows
                        .into_iter()
                        .map(|row| {
                            let doc = show_profile(&row.name).ok();
                            let git = doc.as_ref().and_then(|d| {
                                git_identity(
                                    d.git.user_name.as_deref(),
                                    d.git.user_email.as_deref(),
                                )
                            });
                            views::ProfileView {
                                ssh: doc.as_ref().is_some_and(|d| d.integrations.ssh_agent),
                                gpg: doc.as_ref().is_some_and(|d| d.integrations.gpg_agent),
                                credentials: doc.as_ref().map_or(0, |d| d.credentials.len()),
                                git,
                                name: row.name,
                                policy: row.default_policy,
                                description: row.description.filter(|d| !d.is_empty()),
                                home: row.home.display().to_string(),
                            }
                        })
                        .collect();
                    views::profiles(&view);
                }
                Ok(rows) => {
                    for row in rows {
                        let desc = row.description.unwrap_or_default();
                        println!(
                            "{:<16}  policy={}  home={}{}{}",
                            row.name,
                            row.default_policy,
                            row.home.display(),
                            if desc.is_empty() { "" } else { "  " },
                            desc
                        );
                    }
                }
                Err(err) => die_core(err),
            },
            ProfileCommands::Edit { name } => edit_profile(name),
            ProfileCommands::Env { name } => match incog_core::profile_runtime_env(name) {
                Ok(pairs) => {
                    for (k, v) in pairs {
                        let shown = if is_sensitive_env_key(&k) {
                            "[REDACTED]"
                        } else {
                            v.as_str()
                        };
                        println!("{k}={shown}");
                    }
                    println!("# plus TERM/LANG/locale from your terminal; other host variables are not passed");
                }
                Err(err) => die_core(err),
            },
            ProfileCommands::Tool { command } => match command {
                ProfileToolCommands::Add { profile, tool, env } => {
                    let adapter = incog_core::profile::ToolAdapter {
                        name: tool.clone(),
                        env: env.iter().cloned().collect(),
                    };
                    match incog_core::set_profile_tool(profile, adapter) {
                        Ok(_) => println!(
                            "profile `{profile}`: {tool} keeps its config in the profile home"
                        ),
                        Err(err) => die_core(err),
                    }
                }
                ProfileToolCommands::Remove { profile, tool } => {
                    match incog_core::remove_profile_tool(profile, tool) {
                        Ok(_) => println!("profile `{profile}`: removed {tool}"),
                        Err(err) => die_core(err),
                    }
                }
                ProfileToolCommands::List { profile } => match show_profile(profile) {
                    Ok(doc) if doc.tools.is_empty() => println!("no tools"),
                    Ok(doc) => {
                        for tool in &doc.tools {
                            let vars: Vec<String> =
                                tool.env.iter().map(|(k, v)| format!("{k}=~/{v}")).collect();
                            println!("{}  {}", tool.name, vars.join(" "));
                        }
                    }
                    Err(err) => die_core(err),
                },
            },
            ProfileCommands::Show { name } => match show_profile(name) {
                Ok(doc) if views::fancy() => show_profile_card(&doc),
                Ok(doc) => {
                    let home = incog_core::profile::home_path(&doc.name);
                    println!("name: {}", doc.name);
                    println!("id: {}", doc.id);
                    if let Some(t) = &doc.created_at {
                        println!("created: {}", format_time(t));
                    }
                    if let Some(t) = &doc.updated_at {
                        println!("updated: {}", format_time(t));
                    }
                    if let Some(d) = &doc.description {
                        println!("description: {d}");
                    }
                    println!("default_policy: {}", doc.default_policy);
                    println!("home: {}", home.display());
                    if let Some(shell) = &doc.shell {
                        println!("shell: {shell}");
                    }
                    if !doc.environment.is_empty() {
                        println!("environment:");
                        for (k, v) in &doc.environment {
                            let shown = if is_sensitive_env_key(k) {
                                "[REDACTED]"
                            } else {
                                v.as_str()
                            };
                            println!("  {k}={shown}");
                        }
                    }
                    if !doc.credentials.is_empty() {
                        println!("credentials:");
                        for cred in &doc.credentials {
                            println!(
                                "  {} -> {} ({})",
                                cred.name,
                                cred.target,
                                if cred.imported {
                                    "imported"
                                } else {
                                    "reference"
                                }
                            );
                        }
                    }
                    println!(
                        "integrations: claude_code={} codex={} ssh_agent={} gpg_agent={}",
                        doc.integrations.claude_code,
                        doc.integrations.codex,
                        doc.integrations.ssh_agent,
                        doc.integrations.gpg_agent
                    );
                    if doc.git.user_name.is_some() || doc.git.user_email.is_some() {
                        println!(
                            "git: {}",
                            git_identity(
                                doc.git.user_name.as_deref(),
                                doc.git.user_email.as_deref()
                            )
                            .unwrap_or_default()
                        );
                    }
                    if doc.git.signing_key.is_some() || doc.git.sign_commits {
                        println!(
                            "git signing: key={} format={} sign_commits={}",
                            doc.git.signing_key.as_deref().unwrap_or("-"),
                            doc.git.signing_format.as_deref().unwrap_or("openpgp"),
                            doc.git.sign_commits
                        );
                    }
                    for tool in &doc.tools {
                        let vars: Vec<String> = tool.env.keys().cloned().collect();
                        println!("tool: {} ({})", tool.name, vars.join(", "));
                    }
                    println!("shell_bootstrap: {:?}", doc.shell_bootstrap.mode);
                }
                Err(err) => die_core(err),
            },
            ProfileCommands::Delete { name, yes } => {
                confirm_profile_delete(name, *yes);
                match delete_profile(name) {
                    Ok(()) => {
                        println!("deleted profile `{name}`");
                        desktop::refresh_if_installed(&profile_names());
                    }
                    Err(err) => die_core(err),
                }
            }
            ProfileCommands::Update {
                name,
                description,
                policy,
                shell,
                git_name,
                git_email,
                git_signing_key,
                git_signing_format,
                sign_commits,
                no_sign_commits,
                set_env,
                unset_env,
                claude,
                no_claude,
                codex,
                no_codex,
                ssh_agent,
                no_ssh_agent,
                gpg_agent,
                no_gpg_agent,
                copy_shell_config,
            } => {
                let patch = ProfileUpdate {
                    description: description.clone().map(Some),
                    default_policy: policy.clone(),
                    shell: shell.clone().map(Some),
                    git_user_name: git_name.clone().map(Some),
                    git_user_email: git_email.clone().map(Some),
                    git_signing_key: git_signing_key.clone().map(Some),
                    git_signing_format: git_signing_format.clone().map(Some),
                    git_sign_commits: if *no_sign_commits {
                        Some(false)
                    } else if *sign_commits {
                        Some(true)
                    } else {
                        None
                    },
                    environment_set: set_env.to_vec(),
                    environment_unset: unset_env.to_vec(),
                    claude_code: if *no_claude {
                        Some(false)
                    } else if *claude {
                        Some(true)
                    } else {
                        None
                    },
                    codex: if *no_codex {
                        Some(false)
                    } else if *codex {
                        Some(true)
                    } else {
                        None
                    },
                    ssh_agent: if *no_ssh_agent {
                        Some(false)
                    } else if *ssh_agent {
                        Some(true)
                    } else {
                        None
                    },
                    gpg_agent: if *no_gpg_agent {
                        Some(false)
                    } else if *gpg_agent {
                        Some(true)
                    } else {
                        None
                    },
                    copy_shell_config: if *copy_shell_config { Some(true) } else { None },
                };
                let changes = describe_update(&patch);
                if changes.is_empty() {
                    die_usage_hint(
                        "nothing to change: pass an option such as --policy, --git-name or --ssh-agent",
                        &format!("`incog profile update {name} --help` lists them"),
                    );
                }
                match update_profile(name, patch) {
                    Ok(doc) => {
                        println!("updated profile `{}`", doc.name);
                        for change in changes {
                            println!("  {change}");
                        }
                    }
                    Err(err) => die_core(err),
                }
            }
            ProfileCommands::Credential { command } => match command {
                ProfileCredentialCommands::List { profile } => {
                    match list_profile_credentials(profile) {
                        Ok(rows) if rows.is_empty() => {
                            println!("no credential references on `{profile}`");
                            eprintln!("note: {}", list_import_block_reason());
                        }
                        Ok(rows) if views::fancy() => views::credentials(profile, &rows),
                        Ok(rows) => {
                            for cred in rows {
                                let mode = if cred.imported {
                                    "imported"
                                } else {
                                    "reference"
                                };
                                if cred.provider == "command" {
                                    println!(
                                        "{}  provider=command  env={}  command={}",
                                        cred.name,
                                        cred.env.as_deref().unwrap_or(""),
                                        cred.command.join(" ")
                                    );
                                    continue;
                                }
                                println!(
                                    "{}  provider={}  path={}  target={}  ({mode})",
                                    cred.name, cred.provider, cred.path, cred.target
                                );
                            }
                        }
                        Err(err) => die_core(err),
                    }
                }
                ProfileCredentialCommands::Add {
                    profile,
                    name,
                    file,
                    target,
                    import,
                    env,
                    command,
                } => {
                    let result = match (file, env) {
                        (Some(file), _) => {
                            add_profile_credential(profile, name, file, target.as_deref(), *import)
                        }
                        (None, Some(env)) => {
                            add_profile_command_credential(profile, name, command.clone(), env)
                        }
                        (None, None) => die_usage("give --file PATH or --env VAR -- COMMAND"),
                    };
                    match result {
                        Ok(_) if env.is_some() => println!(
                            "credential `{name}` on profile `{profile}`: `{}` runs at session start and sets {}",
                            command.join(" "),
                            env.as_deref().unwrap_or("")
                        ),
                        Ok(_) => println!(
                            "credential `{name}` on profile `{profile}`{}",
                            if *import {
                                " (imported into profile home)"
                            } else {
                                ""
                            }
                        ),
                        Err(err) => die_core(err),
                    }
                }
                ProfileCredentialCommands::Remove { profile, name } => {
                    match remove_profile_credential(profile, name) {
                        Ok(_) => println!("removed credential `{name}` from `{profile}`"),
                        Err(err) => die_core(err),
                    }
                }
            },
        },
        Commands::Policy { command } => match command {
            PolicyCommands::List if views::fancy() => {
                let default = load_config().unwrap_or_default().general.default_policy;
                let builtin: Vec<&str> = incog_core::policy::BUILTIN_POLICIES
                    .iter()
                    .map(|(n, _)| *n)
                    .collect();
                let view: Vec<views::PolicyView> = list_policy_names()
                    .into_iter()
                    .map(|name| {
                        let text = policy_text(&name);
                        let is_builtin = builtin.contains(&name.as_str())
                            && text.as_deref()
                                == incog_core::policy::BUILTIN_POLICIES
                                    .iter()
                                    .find(|(n, _)| *n == name)
                                    .map(|(_, t)| *t);
                        views::PolicyView {
                            policy: load_policy_by_name(&name),
                            builtin: is_builtin,
                            default: name == default,
                            name,
                        }
                    })
                    .collect();
                views::policies(&view);
            }
            PolicyCommands::List => {
                for name in list_policy_names() {
                    println!("{name}");
                }
            }
            PolicyCommands::Show { name } => {
                let Some(text) = policy_text(name) else {
                    die_policy(&format!("policy not found: {name}"));
                };
                print!("{text}");
            }
            PolicyCommands::Validate { name: Some(name) } => match check_policy(name) {
                Ok(()) => println!("policy {name}: valid"),
                Err(e) if e.starts_with("policy not found") => die_policy(&e),
                Err(e) => die_policy(&format!("policy {name} is invalid: {e}")),
            },
            PolicyCommands::Validate { name: None } => {
                let mut invalid = 0;
                for name in list_policy_names() {
                    match check_policy(&name) {
                        Ok(()) => println!("policy {name}: valid"),
                        Err(e) => {
                            invalid += 1;
                            println!("policy {name}: invalid: {}", redact_text(&e));
                        }
                    }
                }
                if invalid > 0 {
                    die_policy(&format!("{invalid} policy file(s) invalid"));
                }
            }
            PolicyCommands::Inspect { name } => {
                let config = load_config().unwrap_or_default();
                let name = name
                    .clone()
                    .unwrap_or_else(|| resolve_policy_name(cli, &config));
                match load_policy_by_name(&name)
                    .and_then(|p| compile_policy(&p).map_err(|e| e.to_string()))
                {
                    Ok(plan) => {
                        print_effective_permissions(&plan, &config, SessionHome::Temporary, false)
                    }
                    Err(e) => die_policy(&e),
                }
            }
        },
    }
}

/// One page per command and subcommand: `incog.1`, `incog-profile.1`,
/// `incog-profile-create.1`, ...; hidden commands are left out.
fn write_man_pages(dir: &std::path::Path) -> std::io::Result<usize> {
    use clap::CommandFactory;
    fn walk(
        cmd: &clap::Command,
        name: String,
        dir: &std::path::Path,
        n: &mut usize,
    ) -> std::io::Result<()> {
        // One-shot command: leaking the few page names is fine.
        let page_name: &'static str = Box::leak(name.clone().into_boxed_str());
        let bin_name: &'static str = Box::leak(name.replace('-', " ").into_boxed_str());
        let cmd = cmd.clone().name(page_name).bin_name(bin_name);
        let mut page = Vec::new();
        clap_mangen::Man::new(cmd.clone()).render(&mut page)?;
        std::fs::write(dir.join(format!("{name}.1")), page)?;
        *n += 1;
        for sub in cmd.get_subcommands() {
            if sub.is_hide_set() || sub.get_name() == "help" {
                continue;
            }
            walk(sub, format!("{name}-{}", sub.get_name()), dir, n)?;
        }
        Ok(())
    }
    std::fs::create_dir_all(dir)?;
    let mut cmd = Cli::command();
    cmd.build();
    let mut n = 0;
    walk(&cmd, "incog".into(), dir, &mut n)?;
    Ok(n)
}

fn wire_incog_exec_env() {
    if std::env::var_os("INCOG_EXEC").is_some() {
        return;
    }
    if let Ok(exe) = std::env::current_exe() {
        let candidate = exe.parent().map(|dir| dir.join("incog-exec"));
        if let Some(path) = candidate {
            if path.is_file() {
                unsafe {
                    std::env::set_var("INCOG_EXEC", path);
                }
            }
        }
    }
}

fn run_interactive_session(cli: &Cli) {
    run_session(cli, None);
}

fn run_session(cli: &Cli, run_command: Option<Vec<String>>) {
    let config = load_config().unwrap_or_else(|err| {
        eprintln!("error: {}", redact_text(&err));
        std::process::exit(ExitCode::Config.as_i32());
    });
    if cli.temporary && cli.profile.is_some() {
        die_usage("`--profile` uses a persistent managed home; omit `--temporary`");
    }
    let service = SessionService::new();
    let policy_name = resolve_policy_name(cli, &config);
    let policy = load_session_policy(&policy_name);
    let temporary = cli.profile.is_none()
        && (cli.temporary || run_command.is_some() || policy.name != "standard");
    if cli.preview {
        let plan = compile_policy(&policy).unwrap_or_else(|e| die_policy(&e.to_string()));
        let (home, profile_agent) = match cli.profile.as_deref() {
            Some(name) => {
                let doc = show_profile(name).unwrap_or_else(|e| die_core(e));
                (
                    SessionHome::Profile(incog_core::profile::home_path(name)),
                    doc.integrations.ssh_agent,
                )
            }
            None if temporary => (SessionHome::Temporary, false),
            None => (SessionHome::Host, false),
        };
        print_effective_permissions(&plan, &config, home, profile_agent);
        return;
    }
    if temporary && config.privacy.show_ephemeral_disclaimer {
        eprintln!("{EPHEMERAL_DISCLAIMER}");
    }
    if policy.name != "standard" && incog_domain::sandbox::shareable_launch_dir().is_none() {
        eprintln!(
            "Not sharing this directory (your home, or one holding keys and logins): \
the session starts in its own home. cd into a project, or use --project DIR, to work on one."
        );
    }
    let shell = cli.shell.clone().or_else(|| {
        config
            .general
            .default_shell
            .as_ref()
            .map(|s| OsString::from(s.as_str()))
    });
    let request = CreateSessionRequest {
        temporary,
        shell,
        policy,
        policy_name,
        profile_name: cli.profile.clone(),
        run_command,
        name: cli.name.clone(),
        max_age_secs: cli.max_age,
        idle_timeout_secs: cli.idle_timeout,
    };

    let (kind, label) = match cli.profile.as_deref() {
        Some(name) => (term_ui::Kind::Profile, name.to_string()),
        None => (term_ui::Kind::Incognito, "incognito".to_string()),
    };
    let details = session_summary(&request, &config);
    let indicator =
        term_ui::Indicator::start(kind, &label, &details, request.run_command.is_none());
    let outcome = service.create(request);
    // process::exit skips destructors: restore the terminal title first.
    drop(indicator);
    match outcome {
        Ok(result) => std::process::exit(result.exit_code),
        Err(err) => die_core(err),
    }
}

fn open_in_window() -> ! {
    // The icon comes from the launcher entry (matched by app id): install it on
    // first use, and rewrite it so it matches this binary and version.
    if let Err(err) = desktop::install(&profile_names()) {
        eprintln!("warning: could not install the launcher entry for the icon: {err}");
    }
    let args = window::args_without_window_flag(std::env::args());
    match window::open(&args) {
        Ok((term, true)) => {
            eprintln!("opened in a new {term} window");
            std::process::exit(0);
        }
        Ok((term, false)) => {
            eprintln!(
                "opened in a new {term} window ({term} cannot set a per-window icon; \
                 kitty, wezterm, foot or alacritty can)"
            );
            std::process::exit(0);
        }
        Err(err) => {
            eprintln!("error: {err}");
            std::process::exit(1);
        }
    }
}

fn profile_names() -> Vec<String> {
    list_profiles()
        .map(|rows| rows.into_iter().map(|r| r.name).collect())
        .unwrap_or_default()
}

fn pick_session(print: bool) {
    let profiles: Vec<(String, String)> = list_profiles()
        .map(|rows| {
            rows.into_iter()
                .map(|r| (r.name, r.default_policy))
                .collect()
        })
        .unwrap_or_default();
    let choice = match picker::run(&profiles) {
        Ok(Some(choice)) => choice,
        Ok(None) => std::process::exit(1),
        Err(err) => {
            eprintln!("error: cannot open the terminal for the menu: {err}");
            std::process::exit(ExitCode::Usage.as_i32());
        }
    };
    // The --print output is run by the shell widget: only validated names reach it.
    if let picker::Choice::NewProfile(ref name) = choice {
        if let Err(err) = incog_core::profile::validate_profile_name(name) {
            eprintln!("error: {err}");
            std::process::exit(ExitCode::Usage.as_i32());
        }
    }
    let steps: Vec<picker::Choice> = match &choice {
        picker::Choice::NewProfile(name) => {
            vec![choice.clone(), picker::Choice::Profile(name.clone())]
        }
        _ => vec![choice],
    };
    if print {
        let lines: Vec<String> = steps.iter().map(picker::Choice::command_line).collect();
        println!("{}", lines.join(" && "));
        return;
    }
    let exe = std::env::current_exe().unwrap_or_else(|_| "incog".into());
    let (last, before) = steps.split_last().expect("at least one step");
    for step in before {
        let status = std::process::Command::new(&exe).args(step.args()).status();
        if !matches!(status, Ok(s) if s.success()) {
            std::process::exit(1);
        }
    }
    use std::os::unix::process::CommandExt;
    let err = std::process::Command::new(&exe).args(last.args()).exec();
    eprintln!("error: {err}");
    std::process::exit(1);
}

/// `github.com, npmjs.org +3` for the banner.
fn summarize_domains(domains: &[String]) -> String {
    let shown: Vec<&str> = domains.iter().take(2).map(String::as_str).collect();
    match domains.len().saturating_sub(shown.len()) {
        0 => shown.join(", "),
        more => format!("{} +{more}", shown.join(", ")),
    }
}

/// Policy, network and storage of a session, for the start banner (SRS 17.2).
fn session_summary(
    request: &CreateSessionRequest,
    config: &incog_core::policy::IncogConfig,
) -> String {
    let policy = &request.policy;
    let network = if policy.network_disabled
        || config.defaults.network == incog_core::policy::DefaultNetwork::Disabled
    {
        "no network".to_string()
    } else if let Some(domains) = &policy.allowed_domains {
        format!("network: {} only", summarize_domains(domains))
    } else if let Some(ports) = &policy.allowed_tcp_ports {
        let ports: Vec<String> = ports.iter().map(u16::to_string).collect();
        format!("network: TCP {} only", ports.join(", "))
    } else {
        "network on".to_string()
    };
    let storage = if request.profile_name.is_some() {
        "profile home"
    } else if request.temporary && !config.general.cleanup_on_exit {
        "temporary home, kept"
    } else if request.temporary {
        "temporary home"
    } else {
        "your home"
    };
    format!("policy {} · {network} · {storage}", request.policy_name)
}

fn check_policy(name: &str) -> Result<(), String> {
    let policy = load_policy_by_name(name).map_err(|e| e.to_string())?;
    let plan = compile_policy(&policy).map_err(|e| e.to_string())?;
    validate_deny_vs_mounts(&policy, &plan).map_err(|e| e.to_string())
}

fn resolve_policy_name(cli: &Cli, config: &incog_core::policy::IncogConfig) -> String {
    if let Some(ref profile_name) = cli.profile {
        if cli.policy != "private" {
            return cli.policy.clone();
        }
        if let Ok(doc) = show_profile(profile_name) {
            return doc.default_policy;
        }
    }
    if cli.policy == "private" {
        config.general.default_policy.clone()
    } else {
        cli.policy.clone()
    }
}

fn load_session_policy(name: &str) -> SecurityPolicy {
    load_policy_by_name(name).unwrap_or_else(|err| die_policy(&err.to_string()))
}

#[allow(dead_code)]
fn fallback_private_policy() -> SecurityPolicy {
    SecurityPolicy {
        id: incog_domain::ids::PolicyId::new_v4(),
        name: "private".into(),
        filesystem_default: FilesystemDefault::Allow,
        filesystem_rules: vec![],
        network_disabled: false,
        no_new_privileges: true,
        allow_ssh_agent: false,
        allow_gpg_agent: false,
        sanitize_host_env: true,
        enforce_landlock: incog_domain::policy::HardeningMode::Off,
        enforce_seccomp: incog_domain::policy::HardeningMode::Off,
        allowed_tcp_ports: None,
        allowed_domains: None,
        limits: Default::default(),
    }
}

/// `--project DIR`: run from that directory, so it becomes the session's
/// writable working directory (and the only one under default-deny policies).
fn enter_project(dir: &std::path::Path) {
    let canonical = match std::fs::canonicalize(dir) {
        Ok(p) if p.is_dir() => p,
        Ok(p) => die_usage(&format!("--project: {} is not a directory", p.display())),
        Err(e) => die_usage(&format!("--project {}: {e}", dir.display())),
    };
    if let Err(e) = std::env::set_current_dir(&canonical) {
        die_usage(&format!("--project {}: {e}", canonical.display()));
    }
}

fn validate_session_name(name: &str) -> Result<(), String> {
    let ok = !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    if ok {
        Ok(())
    } else {
        Err("session name: 1-64 letters, digits, `-`, `_` or `.`".into())
    }
}

/// Unix seconds to local `YYYY-MM-DD HH:MM`; anything else is shown as stored.
fn format_time(stored: &str) -> String {
    let Ok(secs) = stored.trim().parse::<i64>() else {
        return stored.to_string();
    };
    // `time_t` is 32-bit on some targets, so keep the checked conversion.
    #[allow(clippy::useless_conversion)]
    let Some(t) = libc::time_t::try_from(secs).ok() else {
        return stored.to_string();
    };
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&t, &mut tm) }.is_null() {
        return stored.to_string();
    }
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min
    )
}

/// One line per setting an update changes, for the confirmation message.
fn describe_update(p: &ProfileUpdate) -> Vec<String> {
    let mut out = Vec::new();
    let text = |label: &str, v: &Option<Option<String>>, out: &mut Vec<String>| {
        if let Some(v) = v {
            out.push(match v.as_deref().filter(|s| !s.is_empty()) {
                Some(s) => format!("{label}: {s}"),
                None => format!("{label}: cleared"),
            });
        }
    };
    let flag = |label: &str, v: Option<bool>, out: &mut Vec<String>| {
        if let Some(on) = v {
            out.push(format!("{label}: {}", if on { "on" } else { "off" }));
        }
    };
    text("description", &p.description, &mut out);
    if let Some(policy) = &p.default_policy {
        out.push(format!("policy: {policy}"));
    }
    text("shell", &p.shell, &mut out);
    text("git name", &p.git_user_name, &mut out);
    text("git email", &p.git_user_email, &mut out);
    text("git signing key", &p.git_signing_key, &mut out);
    text("git signing format", &p.git_signing_format, &mut out);
    flag("sign commits", p.git_sign_commits, &mut out);
    for (k, _) in &p.environment_set {
        out.push(format!("environment: {k} set"));
    }
    for k in &p.environment_unset {
        out.push(format!("environment: {k} removed"));
    }
    flag("claude code", p.claude_code, &mut out);
    flag("codex", p.codex, &mut out);
    flag("ssh agent", p.ssh_agent, &mut out);
    flag("gpg agent", p.gpg_agent, &mut out);
    if p.copy_shell_config == Some(true) {
        out.push("shell config: copied from the host".into());
    }
    out
}

/// `Name <email>`, `Name`, or `<email>`; `None` when neither is set.
fn git_identity(name: Option<&str>, email: Option<&str>) -> Option<String> {
    match (
        name.filter(|s| !s.is_empty()),
        email.filter(|s| !s.is_empty()),
    ) {
        (Some(n), Some(e)) => Some(format!("{n} <{e}>")),
        (Some(n), None) => Some(format!("{n} (no email set)")),
        (None, Some(e)) => Some(format!("<{e}>")),
        (None, None) => None,
    }
}

/// `incog profile show` on a terminal.
fn show_profile_card(doc: &incog_core::profile::ProfileDocument) {
    use views::{value, value_dim, value_flag, value_none, value_when};
    let home = incog_core::profile::home_path(&doc.name)
        .display()
        .to_string();
    let mut rows = vec![("policy", value(&doc.default_policy))];
    if let Some(d) = doc.description.as_deref().filter(|d| !d.is_empty()) {
        rows.push(("description", value(d)));
    }
    rows.push(("home", value(views::tilde(&home))));
    rows.push((
        "shell",
        doc.shell
            .as_deref()
            .map(value)
            .unwrap_or_else(|| value_dim("your login shell")),
    ));
    rows.push((
        "shell config",
        value(match doc.shell_bootstrap.mode {
            incog_core::profile::ShellBootstrapMode::CopyHost => "copied from the host",
            _ => "starter, with your Oh My Zsh theme and plugins (read-only)",
        }),
    ));
    let git = git_identity(doc.git.user_name.as_deref(), doc.git.user_email.as_deref())
        .map(value)
        .unwrap_or_else(value_none);
    rows.push(("git identity", git));
    if doc.git.signing_key.is_some() || doc.git.sign_commits {
        rows.push((
            "git signing",
            value(format!(
                "{} key {}{}",
                doc.git.signing_format.as_deref().unwrap_or("openpgp"),
                doc.git.signing_key.as_deref().unwrap_or("-"),
                if doc.git.sign_commits {
                    ", every commit"
                } else {
                    ""
                }
            )),
        ));
    }
    rows.push((
        "ssh agent",
        value_flag(doc.integrations.ssh_agent, "forwarded", "not forwarded"),
    ));
    rows.push((
        "gpg agent",
        value_flag(
            doc.integrations.gpg_agent,
            "forwarded (signing only)",
            "not forwarded",
        ),
    ));
    rows.push((
        "claude code",
        value_flag(
            doc.integrations.claude_code,
            "own login in the profile",
            "off",
        ),
    ));
    rows.push((
        "codex",
        value_flag(doc.integrations.codex, "own login in the profile", "off"),
    ));
    if !doc.environment.is_empty() {
        let vars: Vec<String> = doc
            .environment
            .iter()
            .map(|(k, v)| {
                if is_sensitive_env_key(k) {
                    format!("{k}=[REDACTED]")
                } else {
                    format!("{k}={v}")
                }
            })
            .collect();
        rows.push(("environment", value(vars.join("\n"))));
    }
    if !doc.credentials.is_empty() {
        let creds: Vec<String> = doc
            .credentials
            .iter()
            .map(|c| match c.provider.as_str() {
                "command" => format!("{} → ${}", c.name, c.env.as_deref().unwrap_or("?")),
                _ => format!("{} → ~/{}", c.name, c.target.trim_start_matches('/')),
            })
            .collect();
        rows.push(("secrets", value(creds.join("\n"))));
    }
    if !doc.tools.is_empty() {
        let tools: Vec<String> = doc.tools.iter().map(|t| t.name.clone()).collect();
        rows.push(("tools", value(tools.join(", "))));
    }
    if let Some(t) = &doc.created_at {
        rows.push(("created", value_when(t)));
    }
    if let Some(t) = &doc.updated_at {
        rows.push(("updated", value_when(t)));
    }
    rows.push(("id", value_dim(&doc.id)));
    views::card(&format!("Profile {}", doc.name), "", &rows);
    views::print_hint(&format!(
        "incog --profile {0} · incog profile update {0} --help · incog profile credential list {0}",
        doc.name
    ));
}

/// `incog inspect` on a terminal.
fn inspect_card(record: &incog_core::storage::SessionRecord, pid: Option<u32>, alive: bool) {
    use views::{value, value_dim, value_kind, value_none, value_state, value_when};
    let mut rows = vec![
        ("session", value_kind(record.profile_name.as_deref())),
        (
            "name",
            record.name.as_deref().map(value).unwrap_or_else(value_none),
        ),
        ("state", value_state(&record.lifecycle_state)),
        ("policy", value(&record.policy_name)),
    ];
    if let Some(policy) = record
        .policy_snapshot
        .as_deref()
        .and_then(|s| serde_json::from_str::<SecurityPolicy>(s).ok())
    {
        rows.push(("files", value(views::filesystem_summary(&policy))));
        rows.push(("network", value(views::network_summary(&policy))));
        rows.push(("kernel guards", value(views::hardening_summary(&policy))));
    }
    rows.push(("command", value(&record.shell)));
    rows.push((
        "directory",
        record
            .working_dir
            .as_deref()
            .map(|d| value(views::tilde(d)))
            .unwrap_or_else(|| value_dim("its own home")),
    ));
    let home = match &record.ephemeral_home {
        Some(home) => value(format!(
            "{} (temporary{})",
            views::tilde(home),
            if std::path::Path::new(home).exists() {
                ""
            } else {
                ", deleted"
            }
        )),
        None => match &record.profile_name {
            Some(p) => value(format!(
                "{} (profile)",
                views::tilde(&incog_core::profile::home_path(p).display().to_string())
            )),
            None => value_none(),
        },
    };
    rows.push(("home", home));
    rows.push((
        "started",
        value_when(record.started_at.as_deref().unwrap_or(&record.created_at)),
    ));
    if let Some(ended) = &record.ended_at {
        rows.push(("ended", value_when(ended)));
    }
    if let Some(cleanup) = record.cleanup_state.as_deref().filter(|c| *c != "none") {
        rows.push(("cleanup", value(cleanup)));
    }
    if let Some(pid) = pid {
        rows.push((
            "process",
            value(format!(
                "{pid} ({})",
                if alive { "running" } else { "gone" }
            )),
        ));
    }
    rows.push(("id", value_dim(&record.id)));
    views::card("Session", &record.id[..8.min(record.id.len())], &rows);
    if record.lifecycle_state == "running" && !alive && pid.is_some() {
        views::print_hint("the process is gone; `incog recover` will clean this up");
    } else if record.lifecycle_state == "running" {
        views::print_hint(&format!(
            "incog close {}",
            &record.id[..8.min(record.id.len())]
        ));
    }
}

fn inspect_session(key: &str) {
    let details = match SessionService::new().inspect(key) {
        Ok(Some(d)) => d,
        Ok(None) => die_core(CoreError::InvalidRequest(format!(
            "session not found: {key}"
        ))),
        Err(err) => die_core(err),
    };
    let (record, pid, alive) = (details.record, details.pid, details.process_alive);
    let resources = details.resources;
    if views::fancy() {
        inspect_card(&record, pid, alive);
        return;
    }
    println!("id:        {}", record.id);
    if let Some(name) = &record.name {
        println!("name:      {name}");
    }
    println!("type:      {}", record.session_type);
    if let Some(profile) = &record.profile_name {
        match &record.profile_id {
            Some(id) => println!("profile:   {profile} ({id})"),
            None => println!("profile:   {profile}"),
        }
    }
    println!("policy:    {}", record.policy_name);
    println!("shell:     {}", record.shell);
    println!("state:     {}", record.lifecycle_state);
    println!("created:   {}", format_time(&record.created_at));
    if let Some(started) = &record.started_at {
        println!("started:   {}", format_time(started));
    }
    if let Some(ended) = &record.ended_at {
        println!("ended:     {}", format_time(ended));
    }
    if let Some(cleanup) = record.cleanup_state.as_deref().filter(|c| *c != "none") {
        println!("cleanup:   {cleanup}");
    }
    for res in &resources {
        println!(
            "resource:  {} {} (owner marker {}, {})",
            res.resource_type, res.resource_path, res.ownership_marker, res.cleanup_status
        );
    }
    if let Some(snapshot) = &record.policy_snapshot {
        println!("policy snapshot: {snapshot}");
    }
    if let Some(cwd) = &record.working_dir {
        println!("cwd:       {cwd}");
    }
    match &record.ephemeral_home {
        Some(home) => println!(
            "home:      {home} (temporary{})",
            if std::path::Path::new(home).exists() {
                ""
            } else {
                ", removed"
            }
        ),
        None => {
            if let Some(profile) = &record.profile_name {
                let home = incog_core::profile::home_path(profile);
                println!("home:      {} (profile)", home.display());
            }
        }
    }
    if let Some(pid) = pid {
        println!(
            "process:   {pid} ({})",
            if alive { "running" } else { "not running" }
        );
    }
    if record.lifecycle_state == "running" && !alive && pid.is_some() {
        println!("note:      the process is gone; `incog recover` will clean this up");
    }
}

/// A profile's home holds logins, keys in agents' configs and history: ask
/// before deleting it, and refuse without `--yes` when nobody can answer.
fn confirm_profile_delete(name: &str, yes: bool) {
    let home = match show_profile(name) {
        Ok(doc) => incog_core::profile::home_path(&doc.name),
        Err(err) => die_core(err),
    };
    if yes {
        return;
    }
    use std::io::{BufRead, IsTerminal, Write};
    if !std::io::stdin().is_terminal() {
        die_usage("profile delete needs confirmation; pass --yes when not running interactively");
    }
    eprint!(
        "Delete profile `{name}` and its home {}? Logins, history and files in it are lost. [y/N] ",
        home.display()
    );
    let _ = std::io::stderr().flush();
    let mut answer = String::new();
    let _ = std::io::stdin().lock().read_line(&mut answer);
    if !matches!(answer.trim(), "y" | "Y" | "yes" | "YES" | "Yes") {
        eprintln!("cancelled");
        std::process::exit(ExitCode::Usage.as_i32());
    }
}

fn confirm_close_all(yes: bool) {
    if yes {
        return;
    }
    let running = match list_active_sessions() {
        Ok(rows) => rows.len(),
        Err(err) => die_core(err),
    };
    if running == 0 {
        return;
    }
    use std::io::{BufRead, IsTerminal, Write};
    if !std::io::stdin().is_terminal() {
        die_usage("close --all needs confirmation; pass --yes when not running interactively");
    }
    eprint!("Close {running} running session(s)? Unsaved work in them is lost. [y/N] ");
    let _ = std::io::stderr().flush();
    let mut answer = String::new();
    let _ = std::io::stdin().lock().read_line(&mut answer);
    if !matches!(answer.trim(), "y" | "Y" | "yes" | "YES" | "Yes") {
        eprintln!("cancelled");
        std::process::exit(ExitCode::Usage.as_i32());
    }
}

/// `profile edit`: edit a copy, validate it, and only then replace the profile.
fn edit_profile(name: &str) {
    let path = incog_core::profile::profile_config_path(name);
    if !path.is_file() {
        die_usage(&format!("profile not found: {name}"));
    }
    let editor = std::env::var("VISUAL")
        .or_else(|_| std::env::var("EDITOR"))
        .ok()
        .filter(|e| !e.trim().is_empty())
        .unwrap_or_else(|| "vi".into());
    let draft = path.with_extension("toml.edit");
    if let Err(e) = std::fs::copy(&path, &draft) {
        die_usage(&format!("{}: {e}", path.display()));
    }
    loop {
        // The editor value may carry arguments (`code --wait`); run it via sh.
        let status = std::process::Command::new("/bin/sh")
            .arg("-c")
            .arg(format!("{editor} \"$1\""))
            .arg("incog-edit")
            .arg(&draft)
            .status();
        if !status.is_ok_and(|s| s.success()) {
            let _ = std::fs::remove_file(&draft);
            die_usage(&format!("editor `{editor}` failed; profile unchanged"));
        }
        match check_profile_draft(name, &draft) {
            Ok(()) => break,
            Err(err) => {
                eprintln!("error: {err}");
                use std::io::{BufRead, IsTerminal, Write};
                if !std::io::stdin().is_terminal() {
                    let _ = std::fs::remove_file(&draft);
                    std::process::exit(ExitCode::Usage.as_i32());
                }
                eprint!("Edit again? [Y/n] ");
                let _ = std::io::stderr().flush();
                let mut answer = String::new();
                let _ = std::io::stdin().lock().read_line(&mut answer);
                if matches!(answer.trim(), "n" | "N" | "no") {
                    let _ = std::fs::remove_file(&draft);
                    eprintln!("profile unchanged");
                    std::process::exit(ExitCode::Usage.as_i32());
                }
            }
        }
    }
    if let Err(e) = std::fs::rename(&draft, &path) {
        let _ = std::fs::remove_file(&draft);
        die_usage(&format!("{}: {e}", path.display()));
    }
    println!("profile {name} updated");
}

fn check_profile_draft(name: &str, draft: &std::path::Path) -> Result<(), String> {
    let text = std::fs::read_to_string(draft).map_err(|e| e.to_string())?;
    let doc: incog_core::profile::ProfileDocument =
        toml::from_str(&text).map_err(|e| format!("invalid profile: {e}"))?;
    incog_domain::format::check_format_version("profile", Some(doc.version))?;
    if doc.name != name {
        return Err(format!(
            "`name` must stay \"{name}\" (create a new profile to rename)"
        ));
    }
    load_policy_by_name(&doc.default_policy)
        .map_err(|e| format!("default_policy \"{}\": {e}", doc.default_policy))?;
    Ok(())
}

enum SessionHome {
    Temporary,
    Profile(std::path::PathBuf),
    Host,
}

/// Effective permissions in plain words (FR-097), for `--preview` and
/// `policy inspect`.
fn print_effective_permissions(
    plan: &incog_domain::sandbox::SandboxPlan,
    config: &incog_core::policy::IncogConfig,
    home: SessionHome,
    profile_ssh_agent: bool,
) {
    let policy = &plan.effective_policy;
    println!("policy:      {}", policy.name);
    match home {
        SessionHome::Temporary => {
            println!("home:        new temporary home, deleted when the session ends")
        }
        SessionHome::Profile(path) => {
            println!("home:        profile home {} (kept)", path.display())
        }
        SessionHome::Host => println!("home:        YOUR REAL HOME (standard policy)"),
    }
    if plan.filesystem_default_deny {
        println!("files:       only the paths below; everything else is invisible");
    } else {
        println!(
            "files:       system dirs read-only (/usr /bin /lib /etc ...), plus the paths below"
        );
    }
    for mount in &plan.mounts {
        let mode = if mount.read_only {
            "read-only "
        } else {
            "read-write"
        };
        println!("  {mode}  {}", mount.host);
    }
    let offline = plan.network_disabled
        || config.defaults.network == incog_core::policy::DefaultNetwork::Disabled;
    if plan.filesystem_default_deny && !offline {
        println!("  read-only   DNS config (/etc/resolv.conf, /etc/hosts, resolver runtime dirs)");
    }
    for path in &plan.masked_paths {
        println!("  hidden      {path}");
    }
    let network = if offline {
        "none (only loopback)".to_string()
    } else if let Some(domains) = &policy.allowed_domains {
        let ports = incog_core::netproxy_ports(policy.allowed_tcp_ports.as_deref());
        let ports: Vec<String> = ports.iter().map(u16::to_string).collect();
        format!(
            "restricted to hosts, through Incog's proxy: {} on TCP {}; own network namespace, no direct TCP, UDP or DNS",
            domains.join(", "),
            ports.join(", ")
        )
    } else if let Some(ports) = &policy.allowed_tcp_ports {
        let list: Vec<String> = ports.iter().map(u16::to_string).collect();
        format!(
            "restricted: TCP out to port(s) {}; no listening; UDP/DNS allowed",
            if list.is_empty() {
                "none".into()
            } else {
                list.join(", ")
            }
        )
    } else {
        "host network".to_string()
    };
    println!("network:     {network}");
    let agent = if policy.allow_ssh_agent {
        "forwarded (policy)"
    } else if profile_ssh_agent && !plan.filesystem_default_deny {
        "forwarded (profile switch)"
    } else if profile_ssh_agent {
        "not forwarded (profile switch ignored under a default-deny policy)"
    } else {
        "not forwarded"
    };
    println!("ssh agent:   {agent}");
    if policy.allow_gpg_agent {
        println!("gpg agent:   forwarded (policy), signing only");
    }
    let mode = |m: incog_domain::policy::HardeningMode| {
        if m.required() {
            "required"
        } else if m.enabled() {
            "best effort"
        } else {
            "off"
        }
    };
    println!(
        "hardening:   landlock {}, seccomp {}, no-new-privileges {}",
        mode(policy.enforce_landlock),
        mode(policy.enforce_seccomp),
        if policy.no_new_privileges {
            "on"
        } else {
            "off"
        }
    );
    println!(
        "host env:    {}",
        if policy.sanitize_host_env {
            "allowlist only (secrets stripped)"
        } else {
            "passed through"
        }
    );
    let l = &policy.limits;
    if !l.is_empty() {
        let mut parts = Vec::new();
        if let Some(n) = l.max_processes {
            parts.push(format!("{n} processes"));
        }
        if let Some(n) = l.max_memory_mb {
            parts.push(format!("{n} MB memory"));
        }
        if let Some(n) = l.max_cpu_percent {
            parts.push(format!("{n}% CPU"));
        }
        if let Some(n) = l.max_open_files {
            parts.push(format!("{n} open files"));
        }
        println!("limits:      {}", parts.join(", "));
    }
}

/// Owner-only runtime directory for the tray lock and the kitty logo:
/// `$XDG_RUNTIME_DIR/incog`, else `$TMPDIR/incog-<uid>`. Refuses a directory
/// that is a symlink, owned by someone else or open to others, so another
/// local user cannot plant one in a shared `/tmp`.
fn user_runtime_dir() -> Option<std::path::PathBuf> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
    let uid = unsafe { libc::getuid() };
    let dir = match std::env::var_os("XDG_RUNTIME_DIR")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute() && p.is_dir())
    {
        Some(run) => run.join("incog"),
        None => std::env::temp_dir().join(format!("incog-{uid}")),
    };
    let _ = std::fs::DirBuilder::new().mode(0o700).create(&dir);
    let meta = std::fs::symlink_metadata(&dir).ok()?;
    if !meta.is_dir() || meta.uid() != uid {
        return None;
    }
    if meta.permissions().mode() & 0o077 != 0 {
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).ok()?;
    }
    Some(dir)
}
