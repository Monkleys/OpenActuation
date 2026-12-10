# Repository rulesets

GitHub only enforces rulesets on public repositories (or with GitHub Pro). Apply these once the
repository is public:

```sh
for f in .github/rulesets/*.json; do
  gh api -X POST repos/Monkleys/openactuation/rulesets --input "$f"
done
```

- `main.json`: changes reach `main` only through a squash-merged pull request whose `CI ok` and
  `Conventional title` checks passed against the latest `main`; no force pushes, no deletion,
  linear history.
- `release-tags.json`: `v*` tags can't be moved or deleted once pushed, so a published release
  always matches its source.

To change a rule later, edit it under *Settings → Rules → Rulesets* and update the file here.
