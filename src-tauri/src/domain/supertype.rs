//! 型の継承元（HasSubtype の上位の型）の変更

use std::collections::HashSet;

use super::editor::EditError;
use super::instantiate::supertype;
use super::property::is_reference_type;
use super::references::ReferenceLibrary;
use super::standard_ids::HAS_SUBTYPE_ID;
use super::{NodeClass, NodeId, NodeSet, Reference};

const HAS_SUBTYPE: &str = "HasSubtype";

/// 型 `node_id` の上位の型を `new_supertype` に変える。今の HasSubtype の参照（型の逆方向参照・
/// 上位の型の順方向参照のどちらに記録されていても）を取り除き、型に逆方向参照を 1 つ記録する。
/// 上位の型は編集中の NodeSet になければ `library`（参照用 NodeSet）から探し、
/// 見つかれば同じノードクラスであることを確かめる。失敗したときは `set` を変更しない
pub(super) fn change_supertype(
    set: &mut NodeSet,
    library: &ReferenceLibrary,
    node_id: &NodeId,
    new_supertype: NodeId,
) -> Result<(), EditError> {
    let node_class = set
        .find_node(node_id)
        .ok_or_else(|| EditError::NodeNotFound(node_id.clone()))?
        .node_class();
    if !is_type_class(node_class) {
        return Err(EditError::NotATypeNode(node_id.clone()));
    }
    if is_self_or_subtype(set, &new_supertype, node_id) {
        return Err(EditError::SupertypeCycle(node_id.clone()));
    }
    let found = set.find_node(&new_supertype).or_else(|| {
        library
            .find(&set.namespace_uris, &new_supertype)
            .map(|(_, _, node)| node)
    });
    match found {
        Some(found) if found.node_class() != node_class => {
            return Err(EditError::SupertypeClassMismatch {
                node_id: node_id.clone(),
                supertype: new_supertype,
            });
        }
        Some(_) => {}
        // この NodeSet が定義している名前空間のノードは実在するものだけを上位の型にできる
        None if defines_namespace(set, new_supertype.namespace_index) => {
            return Err(EditError::TargetNotFound(new_supertype));
        }
        None => {}
    }

    // 参照型の判定は `set` を借りるので、先に取り除く参照の位置を集める
    let stale: Vec<(usize, usize)> = set
        .nodes
        .iter()
        .enumerate()
        .flat_map(|(node_index, node)| {
            let is_type = node.node_id() == node_id;
            node.base()
                .references
                .iter()
                .enumerate()
                .filter(move |(_, r)| {
                    if is_type {
                        !r.is_forward
                    } else {
                        r.is_forward && &r.target == node_id
                    }
                })
                .filter(|(_, r)| is_reference_type(set, &r.reference_type, HAS_SUBTYPE_ID))
                .map(move |(reference_index, _)| (node_index, reference_index))
        })
        .collect();
    // 後ろから消して、残りの記録の位置をずらさない
    for (node_index, reference_index) in stale.into_iter().rev() {
        set.nodes[node_index]
            .base_mut()
            .references
            .remove(reference_index);
    }
    let node = set
        .nodes
        .iter_mut()
        .find(|n| n.node_id() == node_id)
        .expect("the type was found above");
    node.base_mut().references.insert(
        0,
        Reference {
            reference_type: HAS_SUBTYPE.into(),
            is_forward: false,
            target: new_supertype,
        },
    );
    Ok(())
}

fn is_type_class(node_class: NodeClass) -> bool {
    matches!(
        node_class,
        NodeClass::ObjectType
            | NodeClass::VariableType
            | NodeClass::DataType
            | NodeClass::ReferenceType
    )
}

fn defines_namespace(set: &NodeSet, namespace_index: u16) -> bool {
    set.nodes
        .iter()
        .any(|n| n.node_id().namespace_index == namespace_index)
}

