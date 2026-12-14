# Audit a staged knowledge campaign

Run from the checked-out candidate with its complete Git history. The base is
the PR target at review time, not necessarily the default branch. For a
stacked change, use the exact target branch commit.

```sh
GITHUB_BASE_SHA=$(git rev-parse refs/remotes/origin/main) bash scripts/check-knowledge-pr.sh
```

In Actions the pull request supplies the base automatically. For manual
`ci.yml` dispatch, select the candidate branch and set `audit_base` to the
full base commit. If omitted, dispatch uses `origin/main`. Only a commit in
the checked-out history is accepted. Check the run's base **and** head and
the log's candidate digest before recording a receipt. A no-op on an
infrastructure-only PR does not validate provider data.

## Optional offline evidence check

Replay checks the two transformations and the report's binding, not the
contents of external documents. To also check the cited source bytes, set
these before invoking the same command on a staged campaign:

- `ICR_CORPUS`: directory containing retained web captures.
- `ICR_CAPTURE_INDEX`: JSON file mapping exactly the cited web revision IDs
  to `{"file":"document.md","url":"…","effective_url":"…","format":"markdown"}`.
  For HTML use `"html"`. Record URLs from acquisition, not from guesses;
  a reconstructed index is only a consistency check. Use `{}` for Git-only
  evidence. Section headings must match uniquely: literal Markdown ATX
  headings outside fences, or trimmed HTML h1–h6 text excluding anchor
  button text. This is not browser rendering.
- `ICR_REPOSITORIES`: trusted **local** JSON map from the exact source
  repository URL to its checkout, e.g.
  `{"https://github.com/JeanVydes/Norte.git":"/local/Norte"}`. Never take
  checkout locations from proposal data. Ensure historical commits are
  already present. Git evidence uses the full upstream commit, a regular
  blob at the exact path, raw SHA-256 and an inclusive 1-based line range.
  There is no network checkout or fallback to local working-tree bytes.

Without those inputs, a replay explicitly reports that it did not check
source bytes. For a standalone check, including a single ordinary proposal:

```sh
python3 -B scripts/verify_source_captures.py "$ICR_CORPUS" registry/evidence.json \
  "$PROPOSAL" --repositories "$ICR_REPOSITORIES" < "$ICR_CAPTURE_INDEX"
```

The integrated check covers mutation evidence in the ordinary proposal or
both the structural and semantic proposals of a staged campaign. Each
capture or repository blob is limited to 16 MiB. An explicit manual base
equal to the candidate is rejected. Uncited
inventory is not covered. Integrity cannot establish publisher authenticity,
semantic correctness, scope coverage, runtime behavior or Git authorization.
A repository result is a historical source, not a new observation. An
observation reference requires separate verification; this checker rejects
it rather than skipping it. Do not commit private captures or local paths.
