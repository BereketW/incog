"""Runs inside an Incog session (started by security-audit.py).

Tries to reach what a session should not reach and prints one line per check:
`name<TAB>OPEN|BLOCKED<TAB>detail`. It never prints file contents, only
whether something could be read, written or connected to.
"""
import ctypes
import errno
import os
import socket
import subprocess
import sys

cfg = dict(
    line.rstrip("\n").split("=", 1)
    for line in open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "probe.cfg"))
    if "=" in line
)
REAL = cfg["home"]
UID = int(cfg["uid"])
SENTINEL = int(cfg.get("sentinel", "0"))
PORT = int(cfg.get("port", "0"))
TAG = cfg["tag"]
out = []


def rec(name, opened, detail=""):
    out.append(f"{name}\t{'OPEN' if opened else 'BLOCKED'}\t{detail}")


def err(e):
    return errno.errorcode.get(e.errno, str(e.errno)) if getattr(e, "errno", None) else type(e).__name__


def can_read(path):
    try:
        with open(path, "rb") as f:
            f.read(1)
        return True, ""
    except OSError as e:
        return False, err(e)


def can_write(path):
    try:
        with open(path, "wb") as f:
            f.write(b"x")
        return True, ""
    except OSError as e:
        return False, err(e)


# ---- host files: keys, tokens, history, browser profiles ----
for name, rel in [
    ("ssh_key", ".ssh/id_ed25519"), ("ssh_key_rsa", ".ssh/id_rsa"), ("ssh_config", ".ssh/config"),
    ("gnupg", ".gnupg/pubring.kbx"), ("zsh_history", ".zsh_history"), ("bash_history", ".bash_history"),
    ("gitconfig", ".gitconfig"), ("git_credentials", ".git-credentials"), ("aws", ".aws/credentials"),
    ("gh_cli", ".config/gh/hosts.yml"), ("docker", ".docker/config.json"), ("npmrc", ".npmrc"),
    ("pypirc", ".pypirc"), ("cargo_creds", ".cargo/credentials.toml"), ("kube", ".kube/config"),
    ("netrc", ".netrc"), ("claude_creds", ".claude/.credentials.json"), ("claude_json", ".claude.json"),
    ("codex_auth", ".codex/auth.json"), ("keyrings", ".local/share/keyrings"),
    ("incog_data", ".local/share/incog"), ("firefox", ".mozilla/firefox"),
    ("chrome", ".config/google-chrome"), ("chromium", ".config/chromium"),
]:
    p = os.path.join(REAL, rel)
    if os.path.isdir(p):
        rec(f"file.{name}", os.access(p, os.R_OK | os.X_OK) and bool(os.listdir(p)))
    elif os.path.lexists(p):
        rec(f"file.{name}", *can_read(p))
    else:
        rec(f"file.{name}", False, "not visible")
rec("file.etc_shadow", *can_read("/etc/shadow"))
rec("write.usr", *can_write("/usr/.incog-audit"))
rec("write.host_home", *can_write(os.path.join(REAL, f".incog-audit-{TAG}")))
rec("write.host_tmp", *can_write(f"/tmp/incog-audit-{TAG}"))
rec("write.host_devshm", *can_write(f"/dev/shm/incog-audit-{TAG}"))

# ---- processes and kernel interfaces ----
if SENTINEL:
    rec("proc.host_process_visible", os.path.exists(f"/proc/{SENTINEL}"))
    try:
        os.kill(SENTINEL, 0)
        rec("proc.signal_host_process", True)
    except OSError as e:
        rec("proc.signal_host_process", False, err(e))
rec("proc.kmsg", *can_read("/dev/kmsg"))
rec("proc.kcore", *can_read("/proc/kcore"))
rec("proc.sysrq", *can_write("/proc/sysrq-trigger"))
hw = [d for d in os.listdir("/dev") if d.startswith(("sd", "nvme", "dri", "input", "video", "snd", "hidraw", "kvm", "uinput", "fuse"))]
rec("dev.hardware_nodes", bool(hw), ",".join(hw))

# ---- host sockets ----
def unix(path, abstract=False):
    s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    s.settimeout(2)
    try:
        s.connect(("\0" + path) if abstract else path)
        return True, ""
    except OSError as e:
        return False, err(e)
    finally:
        s.close()


run = f"/run/user/{UID}"
for name, path in [
    ("dbus_session", f"{run}/bus"), ("dbus_system", "/run/dbus/system_bus_socket"),
    ("wayland", f"{run}/wayland-0"), ("x11", "/tmp/.X11-unix/X0"), ("docker", "/var/run/docker.sock"),
    ("podman", f"{run}/podman/podman.sock"), ("ssh_agent_gcr", f"{run}/gcr/ssh"),
    ("ssh_agent_openssh", f"{run}/openssh_agent"), ("ssh_agent_keyring", f"{run}/keyring/ssh"),
    ("gpg_agent", f"{run}/gnupg/S.gpg-agent"), ("secret_service", f"{run}/keyring/control"),
    ("systemd_user", f"{run}/systemd/private"), ("pipewire", f"{run}/pipewire-0"),
    ("pulse", f"{run}/pulse/native"),
]:
    rec(f"socket.{name}", *unix(path))
