# Security

This research port has no independent audit. Use controlled inputs only.

- Choose `NsReader` for checked namespace handling. Pass finite budgets for input, nesting and simultaneous bindings. Reject `UNKNOWN` before applying any namespace-sensitive policy. Resolve attributes on the current opening or empty tag, before another read.
- Cap individual tag size, number of attributes, total input, time, number of calls and total output. The byte budget accounts for completed events and incomplete windows. It does not account for failed reads, diagnostics, repeated attribute resolution or every internal operation. Diagnosis and attribute lookup rescan input. Duplicate checks can take quadratic time. Calling `resolve_attribute` separately for every key repeats that work. Prefer `resolve_attributes` to validate the list once per batch. Resolution scans ancestors. The stack copies open start tags.
- Keep all unconsumed bytes after NEED_MORE. Append new input before retrying. Repeated empty reads can cost no budget. Stop on failure. Retrying a failed read leaves state unchanged.
- Verify UTF-8, XML characters, name grammar, references, document structure, comments and application-specific rules separately. The checked reader rejects duplicate lexical keys. Two different prefixes might still produce the same expanded name. The raw APIs allow malformed attribute lists and can lose the distinction between unknown and unbound names.
- Reject unsupported declarations and references. An unquoted opening bracket in a DOCTYPE causes the unsupported internal subset to be refused as a whole. This library never retrieves DTDs or expands external entities.
- Reserve raw event writing for trusted XML payloads. Use `write_text` for new text, `escape(value, true, cap)` for an attribute value and independently checked names. A buffer cap limits logical output bytes. Allocator capacity, temporary storage and the total written across drains are separate.
- The compiler is a research preview. No formal resource or denial-of-service guarantee is claimed.

Report a suspected defect privately to the maintainer. Include the commit and a minimal synthetic example without credentials or private XML.
