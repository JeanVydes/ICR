# Norte shared types

ICR pins the consolidated Norte SDK at
`82a46c5924a22775f60670bf6f00424201284757`.

```toml
norte = { git = "https://github.com/JeanVydes/Norte", rev = "82a46c5924a22775f60670bf6f00424201284757", default-features = false, features = ["schema"] }
norte-types = { git = "https://github.com/JeanVydes/Norte", rev = "82a46c5924a22775f60670bf6f00424201284757", default-features = false, features = ["schema"] }
```

ICR uses the facade `norte` for the core shared vocabulary, including
`ProviderId`, `ModelId`, `ModelRef`, `WireFamily`, `Digest`, inference
operations, execution modes, transports, modalities and `AuthRequirement`.
Schemas use Norte's canonical Serde representations and schema feature.

Some wire description types remain public in `norte-types` but are not exposed
by the facade without enabling Norte's HTTP feature. ICR uses `norte-types`
for `Endpoint`, `Quirk`, `Quirks` and the wire behavior descriptors. Enabling
HTTP solely to import these types would add transport dependencies to the core.
Both dependencies resolve to the same Norte revision; ICR defines no aliases or
compatibility wrappers for them.

The schema generator derives schemas from the types that cross the JSON
boundary. Serialization remains Serde, typed validation remains in domain
constructors, and schemas are regenerated from the pinned upstream types.
