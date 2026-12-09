//! 参照型の表記（Alias 名・NodeId の表記・標準参照型の名前）を問わない比較

use super::graph::OTHER_REFERENCE_TYPES;
use super::hierarchy::HIERARCHICAL_REFERENCE_TYPES;
use super::standard_ids::ns0;
use super::{NodeId, NodeSet};

/// 参照型の NodeId。Alias・NodeId 文字列のほか、Alias 未定義の標準参照型名も解決する
pub(super) fn reference_type_id(set: &NodeSet, reference_type: &str) -> Option<NodeId> {
    set.resolve_node_id(reference_type).ok().or_else(|| {
        HIERARCHICAL_REFERENCE_TYPES
            .iter()
            .chain(OTHER_REFERENCE_TYPES.iter())
            .find(|(name, _)| *name == reference_type.trim())
            .map(|(_, id)| ns0(*id))
    })
}

/// 表記が違っても（例: `HasComponent` と `i=47`）同じ参照型か
pub(super) fn same_reference_type(set: &NodeSet, a: &str, b: &str) -> bool {
    a.trim() == b.trim()
        || matches!(
            (reference_type_id(set, a), reference_type_id(set, b)),
            (Some(x), Some(y)) if x == y
        )
}

/// 参照型が `id`（ns=0 の数値 NodeId）を表すか（Alias・NodeId 表記を問わない）
pub(super) fn is_reference_type(set: &NodeSet, reference_type: &str, id: u32) -> bool {
    same_reference_type(set, reference_type, &ns0(id).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Alias;

    fn nodeset() -> NodeSet {
        NodeSet {
            namespace_uris: vec!["urn:test".into()],
            aliases: vec![Alias {
                alias: "Drives".into(),
                node_id: NodeId::numeric(1, 7),
            }],
            ..NodeSet::default()
        }
    }

    #[test]
    fn finds_the_node_id_of_a_reference_type_in_any_notation() {
        let set = nodeset();
        for notation in ["HasComponent", " i=47 "] {
            assert_eq!(
                reference_type_id(&set, notation),
                Some(NodeId::numeric(0, 47)),
                "{notation}"
            );
        }
        assert_eq!(
            reference_type_id(&set, "Drives"),
            Some(NodeId::numeric(1, 7))
        );
        assert_eq!(
            reference_type_id(&set, "HasTypeDefinition"),
            Some(NodeId::numeric(0, 40))
        );
        assert_eq!(reference_type_id(&set, "Unknown"), None);
    }

    #[test]
    fn compares_reference_types_whatever_their_notation() {
        let set = nodeset();
        assert!(same_reference_type(&set, "HasComponent", "i=47"));
        assert!(same_reference_type(&set, "Drives", "ns=1;i=7"));
        assert!(same_reference_type(&set, " Unknown ", "Unknown"));
        assert!(!same_reference_type(&set, "HasComponent", "HasProperty"));
        assert!(!same_reference_type(&set, "Unknown", "Other"));
        assert!(is_reference_type(&set, "HasTypeDefinition", 40));
        assert!(!is_reference_type(&set, "Drives", 40));
    }
}
