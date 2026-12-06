//! NodeSet2.xml → ドメインモデル（`NodeSet`）の読み込み

use std::collections::{BTreeSet, HashMap};
use std::str::FromStr;

use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

use crate::domain::{
    Alias, LocalizedText, NodeBase, NodeClass, NodeId, NodeSet, QualifiedName, Reference,
    UADataType, UAMethod, UANode, UAObject, UAObjectType, UAReferenceType, UAVariable,
    UAVariableType,
};

use super::{validate_non_empty_xml, XmlError};
use crate::domain::defaults;

/// NodeSet2.xml 文字列を `NodeSet` にデシリアライズする。
///
/// 現時点で読み込み対象外の要素（`Value`, `Definition`, `Extensions`, `Models`, `UAView` など）は読み飛ばす。
/// 読み込み時に NodeWeaver のモデルへ取り込めず捨てた内容の一覧
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ReadReport {
    /// 要素名（例: `Value`）、`要素名@属性名`（例: `UAVariable@Historizing`）、
    /// `要素名 (additional locales)` の形式。重複なし・辞書順
    pub dropped: Vec<String>,
}

/// NodeSet2.xml を読み込み、取り込めなかった内容のレポートも返す
pub fn read_nodeset_with_report(xml: &str) -> Result<(NodeSet, ReadReport), XmlError> {
    validate_non_empty_xml(xml)?;
    let mut parser = Parser {
        reader: Reader::from_str(xml),
        set: NodeSet::default(),
        dropped: BTreeSet::new(),
    };
    parser.read_document()?;
    let report = ReadReport {
        dropped: parser.dropped.into_iter().collect(),
    };
    Ok((parser.set, report))
}

pub fn read_nodeset(xml: &str) -> Result<NodeSet, XmlError> {
    read_nodeset_with_report(xml).map(|(set, _)| set)
}

/// ノードクラスごとに NodeWeaver が取り込む属性（NodeId / BrowseName 以外）
fn supported_attributes(class: NodeClass) -> &'static [&'static str] {
    match class {
        NodeClass::Object => &["ParentNodeId", "EventNotifier"],
        NodeClass::Variable => &[
            "ParentNodeId",
            "DataType",
            "ValueRank",
            "ArrayDimensions",
            "AccessLevel",
        ],
        NodeClass::Method => &["ParentNodeId", "Executable"],
        NodeClass::ObjectType | NodeClass::DataType => &["IsAbstract"],
        NodeClass::VariableType => &["DataType", "ValueRank", "ArrayDimensions", "IsAbstract"],
        NodeClass::ReferenceType => &["IsAbstract", "Symmetric"],
    }
}

fn malformed(err: impl std::fmt::Display) -> XmlError {
    XmlError::Malformed(err.to_string())
}

fn unexpected_eof() -> XmlError {
    XmlError::Malformed("unexpected end of document".into())
}

/// 開始タグ（または空要素タグ）の名前と属性
struct Element {
    name: String,
    attributes: HashMap<String, String>,
    is_empty: bool,
}

impl Element {
    fn from_start(start: &BytesStart, is_empty: bool) -> Result<Self, XmlError> {
        let name = String::from_utf8_lossy(start.local_name().as_ref()).into_owned();
        let mut attributes = HashMap::new();
        for attr in start.attributes() {
            let attr = attr.map_err(malformed)?;
            if attr.key.as_namespace_binding().is_some() {
                continue;
            }
            let key = String::from_utf8_lossy(attr.key.local_name().as_ref()).into_owned();
            let value = attr.unescape_value().map_err(malformed)?.into_owned();
            attributes.insert(key, value);
        }
        Ok(Self {
            name,
            attributes,
            is_empty,
        })
    }

    fn optional(&self, attribute: &str) -> Option<&str> {
        self.attributes.get(attribute).map(String::as_str)
    }

    fn required(&self, attribute: &str) -> Result<&str, XmlError> {
        self.optional(attribute)
            .ok_or_else(|| XmlError::MissingAttribute {
                element: self.name.clone(),
                attribute: attribute.into(),
            })
    }

