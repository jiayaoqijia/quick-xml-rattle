<img src="docs/logo.svg" width="84" alt="XML brackets and event lines">

# quick-xml-rattle

A private, unaudited Rattle port of the quick-xml pull reader and raw event writer. It processes borrowed bytes and caller-buffered chunks, checks element nesting, exposes raw attributes and resolves namespace declarations on opening tags. The input profile assumes UTF-8 XML with well-formed names, attribute lists and namespace declarations. It does not validate complete XML documents.

The reader keeps open start tags so a caller can inspect in-scope declarations without constructing a document tree.

```mermaid
flowchart LR
    Input[Byte slice or retained chunk] --> Scan[Scan event boundaries]
    Scan --> Match[Match open element names]
    Match --> Event[Borrow payload]
    Event --> Attr[Inspect attributes and namespaces]
    Event --> Writer[Write raw XML]
```

## Build and compare

Use x86-64 Linux with Bazel, Cargo and [Rattle](https://github.com/anthropics/rattle) at `3237c1496bb7566637d2bacf51c67d8c984d4e56` in a sibling checkout. Change the local path in MODULE.bazel if necessary.

```bash
set -eu
bazel build //...
mkdir -p build
cargo run --quiet --locked --manifest-path tests/oracle/Cargo.toml >build/events.bin
bazel-bin/tests/vector_test/vector_test build/events.bin
bazel-bin/tests/chunk_test/chunk_test
```

## Read one event

Depend on `//quick_xml`. Event data borrows from the input. Keep text and attribute values escaped when forwarding them to the writer.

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

`Reader::read_event` returns `None` on an error and leaves the cursor and open tags unchanged. Stop on error. At EOF it returns the EOF event again.

The reader strips the full run of XML whitespace between `<!DOCTYPE` and the name. It rejects a missing name when the declaration body is empty or all whitespace. The writer emits one space before the payload. This normalization and trimming whitespace on end tags can change the spelling of the original bytes.

For streaming, call `ChunkReader::read_chunk(buffer, last)` and consume exactly the returned byte count. On NEED_MORE, keep all unconsumed bytes and append more input. Set last only when no further bytes will arrive. The final text run waits for a delimiter or the last input. The reader may defer errors until then. See [the split tests](tests/chunk_test/src/main.rs).

Call `name` on START or EMPTY to get the raw name and remaining attributes. Consume one key, value and suffix at a time with `attribute`. A failed parse is the end of the list only when `skip(suffix)` is empty. `resolve(raw, qualified, is_attribute)` returns a copied namespace URI at the current START or EMPTY, including declarations in that tag. The default binding applies to elements only. A missing or unbound prefix returns `None`.

## What is proved

The total Rattle libraries have contracts for these operations.

- [Scanning](xml_scan/specs/Lib.antt) follows a byte-state machine for XML whitespace, quote tracking and delimiter recognition.
- [Event framing](xml_event/specs/Lib.antt) specifies exact spans, bounds and positive consumption for nonempty input.
- [The pull reader](quick_xml/specs/Lib.antt) specifies each state transition, matching end tags, failure atomicity and the empty stack at EOF. The chunk reader specifies when to wait with no consumption.
- [Attributes](xml_attr/specs/Lib.antt) return the exact key, quoted payload and shorter suffix. [Namespaces](xml_ns/specs/Lib.antt) fold open declarations in lexical order with inner bindings taking precedence.
- [Writing](xml_writer/specs/Lib.antt) appends the specified delimiters and raw bytes or leaves the output unchanged for unknown kinds.

The contracts define a byte-level profile. Conformance to the XML recommendation, comparison with upstream and equality across all possible chunk partitions have no general proof.

## What is tested

The [Rust oracle](tests/oracle/src/main.rs) pins quick-xml 0.43.0. It compares 2,898 documents and fragments including 21,095 events, 14,413 raw attributes, resolved element and attribute namespaces, and complete writer output. It also checks five missing-name errors for DOCTYPE. Additional tests cover two-way splits, small chunks, malformed input and stable failure.

## Limits

This checkpoint excludes DTD internal subsets, entity expansion, encoding conversion, BOM handling, normalized content APIs, pretty printing, Serde and async I/O. It accepts fragments and some malformed XML, including duplicate attributes and invalid names. Namespace lookup assumes valid declarations and conflates unknown and unbound names. The writer adds no escaping to raw input. Review [SECURITY.md](SECURITY.md) before use.

GPL-3.0-only. Rattle is a research preview. No production or independent audit claims.
