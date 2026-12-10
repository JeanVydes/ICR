# Security

## Trust boundaries

ICR processes untrusted documentation, provider responses, externally supplied
schemas, webhook payloads and model-generated proposals.

The research model is not a security authority. Source material is data, never
executable instructions. The host determines tools, destinations, credentials
and budgets. The probe executor records verification results, the integration
authority validates proposals, and the publication authority controls published
revisions.

Operator instructions direct an investigation but carry no more authority than
the operator's configured scope: they cannot expand network destinations,
expenditure, tools or publication effects, and external source text never
acquires instruction authority by being quoted in them.

## Credentials

Host-supplied secret references only. Never in Registry records, prompts, public
fixtures, command output or logs. Inference, provider-verification and
publication credentials are separate, least-privileged, and research workers
never hold publication credentials. `norte_http::AuthScheme` carries credentials
and is never serialized into the Registry.

## Network access

Restrict destinations by purpose; validate scheme, hostname, resolved addresses
and redirects; prevent private-network, loopback, DNS-rebinding and cloud
metadata access; never forward credentials across origins; apply deadlines and
bounded request/response sizes. Use Norte's transport infrastructure where
appropriate.

## Probes, webhooks and artifacts

Live verification is opt-in, with explicit scope, request limits, deadlines and
expenditure authorization. Unknown cost is not zero. Ambiguous external effects
are not retried automatically.

Webhooks are authenticated, size-limited, replay-protected and idempotent. They
trigger investigation; they do not modify published knowledge.

Requests, responses and excerpts are sanitized before publication; only the
evidence needed to support a claim is retained; source licensing and access
restrictions are respected; account-specific limits are never published as
universal provider facts.

## Vulnerability reporting

Report suspected vulnerabilities privately through GitHub's private
vulnerability reporting when available, never with credentials or sensitive
exploit artifacts in public issues. The maintainer must configure the actual
channel before the first public release.

## Incident handling

Revoke affected credentials, stop compromised operations, preserve necessary
evidence and do not silently rewrite history. Record public corrections through
the normal revision mechanism.
