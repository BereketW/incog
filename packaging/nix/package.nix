# nixpkgs package for Incog: pkgs/by-name/in/incog/package.nix.
# Submit with the real `hash` and `cargoHash` for the release tag; the files in
# this directory build it from a local checkout for testing (see test.nix).
{
  lib,
  rustPlatform,
  fetchFromGitHub,
  pkg-config,
  installShellFiles,
  makeBinaryWrapper,
  libseccomp,
  sqlite,
  bubblewrap,
  gitMinimal,
  src ? null,
  cargoLock ? null,
}:

rustPlatform.buildRustPackage (finalAttrs: {
  pname = "incog";
  version = "0.1.13";

  src =
    if src != null then
      src
    else
      fetchFromGitHub {
        owner = "BereketW";
        repo = "incog";
        tag = "v${finalAttrs.version}";
        hash = lib.fakeHash;
      };

  ${if cargoLock != null then "cargoLock" else "cargoHash"} =
    if cargoLock != null then cargoLock else lib.fakeHash;

  nativeBuildInputs = [
    pkg-config
    installShellFiles
    makeBinaryWrapper
  ];
  buildInputs = [
    libseccomp
    sqlite
  ];

  # The system SQLite, not the bundled copy; the tray stays on.
  buildNoDefaultFeatures = true;
  buildFeatures = [ "incog-cli/tray" ];
  checkNoDefaultFeatures = true;
  checkFeatures = [ "incog-cli/tray" ];

  # libseccomp-sys links the store's libseccomp.
  env.LIBSECCOMP_LIB_PATH = "${lib.getLib libseccomp}/lib";

  # Sandboxed tests need user namespaces and bubblewrap; they are #[ignore]d.
  # The unit tests run; a few call git.
  nativeCheckInputs = [ gitMinimal ];

  postInstall = ''
    installShellCompletion --cmd incog \
      --bash <($out/bin/incog completion bash) \
      --zsh <($out/bin/incog completion zsh) \
      --fish <($out/bin/incog completion fish)
    $out/bin/incog man man-pages
    installManPage man-pages/*.1
    install -Dm644 policies/*.toml -t $out/share/incog/policies
    cp -r integrations $out/share/incog/
    # Sessions run in bubblewrap; incog finds incog-exec next to itself.
    wrapProgram $out/bin/incog --prefix PATH : ${lib.makeBinPath [ bubblewrap ]}
  '';

  meta = {
    description = "Incognito mode for your terminal: throwaway shells, separate identities and sandboxes for AI agents";
    homepage = "https://incog-cli.vercel.app";
    changelog = "https://github.com/BereketW/incog/blob/v${finalAttrs.version}/CHANGELOG.md";
    license = with lib.licenses; [
      asl20
      mit
    ];
    maintainers = [ ];
    mainProgram = "incog";
    platforms = lib.platforms.linux;
  };
})
