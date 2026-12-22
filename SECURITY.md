# Security

This research port has no independent audit. Use controlled inputs only.

- Enforce byte, nesting, event length, time and output limits outside the parser. The open stack copies tag payloads. The namespace resolver scans ancestors. Resubmitting an incomplete event after every byte can lead to quadratic work.
- Check UTF-8, XML characters and application-specific rules separately. Reject declarations and references you do not support. This library never retrieves DTDs or expands external entities.
- A successful parse alone does not establish valid XML. It can accept malformed names, duplicate attributes, undeclared prefixes, invalid comments or multiple roots. Reject unknown prefixes explicitly before applying namespace-sensitive policy.
- The writer assumes raw, correctly escaped events. Never pass untrusted strings directly to the writer. Use a separately reviewed XML escaping or validation layer.
- On NEED_MORE preserve the complete unread suffix. On failure stop. Repeating the same failed call cannot make progress.

Report a suspected defect privately to the maintainer. Include the commit and a minimal synthetic example without credentials or private XML.
