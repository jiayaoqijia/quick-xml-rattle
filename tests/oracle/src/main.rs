// SPDX-License-Identifier: GPL-3.0-only
//! Generate portable binary event fixtures using the published Rust crate.
use quick_xml::{
    errors::{Error, IllFormedError},
    events::{attributes::Attribute, Event},
    name::{NamespaceError, ResolveResult, DEFAULT_MAX_NAMESPACE_BINDINGS},
    NsReader, Writer,
};
use std::io::{self, Write};

fn field(out: &mut Vec<u8>, data: &[u8]) {
    out.extend(u32::try_from(data.len()).unwrap().to_le_bytes());
    out.extend(data);
}

fn namespace(out: &mut Vec<u8>, result: ResolveResult<'_>) {
    match result {
        ResolveResult::Bound(uri) => {
            out.push(1);
            field(out, uri.0.as_bytes());
        }
        ResolveResult::Unbound => {
            out.push(0);
            field(out, &[]);
        }
        ResolveResult::Unknown(prefix) => {
            out.push(2);
            field(out, prefix.as_bytes());
        }
    }
}

fn sample(out: &mut Vec<u8>, xml: &str) {
    field(out, xml.as_bytes());
    let mut reader = NsReader::from_str(xml);
    let mut writer = Writer::new(Vec::new());
    loop {
        let before = reader.buffer_position();
        let event = reader.read_event().unwrap();
        let consumed = reader.buffer_position().checked_sub(before).unwrap();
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
        out.extend(u32::try_from(consumed).unwrap().to_le_bytes());
        field(out, event.as_bytes());
        let resolution = match &event {
            Event::Start(e) | Event::Empty(e) => reader.resolver().resolve_element(e.name()).0,
            Event::End(e) => reader.resolver().resolve_element(e.name()).0,
            _ => ResolveResult::Unbound,
        };
        namespace(out, resolution);
        if let Event::Start(e) | Event::Empty(e) = &event {
            field(out, e.name().0.as_bytes());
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

fn bindings(n: usize) -> String {
    let mut xml = String::from("<p0:r");
    for i in 0..n {
        xml.push_str(&format!(" xmlns:p{i}='urn:{i}'"));
    }
    xml.push_str("/>");
    xml
}

fn depth(out: &mut Vec<u8>) {
    let n = u16::MAX as u32;
    let mut xml = "<xml:r>".repeat(n as usize);
    xml.push_str("<xml:r/>");
    let mut reader = NsReader::from_str(&xml);
    for _ in 0..n {
        assert!(matches!(reader.read_event(), Ok(Event::Start(_))));
    }
    assert!(matches!(
        reader.read_event(),
        Err(Error::Namespace(NamespaceError::TooDeeplyNested(65535)))
    ));
    out.extend(n.to_le_bytes());
}

fn escaped(out: &mut Vec<u8>) {
    let cases = ["", "raw", "<&>", "\t\r\n", "a'&<\">", "&amp;", "π→书\n&\t"];
    out.extend(u32::try_from(cases.len() * cases.len()).unwrap().to_le_bytes());
    for a in cases {
        for b in cases {
            let text = format!("{a}{b}");
            field(out, text.as_bytes());
            field(out, quick_xml::escape::escape(&text[..]).as_bytes());
            field(out, Attribute::from(("k", &text[..])).value.as_bytes());
        }
    }
}

fn namespace_errors(out: &mut Vec<u8>) {
    let cases = [
        "<a xmlns:xml='urn:no'/>",
        "<a xmlns:xmlns='urn:no'/>",
        "<a xmlns:='urn:broken'/>",
        "<a xmlns='http://www.w3.org/XML/1998/namespace'/>",
        "<a xmlns='http://www.w3.org/2000/xmlns/'/>",
        "<a xmlns:q='http://www.w3.org/XML/1998/namespace'/>",
        "<a xmlns:q='http://www.w3.org/2000/xmlns/'/>",
        "<a xmlns='u' xmlns='v'/>",
        "<a xmlns:q='u' xmlns:q='v'/>",
        &bindings(129),
    ];
    out.extend(u32::try_from(cases.len()).unwrap().to_le_bytes());
    for input in cases {
        let mut reader = NsReader::from_str(input);
        assert!(matches!(reader.read_event(), Err(Error::Namespace(_))), "{input}");
        field(out, input.as_bytes());
    }
    let malformed = [
        "<a k='v' k='w'/>",
        "<a broken/>",
        "<a k=no/>",
        "<a k=/>",
    ];
    out.extend(u32::try_from(malformed.len()).unwrap().to_le_bytes());
    for input in malformed {
        let mut reader = NsReader::from_str(input);
        let Event::Empty(event) = reader.read_event().unwrap() else { panic!() };
        assert!(event.attributes().any(|result| result.is_err()));
        field(out, input.as_bytes());
    }
}

// Explicit differences from the upstream lexer. No DTD contents are interpreted.
fn unsupported(out: &mut Vec<u8>) {
    let closed = [
        "<!DOCTYPE r [<!ELEMENT r ANY>]><r/>",
        "<!DOCTYPE r []><r/>",
        "<!DOCTYPE r [<!ELEMENT r EMPTY><!ATTLIST r a CDATA #IMPLIED>]><r/>",
    ];
    for xml in closed {
        let mut reader = NsReader::from_str(xml);
        let Event::DocType(decl) = reader.read_event().unwrap() else { panic!() };
        assert_eq!(decl.as_bytes(), &xml.as_bytes()[10..xml.len() - 5]);
        assert_eq!(reader.buffer_position() as usize, xml.len() - 4);
        assert!(matches!(reader.read_event(), Ok(Event::Empty(_))));
        field(out, xml.as_bytes());
    }
    for xml in ["<!DOCTYPE r [", "<!DOCTYPE r [<!ELEMENT r ANY>", "<!DOCTYPE r []"] {
        let mut reader = NsReader::from_str(xml);
        assert!(reader.read_event().is_err());
        field(out, xml.as_bytes());
    }
    let mut reader = NsReader::from_str("&;");
    let Event::GeneralRef(body) = reader.read_event().unwrap() else { panic!() };
    assert!(body.is_empty());
    assert_eq!(reader.buffer_position(), 2);
    field(out, b"&;");
}

fn main() {
    let mut out = b"QXE5".to_vec();
    assert_eq!(DEFAULT_MAX_NAMESPACE_BINDINGS, 128);
    unsupported(&mut out);
    depth(&mut out);
    escaped(&mut out);
    namespace_errors(&mut out);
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
        "<?xml?>",
        "<?xml-stylesheet?>",
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?><r/>",
        "<!DOCTYPE r SYSTEM 'urn:[quoted]'><r/>",
        "<!DOCTYPE r SYSTEM \"id[1].dtd\"><r/>",
        "text followed by &amp; and a final tail",
        "<r>text&amp;more</r  >after",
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
    for xml in [
        "<u:root u:k='v'><u:x/></u:root>",
        "<p:a xmlns:p='one'><p:a xmlns:p='two'></p:a><p:b/></p:a>",
        "<p:r xmlns:p='one'><p:a xmlns:p=''><p:b/></p:a><p:c/></p:r>",
        "<xml:r xmlns:xml='http://www.w3.org/XML/1998/namespace' xml:lang='en'></xml:r>",
        "<r xmlns='u'><a xmlns=''><b/></a><b/></r>",
        "<r xmlns='u' xmlns:p='v'><a q:absent='z' k='x' p:k='x'/></r>",
        &bindings(128),
    ] {
        sample(&mut out, xml);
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
