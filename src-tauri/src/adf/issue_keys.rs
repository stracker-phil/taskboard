//! Issue keys (`NW-123`) in a typed comment become links to the issue. Code and text that is already a link
//! keep their keys as written.

use serde_json::{Value, json};

/// Splits every plain text node at its issue keys and links each key to `browse(key)`; a key without an address
/// stays text.
pub fn link_issue_keys(doc: &mut Value, browse: &dyn Fn(&str) -> Option<String>) {
    if doc["type"] == "codeBlock" {
        return;
    }
    let Some(content) = doc.get_mut("content").and_then(Value::as_array_mut) else {
        return;
    };
    let mut linked = Vec::with_capacity(content.len());
    for mut node in content.drain(..) {
        if node["type"] == "text" && !has_code_or_link(&node) {
            linked.extend(split_text_node(&node, browse));
        } else {
            link_issue_keys(&mut node, browse);
            linked.push(node);
        }
    }
    *content = linked;
}

fn has_code_or_link(node: &Value) -> bool {
    node["marks"].as_array().is_some_and(|marks| {
        marks
            .iter()
            .any(|m| m["type"] == "code" || m["type"] == "link")
    })
}

fn split_text_node(node: &Value, browse: &dyn Fn(&str) -> Option<String>) -> Vec<Value> {
    let text = node["text"].as_str().unwrap_or_default();
    let marks = node["marks"].as_array().cloned().unwrap_or_default();
    let piece = |text: &str, link: Option<String>| {
        let mut marks = marks.clone();
        if let Some(href) = link {
            marks.push(json!({ "type": "link", "attrs": { "href": href } }));
        }
        let mut node = json!({ "type": "text", "text": text });
        if !marks.is_empty() {
            node["marks"] = Value::Array(marks);
        }
        node
    };
    let mut pieces = Vec::new();
    let mut plain_from = 0;
    for (start, end) in keys(text) {
        let Some(href) = browse(&text[start..end]) else {
            continue;
        };
        if plain_from < start {
            pieces.push(piece(&text[plain_from..start], None));
        }
        pieces.push(piece(&text[start..end], Some(href)));
        plain_from = end;
    }
    if pieces.is_empty() {
        return vec![node.clone()];
    }
    if plain_from < text.len() {
        pieces.push(piece(&text[plain_from..], None));
    }
    pieces
}

/// Byte ranges of the issue keys in `text`, between word boundaries.
fn keys(text: &str) -> Vec<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        // A non-ASCII letter before the capital (as in `ÄNW-1`) also puts it inside a word.
        let starts_word = i == 0 || (!is_word(bytes[i - 1]) && bytes[i - 1].is_ascii());
        match starts_word.then(|| key_end(bytes, i)).flatten() {
            Some(end) => {
                found.push((i, end));
                i = end;
            }
            None => i += 1,
        }
    }
    found
}

/// The end of a key starting at `start`: a capital, then capitals, digits or `_`, a dash and digits, then a word
/// boundary.
fn key_end(bytes: &[u8], start: usize) -> Option<usize> {
    if !bytes[start].is_ascii_uppercase() {
        return None;
    }
    let run = |from: usize, take: fn(u8) -> bool| {
        from + bytes[from..].iter().take_while(|&&b| take(b)).count()
    };
    let dash = run(start + 1, |b| {
        b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_'
    });
    if bytes.get(dash) != Some(&b'-') {
        return None;
    }
    let end = run(dash + 1, |b| b.is_ascii_digit());
    let ends_word = bytes.get(end).is_none_or(|&b| !is_word(b));
    (end > dash + 1 && ends_word).then_some(end)
}

fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

#[cfg(test)]
mod tests {
    use super::*;

    fn browse(key: &str) -> Option<String> {
        Some(format!("https://example.atlassian.net/browse/{key}"))
    }

    fn linked(doc: &Value) -> Value {
        let mut doc = doc.clone();
        link_issue_keys(&mut doc, &browse);
        doc
    }

    fn paragraph(content: Value) -> Value {
        json!({ "type": "doc", "content": [{ "type": "paragraph", "content": content }] })
    }

    fn text(text: &str) -> Value {
        json!({ "type": "text", "text": text })
    }

    fn marked(text: &str, marks: Value) -> Value {
        json!({ "type": "text", "text": text, "marks": marks })
    }

    fn link_mark(key: &str) -> Value {
        json!({ "type": "link", "attrs": { "href": format!("https://example.atlassian.net/browse/{key}") } })
    }

    fn key(key: &str) -> Value {
        marked(key, json!([link_mark(key)]))
    }

