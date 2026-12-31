# Releasing Panelope

Run the commands from the repository root. Replace `VERSION` in both mise commands with the same release number in `MAJOR.MINOR.PATCH` format, without the `v` prefix.

## Prepare the release

On a working branch, run the preparation task.

```sh
mise run release:prepare VERSION
```

The task updates `Cargo.toml` and `Cargo.lock`, checks formatting, and runs the tests. **Update both READMEs manually before opening the release pull request.**

1. In [README.md](../README.md) and [README.ja.md](../README.ja.md), set `version=` in both the AppImage and Flatpak installation examples to the package version in `Cargo.toml`.
2. Review changes since the previous release. Update both languages for added, changed, or removed features, keyboard shortcuts, settings, and dependencies.
3. Compare the [bookshelf and spread screenshot](validation/initial-release/spread.png) with the current app. If the UI has changed, capture a new screenshot in English using sample books and a path free of personal information. Both READMEs use the same image.
4. Check that the English and Japanese instructions agree and that the example filenames match the packaging scripts.

Review the diff and include the Cargo files, both READMEs, and any updated screenshots in the same pull request. Merge it into `main` before publishing.

## Publish and verify

Start with a clean working tree and bring `main` up to date.

```sh
git switch main
git pull --ff-only
mise run release VERSION
```

The publish task verifies that the version matches `Cargo.toml` and that local `main` matches `origin/main`. It checks formatting, runs tests, and pushes an annotated tag.

Check the [release workflow](https://github.com/sett4/panelope/actions/workflows/release.yml). On [GitHub Releases](https://github.com/sett4/panelope/releases), verify that the new release includes the AppImage, its `.zsync` file, the Flatpak bundle, and `SHA256SUMS`. If the Windows build and tests pass, verify that the Windows x64 ZIP appears in both the release and `SHA256SUMS`. A Windows failure allows Linux publication. Rerun failed jobs to add the ZIP and refresh the checksums.

If the remote tag already points to the same commit, the task reports that and exits. If the build failed after the tag was pushed, rerun the failed workflow in GitHub Actions. If the tag points to a different commit, the task stops. Choose a new version or resolve the existing release before retrying.

## Microsoft Store

Download the unsigned x64 MSIX from the Windows workflow's `windows-store-x64` artifact for Partner Center. The workflow builds it from the tested ZIP, unpacks it with MakeAppx, and compares each file with the staging directory. A packaging failure leaves the verified ZIP eligible for GitHub Releases.

To reproduce this on Windows with the Windows SDK and PowerShell 7, run `./scripts/build-msix.ps1 -Zip ./Panelope-0.2.2-windows-x64.zip` with the release ZIP path. The script uses the three version components from the filename and sets the fourth to zero. Keep the package identity in `packaging/AppxManifest.xml` aligned with Partner Center.