    fn invalid(&self, attribute: &str, value: &str) -> XmlError {
        XmlError::InvalidAttribute {
            element: self.name.clone(),
            attribute: attribute.into(),
            value: value.into(),
        }
    }

    /// 値を変換する。失敗したら、どの要素のどの属性の値かが分かるエラーにする
    fn convert<T, E>(
        &self,
        attribute: &str,
        raw: &str,
        parse: impl FnOnce(&str) -> Result<T, E>,
    ) -> Result<T, XmlError> {
        parse(raw).map_err(|_| self.invalid(attribute, raw))
    }

    fn parsed<T: FromStr>(&self, attribute: &str, default: T) -> Result<T, XmlError> {
        match self.optional(attribute) {
            Some(raw) => raw.trim().parse().map_err(|_| self.invalid(attribute, raw)),
            None => Ok(default),
        }
    }

    /// xs:boolean（`true` / `false` / `1` / `0`）
    fn boolean(&self, attribute: &str, default: bool) -> Result<bool, XmlError> {
        match self.optional(attribute).map(str::trim) {
            None => Ok(default),
            Some("true" | "1") => Ok(true),
            Some("false" | "0") => Ok(false),
            Some(raw) => Err(self.invalid(attribute, raw)),
        }
    }

    fn string_or(&self, attribute: &str, default: &str) -> String {
        self.optional(attribute).unwrap_or(default).to_string()
    }
}

struct Parser<'a> {
    reader: Reader<&'a [u8]>,
    set: NodeSet,
    dropped: BTreeSet<String>,
}

