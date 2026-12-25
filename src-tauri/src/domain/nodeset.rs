//! NodeSet（NodeSet2.xml 1 ファイル分の情報モデル）

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::reference_type::is_reference_type;
use super::standard_ids::HAS_TYPE_DEFINITION_ID;
use super::{DomainError, NodeId, RolePermission, UANode, XmlExtras, OPC_UA_NAMESPACE_URI};

/// `<Aliases>` 内の `<Alias Alias="...">NodeId</Alias>`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Alias {
    pub alias: String,
    pub node_id: NodeId,
}

/// `<Models>` 内の `<Model>`（およびその `<RequiredModel>`）
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelTableEntry {
    pub model_uri: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xml_schema_uri: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// xs:dateTime の表記のまま保持する
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub publication_date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_version: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub role_permissions: Vec<RolePermission>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub required_models: Vec<ModelTableEntry>,
    /// 未対応の属性（`AccessRestrictions` など）・子要素
    #[serde(default, skip_serializing_if = "XmlExtras::is_empty")]
    pub extras: XmlExtras,
}

impl ModelTableEntry {
    pub fn new(model_uri: impl Into<String>) -> Self {
        Self {
            model_uri: model_uri.into(),
            xml_schema_uri: None,
            version: None,
            publication_date: None,
            model_version: None,
            role_permissions: Vec::new(),
            required_models: Vec::new(),
            extras: XmlExtras::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeSet {
    pub namespace_uris: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub models: Vec<ModelTableEntry>,
    pub aliases: Vec<Alias>,
    pub nodes: Vec<UANode>,
    /// ルート要素の未対応の属性（`LastModified`、名前空間宣言など）と、
    /// 未対応の要素（`Extensions`, `ServerUris`, `UAView` など）
    #[serde(default, skip_serializing_if = "XmlExtras::is_empty")]
    pub extras: XmlExtras,
    /// ルート要素より前にあったコメント（ライセンスの表記など）と処理命令。XML の表記のまま、出現順
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<String>,
}

impl NodeSet {
    /// Alias 名なら対応する NodeId を、そうでなければ NodeId 文字列としてパースした結果を返す
    pub fn resolve_node_id(&self, raw: &str) -> Result<NodeId, DomainError> {
        let key = raw.trim();
        match self.aliases.iter().find(|a| a.alias == key) {
            Some(alias) => Ok(alias.node_id.clone()),
            None => NodeId::parse(raw),
        }
    }

    pub fn find_node(&self, node_id: &NodeId) -> Option<&UANode> {
        self.nodes.iter().find(|n| n.node_id() == node_id)
    }

    /// `node_id` の書き方。Alias があればその名前、無ければ NodeId の表記
    pub fn alias_or_node_id(&self, node_id: &NodeId) -> String {
        self.aliases
            .iter()
            .find(|alias| alias.node_id == *node_id)
            .map_or_else(|| node_id.to_string(), |alias| alias.alias.clone())
    }

    /// `node` の TypeDefinition（順方向の HasTypeDefinition の参照先。Alias・NodeId 表記を問わない）
    pub fn type_definition(&self, node: &UANode) -> Option<NodeId> {
        node.base()
            .references
            .iter()
            .find(|r| {
                r.is_forward && is_reference_type(self, &r.reference_type, HAS_TYPE_DEFINITION_ID)
            })
            .map(|r| r.target.clone())
    }

    /// NamespaceUris に書かれた、名前空間番号 `index`（1 から）の URI
    pub fn namespace_uri(&self, index: u16) -> Option<&str> {
        let position = usize::from(index.checked_sub(1)?);
        self.namespace_uris.get(position).map(String::as_str)
    }

    /// 名前空間番号 `index` の URI（0 は OPC UA の名前空間。NamespaceUris に無ければ "ns=番号"）
    pub fn namespace_uri_text(&self, index: u16) -> String {
        match index {
            0 => OPC_UA_NAMESPACE_URI.to_string(),
            _ => self
                .namespace_uri(index)
                .map_or_else(|| format!("ns={index}"), str::to_string),
        }
    }

    /// NodeId から `nodes` での位置への索引（同じ NodeId が複数あれば、`find_node` と同じく最初のもの）
    pub fn node_positions(&self) -> HashMap<&NodeId, usize> {
        let mut positions = HashMap::with_capacity(self.nodes.len());
        for (position, node) in self.nodes.iter().enumerate() {
            positions.entry(node.node_id()).or_insert(position);
        }
        positions
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{NodeBase, QualifiedName, Reference, UAObject};

    fn nodeset() -> NodeSet {
        NodeSet {
            namespace_uris: vec!["urn:test".into()],
            aliases: vec![Alias {
                alias: "HasComponent".into(),
                node_id: NodeId::numeric(0, 47),
            }],
            nodes: vec![UANode::Object(UAObject {
                base: NodeBase::new(NodeId::numeric(1, 1), QualifiedName::new(1, "A")),
                parent_node_id: None,
                event_notifier: 0,
            })],
            ..NodeSet::default()
        }
    }

    #[test]
    fn indexes_node_positions_by_node_id() {
        let mut set = nodeset();
        let duplicate = set.nodes[0].clone();
        set.nodes.push(duplicate);
        let positions = set.node_positions();
        // 同じ NodeId が複数あれば、find_node と同じく最初のもの
        assert_eq!(positions.len(), 1);
        assert_eq!(positions.get(&NodeId::numeric(1, 1)), Some(&0));
        assert_eq!(positions.get(&NodeId::numeric(1, 2)), None);
    }

    #[test]
    fn looks_up_namespace_uris_by_index() {
        let set = nodeset();
        assert_eq!(set.namespace_uri(0), None);
        assert_eq!(set.namespace_uri(1), Some("urn:test"));
        assert_eq!(set.namespace_uri(2), None);
        assert_eq!(set.namespace_uri_text(0), "http://opcfoundation.org/UA/");
        assert_eq!(set.namespace_uri_text(1), "urn:test");
        assert_eq!(set.namespace_uri_text(2), "ns=2");
    }

    #[test]
    fn writes_node_ids_by_their_alias_when_there_is_one() {
        let set = nodeset();
        assert_eq!(
            set.alias_or_node_id(&NodeId::numeric(0, 47)),
            "HasComponent"
        );
        assert_eq!(set.alias_or_node_id(&NodeId::numeric(0, 46)), "i=46");
    }

    #[test]
    fn finds_the_type_definition_written_in_any_notation() {
        let set = nodeset();
        let with = |references: Vec<Reference>| {
            let mut node = set.nodes[0].clone();
            node.base_mut().references = references;
            node
        };
        let reference = |reference_type: &str, is_forward: bool, id: u32| Reference {
            reference_type: reference_type.into(),
            is_forward,
            target: NodeId::numeric(0, id),
        };
        for notation in ["HasTypeDefinition", "i=40"] {
            let node = with(vec![
                reference("HasComponent", false, 85),
                reference(notation, true, 58),
            ]);
            assert_eq!(set.type_definition(&node), Some(NodeId::numeric(0, 58)));
        }
        let inverse = with(vec![reference("HasTypeDefinition", false, 58)]);
        assert_eq!(set.type_definition(&inverse), None);
        assert_eq!(set.type_definition(&set.nodes[0]), None);
    }

    #[test]
    fn resolves_alias_before_parsing_node_id() {
        let set = nodeset();
        assert_eq!(
            set.resolve_node_id("HasComponent").unwrap(),
            NodeId::numeric(0, 47)
        );
        assert_eq!(
            set.resolve_node_id(" ns=1;i=5 ").unwrap(),
            NodeId::numeric(1, 5)
        );
        assert_eq!(
            set.resolve_node_id("Unknown"),
            Err(DomainError::InvalidNodeId("Unknown".into()))
        );
    }

    #[test]
    fn finds_node_by_id() {
        let set = nodeset();
        assert_eq!(
            set.find_node(&NodeId::numeric(1, 1))
                .map(|n| n.base().browse_name.name.as_str()),
            Some("A")
        );
        assert!(set.find_node(&NodeId::numeric(1, 2)).is_none());
    }
}
