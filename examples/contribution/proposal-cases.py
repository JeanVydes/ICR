#!/usr/bin/env python3
"""Run the thirteen documented proposal cases through the real ICR CLI."""

import hashlib
import json
import os
import pathlib
import subprocess
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
EVIDENCE = [{"kind": "source", "revision": "fixture/docs-r1", "locator": {"kind": "section", "heading": "Synthetic fixture"}}]
OBSERVATION = [{"kind": "observation", "observation": "fixture/probe-1", "assertion": "capability"}]


def canonical(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()


def digest(value):
    return hashlib.sha256(canonical(value)).hexdigest()


def write(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=2) + "\n")


def matches_expected(expected, actual):
    if isinstance(expected, dict):
        return all(
            actual.get(key) is not None and matches_expected(value, actual[key])
            for key, value in expected.items()
            if value is not None and value != []
        )
    if isinstance(expected, list):
        return len(actual) == len(expected) and all(
            matches_expected(left, right) for left, right in zip(expected, actual)
        )
    return expected == actual


def knowledge(value, refs):
    return {"state": "established", "value": value, "evidence": refs}


def add_change(identifier, pointer, mutation, expected):
    return {
        "target": {"entity": identifier, "pointer": pointer},
        "expected": expected,
        "mutation": mutation,
    }


def set_entity(kind, identifier, record):
    return add_change({"kind": kind, "id": identifier}, "", {"mutation": "set", "payload": record}, {"state": "absent"})


def semantic(kind, identifier, pointer, before, operation, payload, refs):
    mutation = {"mutation": operation, "evidence": refs}
    if operation == "resolve_dispute":
        mutation["alternative"] = payload
    else:
        mutation["payload"] = payload
    return add_change(
        {"kind": kind, "id": identifier}, pointer, mutation,
        {"state": "present", "digest": digest(before)},
    )


