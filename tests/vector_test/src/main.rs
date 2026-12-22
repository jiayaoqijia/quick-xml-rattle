// SPDX-License-Identifier: GPL-3.0-only
use quick_xml::{attribute, name, skip, Reader, Writer, EMPTY, EOF, START};

fn field<'a>(input: &mut &'a [u8]) -> &'a [u8] {
    let len = u32::from_le_bytes(input[..4].try_into().unwrap()) as usize;
    let (bytes, rest) = input[4..].split_at(len);
    *input = rest;
    bytes
}

fn main() {
    let path = std::env::args().nth(1).expect("vector file");
    let buf = std::fs::read(path).unwrap();
    assert_eq!(&buf[..4], b"QXE3");
    let errors = u32::from_le_bytes(buf[4..8].try_into().unwrap());
    assert_eq!(errors, 5);
    let mut data = &buf[8..];
    for _ in 0..errors {
        let input = field(&mut data);
        let mut reader = Reader::from_slice(input);
        assert_eq!(reader.read_event(), None);
        assert_eq!(reader.remaining(), input);
        assert_eq!(reader.depth(), 0);
    }
    let mut documents = 0;
    let mut events = 0;
    let mut attrs = 0;
    while !data.is_empty() {
        let input = field(&mut data);
        let mut reader = Reader::from_slice(input);
        let mut writer = Writer::new();
        loop {
            let tag = data[0];
            data = &data[1..];
            let payload = field(&mut data);
            let before = reader.remaining().len();
            let (kind, raw) = reader.read_event().expect("valid reference event");
            assert_eq!(kind, tag, "document {documents}");
            assert_eq!(raw, payload, "document {documents}");
            assert!(writer.write_event(kind, raw));
            events += 1;
            if tag == EOF {
                assert_eq!(reader.depth(), 0);
                assert_eq!(reader.remaining(), &[]);
                break;
            }
            assert!(reader.remaining().len() < before);
            if tag == START || tag == EMPTY {
                let (actual, mut rest) = name(raw);
                assert_eq!(actual, field(&mut data));
                assert_eq!(
                    reader
                        .resolve(raw, actual, false)
                        .unwrap_or_default()
                        .as_slice(),
                    field(&mut data)
                );
                loop {
                    let key = field(&mut data);
                    if key.is_empty() {
                        break;
                    }
                    let val = field(&mut data);
                    let (k, v, tail) = attribute(rest).unwrap();
                    assert_eq!((k, v), (key, val));
                    assert_eq!(
                        reader.resolve(raw, k, true).unwrap_or_default().as_slice(),
                        field(&mut data)
                    );
                    assert!(tail.len() < rest.len());
                    rest = tail;
                    attrs += 1;
                }
                assert!(skip(rest).is_empty());
            }
        }
        assert_eq!(writer.as_slice(), field(&mut data));
        documents += 1;
    }
    assert_eq!(documents, 2898);
    let total = documents + errors;
    println!("vector_test: {total} passed, 0 failed ({documents} valid, {errors} errors, {events} events, {attrs} attributes)");
}
