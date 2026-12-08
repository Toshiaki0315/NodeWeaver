//! ノードのプロパティ（HasProperty でつながった子の Variable）の検索

use super::editor::same_reference_type;
use super::standard_ids::{ns0, HAS_PROPERTY_ID};
use super::{NodeId, NodeSet, QualifiedName, Reference, UANode, UAVariable};

/// 参照型が `id`（ns=0 の数値 NodeId）を表すか（Alias・NodeId 表記を問わない）
pub(super) fn is_reference_type(set: &NodeSet, reference_type: &str, id: u32) -> bool {
    same_reference_type(set, reference_type, &ns0(id).to_string())
}

/// `owner` の BrowseName が `name` のプロパティ（位置, ノード）。
/// HasProperty は子の逆方向参照・`owner` の順方向参照のどちらに記録されていてもよい
pub(super) fn find_property<'a>(
    set: &'a NodeSet,
    owner: &NodeId,
    name: &QualifiedName,
) -> Option<(usize, &'a UAVariable)> {
    let owner_references = set
        .find_node(owner)
        .map(|node| node.base().references.as_slice())
        .unwrap_or_default();
    let is_property =
        |reference: &Reference| is_reference_type(set, &reference.reference_type, HAS_PROPERTY_ID);
    set.nodes.iter().enumerate().find_map(|(index, node)| {
        let UANode::Variable(var) = node else {
            return None;
        };
        let recorded_by_child = var
            .base
            .references
            .iter()
            .any(|r| !r.is_forward && &r.target == owner && is_property(r));
        let recorded_by_owner = owner_references
            .iter()
            .any(|r| r.is_forward && r.target == var.base.node_id && is_property(r));
        (&var.base.browse_name == name && (recorded_by_child || recorded_by_owner))
            .then_some((index, var))
    })
}
