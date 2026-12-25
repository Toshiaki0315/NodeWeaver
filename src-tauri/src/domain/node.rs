//! OPC UA ノードのドメインモデル（NodeSet2.xml の UANode 系要素に対応）

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::{DataTypeDefinition, DomainError, NodeId};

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

/// NodeWeaver のモデルに対応する項目がなく、NodeSet2.xml の表記のまま保持する内容
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct XmlExtras {
    /// 未対応の属性（接頭辞付きの属性名, エスケープ解除済みの値）。出現順
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attributes: Vec<(String, String)>,
    /// 未対応の子要素（開始タグから終了タグまでの XML 文字列そのまま）。出現順
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub elements: Vec<String>,
}

impl XmlExtras {
    pub fn is_empty(&self) -> bool {
        self.attributes.is_empty() && self.elements.is_empty()
    }
}

/// ノードの公開状態（`ReleaseStatus` 属性）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ReleaseStatus {
    #[default]
    Released,
    Draft,
    Deprecated,
}

impl ReleaseStatus {
    pub const ALL: [ReleaseStatus; 3] = [
        ReleaseStatus::Released,
        ReleaseStatus::Draft,
        ReleaseStatus::Deprecated,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            ReleaseStatus::Released => "Released",
            ReleaseStatus::Draft => "Draft",
            ReleaseStatus::Deprecated => "Deprecated",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.as_str() == raw.trim())
    }

    pub fn is_released(&self) -> bool {
        *self == ReleaseStatus::Released
    }
}

impl fmt::Display for ReleaseStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// ロールごとの権限（`RolePermission` 要素）
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RolePermission {
    /// ロール（Alias 名 または NodeId 文字列。NodeSet2.xml の表記を保持）
    pub role_id: String,
    /// 権限ビットマスク（`PermissionType`）
    pub permissions: u32,
}

