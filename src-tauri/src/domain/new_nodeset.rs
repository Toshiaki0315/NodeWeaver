//! 新しい（空の）NodeSet の作成

use thiserror::Error;

use super::standard_ids::ns0;
use super::{Alias, Identifier, ModelTableEntry, NodeId, NodeSet};

/// OPC UA 基本モデル（ns=0）の名前空間 URI
pub const OPC_UA_NAMESPACE_URI: &str = "http://opcfoundation.org/UA/";
/// 新しい NodeSet が依存する基本モデルの版（UA-Nodeset の Opc.Ua.NodeSet2.xml に合わせる）
pub const BASE_MODEL_VERSION: &str = "1.05.07";
pub const BASE_MODEL_PUBLICATION_DATE: &str = "2026-07-30T00:00:00Z";
/// 新しいモデルの初版
const INITIAL_MODEL_VERSION: &str = "1.0.0";

/// 標準の参照型・データ型の Alias（名前, ns=0 の数値 NodeId）。編集画面が名前で書き込む参照型を含める
pub(super) const STANDARD_ALIASES: [(&str, u32); 29] = [
    ("Boolean", 1),
    ("SByte", 2),
    ("Byte", 3),
    ("Int16", 4),
    ("UInt16", 5),
    ("Int32", 6),
    ("UInt32", 7),
    ("Int64", 8),
    ("UInt64", 9),
    ("Float", 10),
    ("Double", 11),
    ("String", 12),
    ("DateTime", 13),
    ("LocalizedText", 21),
    ("Organizes", 35),
    ("HasEventSource", 36),
    ("HasModellingRule", 37),
    ("HasEncoding", 38),
    ("HasTypeDefinition", 40),
    ("GeneratesEvent", 41),
    ("HasSubtype", 45),
    ("HasProperty", 46),
    ("HasComponent", 47),
    ("HasNotifier", 48),
    ("HasOrderedComponent", 49),
    ("AlwaysGeneratesEvent", 3065),
    ("HasCondition", 9006),
    ("HasInterface", 17603),
    ("HasAddIn", 17604),
];

/// 標準の Alias に名前がある ns=0 の NodeId なら、その名前
pub(super) fn standard_alias_name(node_id: &NodeId) -> Option<&'static str> {
    match (node_id.namespace_index, &node_id.identifier) {
        (0, Identifier::Numeric(value)) => STANDARD_ALIASES
            .iter()
            .find(|(_, id)| id == value)
            .map(|(name, _)| *name),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum NewNodeSetError {
    #[error("The namespace URI is empty")]
    EmptyNamespaceUri,
    #[error("{} is the namespace of the OPC UA base model", OPC_UA_NAMESPACE_URI)]
    ReservedNamespaceUri,
}

/// NodeSet が定義する名前空間の URI として使えるよう前後の空白を除く。空・基本モデルの URI は拒否する
pub(super) fn normalize_namespace_uri(raw: &str) -> Result<&str, NewNodeSetError> {
    match raw.trim() {
        "" => Err(NewNodeSetError::EmptyNamespaceUri),
        OPC_UA_NAMESPACE_URI => Err(NewNodeSetError::ReservedNamespaceUri),
        uri => Ok(uri),
    }
}

/// 名前空間 URI を 1 つ持つ空の NodeSet を作る。
/// モデル表には基本モデルへの依存を、Alias には標準の参照型・データ型を入れておく
pub fn new_nodeset(namespace_uri: &str) -> Result<NodeSet, NewNodeSetError> {
    let uri = normalize_namespace_uri(namespace_uri)?;

    let mut base_model = ModelTableEntry::new(OPC_UA_NAMESPACE_URI);
    base_model.version = Some(BASE_MODEL_VERSION.into());
    base_model.publication_date = Some(BASE_MODEL_PUBLICATION_DATE.into());
    let mut model = ModelTableEntry::new(uri);
    model.version = Some(INITIAL_MODEL_VERSION.into());
    model.required_models = vec![base_model];

    Ok(NodeSet {
        namespace_uris: vec![uri.to_string()],
        models: vec![model],
        aliases: STANDARD_ALIASES
            .iter()
            .map(|(alias, id)| Alias {
                alias: (*alias).into(),
                node_id: ns0(*id),
            })
            .collect(),
        ..NodeSet::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    const URI: &str = "http://example.com/UA/Boiler/";

    #[test]
    fn has_the_namespace_and_a_model_that_requires_the_base_model() {
        let set = new_nodeset(URI).unwrap();
        assert_eq!(set.namespace_uris, [URI.to_string()]);
        assert!(set.nodes.is_empty());

        let mut base = ModelTableEntry::new(OPC_UA_NAMESPACE_URI);
        base.version = Some(BASE_MODEL_VERSION.into());
        base.publication_date = Some(BASE_MODEL_PUBLICATION_DATE.into());
        let mut model = ModelTableEntry::new(URI);
        model.version = Some("1.0.0".into());
        model.required_models = vec![base];
        assert_eq!(set.models, [model]);
    }

    #[test]
    fn defines_aliases_for_the_standard_reference_and_data_types() {
        let set = new_nodeset(URI).unwrap();
        for (alias, id) in [
            ("HasComponent", 47),
            ("HasProperty", 46),
            ("Organizes", 35),
            ("HasTypeDefinition", 40),
            ("HasSubtype", 45),
            ("HasModellingRule", 37),
            ("Boolean", 1),
            ("Int32", 6),
            ("Double", 11),
            ("String", 12),
            ("LocalizedText", 21),
        ] {
            assert_eq!(
                set.resolve_node_id(alias),
                Ok(NodeId::numeric(0, id)),
                "{alias}"
            );
        }
        let names: HashSet<_> = set.aliases.iter().map(|a| a.alias.as_str()).collect();
        assert_eq!(names.len(), set.aliases.len(), "aliases are unique");
    }

    #[test]
    fn trims_the_namespace_uri() {
        let set = new_nodeset("  urn:example:boiler \n").unwrap();
        assert_eq!(set.namespace_uris, ["urn:example:boiler".to_string()]);
        assert_eq!(set.models[0].model_uri, "urn:example:boiler");
    }

    #[test]
    fn rejects_empty_and_reserved_namespace_uris() {
        assert_eq!(new_nodeset(" "), Err(NewNodeSetError::EmptyNamespaceUri));
        assert_eq!(
            new_nodeset(OPC_UA_NAMESPACE_URI),
            Err(NewNodeSetError::ReservedNamespaceUri)
        );
        assert_eq!(
            NewNodeSetError::EmptyNamespaceUri.to_string(),
            "The namespace URI is empty"
        );
        assert_eq!(
            NewNodeSetError::ReservedNamespaceUri.to_string(),
            "http://opcfoundation.org/UA/ is the namespace of the OPC UA base model"
        );
    }

    #[test]
    fn can_be_written_and_read_back() {
        let set = new_nodeset(URI).unwrap();
        let xml = crate::xml::write_nodeset(&set);
        assert_eq!(crate::xml::read_nodeset(&xml).unwrap(), set);
    }
}
