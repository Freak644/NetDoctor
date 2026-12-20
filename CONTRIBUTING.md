# Working on NetDoctor

Start from a clean dev branch. Use a separate branch for independent changes, keep main stable and open a pull request after CI. Use only networks and endpoints you have permission to test.

## Importing the v1 source into an existing v0.8 checkout

Extract the archive outside the repository. It contains a NetDoctor directory and no Git metadata. Compare the trees first, especially if you have changed your workflows or signing configuration since v0.8. Copy the contents of the extracted directory, including .github and .gitignore, to the dev working tree. Review the changes before staging. Preserve your existing .git directory, local secrets and any unmerged work.

```bash
git branch --show-current
git status --short
git diff --stat
git add .github .gitattributes .gitignore *.md Cargo.toml Cargo.lock LICENSE android desktop scripts src tests
git diff --cached --check
git diff --cached --stat
```

Confirm that generated dependencies, reports, keys and build outputs are absent. To request the optional Android emulator check, include its marker in the dev commit.

```bash
git commit -m "feat: prepare NetDoctor 1.0.0 [android-smoke]"
git push origin dev
```

## Validation

Run `cargo fmt --check`, `cargo test --locked` and `cargo clippy --locked --all-targets -- -D warnings`. Under desktop, run `npm ci`, `npm run build` and `npm test`. Use the [Android instructions](android/README.md) for Kotlin. Keep probes opt-in on mobile and desktop. Include a regression test for errors, privacy boundaries and platform-specific behavior.

The CI, Android and dependency workflows run on dev and main. A matching version tag such as v1.0.0 triggers separate builds, checks and a draft GitHub Release containing desktop and CLI archives. The debug APK stays in Actions. Review native testing and signing before publishing. Do not tag a development build by accident.
