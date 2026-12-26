//! A small tree of XML elements, and the JSON the catalogue keeps of them.

use std::collections::BTreeMap;

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use serde_json::{Map, Value};

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Node {
    pub attrs: Vec<(String, String)>,
    pub text: String,
    pub children: Vec<(String, Node)>,
    /// Which entry of the catalogue it is, while custom data changes it.
    pub row: Option<usize>,
}

impl Node {
    /// Plain elements become strings. Others become objects with `@attribute` and `$text` keys;
    /// repeated children become an array.
    pub fn to_json(&self) -> Value {
        let text = self.text.trim();
        if self.attrs.is_empty() && self.children.is_empty() {
            return Value::String(text.to_string());
        }
        let mut map = Map::new();
        for (k, v) in &self.attrs {
            map.insert(format!("@{k}"), Value::String(v.clone()));
        }
        if !text.is_empty() {
            map.insert("$text".to_string(), Value::String(text.to_string()));
        }
        let mut groups: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
        for (tag, child) in &self.children {
            groups.entry(tag).or_default().push(child.to_json());
        }
        for (tag, mut values) in groups {
            let value = if values.len() == 1 {
                values.remove(0)
            } else {
                Value::Array(values)
            };
            map.insert(tag.to_string(), value);
        }
        Value::Object(map)
    }

    /// The way back from [`Node::to_json`]. The order of children with other tags is lost.
    pub fn from_json(value: &Value) -> Node {
        let mut node = Node::default();
        match value {
            Value::Object(map) => {
                for (key, value) in map {
                    if let Some(attr) = key.strip_prefix('@') {
                        node.attrs.push((attr.to_string(), plain(value)));
                    } else if key == "$text" {
                        node.text = plain(value);
                    } else if let Value::Array(all) = value {
                        let all = all.iter().map(|v| (key.clone(), Node::from_json(v)));
                        node.children.extend(all);
                    } else {
                        node.children.push((key.clone(), Node::from_json(value)));
                    }
                }
            }
            other => node.text = plain(other),
        }
        node
    }

    /// How many elements it is made of.
    pub fn size(&self) -> usize {
        1 + self.children.iter().map(|(_, c)| c.size()).sum::<usize>()
    }

    pub fn child(&self, tag: &str) -> Option<&Node> {
        self.children.iter().find(|(t, _)| t == tag).map(|(_, n)| n)
    }

    pub fn attr(&self, name: &str) -> Option<&str> {
        let found = self.attrs.iter().find(|(n, _)| n == name);
        found.map(|(_, v)| v.as_str())
    }
}

fn plain(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// Data files are far from this deep, and what reads them recurses.
const DEEPEST: usize = 60;

/// The root element. Entities of the document itself are refused.
pub(crate) fn parse_xml(xml: &str) -> Result<Node, String> {
    fn open(e: &BytesStart) -> Result<(String, Node), String> {
        let tag = String::from_utf8_lossy(e.local_name().as_ref()).to_string();
        let mut node = Node::default();
        for a in e.attributes() {
            let a = a.map_err(|e| e.to_string())?;
            let key = String::from_utf8_lossy(a.key.as_ref()).to_string();
            if key.starts_with("xmlns") || key.starts_with("xsi:") {
                continue;
            }
            node.attrs.push((
                key,
                a.unescape_value().map_err(|e| e.to_string())?.to_string(),
            ));
        }
        Ok((tag, node))
    }

    let mut reader = Reader::from_str(xml.trim_start_matches('\u{feff}'));
    let mut stack: Vec<(String, Node)> = vec![(String::new(), Node::default())];
    loop {
        let event = reader
            .read_event()
            .map_err(|e| format!("at byte {}: {e}", reader.error_position()))?;
        // The stack always holds the document node; quick-xml rejects unmatched end tags.
        let top = stack.len() - 1;
        match event {
            Event::Start(_) if top >= DEEPEST => {
                return Err(format!("more than {DEEPEST} elements inside each other"));
            }
            Event::Start(e) => stack.push(open(&e)?),
            Event::Empty(e) => stack[top].1.children.push(open(&e)?),
            Event::End(_) => {
                let done = stack.pop().ok_or("unexpected end tag")?;
                stack
                    .last_mut()
                    .ok_or("unexpected end tag")?
                    .1
                    .children
                    .push(done);
            }
            Event::Text(t) => stack[top]
                .1
                .text
                .push_str(&t.decode().map_err(|e| e.to_string())?),
            Event::CData(t) => stack[top]
                .1
                .text
                .push_str(&t.decode().map_err(|e| e.to_string())?),
            Event::GeneralRef(r) => {
                let name = r.decode().map_err(|e| e.to_string())?;
                let resolved = match r.resolve_char_ref().map_err(|e| e.to_string())? {
                    Some(c) => c.to_string(),
                    None => quick_xml::escape::resolve_predefined_entity(&name)
                        .ok_or_else(|| format!("unknown entity &{name};"))?
                        .to_string(),
                };
                stack[top].1.text.push_str(&resolved);
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if stack.len() != 1 {
        return Err(format!("<{}> is never closed", stack[stack.len() - 1].0));
    }
    let mut document = stack.remove(0).1;
    if document.children.len() != 1 {
        return Err("expected exactly one root element".to_string());
    }
    Ok(document.children.remove(0).1)
}
