#!/usr/bin/env python3
"""Offline verifier for the two audited ICR integration orders; no commits or network.
Usage: python3 verify-chain.py CHAIN_JSON REPOSITORY CLI [--reviews DIR] [--require-sources]
Review path: DIR/PROVIDER/semantic/review.json or DIR/PROVIDER/review.json.
The local Git repository must have the eight chain commits and their ancestors.
When supplied, reviews are required for all four semantic candidates.
"""
from pathlib import Path
import argparse, hashlib, json, subprocess, tempfile, contextlib

if not __debug__:
    raise SystemExit("run without Python optimization")
ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument("chain", type=Path)
ap.add_argument("repository", type=Path)
ap.add_argument("cli", type=Path)
ap.add_argument("--reviews",type=Path)
ap.add_argument("--require-sources",action="store_true")
args = ap.parse_args()
repo = args.repository.resolve(strict=True)
cli = args.cli.resolve(strict=True)
manifest = json.loads(args.chain.read_bytes())
sources = {
    "openai": "0098fefb33f345dcb7a4954594b3f2d7e9cb5953",
    "subq": "db822a04c52eceb4f4f39d4f27d9f79cf27ddc89",
    "anthropic": "a4332e648f2b3230d0c9ff1b434b8d33a7bcc122",
    "google": "8ab6f39ac295da973092c1f4148e0f57c957aaf9"
}
base = "ff7b9173b20f969ed5bfa8c0cecf9765280d814e"
heads = {"6160a0584dcfa2a812b9f78d6da5412a2794c09e": list(sources),
         "fa34a393c4056a5a20fcde4fccb625db1fb11527": list(reversed(sources))}
tree = "66473e8ef9664e2fb0dcd40d825061e087084059"
head = manifest["head"]
order = heads[head]
assert base == manifest["foundation"] and manifest["registry_tree"] == tree
assert len(manifest["steps"]) == 8
def sha(raw):
    return hashlib.sha256(raw).hexdigest()

def run(*cmd):
    return subprocess.check_output([str(x) for x in cmd],cwd=repo)

def git(*cmd):
    return run("git",*cmd)

def data(root):
    entries = {}
    for f in root.rglob("*"):
        assert not f.is_symlink(), f
        if f.is_file():
            entries[f.relative_to(root).as_posix()] = f.read_bytes()
    return entries

def gitdata(rev):
    return {name[9:]:git("show",rev+":"+name) for name in
            git("ls-tree","-r","--name-only",rev,"--","registry/").decode().splitlines()}

@contextlib.contextmanager
def checkout(path, rev):
    git("worktree","add","--quiet","--detach",path,rev)
    try:
        yield path/"registry"
    finally:
        git("worktree","remove",path)

def compare_source(step, source, name, proposal):
    raw=git("show",source+":"+name)
    assert sha(raw)==step["source_sha256"]
    before=json.loads(raw)
    after=json.loads(proposal)
    for key in ("id","base","created_at"):
        del before[key], after[key]
    assert before==after

def resolve(reg, key):
    off, surface, op = key
    return run(cli,"resolve","--registry",reg,"--as-of","2026-12-14T12:00:00Z",
               "--offering",off,"--surface",surface,"--operation",op)

def resolved(reg):
    values = {}
    contracts = {doc["id"]:doc for doc in map(json.loads,data(reg/"contracts").values())}
    for offer in map(json.loads,data(reg/"offerings").values()):
        for binding in offer["bindings"]:
            for op in contracts[binding["contract"]]["wire"]["operations"]:
                key=(offer["id"],binding["surface"],op["operation"])
                raw=resolve(reg,key)
                doc=json.loads(raw)
                assert doc["outcome"]=="resolved" and doc["contract"]==binding["contract"]
                facts=doc["operation_description"].get("facts",{})
                provenance=[x for x in doc["provenance"] if x["property"].startswith("operation_description.facts/")]
                assert len(provenance)==len(facts)
                assert facts==op.get("facts",{})=={
                    x["property"].split("/",1)[1]:{k:v for k,v in x.items() if k!="property"}
                    for x in provenance}
                assert key not in values
                values[key]=(raw,len(facts))
    return values

print("CLI SHA-256:",sha(cli.read_bytes()),"(original build:",manifest["binary"]+")")
assert git("rev-parse",head+":registry").decode().strip()==tree
available={p for p,s in sources.items() if not subprocess.run(
    ["git","cat-file","-e",s+"^{commit}"],cwd=repo,stderr=subprocess.DEVNULL).returncode}
if args.require_sources:
    assert available==set(sources),"missing audited source objects"
if len(available)<4:
    print("NOT compared to original commits:",sorted(set(sources)-available))
references=0
with tempfile.TemporaryDirectory() as temp:
    tmp=Path(temp)
    for i, step in enumerate(manifest["steps"]):
        p=order[i//2]
        phase=("structure","semantic")[i%2]
        current=step["commit"]
        assert step["provider"]==p and step["phase"]==phase and step["source"]==sources[p]
        assert current.isalnum() and len(current)==40 and all(c in "0123456789abcdef" for c in current)
        assert git("rev-list","--parents","-n1",current).decode().split()==[current,base]
        assert step["candidate"]["base"]==base
        name="semantic-proposal.json" if i%2 else ("proposal.json" if p=="openai" else "structure-proposal.json")
        name="contributions/first-campaign/"+p+"/"+name
        assert name==step["source_path"]
        changed=git("diff","--name-only",base,current).decode().splitlines()
        assert name in changed and all(x==name or x.startswith("registry/") for x in changed)
        phase_dir=tmp/str(i)
        phase_dir.mkdir()
        proposal=phase_dir/"proposal.json"
        proposal.write_bytes(git("show",current+":"+name))
        doc=json.loads(proposal.read_bytes())
        assert doc["base"]==base
        references+=sum(len(c["mutation"].get("evidence",[])) for c in doc["changes"])
        if p in available:
            compare_source(step,sources[p],name,proposal.read_bytes())
        with checkout(phase_dir/"parent",base) as reg:
            candidate=phase_dir/"candidate.json"
            run(cli,"integrate","--registry",reg,"--revision",base,proposal,"--output",candidate)
            identity=json.loads(candidate.read_bytes())["candidate"]
            assert identity==step["candidate"]
            run(cli,"candidate-verify",candidate,"--registry",reg)
            run(cli,"candidate-diff",candidate,"--registry",reg)
            output=phase_dir/"materialized"
            run(cli,"candidate-materialize",candidate,"--registry",reg,"--output",output)
            run(cli,"validate",output)
            assert data(output)==gitdata(current)
            if args.reviews and i%2:
                folder=args.reviews.resolve()/p
                reviews=[x for x in [folder/"semantic/review.json",folder/"review.json"] if x.is_file()]
                assert len(reviews)==1,(p,"need exactly one review")
                verdict=json.loads(run(cli,"review",reviews[0],"--registry",reg,"--candidate",
                    base+"@"+identity["digest"],"--candidate-file",candidate))
                assert verdict["report_outcome"]["outcome"]=="accepted" and verdict["blocking"]==0
        print(p,phase,current,"verified")
        base=current
    assert base==head
    final=resolved(output)
    facts=sum(n for _,n in final.values())
    assert (len(final),facts,references)==(28,190,804)
    for p in sorted(available):
        with checkout(tmp/p,sources[p]) as original:
            for key,value in resolved(original).items():
                assert final[key]==value,key
    print("PASS tree",tree,"28 bindings, 190 facts, 804 references; original sources checked:",
          len(available),"semantic reviews checked:",4 if args.reviews else 0)
