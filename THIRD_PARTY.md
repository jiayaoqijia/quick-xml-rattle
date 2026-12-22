# Third-party material

This is an independent GPL-3.0-only implementation. The comparison generator uses [quick-xml 0.43.0](https://crates.io/crates/quick-xml/0.43.0) under MIT. The generator's transitive dependency [memchr 2.8.4](https://crates.io/crates/memchr/2.8.4) offers MIT or Unlicense. Cargo checksums are pinned in [Cargo.lock](tests/oracle/Cargo.lock). Neither dependency is linked into the Rattle reader.

The specifications refer to the lexical conventions in [XML 1.0](https://www.w3.org/TR/xml/) and [Namespaces in XML](https://www.w3.org/TR/xml-names/). See the README for exclusions.

The [upstream MIT notice](licenses/quick-xml/LICENSE-MIT.md) accompanies the pinned Rust comparison dependency.
