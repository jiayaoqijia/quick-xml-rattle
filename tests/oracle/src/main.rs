// SPDX-License-Identifier: GPL-3.0-only
//! Generate portable binary event fixtures using the published Rust crate.
use quick_xml::{
    errors::{Error, IllFormedError},
    events::Event,
    name::ResolveResult,
    NsReader, Writer,
};
use std::io::{self, Write};

fn field(out: &mut Vec<u8>, data: &[u8]) {
    out.extend(u32::try_from(data.len()).unwrap().to_le_bytes());
    out.extend(data);
}

fn namespace(out: &mut Vec<u8>, result: ResolveResult<'_>) {
    match result {
        ResolveResult::Bound(uri) => field(out, uri.0.as_bytes()),
        ResolveResult::Unbound => field(out, &[]),
        ResolveResult::Unknown(prefix) => panic!("undeclared prefix {prefix}"),
    }
}

fn sample(out: &mut Vec<u8>, xml: &str) {
    field(out, xml.as_bytes());
    let mut reader = NsReader::from_str(xml);
    let mut writer = Writer::new(Vec::new());
    loop {
        let event = reader.read_event().unwrap();
        let tag = match &event {
            Event::Eof => 0,
            Event::Start(_) => 1,
            Event::End(_) => 2,
            Event::Empty(_) => 3,
            Event::Text(_) => 4,
            Event::CData(_) => 5,
            Event::Comment(_) => 6,
            Event::Decl(_) => 7,
            Event::PI(_) => 8,
            Event::GeneralRef(_) => 9,
            Event::DocType(_) => 10,
        };
        out.push(tag);
        field(out, event.as_bytes());
        if let Event::Start(e) | Event::Empty(e) = &event {
            field(out, e.name().0.as_bytes());
            namespace(out, reader.resolver().resolve_element(e.name()).0);
            for attr in e.attributes() {
                let attr = attr.unwrap();
                field(out, attr.key.0.as_bytes());
                field(out, attr.value.as_bytes());
                namespace(out, reader.resolver().resolve_attribute(attr.key).0);
            }
            field(out, &[]);
        }
        writer.write_event(event).unwrap();
        if tag == 0 {
            break;
        }
    }
    field(out, &writer.into_inner());
}

fn main() {
    let mut out = b"QXE3".to_vec();
    let missing = [
        "<!DOCTYPE>",
        "<!DOCTYPE >",
        "<!DOCTYPE   >",
        "<!DOCTYPE\t>",
        "<!DOCTYPE\n \r\t>",
    ];
    out.extend(u32::try_from(missing.len()).unwrap().to_le_bytes());
    for input in missing {
        let mut reader = NsReader::from_str(input);
        assert!(matches!(
            reader.read_event(),
            Err(Error::IllFormed(IllFormedError::MissingDoctypeName))
        ));
        field(&mut out, input.as_bytes());
    }
    for input in [
        "",
        "<a/>",
        "<a></a>",
        "<a>π</a  >",
        "<p><![CDATA[]]><!----></p>",
        "<?xml version='1.0'?><a><?xml-stylesheet href='x'?></a>",
        "<!DOCTYPE a><a/>",
        "<!DOCTYPE\ta><a/>",
        "<!DOCTYPE  a><a/>",
        "<!DOCTYPE\na><a/>",
        "<!DOCTYPE\ra><a/>",
        "<!DOCTYPE\r\n \t  a  ><a/>",
        "<!DOCTYPE \t书><书/>",
        "<a><a><a/></a></a>",
        "<a xmlns='urn:one'><b xmlns='urn:two'><c xmlns='' k='v'/><d/></b><e/></a>",
        "<x:r xmlns:x='urn:outer'><a xmlns:x='urn:inner' x:id='1'><x:b/></a><x:c/></x:r>",
        "<r xml:lang='en' xmlns='urn:x'><a xml:space='preserve' k='v'/></r>",
        "<r xmlns:x='urn:x'><x:a xmlns:x='urn:shadow'/><x:b/></r>",
    ] {
        sample(&mut out, input);
    }
    for name in ["item", "x", "abc-d", "书", "a.b", "_n"] {
        for gap in [" ", "\t", "\n", "  "] {
            for quote in ["'", "\""] {
                for value in ["", "abc", "→", "a > b", "x=1", "&amp;"] {
                    for text in [
                        "",
                        " ",
                        "π",
                        "&lt;&gt;",
                        "&#65;&#x1f600;",
                        "x&amp;y",
                        "<!-- x > y -->",
                        "<![CDATA[x<y&z]]]>",
                        "<?pi a?>",
                        "<q:child/>",
                    ] {
                        let args = format!("{gap}key{gap}={gap}{quote}{value}{quote}{gap}v='123'");
                        let xml = format!("<root xmlns:q='urn:q'><{name}{args}>{text}</{name}><{name}{args}/></root>");
                        sample(&mut out, &xml);
                    }
                }
            }
        }
    }
    io::stdout().lock().write_all(&out).unwrap();
}
