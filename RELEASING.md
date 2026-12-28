# Releasing

The `tickline` crate and `@tickline/dom` share a version and are released
together, from a tag. The [release workflow](.github/workflows/release.yml)
runs CI, checks the tag against both manifests, the changelog and the READMEs'
links, publishes the crate with trusted publishing (no stored tokens), and
creates the GitHub release from the changelog, with the `@tickline/dom` package
file attached.

`@tickline/dom` isn't on npm yet. The workflow skips npm until the package
exists there, then publishes each new version by itself.

## Every release

1. Set the new version in `Cargo.toml`, and run `cargo check` to update
   `Cargo.lock`. In `dom/`, run `npm version x.y.z --no-git-tag-version`, which
   updates `package.json` and `package-lock.json`. A breaking change needs a new
   major version, and CI's SemVer job catches a missed one. Raise the minimum
   Rust version only in a minor or major release.
2. Run `assets/update.sh` to redraw the README's images. Then put the new version
   in the image links in `README.md` and the install link in `dom/README.md`.
   Both point at the tag, so they work once it is pushed.
3. In `CHANGELOG.md`, move the entries under `[Unreleased]` to a new
   `## [x.y.z] - YYYY-MM-DD` section. Update the links at the bottom.
4. Commit as `chore: release x.y.z`, push to `main`, and wait for CI.
5. Tag that commit and push the tag:

   ```sh
   git tag vx.y.z
   git push origin vx.y.z
   ```

6. Check the [release](https://github.com/alejandroad/Tickline/releases) and the
   images on [crates.io](https://crates.io/crates/tickline).

If a publish job fails, fix the cause and re-run the failed jobs. A version
that is already on a registry is skipped.

## Once: let the workflow publish the crate

0.1.0 was published by hand, because crates.io only trusts a workflow for a crate
that already exists. Do this before you tag 1.0.0, or the publish job fails: open
the crate's Settings → Trusted Publishing → Add → GitHub, and enter owner
`alejandroad`, repository `Tickline`, workflow `release.yml` and environment
`release`.

Optional: on GitHub, under Settings → Environments → `release`, add yourself as a
required reviewer, so each publish waits for your approval.

## When it's time: start publishing to npm

1. At npmjs.com, create the free organization `tickline`: its name is the
   `@tickline` scope.
2. In `dom/README.md`, change the install command to `npm install @tickline/dom`,
   and commit it.
3. Publish the current version by hand:

   ```sh
   npm login
   cd dom
   npm publish --dry-run
   npm publish
   ```

4. In the package's Settings → Trusted publishing → GitHub Actions, enter
   organization or user `alejandroad`, repository `Tickline`, workflow
   `release.yml` and environment `release`, and allow `npm publish`. Then, under
   Publishing access, require two-factor authentication and disallow tokens.
