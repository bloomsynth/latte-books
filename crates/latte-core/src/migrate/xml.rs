//! A small, forgiving XML reader for the desktop accounting app's XML exports.
//!
//! The exports are often UTF-16 with a byte order mark, and carry control characters as
//! character references (`&#4;` before a reserved name), which strict parsers refuse. This
//! reader decodes the bytes, drops those characters, and hands over each record (a group,
//! a ledger, a voucher...) as a small tree as soon as its end tag is read, so a large Day
//! Book never sits in memory as one tree.

use std::collections::HashMap;

/// An element: its tag, attributes, text and children.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Node {
    pub tag: String,
    pub attrs: Vec<(String, String)>,
    pub text: String,
    pub children: Vec<Node>,
}

impl Node {
    /// An attribute's value.
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// The first child with this tag.
    pub fn child(&self, tag: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.tag == tag)
    }

    /// Every child with this tag.
    pub fn all<'a>(&'a self, tag: &'a str) -> impl Iterator<Item = &'a Node> + 'a {
        self.children.iter().filter(move |c| c.tag == tag)
    }

    /// The trimmed text of the first child with this tag, if it has any.
    pub fn text_of(&self, tag: &str) -> Option<&str> {
        self.child(tag)
            .map(|c| c.text.trim())
            .filter(|t| !t.is_empty())
    }

    /// Whether the first child with this tag says Yes.
    pub fn yes(&self, tag: &str) -> bool {
        self.text_of(tag)
            .is_some_and(|t| t.eq_ignore_ascii_case("yes"))
    }

    /// The texts of a list child, such as `ADDRESS.LIST` > `ADDRESS`.
    pub fn list(&self, list: &str, item: &str) -> Vec<String> {
        self.all(list)
            .flat_map(|l| l.all(item))
            .map(|n| n.text.trim().to_owned())
            .filter(|t| !t.is_empty())
            .collect()
    }

    /// The record's name: its `NAME` attribute, else the first of its `NAME.LIST`.
    pub fn name(&self) -> Option<String> {
        self.attr("NAME")
            .map(|n| n.trim().to_owned())
            .filter(|n| !n.is_empty())
            .or_else(|| self.list("NAME.LIST", "NAME").into_iter().next())
            .or_else(|| self.text_of("NAME").map(str::to_owned))
    }
}

/// The tags read as records wherever they stand. Any element directly inside a message
/// (`MESSAGE_TAG`) is a record too.
const RECORD_TAGS: &[&str] = &[
    "COMPANY",
    "GROUP",
    "LEDGER",
    "VOUCHERTYPE",
    "UNIT",
    "GODOWN",
    "STOCKGROUP",
    "STOCKCATEGORY",
    "STOCKITEM",
    "VOUCHER",
    "CURRENCY",
    "COSTCENTRE",
    "COSTCATEGORY",
];

/// The tag that wraps records in an export.
const MESSAGE_TAG: &str = "TALLYMESSAGE";

/// Turns a file's bytes into text: UTF-16 (little or big endian, with or without a byte
/// order mark) or UTF-8.
pub fn decode(bytes: &[u8]) -> String {
    let utf16 = |bytes: &[u8], little: bool| {
        let units: Vec<u16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| {
                if little {
                    u16::from_le_bytes([c[0], c[1]])
                } else {
                    u16::from_be_bytes([c[0], c[1]])
                }
            })
            .collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xFF, 0xFE, rest @ ..] => utf16(rest, true),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, false),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        // Text of UTF-16 without a mark has a zero in every other byte.
        [b'<', 0, ..] => utf16(bytes, true),
        [0, b'<', ..] => utf16(bytes, false),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// What the reader met that it couldn't read, by kind, for the import's review list.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct ReadProblems {
    pub unclosed: usize,
}

