# Releasing

Releases are cut by merging a pull request. Nobody edits version numbers or
the changelog by hand.

This is how the session is released, which is every program until one is
packaged by itself. From then, each program that stands alone has a
version, a changelog, a tag and a release of its own, made the same way
([ADR 102](adr/0102-a-version-for-the-session-and-one-for-each-program-that-stands-alone.md)),
and this page says so once the first is.

## How a release happens

1. Commits land on `main` following
   [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/).
2. The **Release** workflow keeps a pull request open, titled
   `chore(main): release X.Y.Z`. It bumps the version in `Cargo.toml` and
   `Cargo.lock` and adds a section to `CHANGELOG.md`.
3. When you want to release, merge that pull request.
4. The workflow tags `vX.Y.Z`, creates the GitHub release, builds on amd64
   and arm64, install-tests each `.deb` in a clean Ubuntu 26.04 container
   with only its declared dependencies, attests build provenance, and
   attaches to the release (without overwriting existing files), for each
   architecture:
   - `omorfos_X.Y.Z-1_<arch>.deb`
   - `omorfos-X.Y.Z-<target>.tar.gz` (binary, licence, docs, schemas,
     login session entry)
   - a `.sha256` file for each
5. If enabled, it renders the AUR `PKGBUILD`, builds and install-tests it
   in a clean Arch Linux container, and then publishes the `omorfos`
   package to the AUR.

## How the version is chosen

| Commits since the last release | Before 1.0 | From 1.0 |
|---|---|---|
| a breaking change (`!` or `BREAKING CHANGE:`) | minor | major |
| `feat` | minor | minor |
| `fix`, `perf` | patch | patch |
| only others (`docs`, `ci`, `build`, ...) | no release | no release |

The first release is 0.1.0, which `initial-version` in
`.github/release-please-config.json` says: without it release-please makes a
first release 1.0.0, whatever `bump-minor-pre-major` says. To force a
version, add a commit whose body contains `Release-As: 1.0.0`.

## What a version promises

A change is breaking, and marked with `!`, when it takes away or changes
the meaning of something written or started by name elsewhere
([ADR 73](adr/0073-what-a-version-promises.md)). Adding to it is not.

| Promised | Not promised |
|---|---|
| The configuration's file names, and each key and value `schemas/` describes, with the actions' names | |
| The theme's parts, states, properties and variables, as `docs/guide/theme.css.md` lists them | How the built-in theme looks |
| Each IPC request, reply and field (`PROTOCOL` rises when one goes) | |
| `omorfosctl`'s commands and arguments, the JSON of `state` and `watch`, and its exit codes | The text of `version`, `screens`, `frames`, `report` and every error |
| The programs' names: `omorfos`, `omorfosctl`, `omorfos-session`, `omorfos-pinentry` and the rest | Where they are installed |
| The IPC socket's name and `OMORFOS_SOCKET` | The Wayland socket's name |
| Where the session's log is kept | What it says |
| | The defaults: key bindings, looks and settings' values |
| | A Wayland protocol of omorfos's own made while nothing is agreed, as `omorfos-titlebar-v1` ([ADR 128](adr/0128-a-programs-controls-stand-in-the-titlebar-the-compositor-draws.md)), there to be given up for what is |

A changed default is not breaking, as what the user wrote still means
what it did, but its commit says what changed, so that the changelog
does.

What the configuration promises is listed in `schemas/promised.txt`, a
line for each key by the path written to reach it and each value given
by name, made from the schemas as they are. CI fails a commit that takes
a line away from it without being marked breaking
(`.github/promises.sh`). What the holder, the relay and the compositor say to each other
keeps a rule of its own, that lines are added and never changed (ADR 60).

## One-time setup on GitHub

- **Let Actions open pull requests:** Settings → Actions → General →
  "Allow GitHub Actions to create and approve pull requests".
- **Checks on the release pull request (recommended):** a pull request
  opened with the default token does not start other workflows, so it would
  show no lint or test results. Create a fine-grained personal access token
  for this repository with read and write access to *Contents* and *Pull
  requests*, and save it as the secret `RELEASE_PLEASE_TOKEN`.
- **Build provenance:** attestation runs only while the repository is
  public. In a private repository the step is skipped.
- **Immutable releases (recommended):** Settings → General → Releases →
  enable immutable releases so that once a release is published and
  attested its files and tag cannot be replaced.

### Publishing to the AUR

This is off by default. It needs the repository to be public, because the
package builds from the release's source tarball.

1. Create an AUR account and add an SSH public key to it.
2. Create the `omorfos` package once by hand: render the files for a
   released version with `VERSION=X.Y.Z packaging/aur/render.sh out`, then
   push them to `ssh://aur@aur.archlinux.org/omorfos.git`.
3. Save the matching private key as the secret `AUR_SSH_PRIVATE_KEY`.
4. Set the repository variable `AUR_PUBLISH` to `true`.

## Trying the packaging locally

```sh
make

VERSION=0.1.0 TARGET=x86_64-unknown-linux-gnu packaging/package.sh /tmp/dist
```

This needs `cargo-deb`, and `dpkg-dev` for the package's dependency list to
be complete.

To build the AUR package in a container without an Arch machine, see the
comments in `packaging/aur/render.sh`; it accepts `CONTAINER=podman`.

## Verifying a download

```sh
sha256sum -c omorfos_X.Y.Z-1_amd64.deb.sha256
gh attestation verify omorfos_X.Y.Z-1_amd64.deb \
  --repo omorfos/desktop \
  --signer-workflow omorfos/desktop/.github/workflows/release.yml \
  --source-ref refs/heads/main
```

`--source-ref` names `refs/heads/main` because `release.yml` runs on pushes to
`main` when a release pull request is merged, which is the ref recorded in the
build's OIDC token.
