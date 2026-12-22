// SPDX-License-Identifier: GPL-3.0-only
//! Replay the same pinned Rust event trace through the borrowed and
//! namespace-aware streaming APIs with independent chunk schedules.
use quick_xml::{
    attribute, escape, name, skip, NsReader, Reader, Writer, BOUND, DEFAULT_MAX_NAMESPACE_BINDINGS,
    EMPTY, EOF, NEED_MORE, START, UNBOUND, UNKNOWN,
};

fn number(input: &mut &[u8]) -> usize {
    let n = u32::from_le_bytes(input[..4].try_into().unwrap());
    *input = &input[4..];
    n as usize
}

fn field<'a>(input: &mut &'a [u8]) -> &'a [u8] {
    let len = number(input);
    let (bytes, rest) = input.split_at(len);
    *input = rest;
    bytes
}

fn byte(input: &mut &[u8]) -> u8 {
    let b = input[0];
    *input = &input[1..];
    b
}

type Resolution<'a> = (u8, &'a [u8]);

fn namespace<'a>(input: &mut &'a [u8]) -> Resolution<'a> {
    let status = byte(input);
    let value = field(input);
    assert!(matches!(status, UNBOUND | BOUND | UNKNOWN));
    assert_eq!(value.is_empty(), status == UNBOUND);
    (status, value)
}

fn depth(data: &mut &[u8]) {
    let n = number(data);
    assert_eq!(n, 65535);
    let mut reader = NsReader::new(1_000_000, n + 1, 0);
    for i in 0..n {
        let event = reader.read_resolved(b"<xml:r>", false).unwrap();
        assert_eq!((event.0, event.3), (START, BOUND));
        assert_eq!(reader.depth(), i + 1);
    }
    assert_eq!(reader.read_resolved(b"<xml:r/>", false), None);
    assert_eq!(reader.diagnose(b"<xml:r/>", false), quick_xml::TOO_DEEP);
    assert_eq!(reader.depth(), n);
    for i in (0..n).rev() {
        let event = reader.read_resolved(b"</xml:r>", false).unwrap();
        assert_eq!((event.0, event.3), (quick_xml::END, BOUND));
        assert_eq!(reader.depth(), i);
    }
    assert_eq!(reader.read_resolved(b"", true).unwrap().0, EOF);
}

fn escaping(data: &mut &[u8]) -> usize {
    let n = number(data);
    assert_eq!(n, 49);
    for _ in 0..n {
        let raw = field(data);
        let text = field(data);
        let attr = field(data);
        for (attribute, expected) in [(false, text), (true, attr)] {
            assert_eq!(escape(raw, attribute, expected.len()).unwrap(), expected);
            if !expected.is_empty() {
                assert_eq!(escape(raw, attribute, expected.len() - 1), None);
            }
        }
        let mut writer = Writer::new();
        assert!(writer.write_bounded(START, b"a", 3));
        if !text.is_empty() {
            assert!(!writer.write_text(raw, 2 + text.len()));
            assert_eq!(writer.as_slice(), b"<a>");
        }
        assert!(writer.write_text(raw, 3 + text.len()));
        assert_eq!(writer.drain(), [b"<a>".as_slice(), text].concat());
        assert!(writer.as_slice().is_empty());
    }
    n
}

// The pinned lexer returns a single DocType for the first three inputs,
// rejects the next three truncations and emits an empty GeneralRef for &;.
// This profile refuses all seven without exposing part of a declaration.
fn unsupported(data: &mut &[u8]) -> usize {
    for index in 0..7 {
        let input = field(data);
        let marker = if index < 6 {
            input.iter().position(|&b| b == b'[').unwrap()
        } else {
            assert_eq!(input, b"&;");
            1
        };
        let mut reader = Reader::from_slice(input);
        assert_eq!(reader.read_event(), None);
        assert_eq!(reader.remaining(), input);
        for split in 0..=input.len() {
            let mut checked = NsReader::new(4096, 8, 4);
            let mut raw = quick_xml::ChunkReader::new();
            let first = &input[..split];
            if split <= marker {
                assert_eq!(checked.read_resolved(first, false).unwrap().0, NEED_MORE);
                assert_eq!(raw.read_chunk(first, false).unwrap().0, NEED_MORE);
            } else {
                assert_eq!(checked.read_resolved(first, false), None);
                if index < 6 {
                    assert_eq!(raw.read_chunk(first, false), None);
                }
            }
            if split > 0 {
                assert_eq!(checked.read_resolved(first, true), None);
                assert_eq!(raw.read_chunk(first, true), None);
            }
            let prior = checked.remaining_budget();
            assert_eq!(checked.read_resolved(input, true), None);
            assert_eq!(checked.diagnose(input, true), quick_xml::MALFORMED_EVENT);
            assert_eq!(checked.remaining_budget(), prior);
            assert_eq!(raw.read_chunk(input, true), None);
            assert_eq!((checked.depth(), raw.depth()), (0, 0));
        }
    }
    7
}

