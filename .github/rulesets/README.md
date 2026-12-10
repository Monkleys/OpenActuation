# Repository rulesets

These are applied to the repository; the files record them. To apply them to a new copy:

```sh
for f in .github/rulesets/*.json; do
  gh api -X POST repos/Monkleys/openactuation/rulesets --input "$f"
done
```

- `main.json`: changes reach `main` only through a squash-merged pull request whose `CI ok` and
  `Conventional title` checks passed against the latest `main`; no force pushes, no deletion,
  linear history. Repository admins can merge a pull request whose checks haven't reported, still
  only through the pull request: GitHub doesn't start `pull_request` workflows on release-plz's
  release PRs, so their `Conventional title` check never runs (`CI ok` is started by release-plz).
- `release-tags.json`: `v*` tags can't be moved or deleted once pushed, so a published release
  always matches its source.

To change a rule later, edit it under *Settings → Rules → Rulesets* and update the file here.
