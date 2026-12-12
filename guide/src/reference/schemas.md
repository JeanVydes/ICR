# Public schemas

The `schema/` directory contains JSON Schemas for public registry and
contribution records. They provide a language-independent structural contract;
the Rust domain validator also checks semantic rules, references, uniqueness,
preconditions and whole-registry validity.

Generate schemas using `icr schema <directory>`. CI should fail if regenerated
schemas differ from committed output. Modify the normative domain type first,
then regenerate, inspect compatibility, validate all examples and update this
guide. Do not hand-edit generated files to bypass domain constraints.
