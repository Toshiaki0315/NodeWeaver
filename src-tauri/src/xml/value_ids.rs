//! `Value` の XML の中の NodeId・名前空間の番号の読み替え

use quick_xml::events::Event;
use quick_xml::Reader;

use super::element::cdata_text;
use super::variant::escape;
use crate::domain::NodeId;

/// Value の中の NodeId・名前空間の番号の読み替え方
pub trait IdMapper {
    fn node_id(&mut self, id: &NodeId) -> NodeId;
    fn namespace(&mut self, index: u16) -> u16;
}

/// Value の XML の `Identifier`（NodeId・ExpandedNodeId の中身）と `NamespaceIndex`（QualifiedName）を
/// `mapper` で読み替える。それ以外の部分は書かれたまま残す。XML として読めなければそのまま返す
pub fn map_value_ids(raw: &str, mapper: &mut impl IdMapper) -> String {
    match replacements(raw, mapper) {
        Some(replacements) => {
            let mut out = String::with_capacity(raw.len());
            let mut copied = 0;
            for (range, text) in replacements {
                out.push_str(&raw[copied..range.start]);
                out.push_str(&text);
                copied = range.end;
            }
            out.push_str(&raw[copied..]);
            out
        }
        None => raw.to_string(),
    }
}

/// 書き換える範囲（元の XML の位置）と新しいテキスト。XML として読めなければ `None`
fn replacements(
    raw: &str,
    mapper: &mut impl IdMapper,
) -> Option<Vec<(std::ops::Range<usize>, String)>> {
    let mut reader = Reader::from_str(raw);
    let mut open: Vec<Vec<u8>> = Vec::new();
    let mut replacements = Vec::new();
    loop {
        let start = usize::try_from(reader.buffer_position()).ok()?;
        let value = match reader.read_event().ok()? {
            Event::Start(element) => {
                open.push(element.local_name().as_ref().to_vec());
                continue;
            }
            Event::End(_) => {
                open.pop();
                continue;
            }
            Event::Text(text) => text.unescape().ok()?.into_owned(),
            Event::CData(data) => cdata_text(data)?,
            Event::Eof => break,
            _ => continue,
        };
        let mapped = match open.last().map(Vec::as_slice) {
            Some(b"Identifier") => mapped_node_id(value.trim(), mapper),
            Some(b"NamespaceIndex") => mapped_namespace(value.trim(), mapper),
            _ => None,
        };
        if let Some(mapped) = mapped {
            let end = usize::try_from(reader.buffer_position()).ok()?;
            replacements.push((start..end, escape(&mapped)));
        }
    }
    open.is_empty().then_some(replacements)
}

/// 読み替えて変わる NodeId なら、その文字列
fn mapped_node_id(text: &str, mapper: &mut impl IdMapper) -> Option<String> {
    let id = NodeId::parse(text).ok()?;
    let mapped = mapper.node_id(&id);
    (mapped != id).then(|| mapped.to_string())
}

fn mapped_namespace(text: &str, mapper: &mut impl IdMapper) -> Option<String> {
    let index = text.parse::<u16>().ok()?;
    let mapped = mapper.namespace(index);
    (mapped != index).then(|| mapped.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ns=1 → ns=3、ns=1;i=5 は ns=3;i=105 に読み替える
    struct Shift;

    impl IdMapper for Shift {
        fn node_id(&mut self, id: &NodeId) -> NodeId {
            if *id == NodeId::numeric(1, 5) {
                return NodeId::numeric(3, 105);
            }
            NodeId {
                namespace_index: self.namespace(id.namespace_index),
                identifier: id.identifier.clone(),
            }
        }

        fn namespace(&mut self, index: u16) -> u16 {
            if index == 1 {
                3
            } else {
                index
            }
        }
    }

    #[test]
    fn maps_node_ids_and_namespace_indexes() {
        let raw = r#"<ExtensionObject xmlns="http://opcfoundation.org/UA/2008/02/Types.xsd">
  <TypeId><Identifier>ns=1;i=5</Identifier></TypeId>
  <Body>
    <Mapping xmlns="urn:source">
      <Target><Identifier>ns=1;s=Valve &amp; Pump</Identifier></Target>
      <Standard><Identifier>i=85</Identifier></Standard>
      <Name><NamespaceIndex>1</NamespaceIndex><Name>Flow</Name></Name>
    </Mapping>
  </Body>
</ExtensionObject>"#;
        let expected = raw
            .replace(
                "<Identifier>ns=1;i=5</Identifier>",
                "<Identifier>ns=3;i=105</Identifier>",
            )
            .replace(
                "<Identifier>ns=1;s=Valve &amp; Pump</Identifier>",
                "<Identifier>ns=3;s=Valve &amp; Pump</Identifier>",
            )
            .replace(
                "<NamespaceIndex>1</NamespaceIndex>",
                "<NamespaceIndex>3</NamespaceIndex>",
            );
        assert_eq!(map_value_ids(raw, &mut Shift), expected);
    }

    #[test]
    fn maps_prefixed_elements_and_lists() {
        let raw = r#"<uax:ListOfNodeId xmlns:uax="http://opcfoundation.org/UA/2008/02/Types.xsd"><uax:NodeId><uax:Identifier> ns=1;i=7 </uax:Identifier></uax:NodeId><uax:NodeId><uax:Identifier>i=58</uax:Identifier></uax:NodeId></uax:ListOfNodeId>"#;
        assert_eq!(
            map_value_ids(raw, &mut Shift),
            raw.replace(" ns=1;i=7 ", "ns=3;i=7")
        );
    }

    #[test]
    fn keeps_values_without_ids_or_that_cannot_be_read() {
        let mut mapper = Shift;
        for raw in [
            "<Double>1.5</Double>",
            "<Identifier>not a node id</Identifier>",
            "<NamespaceIndex>x</NamespaceIndex>",
            "<ExpandedNodeId><Identifier>nsu=urn:x;i=1</Identifier></ExpandedNodeId>",
            "<Broken><Identifier>ns=1;i=5</Identifier>",
        ] {
            assert_eq!(map_value_ids(raw, &mut mapper), raw, "{raw}");
        }
    }

    #[test]
    fn maps_ids_written_as_cdata() {
        assert_eq!(
            map_value_ids(
                "<A><Identifier><![CDATA[ns=1;s=a&b]]></Identifier><NamespaceIndex><![CDATA[1]]></NamespaceIndex><Text><![CDATA[1]]></Text></A>",
                &mut Shift
            ),
            "<A><Identifier>ns=3;s=a&amp;b</Identifier><NamespaceIndex>3</NamespaceIndex><Text><![CDATA[1]]></Text></A>"
        );
    }
}
