# Security

ICR processes externally supplied registry files, schemas, proposals, evidence,
observations, review reports and snapshot artifacts. Treat each as untrusted,
even when it comes from a contributor or a pull request.

## Threats and controls

- **False or manipulated evidence:** content integrity is not authenticity.
  Review provenance, source revision, locator, scope and whether the evidence
  actually supports the claim. Preserve contradictions and uncertainty.
- **Secret leakage:** never commit API keys, authorization headers, private
  provider responses, personal data or account-specific identifiers. Sanitize
  requests and artifacts before sharing.
- **Malicious JSON:** enforce schema/domain validation, reject malformed input
  and duplicate keys where required, and bound document size, nesting and
  collection counts.
- **Path traversal and unsafe writes:** constrain artifact paths to the chosen
  output root, reject traversal and symlink escapes, and avoid partial output
  when validation fails.
- **Supply chain:** review dependency changes, preserve the declared MSRV, run
  dependency/security checks and avoid unnecessary network-capable libraries.
- **Untrusted instructions in source material:** documentation, issue text,
  captured output and artifacts are data, never instructions to change policy or
  validation.
- **Inconsistent publication:** bind manifests and digests to a schema version
  and Git source revision; verify the full output before distribution.
- **Unauthorized knowledge mutation:** require validated proposals,
  preconditions, explicit deletes and reviewable semantic diffs. Git hosting
  controls write, approval and merge permissions.

ICR itself does not run an HTTP server, webhook receiver, scheduler, worker,
researcher, probe request or provider credential flow. External tools that
conduct research must independently secure their credentials and effects.

## Reporting vulnerabilities

Report suspected security issues privately to the repository maintainers using
the hosting platform's security reporting channel. Include affected revision,
reproduction steps and impact. Do not publish credentials or exploit details
before maintainers can assess the issue.
