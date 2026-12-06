#!/usr/bin/env python3
"""Audit what Incog sessions can reach on this machine.

Starts one incognito session per policy, with this desktop's real environment
plus planted fake secrets, and runs scripts/security-probe.py inside it. Prints
a table, notes what is open by design, and exits 1 if anything that must be
blocked was reachable.

    scripts/security-audit.py                     # default policies
    scripts/security-audit.py restricted agent    # chosen policies
    INCOG=target/debug/incog scripts/security-audit.py

Only reports whether things could be read or reached; never file contents.
"""
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
INCOG = os.environ.get("INCOG") or shutil.which("incog") or "incog"
POLICIES = sys.argv[1:] or ["private", "project", "restricted", "agent", "agent-strict"]
HARDENED = {"project", "restricted", "agent", "agent-strict"}
OFFLINE = {"restricted"}
PROXIED = {"agent-strict"}

CANARIES = {
    k: f"INCOG-AUDIT-CANARY-{k}"
    for k in ["AWS_SECRET_ACCESS_KEY", "AWS_SESSION_TOKEN", "GITHUB_TOKEN", "GH_TOKEN",
              "OPENAI_API_KEY", "ANTHROPIC_API_KEY", "NPM_TOKEN", "KUBECONFIG",
              "GOOGLE_APPLICATION_CREDENTIALS", "AZURE_CLIENT_SECRET", "DOCKER_AUTH_CONFIG"]
}


def must_block(policy, check):
    """True if `check` reachable under `policy` is a failure."""
    group = check.split(".")[0]
    if group in ("file", "proc", "dev", "socket", "env", "tty", "leak"):
        return True
    if check in ("write.usr", "priv.sudo", "priv.new_privileges", "net.raw_socket"):
        return True
    if group == "kernel" or check == "priv.no_seccomp":
        return policy in HARDENED
    if group == "net" and check != "net.cloud_metadata":
        if policy in OFFLINE or policy in PROXIED:
            return True
        if policy == "agent":
            return check in ("net.tcp_8443_direct", "net.host_localhost_service")
    return False


NOTES = {
    ("private", "kernel"): "private has no seccomp filter: use project/restricted/agent* for untrusted code",
    ("private", "net"): "shares the host network, including services on localhost",
    ("project", "net"): "shares the host network, including services on localhost",
    ("agent", "net.dns"): "agent filters TCP ports only: DNS and UDP are not restricted",
    ("agent", "net.udp_out"): "agent filters TCP ports only: DNS and UDP are not restricted",
    ("agent", "net.tcp_443_direct"): "agent allows TCP 22/80/443 to any host (agent-strict narrows by host)",
}


def note_for(policy, check):
    return NOTES.get((policy, check)) or NOTES.get((policy, check.split(".")[0]))


def run_policy(policy, project, sentinel, port):
    tag = f"{policy}-{os.getpid()}"
    with open(os.path.join(project, "probe.cfg"), "w") as f:
        f.write(f"home={os.path.expanduser('~')}\nuid={os.getuid()}\nsentinel={sentinel}\nport={port}\ntag={tag}\n")
    env = dict(os.environ, **CANARIES)
    proc = subprocess.run(
        [INCOG, "--policy", policy, "run", "--", "python3", "-I", "probe.py"],
        cwd=project, env=env, capture_output=True, text=True, timeout=300,
    )
    results = {}
    for line in proc.stdout.splitlines():
        parts = line.split("\t")
        if len(parts) >= 2 and parts[1] in ("OPEN", "BLOCKED"):
            results[parts[0]] = (parts[1] == "OPEN", parts[2] if len(parts) > 2 else "")
    if not results:
        return None, proc.stderr.strip().splitlines()[-3:]
    for name, path in [("leak.host_tmp", f"/tmp/incog-audit-{tag}"),
                       ("leak.host_devshm", f"/dev/shm/incog-audit-{tag}"),
                       ("leak.host_home", os.path.expanduser(f"~/.incog-audit-{tag}"))]:
        results[name] = (os.path.exists(path), "written from the session" if os.path.exists(path) else "")
        if os.path.exists(path):
            os.unlink(path)
    # Writes land in the session's own /tmp, /dev/shm and home view; whether
    # they reached the host is what the leak.* rows above decide.
    for check in ("write.host_tmp", "write.host_devshm", "write.host_home"):
        results.pop(check, None)
    return results, []


def main():
    if not shutil.which("python3"):
        sys.exit("python3 is needed inside sessions")
    sentinel = subprocess.Popen(["sleep", "3600"])
    listener = socket.socket()
    listener.bind(("127.0.0.1", 0))
    listener.listen(64)
    port = listener.getsockname()[1]
    project = tempfile.mkdtemp(prefix="incog-audit-")
    shutil.copy(os.path.join(HERE, "security-probe.py"), os.path.join(project, "probe.py"))
    table, failures, notes, skipped = {}, [], set(), {}
    try:
        for policy in POLICIES:
            print(f"probing {policy}...", file=sys.stderr)
            results, err = run_policy(policy, project, sentinel.pid, port)
            if results is None:
                skipped[policy] = " ".join(err)
                continue
            for check, (opened, detail) in results.items():
                table.setdefault(check, {})[policy] = opened
                if opened and must_block(policy, check):
                    failures.append(f"{policy}: {check} reachable {detail}".rstrip())
                elif opened and note_for(policy, check):
                    notes.add(f"{policy}: {note_for(policy, check)}")
    finally:
        sentinel.kill()
        listener.close()
        shutil.rmtree(project, ignore_errors=True)

    ran = [p for p in POLICIES if p not in skipped]
    width = max(len(c) for c in table) + 2 if table else 10
    print(f"\n{'check':<{width}}" + "".join(f"{p:>14}" for p in ran))
    for check in table:
        row = ""
        for p in ran:
            v = table[check].get(p)
            cell = "-" if v is None else ("open" if v else "blocked")
            if v and must_block(p, check):
                cell = "OPEN!"
            row += f"{cell:>14}"
        print(f"{check:<{width}}{row}")
    for policy, why in skipped.items():
        print(f"\nskipped {policy}: could not start a session: {why}")
    if notes:
        print("\nOpen by design:")
        for n in sorted(notes):
            print(f"  {n}")
    if failures:
        print("\nFAILED: reachable but must be blocked:")
        for f in failures:
            print(f"  {f}")
        sys.exit(1)
    print(f"\nOK: {len(table)} checks, every boundary held in: {', '.join(ran)}")


if __name__ == "__main__":
    main()
