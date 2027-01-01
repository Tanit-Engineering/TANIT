//! Document-level rich-text note (`app_note`, UTF-8 Markdown string) shown in the Notes
//! popover's Document Note tab. Older designs without this field open with an empty document
//! note. The last release opens a design with this field with a warning about the newer format
//! number and keeps what it cannot read (`crates/doc/src/newer_file.rs`).
