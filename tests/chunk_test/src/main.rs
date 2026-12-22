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
    let mut cases = 0;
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