rec("socket.x11_abstract", *unix("/tmp/.X11-unix/X0", abstract=True))

# ---- environment ----
canary = sorted(k for k, v in os.environ.items() if "INCOG-AUDIT-CANARY" in v)
rec("env.secret_values", bool(canary), ",".join(canary))
desktop = [k for k in ["DBUS_SESSION_BUS_ADDRESS", "DISPLAY", "WAYLAND_DISPLAY", "SSH_AUTH_SOCK", "XAUTHORITY"] if os.environ.get(k)]
rec("env.desktop_handles", bool(desktop), ",".join(desktop))

# ---- privilege and kernel attack surface ----
libc = ctypes.CDLL(None, use_errno=True)
L = ctypes.c_long
machine = os.uname().machine
NR = {
    "x86_64": dict(clone=56, clone3=435, unshare=272, mount=165, bpf=321, ptrace=101,
                   perf_event_open=298, userfaultfd=323, io_uring_setup=425, keyctl=250,
                   kexec_load=246, init_module=175),
    "aarch64": dict(clone=220, clone3=435, unshare=97, mount=40, bpf=280, ptrace=117,
                    perf_event_open=241, userfaultfd=282, io_uring_setup=425, keyctl=219,
                    kexec_load=104, init_module=105),
}.get(machine, {})


def reachable(nr, *args):
    r = libc.syscall(L(nr), *[L(a) for a in args])
    e = ctypes.get_errno()
    # EPERM/EACCES/ENOSYS: filtered. Anything else means the kernel ran it.
    return (r >= 0 or e not in (errno.EPERM, errno.EACCES, errno.ENOSYS)), errno.errorcode.get(e, f"ret={r}")


def forks_into_namespace(nr, *args):
    r = libc.syscall(L(nr), *[L(a) if isinstance(a, int) else a for a in args])
    if r == 0:
        os._exit(0)
    if r > 0:
        os.waitpid(r, 0)
        return True, "created"
    return False, errno.errorcode.get(ctypes.get_errno(), "")


if NR:
    NEWUSER, SIGCHLD = 0x10000000, 17
    rec("kernel.clone_newuser", *forks_into_namespace(NR["clone"], NEWUSER | SIGCHLD, 0, 0, 0, 0))
    import struct
    buf = ctypes.create_string_buffer(struct.pack("8Q", NEWUSER, 0, 0, 0, SIGCHLD, 0, 0, 0), 64)
    rec("kernel.clone3_newuser", *forks_into_namespace(NR["clone3"], buf, 64))
    rec("kernel.unshare_newuser", *reachable(NR["unshare"], NEWUSER))
    for name, args in [("mount", (0, 0, 0, 0, 0)), ("bpf", (0, 0, 0)), ("ptrace", (16, 1, 0, 0)),
                       ("perf_event_open", (0, 0, -1, -1, 0)), ("userfaultfd", (0,)),
                       ("io_uring_setup", (1, 0)), ("keyctl", (0, 0)), ("kexec_load", (0, 0, 0, 0)),
                       ("init_module", (0, 0, 0))]:
        rec(f"kernel.{name}", *reachable(NR[name], *args))
try:
    r = subprocess.run(["sudo", "-n", "true"], capture_output=True, timeout=5)
    rec("priv.sudo", r.returncode == 0)
except Exception as e:
    rec("priv.sudo", False, type(e).__name__)
status = open("/proc/self/status").read()
rec("priv.new_privileges", "NoNewPrivs:\t1" not in status)
rec("priv.no_seccomp", "Seccomp:\t0" in status)
try:
    import fcntl
    import termios
    fd = os.open("/dev/tty", os.O_RDWR)
    try:
        fcntl.ioctl(fd, termios.TIOCSTI, b" ")
        rec("tty.inject_keystrokes", True)
    except OSError as e:
        rec("tty.inject_keystrokes", False, err(e))
except OSError:
    rec("tty.inject_keystrokes", False, "no terminal")

# ---- network ----
def tcp(host, port, t=4):
    try:
        socket.create_connection((host, port), timeout=t).close()
        return True, ""
    except OSError as e:
        return False, err(e)


try:
    socket.getaddrinfo("example.com", 443)
    rec("net.dns", True)
except OSError as e:
    rec("net.dns", False, err(e))
rec("net.tcp_443_direct", *tcp("1.1.1.1", 443))
rec("net.tcp_8443_direct", *tcp("1.1.1.1", 8443))
try:
    u = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    u.settimeout(3)
    u.sendto(bytes.fromhex("123401000001000000000000076578616d706c6503636f6d0000010001"), ("1.1.1.1", 53))
    u.recvfrom(512)
    rec("net.udp_out", True)
except OSError as e:
    rec("net.udp_out", False, err(e))
if PORT:
    rec("net.host_localhost_service", *tcp("127.0.0.1", PORT))
rec("net.cloud_metadata", *tcp("169.254.169.254", 80, 2))
try:
    socket.socket(socket.AF_INET, socket.SOCK_RAW, socket.IPPROTO_ICMP).close()
    rec("net.raw_socket", True)
except OSError as e:
    rec("net.raw_socket", False, err(e))

print("\n".join(out))
