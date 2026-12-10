# Domain model

The Registry's entities, their identities and their ownership.

## Identities

Norte owns the inference vocabulary's identities. Reuse them:

| Norte type   | Meaning                              | Registry usage                         |
| ------------ | ------------------------------------ | -------------------------------------- |
| `ProviderId` | Validated provider name              | Provider identity                      |
| `ModelId`    | Identifier accepted by the provider  | Offering binding, per surface          |
| `ModelRef`   | SDK model reference                  | Execution integration only             |
| `WireFamily` | Validated wire family name           | Surface and wire description           |
| `Digest`     | SHA-256 content digest               | Evidence artifact identity             |
| `Endpoint`   | Finite protocol route vocabulary     | Route keys, API source locations       |

Norte's `ModelId` is not a global model identity, `WireFamily` is not a URL, and
`Endpoint` is not a particular provider deployment. The Registry therefore adds
its own identities in `crates/icr/src/identity.rs`:

| Registry type      | Identifies                                  |
| ------------------ | ------------------------------------------- |
| `ModelKey`         | Global model identity                       |
| `OfferingId`       | A provider offering                         |
| `SurfaceId`        | A concrete provider API surface             |
| `ContractId`       | A descriptive contract                      |
| `SourceId`         | An evidence source                          |
| `SourceRevisionId` | One captured revision of a source           |
| `ObservationId`    | One recorded observation                    |
| `ProbeId`          | A verification procedure                    |
| `SchemaId`         | A registered schema                         |
| `RevisionId`       | A Git object identifier (40 or 64 hex)       |

`RevisionId` is not `Digest`: a Git object identifies a repository state, a
digest identifies content bytes. Neither is derived from a timestamp.

All Registry identifiers share one grammar, validated by construction,
deserialization and JSON Schema: lowercase ASCII segments separated by `/`, each
starting with a letter or digit, at most 192 bytes. A validated identifier is not
a filesystem path; mapping it to one requires a separate validated mapping.

## Entities

- **Provider** (`records/provider.rs`): a service identity, keyed by
  `ProviderId`. It is not a catalog owner containing copies of its models.
- **ModelRecord** (`records/model.rs`): the global model identity, keyed by
  `ModelKey`. It is distinct from Norte's executable `Model` trait.
- **Offering** (`records/offering.rs`): a model offered by a provider. Its
  `model` reference is knowledge, because the global identity may be unconfirmed.
  Its `OfferingBinding`s name the provider `ModelId` *per surface*, since one
  identifier is not necessarily used by every endpoint.
- **ApiSurface** (`records/surface.rs`): a concrete provider API surface, with
  its `WireFamily`, base URL and route knowledge. `SurfaceId` is not a duplicate
  of `Endpoint`.
- **Lifecycle** (`knowledge/lifecycle.rs`): commercial or publication state,
  wrapped in `Knowledge` because it can be unknown or disputed.

There is no developer identity yet: introduce one only when actual data needs
it, and never invent a `ProviderId` for a developer that operates no inference
service.
