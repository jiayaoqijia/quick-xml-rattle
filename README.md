<img src="docs/logo.svg" width="96" alt="XML events and a check">

# quick-xml-rattle

[Build and compare](#build-and-compare) · [API](#read-one-event) · [Proof boundary](SOUNDNESS.md) ·
[Performance](#measure-namespace-work) · [Security](SECURITY.md) · [GPL-3.0-only](LICENSE)

Pull XML events from a UTF-8 byte stream, resolve names in the current scope and write raw or escaped output.
This Rattle port covers a subset of [quick-xml 0.43.0](https://docs.rs/quick-xml/0.43.0/quick_xml/).
It uses borrowed byte slices, numbered event kinds and caller-managed buffers.

> **Research preview.** The library and its compiler are unaudited. Use controlled input only.
> This is unsuitable for production. The reader accepts XML fragments and some malformed XML.
> Deep nesting and wide attribute lists can take quadratic time. Set external size and time limits.

| Evidence | Scope |
|---|---|
| Proved | Byte scanning, event spans, matching end tags, scope transitions, budget accounting, escaping and writer limits |
| Tested | Upstream traces, byte positions, chunk splits, diagnostics, namespace lookup and writer output |
| Measured | Ordinary nested elements and two ways to resolve a tag's attributes |
| Outside scope | Full XML validation, DTD subsets, entity expansion, encoding conversion, Serde and async I/O |

## Design

The reader keeps open start tags. Callers can inspect an event, emit its bytes and discard the input
prefix without constructing a document tree.

```mermaid
flowchart LR
    Input[Byte slice or retained chunk] --> Scan[Scan event boundaries]
    Scan --> Scope[Check attributes and resolve namespaces in NsReader]
    Scope --> Match[Match open element names]
    Match --> Event[Borrow payload]
    Event --> Attr[Inspect attributes and namespaces]
    Event --> Writer[Append raw events or escape new text]
```

## Build and compare

Run from this repository root on x86-64 Linux with Bazel 9.3.1 and Cargo.
Use a sibling [Rattle checkout](https://github.com/anthropics/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56)
at `3237c1496bb7566637d2bacf51c67d8c984d4e56`. Adjust the local path in [MODULE.bazel](MODULE.bazel) if needed.

```bash
bazel build //...
mkdir -p build
cargo run --quiet --locked --manifest-path tests/oracle/Cargo.toml >build/events.bin
bazel-bin/tests/vector_test/vector_test build/events.bin
bazel-bin/tests/chunk_test/chunk_test
bazel-bin/bench/namespaces/namespaces
```

A successful build checks the contracts. The two comparisons print `2988 passed` and `648 passed`.
The last command reports timings. The [oracle lockfile](tests/oracle/Cargo.lock) pins upstream sources.

## Read one event

Depend on `//quick_xml`. Event data borrows from the input. Keep text and attribute values escaped when forwarding
them to the writer.

```rust
use quick_xml::{Reader, Writer, EMPTY, EOF, attribute, name};

let mut reader = Reader::from_slice(b"<a xmlns:q='urn:q'><q:item n='2'/></a>");
let mut writer = Writer::new();
loop {
    let (kind, raw) = reader.read_event().unwrap();
    if kind == EOF { break; }
    if kind == EMPTY {
        let (key, attrs) = name(raw);
        assert_eq!(reader.resolve(raw, key, false).unwrap(), b"urn:q");
        let (k, v, _) = attribute(attrs).unwrap();
        assert_eq!((k, v), (&b"n"[..], &b"2"[..]));
    }
    assert!(writer.write_event(kind, raw));
}
```

| Kind | Payload |
|---|---|
| 0 EOF | Empty, with no open elements |
| 1 START, 3 EMPTY | Name and attributes, excluding tag delimiters |
| 2 END | Name without trailing XML whitespace |
| 4 TEXT | Character data up to the next markup or reference |
| 5 CDATA, 6 COMMENT | Content without delimiters |
| 7 DECL, 8 PI | Content between the processing instruction delimiters |
| 9 GENERAL_REF | Spelling between the ampersand and semicolon |
| 10 DOC_TYPE | Nonempty simple declaration body after `<!DOCTYPE` and XML whitespace |
| 11 NEED_MORE | Chunk reader only, zero bytes consumed |

`Reader::read_event` returns `None` on an error and leaves the cursor and open tags unchanged. Stop on error. At
EOF it returns the EOF event again.

The declaration lexer follows the upstream classification of `<?xml?>` as DECL, even though that spelling has no
version. `<?xml-stylesheet?>` remains a PI. The port requires a nonempty reference name and refuses `&;`. Upstream
returns an empty GeneralRef for those two bytes.

An unquoted `[` in a DOCTYPE marks an unsupported internal subset. The reader refuses the whole declaration before
emitting any of its payload. Quoted brackets in a simple SYSTEM identifier are allowed. No DTD content is fetched
or expanded.

The reader strips the full run of XML whitespace between `<!DOCTYPE` and the name. It rejects a missing name when
the declaration body is empty or all whitespace. The writer emits one space before the payload. This normalization
and trimming whitespace on end tags can change the spelling of the original bytes.

For streaming, call `ChunkReader::read_chunk(buffer, last)` and consume exactly the returned byte count. On
NEED_MORE, keep all unconsumed bytes and append more input. Set last only when no further bytes will arrive. The
final text run waits for a delimiter or the last input. The reader may defer errors until then. See
[the split tests](tests/chunk_test/src/main.rs).

Call `name` on START or EMPTY to get the raw name and remaining attributes. Consume one key, value and suffix at a
time with `attribute`. A failed parse is the end of the list only when `skip(suffix)` is empty.
`resolve(raw, qualified, is_attribute)` returns a copied namespace URI at the current START or EMPTY, including declarations in
that tag. The default binding applies to elements only. These raw APIs return `None` for both an unknown prefix
and an unbound name.

## Read with namespace checks

Use `NsReader` when namespace scope matters. Pass a byte budget, maximum nesting depth and maximum simultaneous
namespace declarations to the constructor. A whole slice is a single final chunk. Use the same instance across
chunks.

```rust
use quick_xml::{NsReader, BOUND, END, EOF, DEFAULT_MAX_NAMESPACE_BINDINGS};

let mut ns = NsReader::new(4096, 32, DEFAULT_MAX_NAMESPACE_BINDINGS);
let mut buf = &b"<p:r xmlns:p='u'><p:r xmlns:p='v'></p:r></p:r>"[..];
let mut closed = Vec::new();
loop {
    let (kind, _raw, used, binding, value) = ns.read_resolved(buf, true).unwrap();
    if kind == EOF { break; }
    if kind == END {
        assert_eq!(binding, BOUND);
        closed.push(value);
    }
    buf = &buf[used..];
}
assert_eq!(closed, vec![b"v".to_vec(), b"u".to_vec()]);
```

The `binding` and `value` fields have three meanings.

| Status | Value |
|---|---|
| `BOUND` | The raw URI of the nearest binding |
| `UNBOUND` | Empty bytes for a name without a namespace or a non-element event |
| `UNKNOWN` | The explicit prefix with no active binding |

START resolves its name using both outer and local declarations. EMPTY uses local declarations without changing
later scope. END resolves its name before popping the opening tag. Call `resolve_attribute(raw, key)` on the
current START or EMPTY before the next read. Use `resolve_attributes(raw)` to get all attribute resolutions in
source order with one validation pass. Default declarations apply only to elements. An empty binding hides an
outer binding. The built-in `xml` and `xmlns` prefixes have fixed URIs.

The checked reader scans the entire attribute list and rejects malformed separators or quoting, raw less-than in
values, duplicate lexical keys, malformed colon placement, invalid ASCII name syntax and invalid reserved
bindings. Non-ASCII name bytes are assumed to belong to valid XML name characters. This is stricter than calling
upstream `NsReader::read_event` alone. Upstream leaves some errors to its attribute iterator. XML character
validity, full name grammar, entity syntax and uniqueness by expanded name remain caller responsibilities.

Use the same retained-buffer convention as `ChunkReader`. The input window must fit the remaining byte budget. A
complete event costs its consumed length. NEED_MORE costs the full window inspected, including previously
submitted bytes. An empty window has zero cost. Enforce a separate call or time limit. Empty elements also require
a free depth slot. The depth ceiling is 65,535 and `DEFAULT_MAX_NAMESPACE_BINDINGS` is 128.

`None` leaves this reader unchanged. For a reason call `diagnose` once on the same input and final flag. It
returns `BUDGET_EXCEEDED`, `MALFORMED_EVENT`, `TOO_DEEP`, `INVALID_TAG`, `TOO_MANY_BINDINGS` or `UNBALANCED`. It
returns `NO_ERROR` for any successful read including NEED_MORE. Stop on failure. Diagnosis repeats parsing work.

## Write bounded output

- `write_bounded(kind, raw, cap)` accepts raw event payloads and limits the total buffered length to `cap`.
  Over-limit appends leave the writer unchanged.
- `write_text(bytes, cap)` escapes text before appending. For an attribute value use `escape(bytes, true, cap)`
  and add the quoted delimiters yourself. Text escapes both quote marks, ampersand, angle brackets and carriage
  return. Attribute mode also protects tab and line feed. The input must contain valid XML characters.
- `drain()` returns the accumulated bytes and empties the writer. Enforce an overall output limit separately
  across drains.

## Formal verification

```mermaid
flowchart LR
    Bytes[Byte-level AnTT definitions] --> Contract[Function contracts]
    Program[Total Rattle implementation] --> Goals[Generated proof goals]
    Contract --> Goals
    Invariants[Loop invariants and lemmas] --> Check[Rattle and AnTT checkers]
    Goals --> Check
    Check --> Build[Successful Bazel build]
```

### What is proved

The total Rattle libraries have contracts for these operations.

- [Scanning](xml_scan/specs/Lib.antt) follows a byte-state machine for XML whitespace, quote tracking and
  delimiter recognition. Once it finds a terminator, an arbitrary suffix leaves that offset unchanged.
- [Event framing](xml_event/specs/Lib.antt) specifies exact spans, bounds and positive consumption for nonempty
  input.
- [The pull reader](quick_xml/specs/Lib.antt) specifies each state transition, matching end tags, failure
  atomicity and the empty stack at EOF. The raw final chunk agrees with the slice transition, including errors.
  Completed events from either streaming API agree with the slice transition on the same window. The namespace
  reader accounts for the byte budget and depth and proves that diagnostics agree with success or failure.
- [Attributes](xml_attr/specs/Lib.antt) return the exact key, quoted payload and shorter suffix.
  [Namespaces](xml_ns/specs/Lib.antt) fold open declarations in lexical order with inner bindings taking
  precedence. [Checked scope handling](xml_scope/specs/Lib.antt) specifies attribute validation, reserved
  bindings, declaration charges and three-way namespace resolution.
- [Writing](xml_writer/specs/Lib.antt) specifies exact raw and escaped bytes, atomic capped appends and the drain
  result.

The contracts define a byte-level profile. Conformance to the XML recommendation, comparison with upstream and
equality across all possible chunk partitions have no general proof.

### What the proofs rest on

The [proof boundary](SOUNDNESS.md) describes the compiler, standard library, target assumptions and the
difference between per-call guarantees and end-to-end comparisons. Rust provides the test harness and
upstream reference. The Rattle implementation does not call the reference crate.

### What it took

Across seven Rattle libraries, excluding blank and comment-only lines, the implementation has 636 lines of code,
172 lines of contracts and ghost declarations, 456 lines of specifications and 103 lines of proof and invariant
files.
These counts exclude the test drivers, documentation and build files.

One incremental build of all 20 targets took 55.7 seconds with a warm cache and six Bazel workers on x86-64 Linux.
The optimized vector replay took 1.73 seconds on that guest, excluding oracle generation. These are single
observations.
A clean build can take considerably longer.

## What is tested

The [Rust oracle](tests/oracle/src/main.rs) pins quick-xml 0.43.0. It compares 2,912 documents and fragments
including 21,152 events, 14,555 raw attributes, resolved namespaces and complete writer output. Each consumed
length is compared with the change in upstream `buffer_position()`. Other cases cover 19 namespace, attribute and
DOCTYPE errors, 49 text and attribute escaping pairs, the upstream depth boundary, and seven explicit profile
exclusions. Three complete DTD subsets and the empty reference are accepted lexically upstream. Three truncated
subsets fail upstream. This port refuses all seven. The replay runs four schedules per document (11,648 schedules)
and checks every two-way split for inputs up to 256 bytes (281,995 splits). The 648
[regression cases](tests/chunk_test/src/main.rs) cover failures, quotas, incomplete windows and draining.

### Planted changes

Twelve one-at-a-time changes to implementation values left open return goals against unchanged specifications.
They changed how the implementation handles default and built-in namespaces, reserved bindings, attribute
delimiters, scope quotas, input charges, attribute lookup, carriage returns, CDATA framing, the internal subset
marker, the bare XML declaration and ASCII name initials. The unchanged source built and passed both test suites.
These checks cover those particular mistakes. They cannot establish that a specification is complete.

## Measure namespace work

The [benchmark](bench/namespaces/src/main.rs) reports medians of five runs in microseconds.
These measurements used an optimized Linux x86-64 build. They compare operations within this port.
There is no performance comparison with upstream Rust.

| Plain nesting depth | Events including EOF | Read time (µs) |
|---:|---:|---:|
| 64 | 129 | 45 |
| 128 | 257 | 152 |
| 256 | 513 | 572 |
| 512 | 1,025 | 2,193 |
| 1,024 | 2,049 | 8,618 |

Each level is a plain `<r>` followed eventually by its matching end tag. The reader searches ancestor tags for
the default namespace even when there are no declarations. Doubling depth roughly quadrupled runtime in the larger
cases.

| Attributes on one empty tag | Per-key calls for all keys (µs) | One batch (µs) |
|---:|---:|---:|
| 8 | 11 | 1 |
| 16 | 73 | 6 |
| 32 | 566 | 20 |
| 64 | 4,295 | 76 |
| 128 | 34,249 | 276 |

Each key is unprefixed with a one-byte value. Both columns exclude initial event parsing.
Single-key lookup revalidates every attribute each time. This can take cubic time across a tag.
Batch resolution validates once per batch but still performs quadratic duplicate checks.
The byte budget does not bound CPU time, peak allocation or repeated diagnostics.

## Limits

This checkpoint excludes DTD internal subsets, entity expansion, encoding conversion, BOM handling, normalized
content APIs, pretty printing, Serde and async I/O. It accepts fragments and some malformed XML. The raw APIs
allow duplicate attributes and collapse unknown and unbound names. The checked reader still permits some invalid
names and comments. Raw event writing preserves payload bytes without escaping. Review [SECURITY.md](SECURITY.md)
before use.

## Skill and layout

The [integration skill](skills/quick-xml-rattle/SKILL.md) covers reader selection, buffering, errors, output
limits and checks. The [plugin manifest](.claude-plugin/plugin.json) packages it for local use.

| Directory | Purpose |
|---|---|
| `quick_xml` | Reader, ChunkReader and NsReader, with public exports |
| `xml_scan`, `xml_event` | Delimiter scanning and event spans |
| `xml_attr`, `xml_ns`, `xml_scope` | Attributes, name resolution and checked declarations |
| `xml_writer` | Raw writing, escaping and draining |
| `tests`, `bench` | Pinned oracle, replay, regressions and namespace timings |

## Common questions

**Does a successful read prove that the document is well formed?** No. The byte profile deliberately allows
fragments.
Check characters, complete XML grammar and application policy separately.

**Will output reproduce every input byte?** No. The reader trims trailing whitespace on closing tags and
the writer normalizes the separator after DOCTYPE. Raw payloads retain their existing escapes.

**Can I process a file larger than the input window?** Yes, if each unfinished event fits in memory.
Retain its full unread suffix across calls and account for repeated inspection in the byte budget.

## Security, contributions and license

Read the [security guidance](SECURITY.md) before using the parser and report suspected problems privately.
See [contributing](CONTRIBUTING.md) for reproducible tests and proof review.
This port is [GPL-3.0-only](LICENSE). The [third-party notices](THIRD_PARTY.md) credit Johann Tuffe and
the upstream quick-xml project for the Rust comparison dependency.
