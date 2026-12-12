# Releasing Omniline

CI runs formatting, Clippy, and tests on pull requests and pushes to `main`, with Linux, macOS, and Windows coverage. The Release workflow runs Release Please after a successful push CI run on `main`.

## Rehearse packaging

Dispatch **Release** on the branch or tag you want to test. A manual dispatch rehearses packaging for that ref without publishing: the workflow builds five target binaries on matching runner architectures. It extracts the tar and ZIP archives and invokes the packaged binaries. For Linux, it also builds a `.deb` and an `.rpm`, runs the extracted `.deb` binary, and checks the RPM file list. The packages are available as workflow artifacts.

## Publish a version

Release Please needs permission to open a release PR. For automatic PR CI, set `RELEASE_PLEASE_TOKEN` to a fine-grained personal access token scoped to this repository with contents, issues, and pull requests write access. If Release Please uses the built-in `GITHUB_TOKEN`, enable Actions-created pull requests and select **Approve workflows to run** in the release PR’s merge box when prompted. A bot update can require approval again. See [Release Please credentials](https://github.com/googleapis/release-please-action#github-credentials) and [GitHub Actions trigger behavior](https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/trigger-a-workflow#triggering-a-workflow-from-a-workflow).

Merging the release PR bumps the package version and updates the changelog. After CI passes on the resulting `main` commit, Release Please creates a draft and version tag. The workflow packages the commit with successful CI, generates `SHA256SUMS.txt` and the Homebrew formula, attests the packages listed in the checksum manifest, and publishes the draft once the assets are attached. To retry a failed packaging or asset upload step, select **Re-run failed jobs** on the original **Release** run (`gh run rerun <run-id> --failed`, not **Re-run all jobs**, so `release-please` outputs from the initial run are preserved).

Verify a download from a release produced by this workflow with:

```sh
gh attestation verify ./omniline-vX.Y.Z-x86_64-unknown-linux-musl.tar.gz \
  --repo abuhamza/omniline --signer-workflow abuhamza/omniline/.github/workflows/release.yml
```

GitHub Releases provides the binary packages. Pages, Homebrew, and crates.io run independently after the GitHub release is public.

- `HOMEBREW_TAP_DEPLOY_KEY` (write-enabled SSH deploy key on `abuhamza/homebrew-tap`, with `HOMEBREW_TAP_TOKEN` supported as a fallback) pushes the rendered `Formula/omniline.rb` to `abuhamza/homebrew-tap`.
- The `Pages` workflow (`.github/workflows/pages.yml`) also runs on pushes to `main` touching the site’s inputs. It uses `PACKAGE_SIGNING_KEY` (matching `packaging/gpg.pub.asc`) to build, verify, and deploy the signed APT and RPM repositories, Scoop manifest (`omniline.json`), one-line installers (`install.sh` and `install.ps1`), and install page to `https://abuhamza.github.io/omniline/`.
- The optional `CARGO_REGISTRY_TOKEN` publishes to crates.io. Without it, the job reports a warning and a skipped-publication summary; a green Release run does not mean the crate was published. To enable the first publication, verify the publishing account's email on crates.io, create an API token scoped to publishing `omniline`, and save it as this repository's `CARGO_REGISTRY_TOKEN` Actions secret. Never commit the token. Then re-run the `crates-io` job on the original release run.
- The `npm` job publishes the [`omniline` npm wrapper](../packaging/npm) with provenance through npm trusted publishing (OIDC, no token). It runs only when the repository variable `NPM_TRUSTED_PUBLISHING` is `true`. To enable it, add a trusted publisher on npmjs.com under the package's **Settings** (GitHub Actions, repository `abuhamza/omniline`, workflow `release.yml`), then set the variable. The wrapper downloads its binary from the GitHub release whose tag matches its version, so a published npm version can never be repointed: fix the wrapper in a new release.

If distribution fails after publication, select **Re-run failed jobs** on the original Release run. To rebuild Pages from the latest public release at any time, dispatch **Pages** from `main`.

npm can accept a publish before registry reads show the version. The npm job polls for the exact published version and checks that `latest` is at least that version. It fails if either remains stale after polling (up to about fifteen minutes, including request timeouts). It also checks visibility when a retry finds the version already published. A newer stable `latest` is accepted so retrying an older release never moves `latest` backwards. Check manually with `npm view omniline version dist-tags --registry=https://registry.npmjs.org`.

The Linux ARM64 build targets glibc 2.39 or later. New Debian and RPM packages declare that dependency. The existing `v0.1.0` ARM64 packages have the same runtime requirement.

## Protect main when the repository goes public

GitHub Free supports branch protection on public repositories. Once the repository is public, apply the [main branch protection settings](github-main-protection.json).

```sh
gh api --method PUT repos/abuhamza/omniline/branches/main/protection \
  --input docs/github-main-protection.json
```

The rule requires a pull request and an up-to-date **CI gate**, applies to administrators, and blocks force pushes and branch deletion. The approval count is zero for a solo maintainer. Keep Actions token permissions read-only by default and leave fork workflows on the `pull_request` event.

CodeQL uses GitHub's default setup. Dependency Review checks pull requests for newly introduced high or critical vulnerabilities across dependency scopes. Keep both outside the required CI gate until the intended coverage is verified on contributor PRs. [CodeQL default setup](https://docs.github.com/en/code-security/concepts/code-scanning/setup-types) · [Dependency Review](https://github.com/actions/dependency-review-action)

Review the repository's branches, tags, issues, and existing Actions output before changing visibility. [GitHub's visibility settings](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/managing-repository-settings/setting-repository-visibility) and [branch protection guide](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/managing-a-branch-protection-rule).