/// Reads `text` and calls `record` with each record, in the order they end.
pub fn read_records(text: &str, mut record: impl FnMut(Node)) -> ReadProblems {
    let mut stack: Vec<Node> = Vec::new();
    // How deep the reader is in elements that aren't kept (outside any record).
    let mut outer: Vec<String> = Vec::new();
    let mut problems = ReadProblems::default();
    let mut tokens = Tokens { text, pos: 0 };
    while let Some(token) = tokens.next() {
        match token {
            Token::Start { tag, attrs, empty } => {
                let in_record = !stack.is_empty();
                let starts_record = !in_record
                    && (RECORD_TAGS.contains(&tag.as_str())
                        || outer.last().is_some_and(|t| t == MESSAGE_TAG));
                if in_record || starts_record {
                    let node = Node {
                        tag,
                        attrs,
                        ..Node::default()
                    };
                    if empty {
                        if let Some(parent) = stack.last_mut() {
                            parent.children.push(node);
                        } else {
                            record(node);
                        }
                    } else {
                        stack.push(node);
                    }
                } else if !empty {
                    outer.push(tag);
                }
            }
            Token::End(tag) => {
                if let Some(node) = stack.pop() {
                    if node.tag != tag {
                        // A tag closed out of order: close what is open up to it.
                        problems.unclosed += 1;
                    }
                    match stack.last_mut() {
                        Some(parent) => parent.children.push(node),
                        None => record(node),
                    }
                } else if let Some(i) = outer.iter().rposition(|t| *t == tag) {
                    outer.truncate(i);
                }
            }
            Token::Text(t) => {
                if let Some(node) = stack.last_mut() {
                    node.text.push_str(&t);
                }
            }
        }
    }
    // A file cut short: keep what was read of its last record.
    while let Some(node) = stack.pop() {
        problems.unclosed += 1;
        match stack.last_mut() {
            Some(parent) => parent.children.push(node),
            None => record(node),
        }
    }
    problems
}

enum Token {
    Start {
        tag: String,
        attrs: Vec<(String, String)>,
        empty: bool,
    },
    End(String),
    Text(String),
}

struct Tokens<'a> {
    text: &'a str,
    pos: usize,
}

impl Tokens<'_> {
    fn next(&mut self) -> Option<Token> {
        loop {
            let rest = &self.text[self.pos..];
            if rest.is_empty() {
                return None;
            }
            if !rest.starts_with('<') {
                let end = rest.find('<').unwrap_or(rest.len());
                self.pos += end;
                return Some(Token::Text(unescape(&rest[..end])));
            }
            // Declarations, comments, CDATA and processing instructions.
            if let Some(body) = rest.strip_prefix("<![CDATA[") {
                let end = body.find("]]>").unwrap_or(body.len());
                self.pos += 9 + end + 3.min(body.len() - end);
                return Some(Token::Text(clean(&body[..end])));
            }
            if rest.starts_with("<!--") {
                let end = rest.find("-->").map_or(rest.len(), |e| e + 3);
                self.pos += end;
                continue;
            }
            if rest.starts_with("<?") || rest.starts_with("<!") {
                let end = rest.find('>').map_or(rest.len(), |e| e + 1);
                self.pos += end;
                continue;
            }
            let end = tag_end(rest);
            self.pos += end;
            let inner = &rest[1..end.saturating_sub(1).max(1)];
            if let Some(name) = inner.strip_prefix('/') {
                return Some(Token::End(name.trim().to_owned()));
            }
            let (inner, empty) = match inner.strip_suffix('/') {
                Some(inner) => (inner, true),
                None => (inner, false),
            };
            let name_end = inner
                .find(|c: char| c.is_whitespace())
                .unwrap_or(inner.len());
            let tag = inner[..name_end].to_owned();
            let attrs = attributes(&inner[name_end..]);
            return Some(Token::Start { tag, attrs, empty });
        }
    }
}

/// Where a tag that starts `rest` ends, past its `>`, minding quoted attribute values.
fn tag_end(rest: &str) -> usize {
    let mut quote = None;
    for (i, c) in rest.char_indices().skip(1) {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), c) if c == q => quote = None,
            (None, '>') => return i + 1,
            _ => {}
        }
    }
    rest.len()
}

fn attributes(text: &str) -> Vec<(String, String)> {
    let mut attrs = Vec::new();
    let mut rest = text.trim_start();
    while let Some(eq) = rest.find('=') {
        let name = rest[..eq].trim().to_owned();
        let after = rest[eq + 1..].trim_start();
        let Some(quote) = after.chars().next().filter(|c| *c == '"' || *c == '\'') else {
            break;
        };
        let body = &after[1..];
        let end = body.find(quote).unwrap_or(body.len());
        attrs.push((name, unescape(&body[..end])));
        rest = body.get(end + 1..).unwrap_or("").trim_start();
    }
    attrs
}

