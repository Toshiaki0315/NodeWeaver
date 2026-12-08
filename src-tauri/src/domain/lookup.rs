//! 編集で使う、NodeId からノードを探す処理（無ければ `EditError::NodeNotFound`）

use super::{EditError, NodeId, NodeSet, UANode};

fn not_found(node_id: &NodeId) -> EditError {
    EditError::NodeNotFound(node_id.clone())
}

/// `node_id` のノード
pub(super) fn existing_node<'a>(
    set: &'a NodeSet,
    node_id: &NodeId,
) -> Result<&'a UANode, EditError> {
    set.find_node(node_id).ok_or_else(|| not_found(node_id))
}

/// `node_id` のノード（書き換え用）
pub(super) fn existing_node_mut<'a>(
    set: &'a mut NodeSet,
    node_id: &NodeId,
) -> Result<&'a mut UANode, EditError> {
    set.nodes
        .iter_mut()
        .find(|n| n.node_id() == node_id)
        .ok_or_else(|| not_found(node_id))
}

/// `node_id` のノードの `set.nodes` での位置
pub(super) fn node_position(set: &NodeSet, node_id: &NodeId) -> Result<usize, EditError> {
    set.nodes
        .iter()
        .position(|n| n.node_id() == node_id)
        .ok_or_else(|| not_found(node_id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{EditError, NodeBase, NodeId, NodeSet, QualifiedName, UANode, UAObject};

    fn set() -> NodeSet {
        let object = |id: u32| {
            UANode::Object(UAObject {
                base: NodeBase::new(NodeId::numeric(1, id), QualifiedName::new(1, "A")),
                parent_node_id: None,
                event_notifier: 0,
            })
        };
        NodeSet {
            nodes: vec![object(1), object(2)],
            ..NodeSet::default()
        }
    }

    #[test]
    fn finds_nodes_by_their_node_id() {
        let mut set = set();
        let id = NodeId::numeric(1, 2);
        assert_eq!(existing_node(&set, &id).unwrap().node_id(), &id);
        assert_eq!(node_position(&set, &id).unwrap(), 1);
        existing_node_mut(&mut set, &id)
            .unwrap()
            .base_mut()
            .symbolic_name = Some("B".into());
        assert_eq!(set.nodes[1].base().symbolic_name.as_deref(), Some("B"));
    }

    #[test]
    fn reports_a_missing_node() {
        let mut set = set();
        let id = NodeId::numeric(1, 9);
        let missing = || EditError::NodeNotFound(id.clone());
        assert_eq!(existing_node(&set, &id).unwrap_err(), missing());
        assert_eq!(node_position(&set, &id).unwrap_err(), missing());
        assert_eq!(existing_node_mut(&mut set, &id).unwrap_err(), missing());
    }
}
