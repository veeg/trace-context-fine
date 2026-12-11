# Releasing

A release publishes `trace-context-fine` to crates.io. [release-plz](https://release-plz.dev) does the work. The
`Release` workflow in `.github/workflows/release.yml` runs it. The configuration is in `release-plz.toml`.

## What a release contains

- The commit gets the tag `vX.Y.Z`, and GitHub gets a release `vX.Y.Z`. The body of the GitHub release is the
  changelog entry.

release-plz writes the changelog from the commit messages. Write commit messages in the
[Conventional Commits](https://www.conventionalcommits.org) format, for example `fix: ...` or `build(ci): ...`.

## Before the first release

The `release` job publishes with the `CARGO_REGISTRY_TOKEN` secret. If the secret is not set, the job uses
crates.io trusted publishing.

crates.io accepts trusted publishing only for a crate that already exists. Thus, for the first release:

1. Make a crates.io API token with the `publish-new` and `publish-update` scopes.
2. Add it as the repository secret `CARGO_REGISTRY_TOKEN`.

After the first release, you can configure trusted publishing for the crate on crates.io, and then remove the
secret.

## Release steps

1. Make sure that CI passes on `main`.
2. Run the `Release` workflow with the command `release-pr`. Use the Actions tab, or:

   ```sh
   gh workflow run release.yml -f command=release-pr
   ```

   release-plz opens a pull request. The pull request changes the version and the changelog.
3. Review the pull request. Check the new version and the changelog entry. Edit the changelog in the pull request
   if necessary.
4. Start CI on the pull request. GitHub does not start workflows for a pull request that `GITHUB_TOKEN` opens.
   Close the pull request and open it again, or push a commit to its branch.
5. Merge the pull request when CI passes.
6. Run the `Release` workflow with the command `release`:

   ```sh
   gh workflow run release.yml -f command=release
   ```

   release-plz publishes the crate, tags the commit, and makes the GitHub release.
7. Check the result:
   - The crate shows the new version on crates.io.
   - The tag `vX.Y.Z` and the GitHub release exist.
   - docs.rs builds the documentation of the new version.

## If the `release` job fails

release-plz skips a crate version that is already on crates.io. Thus, after you fix the cause, run the `release`
command again. Do not change the version by hand.

A version on crates.io is permanent. To withdraw a bad version, yank it with `cargo yank`, and release a fix.