fn nested_error(input: &[u8]) {
    let mut reader = NsReader::new(16_000_000, 64, DEFAULT_MAX_NAMESPACE_BINDINGS);
    let opening = b"<q:outer xmlns:q='urn:test'>";
    let (kind, payload, _, binding, uri) = reader.read_resolved(opening, false).unwrap();
    assert_eq!((kind, binding, uri.as_slice()), (START, BOUND, &b"urn:test"[..]));
    let mut writer = Writer::new();
    assert!(writer.write_bounded(kind, payload, opening.len()));
    for n in 0..input.len() {
        let (kind, _, used, _, _) = reader.read_resolved(&input[..n], false).unwrap();
        assert_eq!((kind, used), (NEED_MORE, 0));
    }
    let before = reader.remaining_budget();
    for last in [false, true] {
        assert_eq!(reader.read_resolved(input, last), None);
        assert_ne!(reader.diagnose(input, last), quick_xml::NO_ERROR);
        assert_eq!(reader.remaining_budget(), before);
        assert_eq!((reader.depth(), reader.remaining_bindings()), (1, 127));
        assert_eq!(writer.as_slice(), opening);
    }
}

fn errors(data: &mut &[u8], expected: usize, missing: bool) -> usize {
    let n = number(data);
    assert_eq!(n, expected);
    for index in 0..n {
        let input = field(data);
        nested_error(input);
        if missing {
            let mut reader = Reader::from_slice(input);
            assert_eq!(reader.read_event(), None);
            assert_eq!(reader.remaining(), input);
            assert_eq!(reader.depth(), 0);
        }
        for final_chunk in [false, true] {
            let mut reader = NsReader::new(input.len(), 64, DEFAULT_MAX_NAMESPACE_BINDINGS);
            assert_eq!(reader.read_resolved(input, final_chunk), None);
            let reason = if missing {
                quick_xml::MALFORMED_EVENT
            } else if n == 10 && index == 9 {
                quick_xml::TOO_MANY_BINDINGS
            } else {
                quick_xml::INVALID_TAG
            };
            assert_eq!(reader.diagnose(input, final_chunk), reason);
            assert_eq!(reader.depth(), 0);
            assert_eq!(reader.remaining_budget(), input.len());
        }
    }
    n
}

struct Expected<'a> {
    kind: u8,
    payload: &'a [u8],
    consumed: usize,
    depth: usize,
    resolution: Resolution<'a>,
    attrs: Vec<(&'a [u8], &'a [u8], Resolution<'a>)>,
}

fn legacy((status, value): Resolution<'_>) -> Option<&[u8]> {
    (status == BOUND).then_some(value)
}

fn baseline<'a>(input: &'a [u8], data: &mut &'a [u8]) -> (Vec<Expected<'a>>, &'a [u8]) {
    let mut reader = Reader::from_slice(input);
    let mut writer = Writer::new();
    let mut trace = Vec::new();
    loop {
        let kind = byte(data);
        let consumed = number(data);
        let payload = field(data);
        let resolution = namespace(data);
        let before = reader.remaining().len();
        assert_eq!(reader.read_event(), Some((kind, payload)));
        assert_eq!(before - reader.remaining().len(), consumed, "upstream byte position");
        assert_eq!(consumed == 0, kind == EOF);
        assert!(writer.write_event(kind, payload));
        let mut attrs = Vec::new();
        if kind == START || kind == EMPTY {
            let (actual, mut rest) = name(payload);
            assert_eq!(actual, field(data));
            assert_eq!(reader.resolve(payload, actual, false).as_deref(), legacy(resolution));
            loop {
                let key = field(data);
                if key.is_empty() {
                    break;
                }
                let value = field(data);
                let uri = namespace(data);
                let (k, v, tail) = attribute(rest).unwrap();
                assert_eq!((k, v), (key, value));
                assert_eq!(reader.resolve(payload, k, true).as_deref(), legacy(uri));
                assert!(tail.len() < rest.len());
                rest = tail;
                attrs.push((key, value, uri));
            }
            assert!(skip(rest).is_empty());
        }
        trace.push(Expected { kind, payload, consumed, depth: reader.depth(), resolution, attrs });
        if kind == EOF {
            assert_eq!(reader.depth(), 0);
            assert!(reader.remaining().is_empty());
            break;
        }
    }
    let output = field(data);
    assert_eq!(writer.as_slice(), output);
    (trace, output)
}