impl Parser<'_> {
    fn next_event(&mut self) -> Result<Event<'_>, XmlError> {
        self.reader.read_event().map_err(malformed)
    }

    fn read_document(&mut self) -> Result<(), XmlError> {
        let root = loop {
            match self.next_event()? {
                Event::Start(e) => break Element::from_start(&e, false)?,
                Event::Empty(e) => break Element::from_start(&e, true)?,
                Event::Eof => return Err(XmlError::UnexpectedRoot("(none)".into())),
                _ => {}
            }
        };
        if root.name != "UANodeSet" {
            return Err(XmlError::UnexpectedRoot(root.name));
        }
        if root.is_empty {
            return Ok(());
        }
        self.for_each_child(|p, child| match child.name.as_str() {
            "NamespaceUris" => p.read_namespace_uris(&child),
            "Aliases" => p.read_aliases(&child),
            name => match NodeClass::from_element_name(name) {
                Some(class) => {
                    let node = p.read_node(class, &child)?;
                    p.set.nodes.push(node);
                    Ok(())
                }
                None => p.drop_element(&child),
            },
        })
    }

    /// 現在の要素の子要素ごとに `f` を呼ぶ。`f` は子要素の内容を読み切る責任を持つ。
    fn for_each_child<F>(&mut self, mut f: F) -> Result<(), XmlError>
    where
        F: FnMut(&mut Self, Element) -> Result<(), XmlError>,
    {
        loop {
            let child = match self.next_event()? {
                Event::Start(e) => Element::from_start(&e, false)?,
                Event::Empty(e) => Element::from_start(&e, true)?,
                Event::End(_) => return Ok(()),
                Event::Eof => return Err(unexpected_eof()),
                _ => continue,
            };
            f(self, child)?;
        }
    }

    /// 取り込まない要素を記録して読み飛ばす
    fn drop_element(&mut self, element: &Element) -> Result<(), XmlError> {
        self.dropped.insert(element.name.clone());
        self.skip(element)
    }

    /// 要素の内容を読み飛ばす
    fn skip(&mut self, element: &Element) -> Result<(), XmlError> {
        if element.is_empty {
            return Ok(());
        }
        let mut depth = 0usize;
        loop {
            match self.next_event()? {
                Event::Start(_) => depth += 1,
                Event::End(_) if depth == 0 => return Ok(()),
                Event::End(_) => depth -= 1,
                Event::Eof => return Err(unexpected_eof()),
                _ => {}
            }
        }
    }

    /// 要素直下のテキスト（CDATA 含む）を前後の空白を除いて返す。子要素は読み飛ばす。
    fn read_text(&mut self, element: &Element) -> Result<String, XmlError> {
        let mut text = String::new();
        if element.is_empty {
            return Ok(text);
        }
        loop {
            match self.next_event()? {
                Event::Text(t) => text.push_str(&t.unescape().map_err(malformed)?),
                Event::CData(c) => {
                    text.push_str(std::str::from_utf8(&c.into_inner()).map_err(malformed)?)
                }
                Event::Start(e) => {
                    let nested = Element::from_start(&e, false)?;
                    self.drop_element(&nested)?;
                }
                Event::End(_) => return Ok(text.trim().to_string()),
                Event::Eof => return Err(unexpected_eof()),
                _ => {}
            }
        }
    }

    fn read_localized_text(&mut self, element: &Element) -> Result<LocalizedText, XmlError> {
        let locale = element
            .optional("Locale")
            .filter(|l| !l.is_empty())
            .map(String::from);
        let text = self.read_text(element)?;
        Ok(LocalizedText { locale, text })
    }

    /// 最初のロケールのみ保持し、2 つ目以降は記録して捨てる
    fn read_first_localized(
        &mut self,
        element: &Element,
        slot: &mut Option<LocalizedText>,
    ) -> Result<(), XmlError> {
        let text = self.read_localized_text(element)?;
        if slot.is_some() {
            self.dropped
                .insert(format!("{} (additional locales)", element.name));
        } else {
            *slot = Some(text);
        }
        Ok(())
    }

    fn read_namespace_uris(&mut self, element: &Element) -> Result<(), XmlError> {
        if element.is_empty {
            return Ok(());
        }
        self.for_each_child(|p, child| {
            if child.name == "Uri" {
                let uri = p.read_text(&child)?;
                p.set.namespace_uris.push(uri);
                Ok(())
            } else {
                p.drop_element(&child)
            }
        })
    }

    fn read_aliases(&mut self, element: &Element) -> Result<(), XmlError> {
        if element.is_empty {
            return Ok(());
        }
        self.for_each_child(|p, child| {
            if child.name != "Alias" {
                return p.drop_element(&child);
            }
            let alias = child.required("Alias")?.to_string();
            let node_id = NodeId::parse(&p.read_text(&child)?)?;
            p.set.aliases.push(Alias { alias, node_id });
            Ok(())
        })
    }

    fn read_references(
        &mut self,
        element: &Element,
        references: &mut Vec<Reference>,
    ) -> Result<(), XmlError> {
        if element.is_empty {
            return Ok(());
        }
        self.for_each_child(|p, child| {
            if child.name != "Reference" {
                return p.drop_element(&child);
            }
            let reference_type = child.required("ReferenceType")?.to_string();
            let is_forward = child.boolean("IsForward", defaults::IS_FORWARD)?;
            let raw_target = p.read_text(&child)?;
            let target = child.convert("target", &raw_target, |raw| p.set.resolve_node_id(raw))?;
            references.push(Reference {
                reference_type,
                is_forward,
                target,
            });
            Ok(())
        })
    }

    fn read_node(&mut self, class: NodeClass, element: &Element) -> Result<UANode, XmlError> {
        let node_id = element.convert("NodeId", element.required("NodeId")?, NodeId::parse)?;
        let browse_name = element.convert(
            "BrowseName",
            element.required("BrowseName")?,
            QualifiedName::parse,
        )?;
        // 空の ParentNodeId は「親なし」とみなす（UA-Nodeset の一部が出力している）
        let parent_node_id = element
            .optional("ParentNodeId")
            .filter(|raw| !raw.trim().is_empty())
            .map(|raw| element.convert("ParentNodeId", raw, |raw| self.set.resolve_node_id(raw)))
            .transpose()?;

        let mut base = NodeBase::new(node_id, browse_name);
        let mut display_name = None;
        let mut inverse_name = None;
        if !element.is_empty {
            self.for_each_child(|p, child| {
                match child.name.as_str() {
                    // 複数ロケールの DisplayName 等は先頭のみ保持し、残りは ReadReport に記録する
                    "DisplayName" => p.read_first_localized(&child, &mut display_name)?,
                    "Description" => p.read_first_localized(&child, &mut base.description)?,
                    "InverseName" => p.read_first_localized(&child, &mut inverse_name)?,
                    "References" => p.read_references(&child, &mut base.references)?,
                    _ => p.drop_element(&child)?,
                }
                Ok(())
            })?;
        }
        if let Some(text) = display_name {
            base.display_name = text;
        }
        let supported = supported_attributes(class);
        for name in element.attributes.keys() {
            if name != "NodeId" && name != "BrowseName" && !supported.contains(&name.as_str()) {
                self.dropped.insert(format!("{}@{name}", element.name));
            }
        }

        let e = element;
        Ok(match class {
            NodeClass::Object => UANode::Object(UAObject {
                base,
                parent_node_id,
                event_notifier: e.parsed("EventNotifier", defaults::EVENT_NOTIFIER)?,
            }),
            NodeClass::Variable => UANode::Variable(UAVariable {
                base,
                parent_node_id,
                data_type: e.string_or("DataType", defaults::DATA_TYPE),
                value_rank: e.parsed("ValueRank", defaults::VALUE_RANK)?,
                array_dimensions: e.optional("ArrayDimensions").map(String::from),
                access_level: e.parsed("AccessLevel", defaults::ACCESS_LEVEL)?,
            }),
            NodeClass::Method => UANode::Method(UAMethod {
                base,
                parent_node_id,
                executable: e.boolean("Executable", defaults::EXECUTABLE)?,
            }),
            NodeClass::ObjectType => UANode::ObjectType(UAObjectType {
                base,
                is_abstract: e.boolean("IsAbstract", defaults::IS_ABSTRACT)?,
            }),
            NodeClass::VariableType => UANode::VariableType(UAVariableType {
                base,
                data_type: e.string_or("DataType", defaults::DATA_TYPE),
                value_rank: e.parsed("ValueRank", defaults::VALUE_RANK)?,
                array_dimensions: e.optional("ArrayDimensions").map(String::from),
                is_abstract: e.boolean("IsAbstract", defaults::IS_ABSTRACT)?,
            }),
            NodeClass::DataType => UANode::DataType(UADataType {
                base,
                is_abstract: e.boolean("IsAbstract", defaults::IS_ABSTRACT)?,
            }),
            NodeClass::ReferenceType => UANode::ReferenceType(UAReferenceType {
                base,
                is_abstract: e.boolean("IsAbstract", defaults::IS_ABSTRACT)?,
                symmetric: e.boolean("Symmetric", defaults::SYMMETRIC)?,
                inverse_name,
            }),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINIMAL: &str = include_str!("../../tests/fixtures/minimal_nodeset2.xml");

    fn wrap(body: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="utf-8"?>
<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">{body}</UANodeSet>"#
        )
    }

    fn reference(reference_type: &str, is_forward: bool, target: &str) -> Reference {
        Reference {
            reference_type: reference_type.into(),
            is_forward,
            target: NodeId::parse(target).unwrap(),
        }
    }

    #[test]
    fn reads_minimal_fixture() {
        let set = read_nodeset(MINIMAL).unwrap();
        assert_eq!(
            set.namespace_uris,
            vec!["http://example.com/NodeWeaver/Sample".to_string()]
        );
        assert!(set.aliases.is_empty());
        assert_eq!(set.nodes.len(), 2);

        let UANode::Object(obj) = &set.nodes[0] else {
            panic!("expected UAObject, got {:?}", set.nodes[0]);
        };
        assert_eq!(obj.base.node_id, NodeId::numeric(1, 1001));
        assert_eq!(obj.base.browse_name, QualifiedName::new(1, "SampleDevice"));
        assert_eq!(obj.base.display_name, LocalizedText::new("SampleDevice"));
        assert_eq!(obj.event_notifier, 0);
        assert_eq!(
            obj.base.references,
            vec![
                reference("Organizes", false, "i=85"),
                reference("HasTypeDefinition", true, "i=58"),
            ]
        );

        let UANode::Variable(var) = &set.nodes[1] else {
            panic!("expected UAVariable, got {:?}", set.nodes[1]);
        };
        assert_eq!(var.base.node_id, NodeId::numeric(1, 1002));
        assert_eq!(var.data_type, "Double");
        assert_eq!(var.value_rank, -1);
        assert_eq!(var.access_level, 1);
        assert_eq!(var.array_dimensions, None);
        assert_eq!(var.parent_node_id, None);
        assert_eq!(
            var.base.references[0],
            reference("HasComponent", false, "ns=1;i=1001")
        );
    }

    #[test]
    fn reads_every_node_class_with_optional_attributes() {
        let xml = wrap(
            r#"
  <Models><Model ModelUri="urn:x"/></Models>
  <UAObjectType NodeId="ns=1;i=1" BrowseName="1:PumpType" IsAbstract="true">
    <DisplayName Locale="en">Pump Type</DisplayName>
    <DisplayName Locale="ja">ポンプ型</DisplayName>
    <Description Locale="en">A pump &amp; motor</Description>
  </UAObjectType>
  <UAVariableType NodeId="ns=1;i=2" BrowseName="1:VT" DataType="i=11" ValueRank="1" ArrayDimensions="3" IsAbstract="1"/>
  <UADataType NodeId="ns=1;i=3" BrowseName="1:DT"><Definition Name="DT"><Field Name="a"/></Definition></UADataType>
  <UAReferenceType NodeId="ns=1;i=4" BrowseName="1:Drives" Symmetric="true">
    <InverseName>DrivenBy</InverseName>
  </UAReferenceType>
  <UAObject NodeId="ns=1;i=5" BrowseName="1:P&amp;1" EventNotifier="5" ParentNodeId="ns=1;i=9"/>
  <UAVariable NodeId="ns=1;i=6" BrowseName="1:Speed" ParentNodeId="ns=1;i=5" ValueRank="-2" AccessLevel="3">
    <Value><Double xmlns="http://opcfoundation.org/UA/2008/02/Types.xsd">1.5</Double></Value>
  </UAVariable>
  <UAMethod NodeId="ns=1;i=7" BrowseName="1:Start" Executable="false"/>
  <UAView NodeId="ns=1;i=8" BrowseName="1:View"><DisplayName>View</DisplayName></UAView>
  <Extensions><Extension><Foo/></Extension></Extensions>
"#,
        );
        let set = read_nodeset(&xml).unwrap();
        let classes: Vec<_> = set.nodes.iter().map(UANode::node_class).collect();
        assert_eq!(
            classes,
            [
                NodeClass::ObjectType,
                NodeClass::VariableType,
                NodeClass::DataType,
                NodeClass::ReferenceType,
                NodeClass::Object,
                NodeClass::Variable,
                NodeClass::Method,
            ]
        );

        let UANode::ObjectType(ot) = &set.nodes[0] else {
            unreachable!()
        };
        assert!(ot.is_abstract);
        assert_eq!(
            ot.base.display_name,
            LocalizedText {
                locale: Some("en".into()),
                text: "Pump Type".into()
            }
        );
        assert_eq!(
            ot.base.description,
            Some(LocalizedText {
                locale: Some("en".into()),
                text: "A pump & motor".into()
            })
        );

        let UANode::VariableType(vt) = &set.nodes[1] else {
            unreachable!()
        };
        assert_eq!(vt.data_type, "i=11");
        assert_eq!(vt.value_rank, 1);
        assert_eq!(vt.array_dimensions.as_deref(), Some("3"));
        assert!(vt.is_abstract);

        let UANode::DataType(dt) = &set.nodes[2] else {
            unreachable!()
        };
        assert!(!dt.is_abstract);
        assert_eq!(dt.base.display_name.text, "DT");

        let UANode::ReferenceType(rt) = &set.nodes[3] else {
            unreachable!()
        };
        assert!(rt.symmetric);
        assert!(!rt.is_abstract);
        assert_eq!(rt.inverse_name, Some(LocalizedText::new("DrivenBy")));

        let UANode::Object(obj) = &set.nodes[4] else {
            unreachable!()
        };
        assert_eq!(obj.base.browse_name, QualifiedName::new(1, "P&1"));
        assert_eq!(obj.event_notifier, 5);
        assert_eq!(obj.parent_node_id, Some(NodeId::numeric(1, 9)));

        let UANode::Variable(var) = &set.nodes[5] else {
            unreachable!()
        };
        assert_eq!(var.data_type, "i=24");
        assert_eq!(var.value_rank, -2);
        assert_eq!(var.access_level, 3);
        assert_eq!(var.parent_node_id, Some(NodeId::numeric(1, 5)));

        let UANode::Method(m) = &set.nodes[6] else {
            unreachable!()
        };
        assert!(!m.executable);
    }

    #[test]
    fn resolves_aliases_in_reference_targets_and_parent_ids() {
        let xml = wrap(
            r#"
  <Aliases>
    <Alias Alias="HasComponent">i=47</Alias>
    <Alias Alias="Root">i=84</Alias>
  </Aliases>
  <UAObject NodeId="ns=1;i=1" BrowseName="1:A" ParentNodeId="Root">
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">Root</Reference>
      <Reference ReferenceType="i=40" IsForward="true"> ns=1;i=2 </Reference>
    </References>
  </UAObject>
"#,
        );
        let set = read_nodeset(&xml).unwrap();
        assert_eq!(set.aliases.len(), 2);
        assert_eq!(set.aliases[0].alias, "HasComponent");
        assert_eq!(set.aliases[0].node_id, NodeId::numeric(0, 47));

        let UANode::Object(obj) = &set.nodes[0] else {
            unreachable!()
        };
        assert_eq!(obj.parent_node_id, Some(NodeId::numeric(0, 84)));
        assert_eq!(
            obj.base.references,
            vec![
                reference("HasComponent", false, "i=84"),
                reference("i=40", true, "ns=1;i=2"),
            ]
        );
    }

    #[test]
    fn accepts_namespace_prefixed_elements_and_cdata() {
        let xml = r#"<ua:UANodeSet xmlns:ua="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <ua:NamespaceUris><ua:Uri><![CDATA[urn:cdata]]></ua:Uri></ua:NamespaceUris>
  <ua:UAObject NodeId="ns=1;i=1" BrowseName="1:A"><!-- comment --><ua:DisplayName>Alpha</ua:DisplayName></ua:UAObject>
</ua:UANodeSet>"#;
        let set = read_nodeset(xml).unwrap();
        assert_eq!(set.namespace_uris, vec!["urn:cdata".to_string()]);
        assert_eq!(set.nodes[0].base().display_name.text, "Alpha");
    }

    #[test]
    fn tolerates_empty_containers_and_unknown_children() {
        let xml = wrap(
            r#"
  <NamespaceUris><Note>ignored</Note><Uri>urn:a</Uri></NamespaceUris>
  <NamespaceUris/>
  <Aliases/>
  <Aliases><Note/><Alias Alias="Obj">i=58</Alias></Aliases>
  <UAObject NodeId="ns=1;i=1" BrowseName="1:A">
    <DisplayName>Al<?pi data?><b>ignored</b>pha</DisplayName>
    <References/>
  </UAObject>
  <UAObject NodeId="ns=1;i=2" BrowseName="1:B">
    <DisplayName/>
    <References><Note/><Reference ReferenceType="HasTypeDefinition">Obj</Reference></References>
  </UAObject>
"#,
        );
        let set = read_nodeset(&xml).unwrap();
        assert_eq!(set.namespace_uris, vec!["urn:a".to_string()]);
        assert_eq!(set.aliases.len(), 1);
        assert_eq!(set.nodes[0].base().display_name.text, "Alpha");
        assert!(set.nodes[0].base().references.is_empty());
        assert_eq!(set.nodes[1].base().display_name.text, "");
        assert_eq!(
            set.nodes[1].base().references,
            vec![reference("HasTypeDefinition", true, "i=58")]
        );
    }

    #[test]
    fn reports_content_that_is_not_preserved() {
        let xml = wrap(
            r#"
  <Models><Model ModelUri="urn:x"/></Models>
  <NamespaceUris><Uri>urn:a</Uri><Note/></NamespaceUris>
  <Aliases><Alias Alias="A">i=1</Alias><Comment/></Aliases>
  <UAObjectType NodeId="ns=1;i=1" BrowseName="1:T" SymbolicName="T" IsAbstract="true">
    <DisplayName Locale="en">T</DisplayName>
    <DisplayName Locale="ja">型</DisplayName>
    <Description>a</Description>
    <Description Locale="ja">b</Description>
    <Documentation>docs</Documentation>
  </UAObjectType>
  <UAVariable NodeId="ns=1;i=2" BrowseName="1:V" Historizing="true" AccessLevel="3" UserAccessLevel="1">
    <DisplayName>V<b>bold</b></DisplayName>
    <References><Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=1</Reference><Extra/></References>
    <Value><Double>1</Double></Value>
  </UAVariable>
  <UAReferenceType NodeId="ns=1;i=3" BrowseName="1:R">
    <InverseName>X</InverseName><InverseName Locale="ja">Y</InverseName>
  </UAReferenceType>
  <UAView NodeId="ns=1;i=4" BrowseName="1:View"/>
  <Extensions/>
"#,
        );
        let (set, report) = read_nodeset_with_report(&xml).unwrap();
        assert_eq!(set, read_nodeset(&xml).unwrap());
        assert_eq!(
            report.dropped,
            [
                "Comment",
                "Description (additional locales)",
                "DisplayName (additional locales)",
                "Documentation",
                "Extensions",
                "Extra",
                "InverseName (additional locales)",
                "Models",
                "Note",
                "UAObjectType@SymbolicName",
                "UAVariable@Historizing",
                "UAVariable@UserAccessLevel",
                "UAView",
                "Value",
                "b",
            ]
        );
    }

    #[test]
    fn reports_nothing_for_fully_supported_files() {
        let (_, report) = read_nodeset_with_report(MINIMAL).unwrap();
        assert_eq!(report, ReadReport::default());

        // ルート要素の属性（名前空間宣言・LastModified など）は対象外
        let xml = r#"<UANodeSet xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" LastModified="2024-01-01T00:00:00Z"/>"#;
        assert!(read_nodeset_with_report(xml).unwrap().1.dropped.is_empty());
        assert_eq!(read_nodeset_with_report(" "), Err(XmlError::EmptyContent));
    }

    #[test]
    fn reads_empty_nodeset() {
        let set = read_nodeset("<UANodeSet/>").unwrap();
        assert_eq!(set, NodeSet::default());
    }

    fn missing(element: &str, attribute: &str) -> XmlError {
        XmlError::MissingAttribute {
            element: element.into(),
            attribute: attribute.into(),
        }
    }

    fn invalid(element: &str, attribute: &str, value: &str) -> XmlError {
        XmlError::InvalidAttribute {
            element: element.into(),
            attribute: attribute.into(),
            value: value.into(),
        }
    }

    #[test]
    fn reports_errors() {
        let cases: Vec<(String, XmlError)> = vec![
            ("  ".into(), XmlError::EmptyContent),
            ("<Foo/>".into(), XmlError::UnexpectedRoot("Foo".into())),
            (
                "<?xml version=\"1.0\"?><!-- only -->".into(),
                XmlError::UnexpectedRoot("(none)".into()),
            ),
            (
                wrap(r#"<UAObject BrowseName="1:A"/>"#),
                missing("UAObject", "NodeId"),
            ),
            (
                wrap(r#"<UAObject NodeId="ns=1;i=1"/>"#),
                missing("UAObject", "BrowseName"),
            ),
            (
                wrap(r#"<UAObject NodeId="bad" BrowseName="1:A"/>"#),
                invalid("UAObject", "NodeId", "bad"),
            ),
            (
                wrap(r#"<UAObject NodeId="i=1" BrowseName="1:"/>"#),
                invalid("UAObject", "BrowseName", "1:"),
            ),
            (
                wrap(r#"<UAMethod NodeId="i=1" BrowseName="A" ParentNodeId="bad"/>"#),
                invalid("UAMethod", "ParentNodeId", "bad"),
            ),
            (
                wrap(r#"<UAVariable NodeId="i=1" BrowseName="A" ValueRank="abc"/>"#),
                invalid("UAVariable", "ValueRank", "abc"),
            ),
            (
                wrap(r#"<UAObjectType NodeId="i=1" BrowseName="A" IsAbstract="yes"/>"#),
                invalid("UAObjectType", "IsAbstract", "yes"),
            ),
            (
                wrap(
                    r#"<UAObject NodeId="i=1" BrowseName="A"><References><Reference IsForward="true">i=2</Reference></References></UAObject>"#,
                ),
                missing("Reference", "ReferenceType"),
            ),
            (
                wrap(
                    r#"<UAObject NodeId="i=1" BrowseName="A"><References><Reference ReferenceType="Organizes">NoSuchAlias</Reference></References></UAObject>"#,
                ),
                invalid("Reference", "target", "NoSuchAlias"),
            ),
            (
                wrap(r#"<Aliases><Alias>i=1</Alias></Aliases>"#),
                missing("Alias", "Alias"),
            ),
        ];
        for (xml, expected) in cases {
            assert_eq!(read_nodeset(&xml), Err(expected), "xml: {xml}");
        }
    }

    #[test]
    fn treats_an_empty_parent_node_id_as_no_parent() {
        // UA-Nodeset の一部（AML など）は親のないノードに ParentNodeId="" を書いている
        let xml = wrap(
            r#"<UAObject NodeId="ns=1;i=1" BrowseName="1:A" ParentNodeId=""/>
  <UAVariable NodeId="ns=1;i=2" BrowseName="1:B" ParentNodeId="  "/>"#,
        );
        let (set, report) = read_nodeset_with_report(&xml).unwrap();
        let parents: Vec<_> = set
            .nodes
            .iter()
            .map(|node| match node {
                UANode::Object(object) => object.parent_node_id.clone(),
                UANode::Variable(variable) => variable.parent_node_id.clone(),
                other => panic!("unexpected node {other:?}"),
            })
            .collect();
        assert_eq!(parents, vec![None, None]);
        assert!(report.dropped.is_empty(), "{:?}", report.dropped);
    }

    #[test]
    fn invalid_values_name_the_element_and_attribute() {
        let err = read_nodeset(&wrap(
            r#"<UAObject NodeId="ns=1;i=1" BrowseName="1:A" ParentNodeId="ns=x;i=1"/>"#,
        ))
        .unwrap_err();
        assert_eq!(
            err.to_string(),
            "<UAObject> has invalid ParentNodeId: ns=x;i=1"
        );
    }

    #[test]
    fn reports_malformed_xml() {
        for xml in [
            "<UANodeSet><UAObject NodeId=\"i=1\" BrowseName=\"A\"></UANodeSet>",
            "<UANodeSet><UAObject NodeId=\"i=1\" BrowseName=\"A\">",
            "<UANodeSet><NamespaceUris><Uri>x",
            "<UANodeSet><Models><Model>",
            "<UANodeSet><UAObject NodeId=\"i=1\" BrowseName=\"A\" NodeId=\"i=2\"/></UANodeSet>",
            "<UANodeSet><NamespaceUris><Uri>&bogus;</Uri></NamespaceUris></UANodeSet>",
        ] {
            assert!(
                matches!(read_nodeset(xml), Err(XmlError::Malformed(_))),
                "xml: {xml} => {:?}",
                read_nodeset(xml)
            );
        }
    }
}
