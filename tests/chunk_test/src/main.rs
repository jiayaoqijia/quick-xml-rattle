// SPDX-License-Identifier: GPL-3.0-only
//! Exhaust every two-way split, including inside a UTF-8 codepoint, and
//! repeat with progressively longer caller buffers. No file or network I/O.
use quick_xml::{
    attribute, name, qname, ChunkReader, Reader, Writer, EMPTY, EOF, NEED_MORE, START,
};

fn segmented(input: &[u8], expected: &[u8], first: usize, step: usize) {
    let mut baseline = Reader::from_slice(input);
    let mut stream = ChunkReader::new();
    let mut writer = Writer::new();
    let mut start = 0;
    let mut end = first;
    for _ in 0..(2 * input.len() + 2) {
        let before = stream.depth();
        let (tag, payload, n) = stream
            .read_chunk(&input[start..end], end == input.len())
            .unwrap();
        if tag == NEED_MORE {
            assert_eq!(stream.depth(), before);
            assert_eq!(n, 0);
            assert!(payload.is_empty() && end < input.len());
            end = (end + step).min(input.len());
            continue;
        }
        assert_eq!((tag, payload), baseline.read_event().unwrap());
        assert_eq!(stream.depth(), baseline.depth());
        if tag == START || tag == EMPTY {
            let key = name(payload).0;
            assert_eq!(
                stream.resolve(payload, key, false),
                baseline.resolve(payload, key, false)
            );
        }
        assert!(writer.write_event(tag, payload));
        start += n;
        assert_eq!(&input[start..], baseline.remaining());
        if tag == EOF {
            assert_eq!(start, input.len());
            assert_eq!(writer.as_slice(), expected);
            return;
        }
        assert!(n > 0);
    }
    panic!("stalled reader");
}

fn main() {
    let mut cases = checked();
    for text in [
        "",
        "π",
        "<x/>",
        "<x a='a>b' b=\"it's\">x&amp;&lt;😀</x>",
        "<?xml version='1.0'?><!DOCTYPE p><p><?proc hi?><!--a > b--><![CDATA[x]]]]></p>",
        "<a xmlns='urn:a' xmlns:p='urn:p'><p:r><c xmlns=''/></p:r></a>",
        "<a><a><a></a></a></a>",
        "<r>α&amp;β&#123;&#x41;z</r>",
    ] {
        let input = text.as_bytes();
        for boundary in 0..=input.len() {
            segmented(input, input, boundary, input.len() + 1);
            cases += 1;
        }
        for size in 1..=9 {
            segmented(input, input, 0, size);
            cases += 1;
        }
    }
    // Whitespace after DOCTYPE is normalized by both readers. The writer
    // rebuilds the declaration with a single space before its payload.
    for (text, expected) in [
        ("<!DOCTYPE\ta><a/>", "<!DOCTYPE a><a/>"),
        ("<!DOCTYPE  a><a/>", "<!DOCTYPE a><a/>"),
        ("<!DOCTYPE\na><a/>", "<!DOCTYPE a><a/>"),
        ("<!DOCTYPE\ra><a/>", "<!DOCTYPE a><a/>"),
        ("<!DOCTYPE\r\n \t  a  ><a/>", "<!DOCTYPE a  ><a/>"),
        ("<!DOCTYPE \t书><书/>", "<!DOCTYPE 书><书/>"),
    ] {
        let input = text.as_bytes();
        for boundary in 0..=input.len() {
            segmented(input, expected.as_bytes(), boundary, input.len() + 1);
            cases += 1;
        }
        segmented(input, expected.as_bytes(), 0, 1);
        cases += 1;
    }
    for text in [
        "<!DOCTYPE>",
        "<!DOCTYPE >",
        "<!DOCTYPE   >",
        "<!DOCTYPE\t>",
        "<!DOCTYPE\n \r\t>",
    ] {
        let input = text.as_bytes();
        for boundary in 0..=input.len() {
            let mut stream = ChunkReader::new();
            assert_eq!(
                stream.read_chunk(&input[..boundary], false),
                Some((NEED_MORE, &b""[..], 0))
            );
            assert_eq!(stream.read_chunk(input, true), None);
            assert_eq!(stream.depth(), 0);
            cases += 1;
        }
    }
    for text in [
        "<",
        "<a",
        "<a></b>",
        "</x>",
        "<a><b/></c>",
        "<x a='unterminated>",
        "<x>&broken</x>",
        "<x><!--no end",
        "<?no end",
        "<![CDATA[",
        "<a>",
        "<a></a x>",
    ] {
        let mut reader = Reader::from_slice(text.as_bytes());
        loop {
            let before = reader.remaining();
            let depth = reader.depth();
            if let Some((tag, _)) = reader.read_event() {
                assert_ne!(tag, EOF);
            } else {
                assert_eq!(reader.remaining(), before);
                assert_eq!(reader.depth(), depth);
                assert_eq!(reader.read_event(), None);
                break;
            }
        }
        cases += 1;
    }
    for bad in ["a='1'", " =''", " k", " k='", " k=x", " k= "] {
        assert!(attribute(bad.as_bytes()).is_none());
        cases += 1;
    }
    assert_eq!(qname(b"p:item"), (&b"p"[..], &b"item"[..]));
    let mut out = Writer::new();
    assert!(out.write_event(EMPTY, b"t"));
    assert!(!out.write_event(255, b"bad"));
    assert_eq!(out.as_slice(), b"<t/>");
    println!("chunk_test: {} passed, 0 failed", cases + 2);
}

