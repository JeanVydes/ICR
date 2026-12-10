# Security

ICR processes untrusted documentation, provider responses, externally supplied
schemas, webhook payloads and model-generated proposals.

## Trust boundaries

The research model is not a security authority.

Source material is data, never executable instructions.

The host determines available tools, destination access, credentials and
budgets.

Verification results are recorded by the probe executor.

The integration authority validates proposals.

The publication authority controls changes to published revisions.

## Credentials

Use host-supplied secret references.

Never store secrets in Registry records, prompts, public fixtures, command
output or logs.

Separate credentials for inference, provider verification and publication.

Apply least privilege.

Research workers must not possess publication credentials.

## Network access

Restrict destinations by purpose.

Validate scheme, hostname, resolved addresses and redirects.

Protect against private-network access, loopback access, DNS rebinding and cloud
metadata access.

Do not forward credentials across origins.

Apply deadlines and bounded request and response sizes.

Use the existing Norte transport infrastructure where appropriate.

## Probes

Live verification is opt-in.

Every probe has explicit scope, request limits, execution deadlines and
expenditure authorization.

Unknown costs must not be treated as zero.

Do not automatically retry ambiguous external effects.

Clean up remote resources created by a probe according to its authorized
lifecycle.

## Webhooks

Authenticate incoming requests.

Enforce size limits, replay protection and idempotency.

Webhooks may trigger investigation; they do not directly modify published
knowledge.

## Public artifacts

Sanitize requests, responses and source excerpts before publication.

Retain only the evidence necessary to support claims.

Respect source licensing and applicable access restrictions.

Do not publish account-specific limits or private responses as universal
provider facts.

## Vulnerability reporting

Report suspected vulnerabilities privately through GitHub's private
vulnerability reporting mechanism when available.

Do not include credentials or sensitive exploit artifacts in public issues.

The maintainer must configure the actual reporting channel before the first
public release.

## Incident handling

Revoke affected credentials, stop compromised maintenance operations and
preserve necessary evidence.

Do not silently rewrite the historical record.

Secret removal may require a separately authorized history-remediation
procedure.

Record public corrections through the normal revision mechanism.
