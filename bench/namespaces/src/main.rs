// SPDX-License-Identifier: GPL-3.0-only
//! Synthetic work measurements for deep ordinary tags and wide attribute
//! lists. Report medians only. This is neither a proof nor a resource bound.
use quick_xml::{NsReader, END, EOF, START, UNBOUND};
use std::time::Instant;

fn median(mut run: impl FnMut()) -> u128 {
    let mut micros = [0; 5];
    for n in &mut micros {
        let start = Instant::now();
        run();
        *n = start.elapsed().as_micros();
    }
    micros.sort_unstable();
    micros[2]
}

fn plain(depth: usize) {
    let mut reader = NsReader::new(7 * depth, depth, 128);
    for _ in 0..depth {
        let p = reader.read_resolved(b"<r>", false).unwrap();
        assert_eq!((p.0, p.2, p.3), (START, 3, UNBOUND));
    }
    for _ in 0..depth {
        let p = reader.read_resolved(b"</r>", false).unwrap();
        assert_eq!((p.0, p.2, p.3), (END, 4, UNBOUND));
    }
    assert_eq!(reader.read_resolved(b"", true).unwrap().0, EOF);
    assert_eq!(reader.remaining_budget(), 0);
}

fn main() {
    for depth in [64, 128, 256, 512, 1024] {
        let elapsed = median(|| plain(depth));
        println!("plain depth={depth} events={} median_us={elapsed}", 2 * depth + 1);
    }
    for count in [8, 16, 32, 64, 128] {
        let keys: Vec<String> = (0..count).map(|i| format!("k{i}")).collect();
        let mut tag = String::from("<r");
        for key in &keys {
            tag.push_str(&format!(" {key}='v'"));
        }
        tag.push_str("/>");
        let mut reader = NsReader::new(tag.len(), 1, 128);
        let (_, raw, _, _, _) = reader.read_resolved(tag.as_bytes(), true).unwrap();
        let single = median(|| {
            for key in &keys {
                assert_eq!(reader.resolve_attribute(raw, key.as_bytes()), Some((UNBOUND, vec![])));
            }
        });
        let batch = median(|| {
            let bindings = reader.resolve_attributes(raw).unwrap();
            assert_eq!(bindings.len(), count);
            assert!(bindings.iter().all(|p| p.0 == UNBOUND && p.1.is_empty()));
        });
        println!("attrs={count} single_us={single} batch_us={batch}");
    }
}