def fixture():
    source = {
        "id": "fixture/docs",
        "publisher": {"name": "Synthetic Fixture Publisher"},
        "location": {"kind": "web", "url": "https://fixture.invalid/docs"},
    }
    source_two = {
        "id": "fixture/docs-secondary",
        "publisher": {"name": "Synthetic Fixture Publisher"},
        "location": {"kind": "web", "url": "https://fixture.invalid/observations"},
    }
    revisions = {}
    for name, source_id, mark in [
        ("docs-r1", "fixture/docs", "a"),
        ("docs-r2", "fixture/docs-secondary", "b"),
    ]:
        revision_id = f"fixture/{name}"
        revisions[revision_id] = {
            "id": revision_id,
            "source": source_id,
            "retrieved_at": "2026-01-01T00:00:00Z",
            "digest": mark * 64,
            "effective_url": "https://fixture.invalid/docs",
        }
    observation = {
        "id": "fixture/probe-1",
        "probe": "fixture/capability",
        "target": {"provider": "fixture", "model_id": "fixture-model-1", "surface": "fixture/chat"},
        "observed_at": "2026-01-02T00:00:00Z",
        "assertions": [{"id": "capability", "outcome": {"result": "passed"}}],
        "artifacts": [],
    }
    provider = {
        "id": "fixture", "name": "Synthetic Fixture Provider",
        "documentation": {"sources": ["fixture/docs"]},
        "lifecycle": knowledge("active", EVIDENCE),
    }
    model = {"key": "fixture/model", "name": "Synthetic Model", "lifecycle": {"state": "unknown"}}
    surface = {
        "id": "fixture/chat", "provider": "fixture", "wire": "example-chat",
        "base_url": knowledge("https://api.fixture.invalid/v1", EVIDENCE),
        "routes": {"inference": knowledge("/chat", EVIDENCE)},
    }
    execution = [
        knowledge({"mode": "unary"}, EVIDENCE),
        knowledge({"mode": "stream"}, OBSERVATION),
    ]
    contract = {
        "id": "fixture/chat", "surface": "fixture/chat",
        "wire": {"family": "example-chat", "operations": [{
            "operation": "generation", "transport": knowledge("http", EVIDENCE),
            "execution": execution, "request_schema": None, "response_schema": None,
        }]},
        "operations": ["generation"],
        "generation": {
            "input": {"text": knowledge(True, EVIDENCE)},
            "output": {"text": knowledge(True, EVIDENCE)},
            "tools": {"calling": {"state": "unknown"}, "parallel_calls": {"state": "unknown"}, "arguments": {"state": "unknown"}},
            "reasoning": {"format": {"state": "unknown"}, "replay": {"state": "unknown"}, "control": {"state": "unknown"}},
            "streaming": {"framing": knowledge("sse", OBSERVATION), "termination": knowledge("sentinel_required", OBSERVATION), "usage": {"state": "unknown"}},
            "limits": {"context_window": {"state": "unknown"}, "max_output_tokens": {"state": "unknown"}},
        },
        "quirks": {"assertions": [{
            "surface": "fixture/chat", "operation": "generation", "scope": {"validity": {}},
            "deviation": {"value": {"stream_framing": "sse"}, "evidence": OBSERVATION},
        }]},
    }
    offering = {
        "id": "fixture/model-1", "provider": "fixture",
        "model": knowledge("fixture/model", EVIDENCE),
        "bindings": [{"surface": "fixture/chat", "model_id": "fixture-model-1", "contract": "fixture/chat"}],
        "lifecycle": {"state": "disputed", "alternatives": [
            {"value": "active", "evidence": EVIDENCE},
            {"value": "preview", "evidence": OBSERVATION},
        ]},
    }
    dataset = {
        "manifest.json": {"schema_version": "0.1.0", "format": "icr"},
        "providers/fixture.json": provider,
        "models/fixture/model.json": model,
        "surfaces/fixture/chat.json": surface,
        "contracts/fixture/chat.json": contract,
        "offerings/fixture/model-1.json": offering,
        "evidence.json": {"sources": {"fixture/docs": source, "fixture/docs-secondary": source_two}, "revisions": revisions, "observations": {"fixture/probe-1": observation}},
    }
    return dataset, provider, contract, offering, revisions["fixture/docs-r1"]