/// Text with its entities read, and control characters dropped.
fn unescape(text: &str) -> String {
    if !text.contains('&') {
        return clean(text);
    }
    let named: HashMap<&str, char> = [
        ("amp", '&'),
        ("lt", '<'),
        ("gt", '>'),
        ("quot", '"'),
        ("apos", '\''),
    ]
    .into_iter()
    .collect();
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        let Some(semi) = after.find(';').filter(|s| *s <= 10) else {
            out.push('&');
            rest = after;
            continue;
        };
        let entity = &after[..semi];
        let c = if let Some(hex) = entity.strip_prefix("#x").or(entity.strip_prefix("#X")) {
            u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
        } else if let Some(dec) = entity.strip_prefix('#') {
            dec.parse::<u32>().ok().and_then(char::from_u32)
        } else {
            named.get(entity).copied()
        };
        match c {
            Some(c) => out.push(c),
            None => out.push_str(&rest[i..i + 1 + semi + 1]),
        }
        rest = &after[semi + 1..];
    }
    out.push_str(rest);
    clean(&out)
}

/// Drops control characters other than tabs and line breaks.
fn clean(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control() || matches!(c, '\t' | '\n' | '\r'))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn records(text: &str) -> Vec<Node> {
        let mut out = Vec::new();
        read_records(text, |n| out.push(n));
        out
    }

    #[test]
    fn reads_records_inside_messages_with_their_names_and_lists() {
        let text = r#"<?xml version="1.0"?>
<ENVELOPE><HEADER><TALLYREQUEST>Import Data</TALLYREQUEST></HEADER>
<BODY><IMPORTDATA><REQUESTDATA>
<TALLYMESSAGE xmlns:UDF="UDF">
<LEDGER NAME="Sharma &amp; Sons" RESERVEDNAME="">
 <PARENT>&#4; Primary</PARENT>
 <ADDRESS.LIST TYPE="String"><ADDRESS>12 MG Road</ADDRESS><ADDRESS>Pune</ADDRESS></ADDRESS.LIST>
 <ISBILLWISEON>Yes</ISBILLWISEON>
 <EMPTY/>
</LEDGER>
</TALLYMESSAGE>
</REQUESTDATA></IMPORTDATA></BODY></ENVELOPE>"#;
        let nodes = records(text);
        assert_eq!(nodes.len(), 1);
        let ledger = &nodes[0];
        assert_eq!(ledger.tag, "LEDGER");
        assert_eq!(ledger.name().as_deref(), Some("Sharma & Sons"));
        assert_eq!(ledger.text_of("PARENT"), Some("Primary"));
        assert_eq!(
            ledger.list("ADDRESS.LIST", "ADDRESS"),
            ["12 MG Road", "Pune"]
        );
        assert!(ledger.yes("ISBILLWISEON"));
        assert!(ledger.child("EMPTY").is_some());
    }

    #[test]
    fn decodes_utf16_with_and_without_a_mark() {
        let text = "<A>₹ 1</A>";
        let mut le = vec![0xFF, 0xFE];
        le.extend(text.encode_utf16().flat_map(|u| u.to_le_bytes()));
        assert_eq!(decode(&le), text);
        let bare: Vec<u8> = text.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
        assert_eq!(decode(&bare), text);
        let mut be = vec![0xFE, 0xFF];
        be.extend(text.encode_utf16().flat_map(|u| u.to_be_bytes()));
        assert_eq!(decode(&be), text);
        assert_eq!(decode(text.as_bytes()), text);
    }

    #[test]
    fn records_stand_anywhere_and_a_cut_file_keeps_what_was_read() {
        let nodes = records(
            "<ENVELOPE><COLLECTION><GROUP NAME='A'><PARENT>B</PARENT></GROUP><GROUP NAME='C'><PARENT>D",
        );
        assert_eq!(nodes.len(), 2);
        assert_eq!(nodes[1].name().as_deref(), Some("C"));
        assert_eq!(nodes[1].text_of("PARENT"), Some("D"));
    }
}
