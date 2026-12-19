# Releasing

The `tickline` crate and `@tickline/dom` share a version and are released
together, from a tag. The [release workflow](.github/workflows/release.yml)
runs CI, checks the tag against both manifests and the changelog, publishes
both packages with trusted publishing (no stored tokens), and creates the
GitHub release from the changelog.

## Every release

1. Set the new version in `Cargo.toml` and `dom/package.json`, then run
   `cargo check` to update `Cargo.lock`. Before 1.0, a breaking change needs a
   new minor version; CI's SemVer job catches a missed one. Raise the minimum
   Rust version only in a minor release.
2. In `CHANGELOG.md`, move the entries under `[Unreleased]` to a new
   `## [x.y.z] - YYYY-MM-DD` section, and add its link at the bottom.
3. Commit as `chore: release x.y.z`, push to `main`, and wait for CI.
4. Tag that commit and push the tag:

   ```sh
   git tag vx.y.z
   git push origin vx.y.z
   ```

If a publish job fails, fix the cause and re-run the failed jobs. A version
that is already on a registry is skipped.

## The first release, once

Neither registry can trust a workflow for a package that doesn't exist yet,
so 0.1.0 is published by hand. The release commit is already made.

1. **crates.io.** Sign in at crates.io with GitHub. Under Account Settings →
   API Tokens, make a token with the `publish-new` scope for the crate
   `tickline`, expiring soon. Then, from the repository's root:

   ```sh
   cargo login            # paste the token
   cargo publish --dry-run
   cargo publish
   cargo logout
   ```

   Revoke the token on crates.io afterwards.

2. **npm.** At npmjs.com, create the free organization `tickline`: its name is
   the `@tickline` scope. Then:

   ```sh
   npm login
   cd dom
   npm publish --dry-run
   npm publish
   ```

3. **Trusted publishing.** From now on only the release workflow publishes.
   - crates.io: the crate's Settings → Trusted Publishing → Add → GitHub.
     Owner `alejandroad`, repository `Tickline`, workflow `release.yml`,
     environment `release`.
   - npm: the package's Settings → Trusted publishing → GitHub Actions.
     Organization or user `alejandroad`, repository `Tickline`, workflow
     `release.yml`, environment `release`, allowing `npm publish`. Then, under
     Publishing access, require two-factor authentication and disallow tokens.
   - GitHub (optional): Settings → Environments → `release`, with yourself as
     a required reviewer, so each publish waits for your approval.

4. **Tag `v0.1.0`** as in step 4 above. Both versions are already published,
   so the workflow skips them and creates the GitHub release.

5. **Check** that crates.io, docs.rs and npm show 0.1.0, and that the README's
   examples build from the published crate in a new project
   (`cargo add tickline`).
