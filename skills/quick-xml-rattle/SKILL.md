---
name: quick-xml-rattle
description: Use for pulling and writing XML events in Rattle, handling namespace scopes, checking attributes and testing arbitrary byte splits.
license: GPL-3.0-only
---

# quick-xml-rattle

Read README.md, SECURITY.md and SOUNDNESS.md before integrating. This private byte-level port is unaudited.

- Depend on `//quick_xml`. Use `Reader::from_slice` for raw borrowed events or `ChunkReader::new` with caller-managed buffering.
- Use `NsReader::new(budget, depth, bindings)` for checked scopes. Pass the complete unread window to `read_resolved`. Resolve attributes on the current START or EMPTY. Prefer `resolve_attributes` for the whole list. Reject unsupported DTD subsets. Handle `UNKNOWN` explicitly. END has already resolved in its closing scope.
- Consume exactly the returned byte count. Keep the full unread suffix on NEED_MORE. Append input, mark the final window, and stop on failure. Call `diagnose` once on the same arguments to classify an error.
- Use `write_bounded` for trusted raw events. Use `write_text` or `escape` for new values. Drain the writer regularly. Limit total input, tag sizes, work and output separately.
- Run the README's pinned oracle and chunk tests on Linux. Only a successful `bazel build` checks the contracts.