/// `candidate` が `type_id` 自身か、その下位の型（NodeSet 内の HasSubtype をたどって `type_id` に着く）か
fn is_self_or_subtype(set: &NodeSet, candidate: &NodeId, type_id: &NodeId) -> bool {
    let mut visited = HashSet::new();
    let mut current = Some(candidate.clone());
    while let Some(id) = current.filter(|id| visited.insert(id.clone())) {
        if &id == type_id {
            return true;
        }
        current = supertype(set, &id);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::references::ReferenceNodeSet;
    use crate::domain::UANode;
    use crate::xml::read_nodeset;

    const MODEL: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris>
    <Uri>urn:vendor</Uri>
    <Uri>urn:di</Uri>
  </NamespaceUris>
  <Aliases>
    <Alias Alias="HasSubtype">i=45</Alias>
  </Aliases>
  <UAObjectType NodeId="ns=1;i=1" BrowseName="1:MachineType">
    <DisplayName>MachineType</DisplayName>
    <References>
      <Reference ReferenceType="HasSubtype" IsForward="false">i=58</Reference>
      <Reference ReferenceType="i=45">ns=1;i=2</Reference>
    </References>
  </UAObjectType>
  <UAObjectType NodeId="ns=1;i=2" BrowseName="1:PumpType">
    <DisplayName>PumpType</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent">ns=1;i=4</Reference>
    </References>
  </UAObjectType>
  <UAObjectType NodeId="ns=1;i=3" BrowseName="1:ValveType">
    <DisplayName>ValveType</DisplayName>
    <References>
      <Reference ReferenceType="HasSubtype" IsForward="false">i=58</Reference>
    </References>
  </UAObjectType>
  <UAVariable NodeId="ns=1;i=4" BrowseName="1:Speed" ParentNodeId="ns=1;i=2" DataType="Double">
    <DisplayName>Speed</DisplayName>
  </UAVariable>
  <UAVariableType NodeId="ns=1;i=5" BrowseName="1:SpeedType" DataType="Double">
    <DisplayName>SpeedType</DisplayName>
    <References>
      <Reference ReferenceType="HasSubtype" IsForward="false">i=63</Reference>
    </References>
  </UAVariableType>
</UANodeSet>"#;

    /// 名前空間番号が編集中の NodeSet と違う（ns=1 が urn:di）参照用 NodeSet
    const DI: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris>
    <Uri>urn:di</Uri>
  </NamespaceUris>
  <UAObjectType NodeId="ns=1;i=1001" BrowseName="1:ComponentType">
    <DisplayName>ComponentType</DisplayName>
  </UAObjectType>
  <UAVariableType NodeId="ns=1;i=1002" BrowseName="1:LifetimeVariableType" DataType="Double">
    <DisplayName>LifetimeVariableType</DisplayName>
  </UAVariableType>
</UANodeSet>"#;

    fn model() -> NodeSet {
        read_nodeset(MODEL).unwrap()
    }

    fn di() -> ReferenceLibrary {
        let mut library = ReferenceLibrary::default();
        library.add(ReferenceNodeSet {
            name: "di.xml".into(),
            path: "/di.xml".into(),
            set: read_nodeset(DI).unwrap(),
        });
        library
    }

    fn id(value: u32) -> NodeId {
        NodeId::numeric(1, value)
    }

    fn references(set: &NodeSet, node_id: &NodeId) -> Vec<(String, bool, String)> {
        set.find_node(node_id)
            .map(UANode::base)
            .unwrap()
            .references
            .iter()
            .map(|r| (r.reference_type.clone(), r.is_forward, r.target.to_string()))
            .collect()
    }

    #[test]
    fn replaces_the_inverse_reference_of_the_type() {
        let mut set = model();
        change_supertype(&mut set, &ReferenceLibrary::default(), &id(3), id(1)).unwrap();
        assert_eq!(
            references(&set, &id(3)),
            vec![("HasSubtype".to_string(), false, "ns=1;i=1".to_string())]
        );
        assert_eq!(supertype(&set, &id(3)), Some(id(1)));
    }

    #[test]
    fn removes_the_forward_reference_recorded_by_the_old_supertype() {
        let mut set = model();
        change_supertype(&mut set, &ReferenceLibrary::default(), &id(2), id(3)).unwrap();
        // 上位の型だった MachineType の順方向参照は消え、PumpType の子への参照は残る
        assert_eq!(
            references(&set, &id(1)),
            vec![("HasSubtype".to_string(), false, "i=58".to_string())]
        );
        assert_eq!(
            references(&set, &id(2)),
            vec![
                ("HasSubtype".to_string(), false, "ns=1;i=3".to_string()),
                ("HasComponent".to_string(), true, "ns=1;i=4".to_string()),
            ]
        );
    }

    #[test]
    fn accepts_a_type_of_a_reference_nodeset_and_standard_types() {
        let mut set = model();
        let library = di();
        // 編集中の NodeSet では urn:di は ns=2
        let component = NodeId::numeric(2, 1001);
        change_supertype(&mut set, &library, &id(3), component.clone()).unwrap();
        assert_eq!(supertype(&set, &id(3)), Some(component));
        // 読み込んでいない標準の型（BaseEventType）は確かめずに受け入れる
        change_supertype(&mut set, &library, &id(3), NodeId::numeric(0, 2041)).unwrap();
        assert_eq!(supertype(&set, &id(3)), Some(NodeId::numeric(0, 2041)));
    }

    #[test]
    fn rejects_a_supertype_of_another_node_class() {
        let mut set = model();
        let before = set.clone();
        let mismatch = |supertype: NodeId| EditError::SupertypeClassMismatch {
            node_id: id(3),
            supertype,
        };
        assert_eq!(
            change_supertype(&mut set, &ReferenceLibrary::default(), &id(3), id(5)),
            Err(mismatch(id(5)))
        );
        let lifetime = NodeId::numeric(2, 1002);
        assert_eq!(
            change_supertype(&mut set, &di(), &id(3), lifetime.clone()),
            Err(mismatch(lifetime))
        );
        assert_eq!(set, before);
    }

    #[test]
    fn rejects_the_type_itself_and_its_subtypes() {
        let mut set = model();
        let before = set.clone();
        let library = ReferenceLibrary::default();
        assert_eq!(
            change_supertype(&mut set, &library, &id(1), id(1)),
            Err(EditError::SupertypeCycle(id(1)))
        );
        assert_eq!(
            change_supertype(&mut set, &library, &id(1), id(2)),
            Err(EditError::SupertypeCycle(id(1)))
        );
        assert_eq!(set, before);
    }

    #[test]
    fn rejects_nodes_that_are_missing_or_not_types() {
        let mut set = model();
        let library = ReferenceLibrary::default();
        assert_eq!(
            change_supertype(&mut set, &library, &id(99), id(1)),
            Err(EditError::NodeNotFound(id(99)))
        );
        assert_eq!(
            change_supertype(&mut set, &library, &id(4), id(1)),
            Err(EditError::NotATypeNode(id(4)))
        );
        assert_eq!(
            change_supertype(&mut set, &library, &id(3), id(98)),
            Err(EditError::TargetNotFound(id(98)))
        );
    }
}
