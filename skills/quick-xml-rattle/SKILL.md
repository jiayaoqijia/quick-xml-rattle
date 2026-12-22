---
name: quick-xml-rattle
description: Use for XML pull events in Rattle, namespace resolution, checking attributes, bounded writing and testing arbitrary byte splits.
license: GPL-3.0-only
---

# quick-xml-rattle

Read the repository's README.md, SECURITY.md and SOUNDNESS.md. This is an unaudited research preview.
Use controlled UTF-8 input. Require external time, depth, tag size, attribute count and output limits.

## Choose a reader

- Depend on `//quick_xml`. Use `Reader::from_slice` for raw borrowed events or `ChunkReader::new` for retained chunks.
- Use `NsReader::new(budget, depth, bindings)` for checked scopes. Pass the full unread window to `read_resolved`.
- Handle `BOUND`, `UNBOUND` and `UNKNOWN` explicitly. For an unknown prefix the value is the prefix itself.
- Resolve attributes on the current START or EMPTY before reading again. Prefer `resolve_attributes` for a whole list.
  END returns the closing scope's resolution. Never infer the old binding from the next event.

## Drive a stream

1. Consume only the returned byte count. Keep the entire unread suffix on NEED_MORE. Append more bytes before retrying.
2. The window must fit the remaining budget. A waiting call spends the entire window. A completed event spends
   its consumed length. Mark the last chunk, including a separate empty final chunk when needed.
3. Stop on failure. For the checked reader, call `diagnose` once with the same arguments to classify it.
   Internal DTD subsets and empty references are unsupported. No reader expands external entities.

## Write and verify

- Use `write_bounded` only for already escaped XML. Use `write_text` or `escape` for new values.
  Drain the writer regularly and account for total output across drains.
- Duplicate checks and ordinary nesting can take quadratic time. Avoid repeated single-key lookup over wide tags.
- Run the README quickstart on x86-64 Linux. Require a successful `bazel build //...` and explicit pass counts
  from both test programs. See `bench/namespaces` for timing measurements.
