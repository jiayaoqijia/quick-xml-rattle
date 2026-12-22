---
name: quick-xml-rattle
description: Use when processing raw XML events in Rattle with quick-xml-rattle, matching tag names, handling namespace scopes or testing arbitrary byte splits.
license: GPL-3.0-only
---

# quick-xml-rattle

Read README.md, SECURITY.md and SOUNDNESS.md in the local checkout before integrating. This private port is a byte-level profile with an unaudited compiler.

Use an x86-64 Linux checkout of Rattle at 3237c1496. Point the consumer's module at the same Rattle location as the port. Add a local dependency on quick_xml_rattle and depend on `@quick_xml_rattle//quick_xml`.

- Use `Reader::from_slice` for borrowed input. Stop at EOF or on None. Only complete START tags add stack entries. EMPTY leaves the parent scope intact.
- Use `ChunkReader::read_chunk` for a caller-buffered stream. Keep the unread tail and append more bytes on NEED_MORE. Never retry with the same buffer. Set the final flag exactly at input exhaustion.
- Use `name`, then consume `attribute` until the remaining suffix is whitespace. Resolve elements with the attribute flag false and attributes with it true, passing the current raw opening tag before the next read.
- Writer accepts raw payloads. Validate names and escape untrusted values separately. Avoid untrusted DTDs. Apply resource limits externally.
- Run both the pinned Rust comparison and the chunk tests after changes. Only a successful `bazel build` checks the contracts.
