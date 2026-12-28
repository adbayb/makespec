---
id: ADR-0006
title: Keep hexagonal boundaries within one binary
date: 2026-11-09
status: accepted
---

# ADR-0006: Keep hexagonal boundaries within one binary

## Context

Document rules and lifecycle policies need tests that do not depend on terminal input or a particular filesystem implementation. CLI parsing and safe file publication have different reasons to change.

## Decision

Keep lightweight hexagonal boundaries within the single Cargo binary:

- src/hexagon/ owns document rules, use cases, and driver/driven ports.
- src/adapters/ implements filesystem access, embedded assets, and CLI parsing.
- src/hosts/cli.rs composes the driven adapter, use cases, and CLI adapter.

Pass the operation date into use cases. Keep direct filesystem and terminal access in adapters. Add no public library, provider interface, generic repository framework, or speculative abstraction.

## Consequences

Document rules can run in tests without filesystem or terminal setup. Storage tests can exercise the same use cases with temporary directories.

The storage port adds an internal boundary that contributors must preserve. Keep it limited to current workflows rather than expanding it for hypothetical adapters.

## References

- [Contributor instructions](../../AGENTS.md) define repository coding and check requirements.
- [Contribution conventions](../../CONTRIBUTING.md) require the existing hexagonal boundaries.
- [Core workflows and storage port](../../src/hexagon/use_cases/mod.rs) define the dependency boundary.