# Releasing Omniline

CI runs formatting, Clippy, and tests on pull requests and pushes to `main`, with Linux, macOS, and Windows coverage. The Release workflow runs Release Please after a successful push CI run on `main`.

## Rehearse packaging

Dispatch **Release** on the branch or tag you want to test, with `draft_tag` empty. The workflow builds five target binaries on matching runner architectures. It extracts the tar and ZIP archives and invokes the packaged binaries. For Linux, it also builds a `.deb` and an `.rpm`, runs the extracted `.deb` binary, and checks the RPM file list. The packages are available as workflow artifacts.

## Publish a version

Release Please needs permission to open a release PR. Configure the repository-scoped `RELEASE_PLEASE_TOKEN` with contents, issues, and pull request write access, or enable Actions-created pull requests for the built-in workflow token. If CI on a bot-created release PR requires approval, approve the run before merging. See [Release Please credentials](https://github.com/googleapis/release-please-action#github-credentials).

Merging the release PR bumps the package version and updates the changelog. After CI passes on the resulting `main` commit, Release Please creates a draft and version tag. The workflow packages the commit with successful CI, generates `SHA256SUMS.txt` and the Homebrew formula, and publishes the draft once the assets are attached. To retry packaging or asset upload for a draft, dispatch **Release** from `main` with its exact tag, for example `v0.1.0`.

GitHub Releases provides the binary packages. After publishing a release:

- `HOMEBREW_TAP_DEPLOY_KEY` (write-enabled SSH deploy key on `abuhamza/homebrew-tap`, with `HOMEBREW_TAP_TOKEN` supported as a fallback) pushes the rendered `Formula/omniline.rb` to `abuhamza/homebrew-tap`.
- The `Pages` workflow (`.github/workflows/pages.yml`) runs automatically via `workflow_call` (and on pushes to `main` touching `packaging/**`), using `PACKAGE_SIGNING_KEY` (matching `packaging/gpg.pub.asc`) to build, self-verify, and deploy the signed APT and RPM repositories, Scoop manifest (`omniline.json`), one-line installers (`install.sh` and `install.ps1`), and install page to `https://abuhamza.github.io/omniline/`.
- The optional `CARGO_REGISTRY_TOKEN` publishes to crates.io. The npm wrapper is unpublished and the workflow does not distribute it.

## Protect main when the repository goes public

GitHub Free supports branch protection on public repositories. Once the repository is public, apply the [main branch protection settings](github-main-protection.json).

```sh
gh api --method PUT repos/abuhamza/omniline/branches/main/protection \
  --input docs/github-main-protection.json
```

The rule requires a pull request and an up-to-date **CI gate**, applies to administrators, and blocks force pushes and branch deletion. The approval count is zero for a solo maintainer. Keep Actions token permissions read-only by default and leave fork workflows on the `pull_request` event.

Review the repository's branches, tags, issues, and existing Actions output before changing visibility. [GitHub's visibility settings](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/managing-repository-settings/setting-repository-visibility) and [branch protection guide](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/managing-a-branch-protection-rule).