fn is_zero(value: &u32) -> bool {
    *value == 0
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
    /// 2 つ目以降のロケールの DisplayName（翻訳）
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub additional_display_names: Vec<LocalizedText>,
    /// 2 つ目以降のロケールの Description（翻訳）
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub additional_descriptions: Vec<LocalizedText>,
    /// コード生成用の名前（`SymbolicName` 属性）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbolic_name: Option<String>,
    #[serde(default, skip_serializing_if = "ReleaseStatus::is_released")]
    pub release_status: ReleaseStatus,
    /// `Category` 要素（出現順）
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub categories: Vec<String>,
    /// `Documentation` 要素（仕様書へのリンクなど）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub documentation: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub role_permissions: Vec<RolePermission>,
    /// クライアントが書き換えられる属性のビットマスク（`WriteMask` 属性）
    #[serde(default, skip_serializing_if = "is_zero")]
    pub write_mask: u32,
    /// 今のユーザーが書き換えられる属性のビットマスク（`UserWriteMask` 属性）
    #[serde(default, skip_serializing_if = "is_zero")]
    pub user_write_mask: u32,
    /// 通信に求める保護のビットマスク（`AccessRestrictions` 属性）。無ければ名前空間の既定に従う
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access_restrictions: Option<u16>,
    /// 未対応の属性・子要素（`Extensions` など）
    #[serde(default, skip_serializing_if = "XmlExtras::is_empty")]
    pub extras: XmlExtras,
    /// ノードの要素の直前にあったコメント（`<!--` から `-->` まで）。出現順
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<String>,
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
            additional_display_names: Vec::new(),
            additional_descriptions: Vec::new(),
            symbolic_name: None,
            release_status: ReleaseStatus::default(),
            categories: Vec::new(),
            documentation: None,
            role_permissions: Vec::new(),
            write_mask: 0,
            user_write_mask: 0,
            access_restrictions: None,
            extras: XmlExtras::default(),
            comments: Vec::new(),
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
    /// 上位のビットは AccessLevelEx（NonatomicRead・WriteFullArrayOnly など）
    pub access_level: u32,
    #[serde(default = "default_access_level")]
    pub user_access_level: u32,
    #[serde(default)]
    pub historizing: bool,
    /// サーバーが値を取り込める最短の間隔（ミリ秒。`MinimumSamplingInterval` 属性の表記のまま）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minimum_sampling_interval: Option<String>,
    /// `Value` 要素の内容（Variant の XML 表現そのまま。前後の空白は除く）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}

fn default_access_level() -> u32 {
    super::defaults::ACCESS_LEVEL
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UAMethod {
    #[serde(flatten)]
    pub base: NodeBase,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_node_id: Option<NodeId>,
    pub executable: bool,
    /// インスタンス化元の型定義上の Method（`MethodDeclarationId` 属性）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method_declaration_id: Option<NodeId>,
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
    /// `Value` 要素の内容（既定値。Variant の XML 表現そのまま）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UADataType {
    #[serde(flatten)]
    pub base: NodeBase,
    pub is_abstract: bool,
    /// 構造体・列挙型のフィールド定義（`Definition` 要素）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub definition: Option<DataTypeDefinition>,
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
    /// 2 つ目以降のロケールの InverseName（翻訳）
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub additional_inverse_names: Vec<LocalizedText>,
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

    /// 型のノードクラス（ObjectType・VariableType・DataType・ReferenceType）か
    pub fn is_type(self) -> bool {
        matches!(
            self,
            NodeClass::ObjectType
                | NodeClass::VariableType
                | NodeClass::DataType
                | NodeClass::ReferenceType
        )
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
    /// 型のノード（ObjectType・VariableType・DataType・ReferenceType）か
    pub fn is_type(&self) -> bool {
        self.node_class().is_type()
    }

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
                user_access_level: 1,
                historizing: false,
                minimum_sampling_interval: None,
                value: None,
            }),
            UANode::Method(UAMethod {
                base: base(3, "Meth"),
                parent_node_id: None,
                executable: true,
                method_declaration_id: None,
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
                value: None,
            }),
            UANode::DataType(UADataType {
                base: base(6, "DT"),
                is_abstract: false,
                definition: None,
            }),
            UANode::ReferenceType(UAReferenceType {
                base: base(7, "RefType"),
                is_abstract: false,
                symmetric: false,
                inverse_name: Some(LocalizedText::new("InverseOf")),
                additional_inverse_names: Vec::new(),
            }),
        ]
    }

    #[test]
    fn tells_types_from_instances() {
        let types: Vec<NodeClass> = sample_nodes()
            .iter()
            .filter(|node| node.is_type())
            .map(UANode::node_class)
            .collect();
        assert_eq!(
            types,
            [
                NodeClass::ObjectType,
                NodeClass::VariableType,
                NodeClass::DataType,
                NodeClass::ReferenceType,
            ]
        );
        assert!(NodeClass::DataType.is_type());
        assert!(!NodeClass::Method.is_type());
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
    fn release_status_parses_formats_and_defaults_to_released() {
        for status in ReleaseStatus::ALL {
            assert_eq!(ReleaseStatus::parse(status.as_str()), Some(status));
            assert_eq!(status.to_string(), status.as_str());
        }
        assert_eq!(ReleaseStatus::parse(" Draft "), Some(ReleaseStatus::Draft));
        assert_eq!(ReleaseStatus::parse("draft"), None);
        assert_eq!(ReleaseStatus::default(), ReleaseStatus::Released);
        assert!(ReleaseStatus::Released.is_released());
        assert!(!ReleaseStatus::Deprecated.is_released());
    }

    #[test]
    fn new_node_fields_are_omitted_from_json_when_empty_and_default_when_missing() {
        let json = serde_json::to_value(&sample_nodes()[1]).unwrap();
        for key in [
            "symbolicName",
            "releaseStatus",
            "categories",
            "documentation",
            "rolePermissions",
            "extras",
            "additionalDisplayNames",
            "additionalDescriptions",
            "value",
        ] {
            assert!(json.get(key).is_none(), "{key} should be omitted: {json}");
        }

        let json = r#"{"nodeClass":"Variable","nodeId":"ns=1;i=2","browseName":"1:Var",
            "displayName":{"text":"Var"},"references":[],"dataType":"Double",
            "valueRank":-1,"accessLevel":3}"#;
        let UANode::Variable(var) = serde_json::from_str::<UANode>(json).unwrap() else {
            unreachable!()
        };
        assert_eq!(var.user_access_level, 1);
        assert!(!var.historizing);
        assert_eq!(var.base.release_status, ReleaseStatus::Released);
        assert!(var.base.extras.is_empty());

        let mut node = sample_nodes()[1].clone();
        let base = node.base_mut();
        base.release_status = ReleaseStatus::Deprecated;
        base.role_permissions.push(RolePermission {
            role_id: "i=15656".into(),
            permissions: 3,
        });
        base.extras
            .attributes
            .push(("WriteMask".into(), "4".into()));
        let json = serde_json::to_value(&node).unwrap();
        assert_eq!(json["releaseStatus"], "Deprecated");
        assert_eq!(json["rolePermissions"][0]["roleId"], "i=15656");
        assert_eq!(json["extras"]["attributes"][0][0], "WriteMask");
        assert_eq!(serde_json::from_value::<UANode>(json).unwrap(), node);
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
