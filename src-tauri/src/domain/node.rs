//! OPC UA ノードのドメインモデル（NodeSet2.xml の UANode 系要素に対応）

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::{DomainError, NodeId};

/// `QualifiedName`（`<ns>:<name>`、ns=0 のときは `<name>` のみ）
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct QualifiedName {
    pub namespace_index: u16,
    pub name: String,
}

impl QualifiedName {
    pub fn new(namespace_index: u16, name: impl Into<String>) -> Self {
        Self {
            namespace_index,
            name: name.into(),
        }
    }

    /// `"1:Name"` / `"Name"` をパースする。数値でない接頭辞はコロンごと名前として扱う。
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let invalid = || DomainError::InvalidQualifiedName(raw.to_string());
        let (namespace_index, name) = match raw.split_once(':') {
            Some((ns, name)) if !ns.is_empty() && ns.bytes().all(|b| b.is_ascii_digit()) => {
                (ns.parse::<u16>().map_err(|_| invalid())?, name)
            }
            _ => (0, raw),
        };
        if name.trim().is_empty() {
            return Err(invalid());
        }
        Ok(Self::new(namespace_index, name))
    }
}

impl fmt::Display for QualifiedName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.namespace_index != 0 {
            write!(f, "{}:", self.namespace_index)?;
        }
        f.write_str(&self.name)
    }
}

impl Serialize for QualifiedName {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for QualifiedName {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Self::parse(&raw).map_err(serde::de::Error::custom)
    }
}

/// `LocalizedText`
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalizedText {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
    pub text: String,
}

impl LocalizedText {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            locale: None,
            text: text.into(),
        }
    }
}

/// ノードが持つ参照（Reference 要素）
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reference {
    /// 参照型（Alias 名 または NodeId 文字列。NodeSet2.xml の表記を保持）
    pub reference_type: String,
    pub is_forward: bool,
    pub target: NodeId,
}

/// 全ノードクラス共通の属性
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeBase {
    pub node_id: NodeId,
    pub browse_name: QualifiedName,
    pub display_name: LocalizedText,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<LocalizedText>,
    pub references: Vec<Reference>,
}

