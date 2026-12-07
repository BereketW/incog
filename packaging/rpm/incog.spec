# Repackages the release tarball (built on Ubuntu 22.04, libseccomp linked
# statically), so it installs on Fedora, RHEL 9+ clones and openSUSE.
#   ./scripts/build-rpm.sh 0.1.12        (needs rpmbuild and curl)
%global debug_package %{nil}
%global __strip /bin/true

Name:           incog
Version:        %{incog_version}
Release:        1%{?dist}
Summary:        Private and per-identity terminal sessions (Bubblewrap, Landlock, seccomp)
License:        Apache-2.0 OR MIT
URL:            https://github.com/BereketW/incog
Source0:        %{url}/releases/download/v%{version}/incog-%{_arch}-unknown-linux-gnu.tar.gz
ExclusiveArch:  x86_64 aarch64
Requires:       bubblewrap

%description
Incog starts terminal sessions that are incognito (temporary home, no
history) or tied to a persistent identity profile (its own git identity,
agent logins and shell history), isolated with Bubblewrap, Landlock and
seccomp. No daemon, no root.

%prep
%setup -q -n incog-%{_arch}-unknown-linux-gnu

%build

%install
install -Dm755 bin/incog %{buildroot}%{_bindir}/incog
install -Dm755 bin/incog-exec %{buildroot}%{_bindir}/incog-exec
install -dm755 %{buildroot}%{_datadir}/incog
cp -R share/incog/policies share/incog/integrations %{buildroot}%{_datadir}/incog/
# Completion scripts ship from 0.1.5 on.
: > completions.list
if [ -d share/bash-completion ]; then
  install -Dm644 share/bash-completion/completions/incog %{buildroot}%{_datadir}/bash-completion/completions/incog
  install -Dm644 share/zsh/site-functions/_incog %{buildroot}%{_datadir}/zsh/site-functions/_incog
  install -Dm644 share/fish/vendor_completions.d/incog.fish %{buildroot}%{_datadir}/fish/vendor_completions.d/incog.fish
  printf '%s\n' %{_datadir}/bash-completion/completions/incog %{_datadir}/zsh/site-functions/_incog \
    %{_datadir}/fish/vendor_completions.d/incog.fish > completions.list
fi
# Man pages ship from 0.1.10 on.
if [ -d share/man/man1 ]; then
  install -dm755 %{buildroot}%{_mandir}/man1
  install -m644 share/man/man1/*.1.gz %{buildroot}%{_mandir}/man1/
  echo '%{_mandir}/man1/incog*' >> completions.list
fi

%files -f completions.list
%license share/doc/incog/LICENSE-APACHE share/doc/incog/LICENSE-MIT
%doc share/doc/incog/README.md share/doc/incog/guide.md
%{_bindir}/incog
%{_bindir}/incog-exec
%{_datadir}/incog/
