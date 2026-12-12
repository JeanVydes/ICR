#!/usr/bin/env bash
# End-to-end synthetic contributor using only JSON, Git and the ICR CLI.
set -euo pipefail

ROOT="$(git -C "$(dirname "$0")" rev-parse --show-toplevel)"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

icr() { cargo run --quiet --manifest-path "$ROOT/Cargo.toml" --bin icr -- "$@"; }
export GIT_AUTHOR_NAME="Synthetic Contributor"
export GIT_AUTHOR_EMAIL="contributor@example.invalid"
export GIT_COMMITTER_NAME="$GIT_AUTHOR_NAME"
export GIT_COMMITTER_EMAIL="$GIT_AUTHOR_EMAIL"

cd "$WORK"
git init -q
git config user.name "$GIT_AUTHOR_NAME"
git config user.email "$GIT_AUTHOR_EMAIL"
mkdir -p registry/providers
cat > registry/manifest.json <<'JSON'
{"schema_version":"0.1.0","format":"icr"}
JSON
cat > registry/providers/synthetic-provider.json <<'JSON'
{
  "id":"synthetic-provider",
  "name":"Synthetic Provider",
  "documentation":{"sources":["synthetic-provider/docs"]},
  "lifecycle":{"state":"unknown"}
}
JSON
cat > registry/evidence.json <<'JSON'
{
  "sources":{
    "synthetic-provider/docs":{
      "id":"synthetic-provider/docs",
      "publisher":{"name":"Synthetic Fixture Publisher"},
      "location":{"kind":"web","url":"https://evidence.example.invalid/docs"}
    },
    "synthetic-provider/observations":{
      "id":"synthetic-provider/observations",
      "publisher":{"name":"Synthetic Fixture Publisher"},
      "location":{"kind":"web","url":"https://evidence.example.invalid/observations"}
    }
  },
  "revisions":{
    "synthetic-provider/docs-v1":{
      "id":"synthetic-provider/docs-v1",
      "source":"synthetic-provider/docs",
      "retrieved_at":"2026-01-01T00:00:00Z",
      "digest":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
      "effective_url":"https://evidence.example.invalid/docs"
    },
    "synthetic-provider/observations-v1":{
      "id":"synthetic-provider/observations-v1",
      "source":"synthetic-provider/observations",
      "retrieved_at":"2026-01-01T00:00:00Z",
      "digest":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
      "effective_url":"https://evidence.example.invalid/observations"
    }
  },
  "observations":{}
}
JSON
git add registry
git commit -qm 'Create synthetic base Registry'
BASE="$(git rev-parse HEAD)"

python3 - "$BASE" <<'PY'
import json, sys
base = sys.argv[1]
p = {
  "schema_version":"1", "id":"synthetic-provider/lifecycle",
  "base":base,
  "origin":{"kind":"contributor","contributor":"independent-script"},
  "created_at":"2026-01-02T00:00:00Z",
  "changes":[{
    "target":{"entity":{"kind":"provider","id":"synthetic-provider"},"pointer":"/lifecycle"},
    "expected":{"state":"present","digest":"PLACEHOLDER"},
    "mutation":{"mutation":"establish","payload":"active","evidence":[{"kind":"source","revision":"synthetic-provider/docs-v1","locator":{"kind":"section","heading":"Lifecycle"}}]}
  }]
}
# Canonical digest of the existing unknown lifecycle.
import hashlib
p["changes"][0]["expected"]["digest"] = hashlib.sha256(b'{"state":"unknown"}').hexdigest()
with open('proposal-a.json','w') as f: json.dump(p,f,indent=2)
PY

integrated="$(icr integrate --registry registry --revision "$BASE" proposal-a.json)"
CANDIDATE_A="$(python3 -c 'import json,sys; print(json.load(sys.stdin)["candidate_export"])' <<<"$integrated")"
IDENTITY_A="$(python3 -c 'import json,sys; c=json.load(sys.stdin)["candidate"]; print(c["base"]+"@"+c["digest"])' <<<"$integrated")"
icr candidate-verify "$CANDIDATE_A" --registry registry
icr candidate-diff "$CANDIDATE_A" --registry registry > diff-a.json
cat > review-a.json <<JSON
{"candidate":{"base":"${BASE}","digest":"${IDENTITY_A##*@}"},"reviewer":{"reviewer":"synthetic-independent-reviewer"},"findings":[],"outcome":{"outcome":"accepted","reason":"Synthetic example review"}}
JSON
icr review review-a.json --candidate "$IDENTITY_A" --candidate-file "$CANDIDATE_A" --registry registry
icr candidate-materialize "$CANDIDATE_A" --registry registry --output candidate-a/registry
git add proposal-a.json candidate-a/registry
git commit -qm 'Materialize first synthetic contribution'
REV_A="$(git rev-parse HEAD)"