impl NodeBase {
    /// DisplayName を BrowseName の名前部分で初期化して生成する
    pub fn new(node_id: NodeId, browse_name: QualifiedName) -> Self {
        let display_name = LocalizedText::new(browse_name.name.clone());
        Self {
            node_id,
            browse_name,
            display_name,
            description: None,
            references: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UAObject {
    #[serde(flatten)]
    pub base: NodeBase,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_node_id: Option<NodeId>,
    pub event_notifier: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UAVariable {
    #[serde(flatten)]
    pub base: NodeBase,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_node_id: Option<NodeId>,
    /// データ型（Alias 名 または NodeId 文字列）
    pub data_type: String,
    pub value_rank: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub array_dimensions: Option<String>,
    pub access_level: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UAMethod {
    #[serde(flatten)]
    pub base: NodeBase,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_node_id: Option<NodeId>,
    pub executable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UAObjectType {
    #[serde(flatten)]
    pub base: NodeBase,
    pub is_abstract: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UAVariableType {
    #[serde(flatten)]
    pub base: NodeBase,
    pub data_type: String,
    pub value_rank: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub array_dimensions: Option<String>,
    pub is_abstract: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UADataType {
    #[serde(flatten)]
    pub base: NodeBase,
    pub is_abstract: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UAReferenceType {
    #[serde(flatten)]
    pub base: NodeBase,
    pub is_abstract: bool,
    pub symmetric: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inverse_name: Option<LocalizedText>,
}

/// NodeSet2.xml の要素名に対応するノードクラス
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NodeClass {
    Object,
    Variable,
    Method,
    ObjectType,
    VariableType,
    DataType,
    ReferenceType,
}

impl NodeClass {
    pub const ALL: [NodeClass; 7] = [
        NodeClass::Object,
        NodeClass::Variable,
        NodeClass::Method,
        NodeClass::ObjectType,
        NodeClass::VariableType,
        NodeClass::DataType,
        NodeClass::ReferenceType,
    ];

    /// NodeSet2.xml の要素名（例: `UAObject`）
    pub fn element_name(self) -> &'static str {
        match self {
            NodeClass::Object => "UAObject",
            NodeClass::Variable => "UAVariable",
            NodeClass::Method => "UAMethod",
            NodeClass::ObjectType => "UAObjectType",
            NodeClass::VariableType => "UAVariableType",
            NodeClass::DataType => "UADataType",
            NodeClass::ReferenceType => "UAReferenceType",
        }
    }

    pub fn from_element_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.element_name() == name)
    }
}

/// 任意のノードクラスのノード
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "nodeClass")]
pub enum UANode {
    Object(UAObject),
    Variable(UAVariable),
    Method(UAMethod),
    ObjectType(UAObjectType),
    VariableType(UAVariableType),
    DataType(UADataType),
    ReferenceType(UAReferenceType),
}

impl UANode {
    pub fn node_class(&self) -> NodeClass {
        match self {
            UANode::Object(_) => NodeClass::Object,
            UANode::Variable(_) => NodeClass::Variable,
            UANode::Method(_) => NodeClass::Method,
            UANode::ObjectType(_) => NodeClass::ObjectType,
            UANode::VariableType(_) => NodeClass::VariableType,
            UANode::DataType(_) => NodeClass::DataType,
            UANode::ReferenceType(_) => NodeClass::ReferenceType,
        }
    }

    pub fn base(&self) -> &NodeBase {
        match self {
            UANode::Object(n) => &n.base,
            UANode::Variable(n) => &n.base,
            UANode::Method(n) => &n.base,
            UANode::ObjectType(n) => &n.base,
            UANode::VariableType(n) => &n.base,
            UANode::DataType(n) => &n.base,
            UANode::ReferenceType(n) => &n.base,
        }
    }

    pub fn base_mut(&mut self) -> &mut NodeBase {
        match self {
            UANode::Object(n) => &mut n.base,
            UANode::Variable(n) => &mut n.base,
            UANode::Method(n) => &mut n.base,
            UANode::ObjectType(n) => &mut n.base,
            UANode::VariableType(n) => &mut n.base,
            UANode::DataType(n) => &mut n.base,
            UANode::ReferenceType(n) => &mut n.base,
        }
    }

    pub fn node_id(&self) -> &NodeId {
        &self.base().node_id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base(id: u32, name: &str) -> NodeBase {
        NodeBase::new(NodeId::numeric(1, id), QualifiedName::new(1, name))
    }

    fn sample_nodes() -> Vec<UANode> {
        vec![
            UANode::Object(UAObject {
                base: base(1, "Obj"),
                parent_node_id: None,
                event_notifier: 0,
            }),
            UANode::Variable(UAVariable {
                base: base(2, "Var"),
                parent_node_id: Some(NodeId::numeric(1, 1)),
                data_type: "Double".into(),
                value_rank: -1,
                array_dimensions: None,
                access_level: 1,
            }),
            UANode::Method(UAMethod {
                base: base(3, "Meth"),
                parent_node_id: None,
                executable: true,
            }),
            UANode::ObjectType(UAObjectType {
                base: base(4, "ObjType"),
                is_abstract: false,
            }),
            UANode::VariableType(UAVariableType {
                base: base(5, "VarType"),
                data_type: "i=24".into(),
                value_rank: -2,
                array_dimensions: None,
                is_abstract: true,
            }),
            UANode::DataType(UADataType {
                base: base(6, "DT"),
                is_abstract: false,
            }),
            UANode::ReferenceType(UAReferenceType {
                base: base(7, "RefType"),
                is_abstract: false,
                symmetric: false,
                inverse_name: Some(LocalizedText::new("InverseOf")),
            }),
        ]
    }

    #[test]
    fn qualified_name_parses_with_and_without_namespace() {
        assert_eq!(
            QualifiedName::parse("1:SampleDevice").unwrap(),
            QualifiedName::new(1, "SampleDevice")
        );
        assert_eq!(
            QualifiedName::parse("Objects").unwrap(),
            QualifiedName::new(0, "Objects")
        );
        // 名前部分にコロンを含む場合は最初のコロンのみ区切りとみなす
        assert_eq!(
            QualifiedName::parse("2:a:b").unwrap(),
            QualifiedName::new(2, "a:b")
        );
        // 数値でない接頭辞は名前の一部
        assert_eq!(
            QualifiedName::parse("urn:x").unwrap(),
            QualifiedName::new(0, "urn:x")
        );
    }

    #[test]
    fn qualified_name_rejects_invalid() {
        for raw in ["", "   ", "1:", "70000:Name"] {
            assert_eq!(
                QualifiedName::parse(raw),
                Err(DomainError::InvalidQualifiedName(raw.to_string())),
                "input: {raw:?}"
            );
        }
    }

    #[test]
    fn qualified_name_formats_omitting_namespace_zero() {
        assert_eq!(QualifiedName::new(0, "Objects").to_string(), "Objects");
        assert_eq!(QualifiedName::new(3, "Pump").to_string(), "3:Pump");
    }

    #[test]
    fn qualified_name_serde_uses_string_representation() {
        let name = QualifiedName::new(2, "Pump");
        assert_eq!(serde_json::to_string(&name).unwrap(), "\"2:Pump\"");
        assert_eq!(
            serde_json::from_str::<QualifiedName>("\"Objects\"").unwrap(),
            QualifiedName::new(0, "Objects")
        );
        let err = serde_json::from_str::<QualifiedName>("\"1:\"").unwrap_err();
        assert!(err.to_string().contains("Invalid QualifiedName format: 1:"));
        assert!(serde_json::from_str::<QualifiedName>("7").is_err());
    }

    #[test]
    fn node_base_defaults_display_name_from_browse_name() {
        let b = base(10, "Motor");
        assert_eq!(b.display_name, LocalizedText::new("Motor"));
        assert_eq!(b.display_name.locale, None);
        assert_eq!(b.description, None);
        assert!(b.references.is_empty());
    }

    #[test]
    fn node_class_element_names_round_trip() {
        let names: Vec<_> = NodeClass::ALL.iter().map(|c| c.element_name()).collect();
        assert_eq!(
            names,
            [
                "UAObject",
                "UAVariable",
                "UAMethod",
                "UAObjectType",
                "UAVariableType",
                "UADataType",
                "UAReferenceType"
            ]
        );
        for class in NodeClass::ALL {
            assert_eq!(
                NodeClass::from_element_name(class.element_name()),
                Some(class)
            );
        }
        assert_eq!(NodeClass::from_element_name("UAView"), None);
    }

    #[test]
    fn ua_node_exposes_common_base_for_every_class() {
        let mut nodes = sample_nodes();
        for (i, (node, class)) in nodes.iter_mut().zip(NodeClass::ALL).enumerate() {
            assert_eq!(node.node_class(), class);
            assert_eq!(node.node_id(), &NodeId::numeric(1, i as u32 + 1));
            node.base_mut().display_name = LocalizedText::new("Renamed");
            assert_eq!(node.base().display_name.text, "Renamed");
        }
    }

    #[test]
    fn ua_node_serializes_with_node_class_tag_and_camel_case() {
        let node = &sample_nodes()[1];
        let json = serde_json::to_value(node).unwrap();
        assert_eq!(json["nodeClass"], "Variable");
        assert_eq!(json["nodeId"], "ns=1;i=2");
        assert_eq!(json["browseName"], "1:Var");
        assert_eq!(json["displayName"]["text"], "Var");
        assert_eq!(json["parentNodeId"], "ns=1;i=1");
        assert_eq!(json["dataType"], "Double");
        assert!(json.get("description").is_none());

        for node in sample_nodes() {
            let json = serde_json::to_string(&node).unwrap();
            let back: UANode = serde_json::from_str(&json).unwrap();
            assert_eq!(back, node);
        }
    }
}
