# Security

This research port has no independent audit. Use controlled inputs only.

- Choose `NsReader` for checked namespace handling. Pass finite budgets for input, nesting and simultaneous bindings. Reject `UNKNOWN` before applying any namespace-sensitive policy. Resolve attributes on the current opening or empty tag, before another read.
- Cap individual tag size, number of attributes, total input, time, number of calls and total output. The byte budget accounts for completed events and incomplete windows. It does not account for failed reads, diagnostics, repeated attribute resolution or every internal operation. Diagnosis and attribute lookup rescan input. Duplicate checks can take quadratic time. Calling `resolve_attribute` separately for every key repeats that work. Prefer `resolve_attributes` to validate the list once per batch. Resolution scans ancestors. The stack copies open start tags.
- Keep all unconsumed bytes after NEED_MORE. Append new input before retrying. Repeated empty reads can cost no budget. Stop on failure. Retrying a failed read leaves state unchanged.
- Verify UTF-8, XML characters, name grammar, references, document structure, comments and application-specific rules separately. The checked reader rejects duplicate lexical keys. Two different prefixes might still produce the same expanded name. The raw APIs allow malformed attribute lists and can lose the distinction between unknown and unbound names.
- Reject unsupported declarations and references. An unquoted opening bracket in a DOCTYPE causes the unsupported internal subset to be refused as a whole. This library never retrieves DTDs or expands external entities.
- Reserve raw event writing for trusted XML payloads. Use `write_text` for new text, `escape(value, true, cap)` for an attribute value and independently checked names. A buffer cap limits logical output bytes. Allocator capacity, temporary storage and the total written across drains are separate.
- The compiler is a research preview. No formal resource or denial-of-service guarantee is claimed.

## Resource hazards and upstream advisories

RustSec describes quadratic duplicate-name checks in
[RUSTSEC-2026-0194](https://rustsec.org/advisories/RUSTSEC-2026-0194.html) and unbounded namespace storage in
[RUSTSEC-2026-0195](https://rustsec.org/advisories/RUSTSEC-2026-0195.html).
Both advisories list Rust quick-xml 0.41.0 and later as patched. This repository uses 0.43.0 only for comparison.

This independent implementation still has quadratic duplicate checks.
[The measurements](README.md#measure-namespace-work) illustrate the cost.
Pass a conservative simultaneous declaration limit to `NsReader`. The suggested constant is 128.
The raw readers have no such limit. Restrict tag bytes, attribute counts and nesting before parsing.
Set a CPU limit independently of any I/O timeout. The proofs give no general protection against resource exhaustion.

## Private reporting

[Report a suspected defect privately](https://github.com/jiayaoqijia/quick-xml-rattle/security/advisories/new).
Include the commit and a minimal synthetic example without credentials or private XML.