def cases(provider, contract, offering, revision):
    provider_new = {
        "id": "fixture-two", "name": "Another Synthetic Provider",
        "documentation": {"sources": []}, "lifecycle": {"state": "unknown"},
    }
    model_new = {"key": "fixture/model-two", "name": "Synthetic Model Two", "lifecycle": {"state": "unknown"}}
    surface_new = {"id": "fixture/chat-two", "provider": "fixture", "wire": "example-chat", "base_url": {"state": "unknown"}, "routes": {}}
    unknown = {"state": "unknown"}
    contract_new = {
        "id": "fixture/chat-two", "surface": "fixture/chat",
        "wire": {"family": "example-chat", "operations": [{
            "operation": "generation", "transport": unknown, "execution": [],
            "request_schema": None, "response_schema": None,
        }]},
        "operations": ["generation"],
        "generation": {
            "input": {"text": unknown}, "output": {"text": unknown},
            "tools": {"calling": unknown, "parallel_calls": unknown, "arguments": unknown},
            "reasoning": {"format": unknown, "replay": unknown, "control": unknown},
            "streaming": {"framing": unknown, "termination": unknown, "usage": unknown},
            "limits": {"context_window": unknown, "max_output_tokens": unknown},
        },
        "quirks": {"assertions": []},
    }
    offering_new = {
        "id": "fixture/model-two", "provider": "fixture", "model": {"state": "unknown"},
        "bindings": [{"surface": "fixture/chat", "model_id": "fixture-model-two", "contract": "fixture/chat"}],
        "lifecycle": {"state": "unknown"},
    }
    provider_lifecycle = provider["lifecycle"]
    contract_row = contract["wire"]["operations"][0]
    alternative = {"value": "active", "evidence": EVIDENCE}
    disputed = offering["lifecycle"]
    quirk = {
        "surface": "fixture/chat", "operation": "generation", "scope": {"validity": {}},
        "deviation": {"value": "no_stream_usage", "evidence": OBSERVATION},
    }
    return [
        ("new-provider", set_entity("provider", "fixture-two", provider_new)),
        ("new-model", set_entity("model", "fixture/model-two", model_new)),
        ("new-offering", set_entity("offering", "fixture/model-two", offering_new)),
        ("new-surface", set_entity("surface", "fixture/chat-two", surface_new)),
        ("new-contract", set_entity("contract", "fixture/chat-two", contract_new)),
        ("documented-capability", semantic("contract", "fixture/chat", "/generation/tools/calling", {"state": "unknown"}, "establish", True, EVIDENCE)),
        ("verified-capability", semantic("contract", "fixture/chat", "/generation/tools/parallel_calls", {"state": "unknown"}, "establish", True, OBSERVATION)),
        ("observed-quirk", add_change({"kind": "contract", "id": "fixture/chat"}, "/quirks/assertions", {"mutation": "set", "payload": contract["quirks"]["assertions"] + [quirk]}, {"state": "present", "digest": digest(contract["quirks"]["assertions"])})),
        ("attach-evidence", semantic("provider", "fixture", "/lifecycle", provider_lifecycle, "establish", "active", [{"kind": "source", "revision": "fixture/docs-r2", "locator": {"kind": "section", "heading": "Additional source"}}])),
        ("contradictory-claim", semantic("provider", "fixture", "/lifecycle", provider_lifecycle, "dispute", "retired", OBSERVATION)),
        ("correct-claim", semantic("provider", "fixture", "/lifecycle", provider_lifecycle, "correct", "preview", OBSERVATION)),
        ("partial-operation-update", semantic("contract", "fixture/chat", "/wire/operations/0/transport", contract_row["transport"], "establish", "http", OBSERVATION)),
        ("resolve-dispute", semantic("offering", "fixture/model-1", "/lifecycle", disputed, "resolve_dispute", canonical(alternative["value"]).decode(), EVIDENCE)),
    ]