fn segmented(input: &[u8], trace: &[Expected], output: &[u8], width: usize, empty_final: bool, initial: usize) {
    let mut reader = NsReader::new(100_000_000, 65535, DEFAULT_MAX_NAMESPACE_BINDINGS);
    let mut writer = Writer::new();
    let mut emitted = Vec::new();
    let (mut start, mut end) = (0, initial);
    let mut final_chunk = initial == input.len() && !empty_final;
    let mut events = trace.iter();
    for _ in 0..(2 * input.len() + 4) {
        let window = &input[start..end];
        let before = reader.remaining_budget();
        let (tag, raw, n, status, value) = reader.read_resolved(window, final_chunk).unwrap();
        if tag == NEED_MORE {
            assert_eq!((n, raw, status, value.len()), (0, &b""[..], UNBOUND, 0));
            assert_eq!(reader.remaining_budget() + window.len(), before);
            assert!(!final_chunk);
            let depth = reader.depth();
            assert_eq!(reader.read_resolved(window, false).unwrap().0, NEED_MORE);
            assert_eq!(reader.depth(), depth);
            if end == input.len() {
                final_chunk = true;
            } else {
                end = (end + width).min(input.len());
                final_chunk = end == input.len() && !empty_final;
            }
            continue;
        }
        let expected = events.next().unwrap();
        assert_eq!((tag, raw, n), (expected.kind, expected.payload, expected.consumed));
        assert_eq!((status, value.as_slice()), expected.resolution);
        assert_eq!(reader.remaining_budget() + n, before);
        assert_eq!(reader.depth(), expected.depth);
        if tag == START || tag == EMPTY {
            let mut rest = name(raw).1;
            let resolved = reader.resolve_attributes(raw).unwrap();
            assert_eq!(resolved.len(), expected.attrs.len());
            for (&(key, val, binding), (state, uri)) in expected.attrs.iter().zip(resolved) {
                let (k, v, tail) = attribute(rest).unwrap();
                assert_eq!((k, v), (key, val));
                if expected.attrs.len() <= 8 {
                    let (single, name) = reader.resolve_attribute(raw, k).unwrap();
                    assert_eq!((single, name.as_slice()), binding);
                }
                assert_eq!((state, uri.as_slice()), binding);
                rest = tail;
            }
            assert!(skip(rest).is_empty());
        }
        assert!(writer.write_bounded(tag, raw, output.len()));
        emitted.extend(writer.drain());
        assert!(writer.as_slice().is_empty());
        start += n;
        if tag == EOF {
            assert_eq!(start, input.len());
            assert!(events.next().is_none());
            assert_eq!(emitted, output);
            return;
        }
        assert!(n > 0);
    }
    panic!("stalled stream");
}

fn main() {
    let path = std::env::args().nth(1).expect("vector file");
    let buf = std::fs::read(path).unwrap();
    assert_eq!(&buf[..4], b"QXE5");
    let mut data = &buf[4..];
    assert_eq!(DEFAULT_MAX_NAMESPACE_BINDINGS, 128);
    let refused = unsupported(&mut data);
    depth(&mut data);
    let escaped = escaping(&mut data);
    let invalid = errors(&mut data, 10, false) + errors(&mut data, 4, false) + errors(&mut data, 5, true);
    let mut documents = 0;
    let mut events = 0;
    let mut attrs = 0;
    let mut schedules = 0;
    let mut splits = 0;
    while !data.is_empty() {
        let input = field(&mut data);
        let (trace, output) = baseline(input, &mut data);
        for (width, empty_final) in [(1, false), (5, true), (31, false), (input.len() + 1, true)] {
            segmented(input, &trace, output, width, empty_final, 0);
            schedules += 1;
        }
        // Exhaust every two-way split except on the 128-binding stress tag.
        if input.len() <= 256 {
            for initial in 0..=input.len() {
                segmented(input, &trace, output, input.len() + 1, false, initial);
                splits += 1;
            }
        }
        documents += 1;
        events += trace.len();
        attrs += trace.iter().map(|item| item.attrs.len()).sum::<usize>();
    }
    assert_eq!(documents, 2912);
    let total = documents + invalid + escaped + refused + 1;
    println!("vector_test: {total} passed, 0 failed ({documents} documents, {invalid} errors, {refused} profile exclusions, {escaped} escaping pairs, 1 depth boundary, {events} events, {attrs} attributes, {schedules} chunk schedules, {splits} two-way splits)");
}
