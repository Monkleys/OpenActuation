# Repository rulesets

GitHub only enforces rulesets on public repositories (or with GitHub Pro). Apply these once the
repository is public:

```sh
for f in .github/rulesets/*.json; do
  gh api -X POST repos/Monkleys/openactuation/rulesets --input "$f"
done
```

- `main.json`: changes reach `main` only through a pull request whose `CI ok` check passed against
  the latest `main`; no force pushes, no deletion, linear history, squash or rebase merges.
- `release-tags.json`: `v*` tags can't be moved or deleted once pushed, so a published release
  always matches its source.

To change a rule later, edit it under *Settings → Rules → Rulesets* and update the file here.