    #[test]
    fn keys_in_a_sentence_are_split_out_and_linked() {
        let doc = paragraph(json!([text("See NW-123 and WEB2-7.")]));
        let expected = paragraph(json!([
            text("See "),
            key("NW-123"),
            text(" and "),
            key("WEB2-7"),
            text("."),
        ]));
        assert_eq!(linked(&doc), expected);
    }

    #[test]
    fn a_key_at_the_start_or_end_of_the_text_leaves_no_empty_pieces() {
        for (input, expected) in [
            ("NW-123 is open", json!([key("NW-123"), text(" is open")])),
            ("see NW-123", json!([text("see "), key("NW-123")])),
            ("NW-123", json!([key("NW-123")])),
        ] {
            assert_eq!(
                linked(&paragraph(json!([text(input)]))),
                paragraph(expected),
                "{input}"
            );
        }
    }

    #[test]
    fn text_that_is_not_a_key_stays_unchanged() {
        for input in [
            "nw-123",
            "NW-",
            "NW123",
            "XNW-12a",
            "aNW-1",
            "NW-12_3",
            "nothing here",
        ] {
            let doc = paragraph(json!([text(input)]));
            assert_eq!(linked(&doc), doc, "{input}");
        }
    }

    #[test]
    fn a_key_in_bold_or_italic_text_keeps_that_mark_and_gains_the_link() {
        for mark in ["strong", "em"] {
            let marks = json!([{ "type": mark }]);
            let doc = paragraph(json!([marked("fix NW-5 now", marks.clone())]));
            let expected = paragraph(json!([
                marked("fix ", marks.clone()),
                marked("NW-5", json!([{ "type": mark }, link_mark("NW-5")])),
                marked(" now", marks),
            ]));
            assert_eq!(linked(&doc), expected, "{mark}");
        }
    }

    #[test]
    fn code_text_and_text_that_is_already_a_link_stay_unchanged() {
        for marks in [
            json!([{ "type": "code" }]),
            json!([{ "type": "link", "attrs": { "href": "https://example.com/other" } }]),
            json!([{ "type": "strong" }, { "type": "code" }]),
        ] {
            let doc = paragraph(json!([marked("NW-123", marks.clone())]));
            assert_eq!(linked(&doc), doc, "{marks}");
        }
    }

    #[test]
    fn text_inside_a_code_block_stays_unchanged() {
        let doc = json!({
            "type": "doc",
            "content": [{ "type": "codeBlock", "content": [text("run NW-123")] }],
        });
        assert_eq!(linked(&doc), doc);
    }

    #[test]
    fn keys_in_nested_structures_are_linked() {
        let doc = json!({
            "type": "doc",
            "content": [
                { "type": "bulletList", "content": [
                    { "type": "listItem", "content": [
                        { "type": "paragraph", "content": [text("NW-1")] },
                    ] },
                ] },
                { "type": "blockquote", "content": [
                    { "type": "paragraph", "content": [text("cf. WEB2-7")] },
                ] },
            ],
        });
        let expected = json!({
            "type": "doc",
            "content": [
                { "type": "bulletList", "content": [
                    { "type": "listItem", "content": [
                        { "type": "paragraph", "content": [key("NW-1")] },
                    ] },
                ] },
                { "type": "blockquote", "content": [
                    { "type": "paragraph", "content": [text("cf. "), key("WEB2-7")] },
                ] },
            ],
        });
        assert_eq!(linked(&doc), expected);
    }

    #[test]
    fn a_key_without_an_address_stays_text() {
        let doc = paragraph(json!([text("NW-123 and WEB2-7")]));
        let mut unchanged = doc.clone();
        link_issue_keys(&mut unchanged, &|_| None);
        assert_eq!(unchanged, doc);

        let mut partly = doc.clone();
        link_issue_keys(&mut partly, &|k| {
            (k == "WEB2-7").then(|| format!("https://example.com/{k}"))
        });
        let expected = paragraph(json!([
            text("NW-123 and "),
            marked(
                "WEB2-7",
                json!([{ "type": "link", "attrs": { "href": "https://example.com/WEB2-7" } }])
            ),
        ]));
        assert_eq!(partly, expected);
    }

    #[test]
    fn mentions_and_hard_breaks_beside_the_text_keep_their_order() {
        let mention = json!({ "type": "mention", "attrs": { "id": "acc-1", "text": "@Ada" } });
        let hard_break = json!({ "type": "hardBreak" });
        let doc = paragraph(json!([
            mention.clone(),
            text(" see NW-123"),
            hard_break.clone(),
            text("WEB2-7"),
        ]));
        let expected = paragraph(json!([
            mention,
            text(" see "),
            key("NW-123"),
            hard_break,
            key("WEB2-7"),
        ]));
        assert_eq!(linked(&doc), expected);
    }
}