# A second, partial proposal changes only the provider name. Lifecycle and its
# prior evidence are kept because omissions do not mean deletion.
python3 - "$REV_A" <<'PY'
import hashlib, json, sys
p={"schema_version":"1","id":"synthetic-provider/rename","base":sys.argv[1],"origin":{"kind":"contributor","contributor":"independent-script"},"created_at":"2026-01-03T00:00:00Z","changes":[{"target":{"entity":{"kind":"provider","id":"synthetic-provider"},"pointer":"/name"},"expected":{"state":"present","digest":hashlib.sha256(b'"Synthetic Provider"').hexdigest()},"mutation":{"mutation":"set","payload":"Synthetic Provider Research"}}]}
with open('proposal-b.json','w') as f: json.dump(p,f,indent=2)
PY
integrated="$(icr integrate --registry candidate-a/registry --revision "$REV_A" proposal-b.json)"
CANDIDATE_B="$(python3 -c 'import json,sys; print(json.load(sys.stdin)["candidate_export"])' <<<"$integrated")"
icr candidate-verify "$CANDIDATE_B" --registry candidate-a/registry
icr candidate-materialize "$CANDIDATE_B" --registry candidate-a/registry --output candidate-b/registry
python3 - candidate-b/registry/providers/synthetic-provider.json <<'PY'
import json,sys
record=json.load(open(sys.argv[1]))
assert record['name']=='Synthetic Provider Research'
assert record['lifecycle']=={'state':'established','value':'active','evidence':[{'kind':'source','revision':'synthetic-provider/docs-v1','locator':{'kind':'section','heading':'Lifecycle'}}]}
PY
git add proposal-b.json candidate-b/registry
git commit -qm 'Materialize partial synthetic contribution'
REV_B="$(git rev-parse HEAD)"

# A third contribution records contradictory evidence explicitly as a dispute.
python3 - "$REV_B" <<'PY'
import hashlib,json,sys
record=json.load(open('candidate-b/registry/providers/synthetic-provider.json'))
old=record['lifecycle']
def canonical(value): return json.dumps(value,sort_keys=True,separators=(',',':')).encode()
p={"schema_version":"1","id":"synthetic-provider/lifecycle-dispute","base":sys.argv[1],"origin":{"kind":"contributor","contributor":"independent-script"},"created_at":"2026-01-04T00:00:00Z","changes":[{"target":{"entity":{"kind":"provider","id":"synthetic-provider"},"pointer":"/lifecycle"},"expected":{"state":"present","digest":hashlib.sha256(canonical(old)).hexdigest()},"mutation":{"mutation":"dispute","payload":"retired","evidence":[{"kind":"source","revision":"synthetic-provider/observations-v1","locator":{"kind":"section","heading":"Recorded synthetic observation"}}]}}]}
with open('proposal-c.json','w') as f: json.dump(p,f,indent=2)
PY
integrated="$(icr integrate --registry candidate-b/registry --revision "$REV_B" proposal-c.json)"
CANDIDATE_C="$(python3 -c 'import json,sys; print(json.load(sys.stdin)["candidate_export"])' <<<"$integrated")"
icr candidate-verify "$CANDIDATE_C" --registry candidate-b/registry
icr candidate-diff "$CANDIDATE_C" --registry candidate-b/registry
icr candidate-materialize "$CANDIDATE_C" --registry candidate-b/registry --output candidate-c/registry
python3 - candidate-c/registry/providers/synthetic-provider.json <<'PY'
import json,sys
lifecycle=json.load(open(sys.argv[1]))['lifecycle']
assert lifecycle['state']=='disputed'
values={a['value'] for a in lifecycle['alternatives']}
assert values=={'active','retired'}
assert any(a['value']=='active' and a['evidence'][0]['revision']=='synthetic-provider/docs-v1' for a in lifecycle['alternatives'])
PY
git add proposal-c.json candidate-c/registry
git commit -qm 'Materialize synthetic dispute'
REV_C="$(git rev-parse HEAD)"
icr validate candidate-c/registry
icr export --registry candidate-c/registry --source-revision "$REV_C" --output dist
icr verify dist
printf 'Independent synthetic contributor flow passed.\n'