fn checked() -> usize {
    use quick_xml::{validate, NsReader, BOUND, UNBOUND, UNKNOWN};
    let mut cases = 0;
    // An unmatched quote leaves the framing layer waiting for the next
    // chunk, even though the attribute checker rejects this tag directly.
    let mut unfinished = NsReader::new(256, 4, 2);
    let broken = b"<x a'bad='v'/>";
    assert_eq!(unfinished.read_resolved(broken, false).unwrap().0, NEED_MORE);
    assert_eq!(unfinished.read_resolved(broken, true), None);
    assert_eq!(validate(b"x a'bad='v'", 2), None);
    cases += 1;
    let mut narrow = NsReader::new(16, 1, 0);
    for (input, last, code) in [
        ("<a/>", true, quick_xml::NO_ERROR),
        ("<a", false, quick_xml::NO_ERROR),
        ("<a", true, quick_xml::MALFORMED_EVENT),
        ("<a k=1/>", false, quick_xml::INVALID_TAG),
        ("<a xmlns='u'/>", true, quick_xml::TOO_MANY_BINDINGS),
        ("</a>", false, quick_xml::UNBALANCED),
        ("<long-name-or-tag/>", false, quick_xml::BUDGET_EXCEEDED),
    ] {
        assert_eq!(narrow.diagnose(input.as_bytes(), last), code);
        assert_eq!(narrow.remaining_budget(), 16);
        cases += 1;
    }
    assert!(narrow.read_resolved(b"<a>", false).is_some());
    assert_eq!(narrow.diagnose(b"<b/>", true), quick_xml::TOO_DEEP);
    assert_eq!(narrow.diagnose(b"", true), quick_xml::UNBALANCED);
    assert_eq!(narrow.diagnose(b"</a>", true), quick_xml::NO_ERROR);
    cases += 1;
    // An invalid inner declaration or malformed attribute never inherits an
    // outer binding. A failure preserves all scopes and accounting.
    let mut reader = NsReader::new(4096, 2, 2);
    let open = reader.read_resolved(b"<p:a xmlns:p='outer'>", false).unwrap();
    assert_eq!((open.3, open.4.as_slice()), (BOUND, &b"outer"[..]));
    assert_eq!((reader.depth(), reader.remaining_bindings()), (1, 1));
    for inner in [
        "<r='v'/>",
        "<x a'bad'='v'/>",
        "<x 9key='v'/>",
        "<x p:1='v'/>",
        "<1/>",
        "<x?/>",
        "<p:b k='1' k='2'/>",
        "<p:b a=b xmlns:p='inner'/>",
        "<p:b xmlns:p='inner' xmlns:p='other'/>",
        "<p:b xmlns:xml='bad'/>",
        "<p:b xmlns:q='new' xmlns:r='overflow'/>",
        "<p:b missing='raw<value'/>",
        "<p:b key='ok'next='missing-space'/>",
        "<p:b xmlns:='empty-prefix'/>",
        "<p:b :local='missing-prefix'/>",
        "<p:b xmlns:z:q='invalid'/>",
        "<p:b:bad/>",
        "<:bad/>",
        "<p:/>",
        "</p:mismatch>",
        "<>",
        "</>",
        "<!bogus",
        "&;",
        "&foo<",
        "&foo&",
        "<!DOCTYPE >",
    ] {
        let before = reader.remaining_budget();
        for last in [true, false] {
            assert!(reader.read_resolved(inner.as_bytes(), last).is_none(), "{inner}");
            assert_eq!(reader.depth(), 1);
            assert_eq!(reader.remaining_bindings(), 1);
            assert_eq!(reader.remaining_budget(), before);
        }
        cases += 1;
    }
    assert_eq!(reader.resolve_attribute(b"p:b broken xmlns:p='new'", b"p:k"), None);
    let inner = reader.read_resolved(b"<p:b xmlns:p='inner'>", false).unwrap();
    assert_eq!((inner.3, inner.4.as_slice()), (BOUND, &b"inner"[..]));
    assert_eq!((reader.depth(), reader.remaining_bindings()), (2, 0));
    assert_eq!(reader.read_resolved(b"<x/>", false), None);
    let close = reader.read_resolved(b"</p:b>", false).unwrap();
    assert_eq!((close.3, close.4.as_slice()), (BOUND, &b"inner"[..]));
    assert_eq!((reader.depth(), reader.remaining_bindings()), (1, 1));
    let empty = reader.read_resolved(b"<p:c xmlns:p=''/>", false).unwrap();
    assert_eq!((empty.3, empty.4.as_slice()), (UNKNOWN, &b"p"[..]));
    assert_eq!((reader.depth(), reader.remaining_bindings()), (1, 1));
    let sibling = reader.read_resolved(b"<p:c/>", false).unwrap();
    assert_eq!((sibling.3, sibling.4.as_slice()), (BOUND, &b"outer"[..]));
    let close = reader.read_resolved(b"</p:a>", false).unwrap();
    assert_eq!((close.3, close.4.as_slice()), (BOUND, &b"outer"[..]));
    assert_eq!((reader.depth(), reader.remaining_bindings()), (0, 2));
    let next = reader.read_resolved(b"<x/>", true).unwrap();
    assert_eq!((next.3, next.4.len()), (UNBOUND, 0));
    assert_eq!(reader.read_resolved(b"", true).unwrap().0, EOF);
    cases += 1;

    for text in [
        "<tag a='quoted > delimited'/>",
        "<!-- comment -->",
        "<![CDATA[<&>]]>",
        "<?pi data?>",
        "&amp;",
        "<!DOCTYPE x>",
    ] {
        for n in 1..text.len() {
            let bytes = &text.as_bytes()[..n];
            let mut checked = NsReader::new(n * 2, 8, 2);
            let (kind, _, consumed, _, _) = checked.read_resolved(bytes, false).unwrap();
            assert_eq!((kind, consumed, checked.remaining_budget()), (NEED_MORE, 0, n));
            assert_eq!(checked.read_resolved(bytes, true), None);
            assert_eq!((checked.remaining_budget(), checked.depth()), (n, 0));
            cases += 1;
        }
    }
    // A growing incomplete tag consumes the exact sum of window lengths.
    let mut checked = NsReader::new(5050, 8, 1);
    let long = format!("<x a='{}", "x".repeat(100));
    for n in 1..=100 {
        let part = &long.as_bytes()[..n];
        assert_eq!(checked.read_resolved(part, false).unwrap().0, NEED_MORE);
        assert_eq!(checked.remaining_budget(), 5050 - n * (n + 1) / 2);
    }
    assert!(checked.read_resolved(long.as_bytes(), false).is_none());
    assert_eq!(checked.depth(), 0);
    assert_eq!(validate(b"a xmlns:xml='http://www.w3.org/XML/1998/namespace'", 0), Some(0));
    assert_eq!(validate(b"a xmlns=''", 0), None);
    assert_eq!(validate(b"a xmlns:x='u' a='1'", 1), Some(0));
    cases += 1;

    let mut writer = Writer::new();
    assert!(!writer.write_bounded(255, b"bad", usize::MAX));
    assert!(writer.write_bounded(EOF, b"ignored", 0));
    for kind in 1..=10 {
        let mut plain = Writer::new();
        assert!(plain.write_event(kind, b"abc"));
        let bytes = plain.drain();
        assert!(!writer.write_bounded(kind, b"abc", bytes.len() - 1));
        assert!(writer.as_slice().is_empty());
        assert!(writer.write_bounded(kind, b"abc", bytes.len()));
        assert!(!writer.write_bounded(EOF, b"", bytes.len() - 1));
        assert_eq!(writer.drain(), bytes);
        assert_eq!(writer.drain(), Vec::<u8>::new());
        cases += 1;
    }
    cases
}