def main():
    work = pathlib.Path(tempfile.mkdtemp(prefix="icr-proposal-cases-"))
    try:
        dataset, provider, contract, offering, revision = fixture()
        registry = work / "registry"
        for relative, value in dataset.items():
            write(registry / relative, value)
        env = os.environ.copy()
        env.update(GIT_AUTHOR_NAME="Synthetic Example", GIT_AUTHOR_EMAIL="example@example.invalid", GIT_COMMITTER_NAME="Synthetic Example", GIT_COMMITTER_EMAIL="example@example.invalid")
        subprocess.run(["git", "init", "-q", str(work)], check=True, env=env)
        subprocess.run(["git", "-C", str(work), "config", "user.name", "Synthetic Example"], check=True)
        subprocess.run(["git", "-C", str(work), "config", "user.email", "example@example.invalid"], check=True)
        subprocess.run(["git", "-C", str(work), "add", "registry"], check=True)
        subprocess.run(["git", "-C", str(work), "commit", "-qm", "Synthetic contribution examples"], check=True, env=env)
        base = subprocess.check_output(["git", "-C", str(work), "rev-parse", "HEAD"], text=True).strip()
        binary = ["cargo", "run", "--quiet", "--locked", "--manifest-path", str(ROOT / "Cargo.toml"), "--bin", "icr", "--"]
        for index, (name, change) in enumerate(cases(provider, contract, offering, revision), start=1):
            proposal = {
                "schema_version": "1", "id": f"example/{name}", "base": base,
                "origin": {"kind": "contributor", "contributor": "synthetic-cli-example"},
                "created_at": f"2026-06-{index:02}T00:00:00Z", "changes": [change],
            }
            path = work / f"{index:02}-{name}.json"
            write(path, proposal)
            common = ["--registry", str(registry), "--revision", base, str(path)]
            subprocess.run(binary + ["proposal-validate"] + common, check=True, cwd=work, stdout=subprocess.DEVNULL)
            output = work / f"candidate-{index:02}.json"
            subprocess.run(binary + ["integrate"] + common + ["--output", str(output)], check=True, cwd=work, stdout=subprocess.DEVNULL)
            subprocess.run(binary + ["candidate-verify", str(output), "--registry", str(registry)], check=True, cwd=work, stdout=subprocess.DEVNULL)
            diff = json.loads(subprocess.check_output(
                binary + ["candidate-diff", str(output), "--registry", str(registry)],
                cwd=work, text=True,
            ))
            candidate_registry = work / f"candidate-registry-{index:02}"
            subprocess.run(binary + ["candidate-materialize", str(output), "--registry", str(registry), "--output", str(candidate_registry)], check=True, cwd=work, stdout=subprocess.DEVNULL)
            entity = change["target"]["entity"]
            expected_change = {
                "new-provider": "entity_added", "new-model": "entity_added",
                "new-offering": "entity_added", "new-surface": "entity_added",
                "new-contract": "entity_added", "documented-capability": "unknown_to_established",
                "verified-capability": "unknown_to_established", "observed-quirk": "value_changed",
                "attach-evidence": "evidence_added", "contradictory-claim": "established_to_disputed",
                "correct-claim": "lifecycle_changed", "partial-operation-update": "evidence_added",
                "resolve-dispute": "dispute_resolved",
            }[name]
            relevant = [item for item in diff["changes"] if item["target"]["entity"] == entity]
            if not relevant or expected_change not in {item["change"] for item in relevant}:
                raise AssertionError(f"{name}: unexpected semantic diff {diff['changes']}")

            collection = {"provider": "providers", "model": "models", "offering": "offerings",
                          "surface": "surfaces", "contract": "contracts"}[entity["kind"]]
            result = json.loads((candidate_registry / collection / f"{entity['id']}.json").read_text())
            pointer = change["target"]["pointer"]
            for segment in pointer.strip("/").split("/") if pointer else []:
                segment = segment.replace("~1", "/").replace("~0", "~")
                result = result[int(segment)] if isinstance(result, list) else result[segment]
            mutation = change["mutation"]
            operation = mutation["mutation"]
            if operation == "set":
                expected_result = mutation["payload"]
                if pointer:
                    assert matches_expected(expected_result, result), f"{name}: unexpected structural candidate value"
                else:
                    assert matches_expected(expected_result, result), f"{name}: candidate record differs from proposal"
            elif operation == "resolve_dispute":
                assert result["state"] == "established", f"{name}: dispute was not resolved"
                assert result["value"] == json.loads(mutation["alternative"]), f"{name}: wrong alternative selected"
            elif operation == "dispute":
                values = {item["value"] for item in result["alternatives"]}
                assert result["state"] == "disputed" and mutation["payload"] in values, f"{name}: dispute result differs"
            else:
                assert result["state"] == "established" and result["value"] == mutation["payload"], f"{name}: claim result differs"
            if name == "resolve-dispute":
                materialized = candidate_registry
                subprocess.run(binary + ["resolve", "--registry", str(materialized), "--offering", "fixture/model-1", "--surface", "fixture/chat"], check=True, cwd=work, stdout=subprocess.DEVNULL)
                snapshot = work / "snapshot"
                subprocess.run(binary + ["export", "--registry", str(materialized), "--source-revision", base, "--output", str(snapshot)], check=True, cwd=work, stdout=subprocess.DEVNULL)
                subprocess.run(binary + ["verify", str(snapshot)], check=True, cwd=work, stdout=subprocess.DEVNULL)
            print(f"validated and integrated {index:02}: {name}")
        print("All thirteen synthetic proposal cases passed through the CLI.")
    finally:
        import shutil
        shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    main()
