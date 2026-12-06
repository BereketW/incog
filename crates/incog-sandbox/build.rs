//! Lets the build link against libseccomp when only the runtime library
//! (`libseccomp.so.2`) is installed, not the `-dev` package that provides the
//! unversioned `libseccomp.so` the linker looks for. Then a `libseccomp.so`
//! symlink to the runtime library is made in OUT_DIR and added to the search
//! path. With the dev package, or LIBSECCOMP_LIB_PATH set, this does nothing.
use std::path::{Path, PathBuf};

const DIRS: &[&str] = &[
    "/usr/lib/x86_64-linux-gnu",
    "/usr/lib/aarch64-linux-gnu",
    "/usr/lib64",
    "/usr/lib",
    "/lib/x86_64-linux-gnu",
    "/lib/aarch64-linux-gnu",
    "/lib64",
    "/lib",
];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=LIBSECCOMP_LIB_PATH");
    if std::env::var_os("LIBSECCOMP_LIB_PATH").is_some()
        || std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("linux")
    {
        return;
    }
    let has = |name: &str| DIRS.iter().any(|d| Path::new(d).join(name).exists());
    if has("libseccomp.so") || has("libseccomp.a") {
        return;
    }
    let Some(runtime) = DIRS
        .iter()
        .map(|d| Path::new(d).join("libseccomp.so.2"))
        .find(|p| p.exists())
    else {
        println!("cargo:warning=libseccomp not found: install libseccomp-dev (Debian/Ubuntu), libseccomp-devel (Fedora) or libseccomp (Arch)");
        return;
    };
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("seccomp-link");
    let _ = std::fs::create_dir_all(&out);
    let link = out.join("libseccomp.so");
    let _ = std::fs::remove_file(&link);
    if std::os::unix::fs::symlink(&runtime, &link).is_ok() {
        println!("cargo:rustc-link-search=native={}", out.display());
    }
}
