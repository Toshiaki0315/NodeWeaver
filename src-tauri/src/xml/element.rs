//! 値の XML を読むための簡単な要素木

use quick_xml::events::{BytesCData, Event};
use quick_xml::Reader;

/// 名前空間接頭辞を除いた要素名・子要素・テキストだけの簡単な要素木
#[derive(Debug, Default)]
pub(crate) struct XmlElement {
    pub name: String,
    pub children: Vec<XmlElement>,
    /// 前後の空白を除いたテキスト
    pub text: String,
}

impl XmlElement {
    /// 子要素が `name` の要素 1 つだけのとき、そのテキスト
    pub fn child_text(&self, name: &str) -> Option<String> {
        match self.children.as_slice() {
            [child] if child.name == name => Some(child.text.clone()),
            _ => None,
        }
    }
}

/// XML を要素木として読む。ルート要素が 1 つだけでなければ `None`
pub(crate) fn parse_element(raw: &str) -> Option<XmlElement> {
    let mut reader = Reader::from_str(raw.trim());
    let mut stack: Vec<XmlElement> = Vec::new();
    let mut root = None;
    loop {
        let event = reader.read_event().ok()?;
        let completed = match event {
            Event::Start(start) => {
                stack.push(XmlElement {
                    name: local_name(start.local_name().as_ref())?,
                    ..XmlElement::default()
                });
                None
            }
            Event::Empty(empty) => Some(XmlElement {
                name: local_name(empty.local_name().as_ref())?,
                ..XmlElement::default()
            }),
            Event::End(_) => {
                let mut element = stack.pop()?;
                element.text = element.text.trim().to_string();
                Some(element)
            }
            Event::Text(text) => {
                let text = text.unescape().ok()?;
                match stack.last_mut() {
                    Some(parent) => parent.text.push_str(&text),
                    None if text.trim().is_empty() => {}
                    None => return None,
                }
                None
            }
            Event::CData(data) => {
                stack.last_mut()?.text.push_str(&cdata_text(data)?);
                None
            }
            Event::Eof => return root.filter(|_| stack.is_empty()),
            _ => None,
        };
        if let Some(element) = completed {
            match stack.last_mut() {
                Some(parent) => parent.children.push(element),
                None if root.is_none() => root = Some(element),
                None => return None,
            }
        }
    }
}

/// CDATA の中身（エスケープは解かない）
pub(super) fn cdata_text(data: BytesCData<'_>) -> Option<String> {
    String::from_utf8(data.into_inner().into_owned()).ok()
}

fn local_name(bytes: &[u8]) -> Option<String> {
    std::str::from_utf8(bytes).ok().map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_cdata_as_text_without_unescaping() {
        let element =
            parse_element("<A><B><![CDATA[Speed]]></B><C>a&amp;<![CDATA[b&amp;<c>]]></C></A>")
                .unwrap();
        let texts: Vec<&str> = element.children.iter().map(|c| c.text.as_str()).collect();
        assert_eq!(texts, ["Speed", "a&b&amp;<c>"]);
        // ルート要素の外の CDATA は XML として正しくない
        assert!(parse_element("<A/><![CDATA[x]]>").is_none());
    }
}
