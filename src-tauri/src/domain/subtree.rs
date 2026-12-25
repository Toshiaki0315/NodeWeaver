//! 子ノードを含むノードの複製と、別の親への移動。
//! 子は HasSubtype 以外の階層参照でつながる下位ノード（どちらのノードに記録された参照も数える）

use std::collections::{HashMap, HashSet};

use super::editor::{parent_node_id_mut, EditError, ParentLink};
use super::hierarchy::HierarchicalTypes;
use super::lookup::{existing_node, node_position};
use super::reference_type::same_reference_type;
use super::standard_ids::{ns0, HAS_COMPONENT, HAS_PROPERTY, HAS_SUBTYPE, ORGANIZES};
use super::{Identifier, NodeId, NodeSet, QualifiedName, Reference, ReferenceLibrary, UANode};

const FOLDER_TYPE: u32 = 61;
const PROPERTY_TYPE: u32 = 68;
const OBJECTS_FOLDER: u32 = 85;

/// `node_id` のノードを子孫ごと複製し、同じ親の下に置く。複製したノードの NodeId を返す。
///
/// - 複製の NodeId は、元の NodeId の名前空間で空いている数値を順に割り当てる
/// - 複製したノードの BrowseName は兄弟と重ならない名前（`Name_Copy`, `Name_Copy2`, ...）にする
/// - 子孫どうしの参照・ParentNodeId は複製先を指すように直し、外のノードへの参照はそのまま残す
/// - サブタイプは複製せず、元の型のサブタイプのままにする
pub(super) fn duplicate_node(
    set: &mut NodeSet,
    library: &ReferenceLibrary,
    node_id: &NodeId,
) -> Result<NodeId, EditError> {
    let root = existing_node(set, node_id)?;
    let hierarchy = Hierarchy::new(set, library);
    let members = hierarchy.subtree(node_id);

    let mut allocator = NodeIdAllocator::new(set);
    let mapping: HashMap<NodeId, NodeId> = members
        .iter()
        .map(|id| (id.clone(), allocator.next(id.namespace_index)))
        .collect();

    let types = HierarchicalTypes::new(set, library);
    // 親が順方向参照で記録している親子関係は、複製側に逆方向参照として記録する
    let incoming: Vec<Reference> = set
        .nodes
        .iter()
        .filter(|node| !mapping.contains_key(node.node_id()))
        .flat_map(|node| {
            node.base()
                .references
                .iter()
                .filter(|r| {
                    r.is_forward && &r.target == node_id && types.is_hierarchical(&r.reference_type)
                })
                .map(|r| Reference {
                    reference_type: r.reference_type.clone(),
                    is_forward: false,
                    target: node.node_id().clone(),
                })
        })
        .collect();
    let copy_name = hierarchy.free_sibling_name(set, root);

    let mut copies = Vec::with_capacity(members.len());
    for member in &members {
        let mut copy = set
            .find_node(member)
            .cloned()
            .expect("members are in the set");
        let base = copy.base_mut();
        base.node_id = mapping[member].clone();
        // コメントは元のノードについての説明なので、複製には付けない
        base.comments.clear();
        base.references.retain(|r| {
            !(r.is_forward
                && !mapping.contains_key(&r.target)
                && same_reference_type(set, &r.reference_type, HAS_SUBTYPE))
        });
        for reference in &mut base.references {
            if let Some(target) = mapping.get(&reference.target) {
                reference.target = target.clone();
            }
        }
        if let Some(parent) = parent_node_id_mut(&mut copy) {
            if let Some(target) = parent.as_ref().and_then(|id| mapping.get(id)) {
                *parent = Some(target.clone());
            }
        }
        copies.push(copy);
    }

    let root_copy = copies[0].base_mut();
    if root_copy.display_name.text == root_copy.browse_name.name {
        root_copy.display_name.text = copy_name.name.clone();
    }
    root_copy.browse_name = copy_name;
    for reference in incoming {
        if !root_copy.references.contains(&reference) {
            root_copy.references.push(reference);
        }
    }

    set.nodes.extend(copies);
    Ok(mapping[node_id].clone())
}

/// `node_id` のノード（Object・Variable・Method）を子孫ごと `parent` の下へ移す。
/// 今の親との親子関係（どちらのノードに記録されたものも）を外し、`parent` を指す逆方向参照を記録する。
/// `parent` は NodeSet 内のノードか、標準ノード（ns=0）
pub(super) fn move_node(
    set: &mut NodeSet,
    library: &ReferenceLibrary,
    node_id: &NodeId,
    parent: ParentLink,
) -> Result<(), EditError> {
    let index = node_position(set, node_id)?;
    if !matches!(
        set.nodes[index],
        UANode::Object(_) | UANode::Variable(_) | UANode::Method(_)
    ) {
        return Err(EditError::CannotMove(node_id.clone()));
    }
    if parent.reference_type.trim().is_empty() {
        return Err(EditError::EmptyReferenceType);
    }
    let parent_in_set = set.find_node(&parent.node_id).is_some();
    if !parent_in_set && parent.node_id.namespace_index != 0 {
        return Err(EditError::ParentNotFound(parent.node_id));
    }
    if Hierarchy::new(set, library).is_in_subtree(node_id, &parent.node_id) {
        return Err(EditError::MoveIntoOwnSubtree(node_id.clone()));
    }

    // 外す参照を先に決めてから消す（参照型の判定に NodeSet 全体を読むため）
    let types = HierarchicalTypes::new(set, library);
    let detached: Vec<Vec<bool>> = set
        .nodes
        .iter()
        .enumerate()
        .map(|(i, node)| {
            node.base()
                .references
                .iter()
                .map(|r| {
                    let links_node = if i == index {
                        !r.is_forward
                    } else {
                        r.is_forward && &r.target == node_id
                    };
                    links_node && types.is_child(&r.reference_type)
                })
                .collect()
        })
        .collect();
    for (node, detached) in set.nodes.iter_mut().zip(detached) {
        let mut flags = detached.into_iter();
        node.base_mut()
            .references
            .retain(|_| !flags.next().unwrap_or(false));
    }

    let node = &mut set.nodes[index];
    node.base_mut().references.push(Reference {
        reference_type: parent.reference_type,
        is_forward: false,
        target: parent.node_id.clone(),
    });
    if let Some(parent_node_id) = parent_node_id_mut(node) {
        *parent_node_id = parent_in_set.then_some(parent.node_id);
    }
    Ok(())
}

/// `node_ids` のうち、ほかに選んだノードの子孫でないもの（重複を除き、選んだ順）。
/// 子孫は祖先と一緒に複製・移動されるので、別に扱わない
pub(super) fn topmost(
    set: &NodeSet,
    library: &ReferenceLibrary,
    node_ids: &[NodeId],
) -> Vec<NodeId> {
    let hierarchy = Hierarchy::new(set, library);
    let mut covered = HashSet::new();
    for node_id in node_ids {
        covered.extend(hierarchy.subtree(node_id).into_iter().skip(1));
    }
    let mut result: Vec<NodeId> = Vec::new();
    for node_id in node_ids {
        if !covered.contains(node_id) && !result.contains(node_id) {
            result.push(node_id.clone());
        }
    }
    result
}

/// 選んだノードをそれぞれ子孫ごと複製する（子孫も選ばれていれば祖先と一緒に複製する）。
/// 複製したノードの NodeId を返す
pub(super) fn duplicate_nodes(
    set: &mut NodeSet,
    library: &ReferenceLibrary,
    node_ids: &[NodeId],
) -> Result<Vec<NodeId>, EditError> {
    if node_ids.is_empty() {
        return Err(EditError::EmptySelection);
    }
    topmost(set, library, node_ids)
        .iter()
        .map(|node_id| duplicate_node(set, library, node_id))
        .collect()
}

/// 選んだノードをそれぞれ子孫ごと `parent` の下へ移す（子孫も選ばれていれば祖先と一緒に移す）
pub(super) fn move_nodes(
    set: &mut NodeSet,
    library: &ReferenceLibrary,
    node_ids: &[NodeId],
    parent: ParentLink,
) -> Result<(), EditError> {
    if node_ids.is_empty() {
        return Err(EditError::EmptySelection);
    }
    for node_id in topmost(set, library, node_ids) {
        move_node(set, library, &node_id, parent.clone())?;
    }
    Ok(())
}

/// 選んだノードをそれぞれ子孫ごと `parent` の下へ移す（ツリーへのドラッグ＆ドロップ）。
/// 参照型は今の親とのつながりと同じものを使い、つながりが無ければ親と子から決める
pub(super) fn move_nodes_into(
    set: &mut NodeSet,
    library: &ReferenceLibrary,
    node_ids: &[NodeId],
    parent: &NodeId,
) -> Result<(), EditError> {
    if node_ids.is_empty() {
        return Err(EditError::EmptySelection);
    }
    for node_id in topmost(set, library, node_ids) {
        let node = existing_node(set, &node_id)?;
        let reference_type = parent_reference_type(set, library, &node_id)
            .unwrap_or_else(|| child_reference_type(set, parent, node));
        move_node(
            set,
            library,
            &node_id,
            ParentLink {
                node_id: parent.clone(),
                reference_type,
            },
        )?;
    }
    Ok(())
}

/// `node_id` のノードと今の親をつなぐ（サブタイプ以外の）階層参照の型
pub(super) fn parent_reference_type(
    set: &NodeSet,
    library: &ReferenceLibrary,
    node_id: &NodeId,
) -> Option<String> {
    let types = HierarchicalTypes::new(set, library);
    set.find_node(node_id)?
        .base()
        .references
        .iter()
        .filter(|r| !r.is_forward)
        .chain(
            set.nodes
                .iter()
                .flat_map(|other| other.base().references.iter())
                .filter(|r| r.is_forward && &r.target == node_id),
        )
        .find(|r| types.is_child(&r.reference_type))
        .map(|r| r.reference_type.clone())
}

/// 親とのつながりが分からないノードを `parent` の下に置くときの参照型。
/// Objects フォルダーやフォルダー（FolderType）の下は Organizes、プロパティ（PropertyType）は HasProperty、
/// それ以外は HasComponent
pub(super) fn child_reference_type(set: &NodeSet, parent: &NodeId, node: &UANode) -> String {
    let parent_is_folder = *parent == ns0(OBJECTS_FOLDER)
        || set
            .find_node(parent)
            .and_then(|parent| set.type_definition(parent))
            == Some(ns0(FOLDER_TYPE));
    if parent_is_folder {
        ORGANIZES.into()
    } else if matches!(node, UANode::Variable(_))
        && set.type_definition(node) == Some(ns0(PROPERTY_TYPE))
    {
        HAS_PROPERTY.into()
    } else {
        HAS_COMPONENT.into()
    }
}

/// NodeSet の親子関係（どちらのノードに記録された階層参照も数える）
pub(super) struct Hierarchy {
    /// 親 → 子（HasSubtype など、子を表さない階層参照を除く）
    children: HashMap<NodeId, Vec<NodeId>>,
    /// 子 → 親（すべての階層参照。兄弟の判定用）
    parents: HashMap<NodeId, HashSet<NodeId>>,
    /// NodeSet にあるノード（参照先には標準ノードなど NodeSet に無いものもある）
    nodes: HashSet<NodeId>,
}

impl Hierarchy {
    pub(super) fn new(set: &NodeSet, library: &ReferenceLibrary) -> Self {
        let types = HierarchicalTypes::new(set, library);
        let mut children: HashMap<NodeId, Vec<NodeId>> = HashMap::new();
        let mut parents: HashMap<NodeId, HashSet<NodeId>> = HashMap::new();
        for node in &set.nodes {
            for r in &node.base().references {
                if !types.is_hierarchical(&r.reference_type) {
                    continue;
                }
                let (parent, child) = if r.is_forward {
                    (node.node_id(), &r.target)
                } else {
                    (&r.target, node.node_id())
                };
                parents
                    .entry(child.clone())
                    .or_default()
                    .insert(parent.clone());
                if types.is_child(&r.reference_type) {
                    let list = children.entry(parent.clone()).or_default();
                    if !list.contains(child) {
                        list.push(child.clone());
                    }
                }
            }
        }
        let nodes = set.nodes.iter().map(|n| n.node_id().clone()).collect();
        Self {
            children,
            parents,
            nodes,
        }
    }

    /// `root` とその子孫（NodeSet 内のもの）。`root` が先頭で、親は子より前に来る。
    /// NodeSet に無いノードは含めず、その先もたどらない
    pub(super) fn subtree(&self, root: &NodeId) -> Vec<NodeId> {
        self.descend(root, |id| self.nodes.contains(id))
    }

    /// `node_id` が `root` 自身かその子孫か（NodeSet に無いノードも子孫に数える）
    fn is_in_subtree(&self, root: &NodeId, node_id: &NodeId) -> bool {
        self.descend(root, |_| true).contains(node_id)
    }

    /// `root` から `follow` が真になる子だけをたどる
    fn descend(&self, root: &NodeId, follow: impl Fn(&NodeId) -> bool) -> Vec<NodeId> {
        let mut result = vec![root.clone()];
        let mut seen: HashSet<NodeId> = result.iter().cloned().collect();
        let mut next = 0;
        while let Some(current) = result.get(next).cloned() {
            next += 1;
            for child in self.children.get(&current).into_iter().flatten() {
                if follow(child) && seen.insert(child.clone()) {
                    result.push(child.clone());
                }
            }
        }
        result
    }

    /// `root` とその子孫。親のすぐ後にその子孫が続く順（深さ優先、子は見つかった順）
    pub(super) fn depth_first(&self, root: &NodeId) -> Vec<NodeId> {
        let mut result = Vec::new();
        let mut seen = HashSet::new();
        let mut stack = vec![root.clone()];
        while let Some(current) = stack.pop() {
            if !seen.insert(current.clone()) {
                continue;
            }
            if let Some(children) = self.children.get(&current) {
                stack.extend(
                    children
                        .iter()
                        .rev()
                        .filter(|c| !seen.contains(*c))
                        .cloned(),
                );
            }
            result.push(current);
        }
        result
    }

    /// `node` の兄弟（親を共有するノード、親が無ければ親の無いノード）が使っていない複製用の名前
    fn free_sibling_name(&self, set: &NodeSet, node: &UANode) -> QualifiedName {
        let empty = HashSet::new();
        let parents_of = |id: &NodeId| self.parents.get(id).unwrap_or(&empty);
        let own = parents_of(node.node_id());
        let taken: HashSet<&QualifiedName> = set
            .nodes
            .iter()
            .filter(|other| {
                let theirs = parents_of(other.node_id());
                if own.is_empty() {
                    theirs.is_empty()
                } else {
                    !own.is_disjoint(theirs)
                }
            })
            .map(|other| &other.base().browse_name)
            .collect();
        let name = &node.base().browse_name;
        (1..)
            .map(|n| {
                let suffix = if n == 1 { String::new() } else { n.to_string() };
                QualifiedName::new(name.namespace_index, format!("{}_Copy{suffix}", name.name))
            })
            .find(|candidate| !taken.contains(candidate))
            .expect("some suffix is free")
    }
}

/// 名前空間ごとに、まだ使われていない数値の NodeId を順に割り当てる。
/// 使われている最大の番号の次から始め、u32 の最大まで使ったら 1 から空きを探す
pub(super) struct NodeIdAllocator {
    namespaces: HashMap<u16, Numbers>,
}

#[derive(Default)]
struct Numbers {
    last: u32,
    used: HashSet<u32>,
}

impl NodeIdAllocator {
    pub(super) fn new(set: &NodeSet) -> Self {
        let mut namespaces: HashMap<u16, Numbers> = HashMap::new();
        for node in &set.nodes {
            if let NodeId {
                namespace_index,
                identifier: Identifier::Numeric(value),
            } = node.node_id()
            {
                let numbers = namespaces.entry(*namespace_index).or_default();
                numbers.last = numbers.last.max(*value);
                numbers.used.insert(*value);
            }
        }
        Self { namespaces }
    }

    pub(super) fn next(&mut self, namespace_index: u16) -> NodeId {
        let Numbers { last, used } = self.namespaces.entry(namespace_index).or_default();
        loop {
            *last = last.checked_add(1).unwrap_or(1);
            if used.insert(*last) {
                return NodeId::numeric(namespace_index, *last);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{build_tree, Reference, UANode};

    /// Objects ─ Plant ─┬ Boiler ─ Temperature
    ///                  └ Pump
    /// と、インスタンス宣言とサブタイプを持つ BoilerType
    const PLANT: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:plant</Uri></NamespaceUris>
  <UAObject NodeId="ns=1;i=1" BrowseName="1:Plant">
    <DisplayName>Plant</DisplayName>
    <References>
      <Reference ReferenceType="Organizes" IsForward="false">i=85</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=2</Reference>
      <Reference ReferenceType="HasTypeDefinition">i=58</Reference>
    </References>
  </UAObject>
  <UAObject NodeId="ns=1;i=2" BrowseName="1:Boiler" ParentNodeId="ns=1;i=1">
    <DisplayName>Boiler</DisplayName>
    <Description>Main boiler</Description>
    <References>
      <Reference ReferenceType="HasTypeDefinition">ns=1;i=10</Reference>
      <Reference ReferenceType="ns=1;i=900">ns=1;i=3</Reference>
    </References>
  </UAObject>
  <UAVariable NodeId="ns=1;i=3" BrowseName="1:Temperature" ParentNodeId="ns=1;i=2" DataType="Double">
    <DisplayName>Temperature (°C)</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=2</Reference>
      <Reference ReferenceType="HasTypeDefinition">i=63</Reference>
    </References>
  </UAVariable>
  <UAObject NodeId="ns=1;i=4" BrowseName="1:Pump" ParentNodeId="ns=1;i=1">
    <DisplayName>Pump</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=1</Reference>
      <Reference ReferenceType="HasTypeDefinition">i=58</Reference>
    </References>
  </UAObject>
  <UAObjectType NodeId="ns=1;i=10" BrowseName="1:BoilerType">
    <DisplayName>BoilerType</DisplayName>
    <References>
      <Reference ReferenceType="HasSubtype" IsForward="false">i=58</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=11</Reference>
      <Reference ReferenceType="HasSubtype">ns=1;i=12</Reference>
    </References>
  </UAObjectType>
  <UAVariable NodeId="ns=1;i=11" BrowseName="1:Level" ParentNodeId="ns=1;i=10" DataType="Double">
    <DisplayName>Level</DisplayName>
    <References>
      <Reference ReferenceType="HasModellingRule">i=78</Reference>
      <Reference ReferenceType="HasTypeDefinition">i=63</Reference>
    </References>
  </UAVariable>
  <UAObjectType NodeId="ns=1;i=12" BrowseName="1:SteamBoilerType">
    <DisplayName>SteamBoilerType</DisplayName>
  </UAObjectType>
</UANodeSet>"#;

    fn plant() -> NodeSet {
        crate::xml::read_nodeset(PLANT).unwrap()
    }

    fn id(value: u32) -> NodeId {
        NodeId::numeric(1, value)
    }

    fn node<'a>(set: &'a NodeSet, node_id: &NodeId) -> &'a UANode {
        set.find_node(node_id).unwrap()
    }

    fn refs(set: &NodeSet, node_id: &NodeId) -> Vec<(String, bool, String)> {
        node(set, node_id)
            .base()
            .references
            .iter()
            .map(|r| (r.reference_type.clone(), r.is_forward, r.target.to_string()))
            .collect()
    }

    fn r(reference_type: &str, is_forward: bool, target: &str) -> (String, bool, String) {
        (reference_type.into(), is_forward, target.into())
    }

    fn parent_node_id(set: &NodeSet, node_id: &NodeId) -> Option<NodeId> {
        match node(set, node_id) {
            UANode::Object(n) => n.parent_node_id.clone(),
            UANode::Variable(n) => n.parent_node_id.clone(),
            other => panic!("{other:?} has no ParentNodeId"),
        }
    }

    /// ツリー上の `parent` の子の BrowseName
    fn children_names(set: &NodeSet, parent: &NodeId) -> Vec<String> {
        fn find<'a>(
            items: &'a [crate::domain::TreeItem],
            set: &NodeSet,
            parent: &NodeId,
        ) -> Option<&'a crate::domain::TreeItem> {
            items.iter().find_map(|item| {
                if set.nodes[item.index].node_id() == parent {
                    Some(item)
                } else {
                    find(&item.children, set, parent)
                }
            })
        }
        let tree = build_tree(set);
        find(&tree, set, parent)
            .unwrap()
            .children
            .iter()
            .map(|child| set.nodes[child.index].base().browse_name.to_string())
            .collect()
    }

    #[test]
    fn duplicates_a_node_with_its_children_under_the_same_parent() {
        let mut set = plant();
        for node in &mut set.nodes {
            node.base_mut().comments = vec!["<!-- c -->".into()];
        }
        let original = set.clone();
        let copy = duplicate_node(&mut set, &ReferenceLibrary::default(), &id(2)).unwrap();
        assert!(node(&set, &copy).base().comments.is_empty());

        assert_eq!(copy, id(13), "the next free number in the namespace");
        let copy_node = node(&set, &copy).base();
        assert_eq!(copy_node.browse_name.to_string(), "1:Boiler_Copy");
        assert_eq!(copy_node.display_name.text, "Boiler_Copy");
        assert_eq!(copy_node.description.as_ref().unwrap().text, "Main boiler");
        assert_eq!(parent_node_id(&set, &copy), Some(id(1)));
        // 親が順方向参照で記録していた親子関係は、複製側に逆方向参照として記録する。
        // 子孫どうしの参照は複製先を指し、外のノードへの参照はそのまま
        assert_eq!(
            refs(&set, &copy),
            [
                r("HasTypeDefinition", true, "ns=1;i=10"),
                r("ns=1;i=900", true, "ns=1;i=14"),
                r("HasComponent", false, "ns=1;i=1"),
            ]
        );

        let child = id(14);
        assert_eq!(
            node(&set, &child).base().browse_name.to_string(),
            "1:Temperature",
            "only the duplicated node itself is renamed"
        );
        assert_eq!(
            node(&set, &child).base().display_name.text,
            "Temperature (°C)"
        );
        assert_eq!(parent_node_id(&set, &child), Some(copy.clone()));
        assert_eq!(
            refs(&set, &child),
            [
                r("HasComponent", false, "ns=1;i=13"),
                r("HasTypeDefinition", true, "i=63"),
            ]
        );

        assert_eq!(set.nodes.len(), original.nodes.len() + 2);
        assert_eq!(&set.nodes[..original.nodes.len()], &original.nodes[..]);
        assert_eq!(
            children_names(&set, &id(1)),
            ["1:Boiler", "1:Pump", "1:Boiler_Copy"]
        );
        assert_eq!(children_names(&set, &copy), ["1:Temperature"]);
    }

    #[test]
    fn copies_get_names_that_their_siblings_do_not_use() {
        let mut set = plant();
        duplicate_node(&mut set, &ReferenceLibrary::default(), &id(2)).unwrap();
        let second = duplicate_node(&mut set, &ReferenceLibrary::default(), &id(2)).unwrap();
        assert_eq!(
            node(&set, &second).base().browse_name.to_string(),
            "1:Boiler_Copy2"
        );
        // 上位のノードは、同じく Objects フォルダの下にあるノードと名前を比べる
        let plant_copy = duplicate_node(&mut set, &ReferenceLibrary::default(), &id(1)).unwrap();
        assert_eq!(
            node(&set, &plant_copy).base().browse_name.to_string(),
            "1:Plant_Copy"
        );
        assert!(refs(&set, &plant_copy).contains(&r("Organizes", false, "i=85")));
    }

    #[test]
    fn duplicating_a_type_copies_its_declarations_but_not_its_subtypes() {
        let mut set = plant();
        let copy = duplicate_node(&mut set, &ReferenceLibrary::default(), &id(10)).unwrap();
        assert_eq!(set.nodes.len(), plant().nodes.len() + 2);
        assert_eq!(
            refs(&set, &copy),
            [
                r("HasSubtype", false, "i=58"),
                r("HasComponent", true, "ns=1;i=14"),
            ],
            "the subtypes stay subtypes of the original only"
        );
        assert_eq!(
            node(&set, &copy).base().browse_name.to_string(),
            "1:BoilerType_Copy"
        );
        let declaration = id(14);
        assert_eq!(
            node(&set, &declaration).base().browse_name.to_string(),
            "1:Level"
        );
        assert!(refs(&set, &declaration).contains(&r("HasModellingRule", true, "i=78")));
        assert_eq!(parent_node_id(&set, &declaration), Some(copy));
    }

    #[test]
    fn duplicating_needs_an_existing_node() {
        let mut set = plant();
        assert_eq!(
            duplicate_node(&mut set, &ReferenceLibrary::default(), &id(99)),
            Err(EditError::NodeNotFound(id(99)))
        );
    }

    fn link(parent: NodeId, reference_type: &str) -> ParentLink {
        ParentLink {
            node_id: parent,
            reference_type: reference_type.into(),
        }
    }

    #[test]
    fn moves_a_node_and_its_children_to_another_parent() {
        let mut set = plant();
        // Boiler の親子関係は親（Plant）側に記録されている
        move_node(
            &mut set,
            &ReferenceLibrary::default(),
            &id(2),
            link(id(4), "Organizes"),
        )
        .unwrap();
        assert_eq!(
            refs(&set, &id(1)),
            [
                r("Organizes", false, "i=85"),
                r("HasTypeDefinition", true, "i=58"),
            ]
        );
        assert_eq!(
            refs(&set, &id(2)),
            [
                r("HasTypeDefinition", true, "ns=1;i=10"),
                r("ns=1;i=900", true, "ns=1;i=3"),
                r("Organizes", false, "ns=1;i=4"),
            ]
        );
        assert_eq!(parent_node_id(&set, &id(2)), Some(id(4)));
        assert_eq!(children_names(&set, &id(4)), ["1:Boiler"]);
        assert_eq!(children_names(&set, &id(2)), ["1:Temperature"]);

        // Temperature の親子関係は子側に記録されている
        move_node(
            &mut set,
            &ReferenceLibrary::default(),
            &id(3),
            link(id(1), "HasComponent"),
        )
        .unwrap();
        assert_eq!(
            refs(&set, &id(3)),
            [
                r("HasTypeDefinition", true, "i=63"),
                r("HasComponent", false, "ns=1;i=1"),
            ]
        );
        assert_eq!(parent_node_id(&set, &id(3)), Some(id(1)));
        assert_eq!(children_names(&set, &id(1)), ["1:Temperature", "1:Pump"]);
    }

    #[test]
    fn moves_a_node_under_a_standard_node() {
        let mut set = plant();
        move_node(
            &mut set,
            &ReferenceLibrary::default(),
            &id(4),
            link(NodeId::numeric(0, 85), "Organizes"),
        )
        .unwrap();
        assert_eq!(parent_node_id(&set, &id(4)), None);
        assert_eq!(
            refs(&set, &id(4)),
            [
                r("HasTypeDefinition", true, "i=58"),
                r("Organizes", false, "i=85"),
            ]
        );
    }

    #[test]
    fn selected_descendants_of_selected_nodes_are_left_out() {
        let set = plant();
        // Temperature は Boiler の子。重複も除き、選んだ順に並べる
        assert_eq!(
            topmost(
                &set,
                &ReferenceLibrary::default(),
                &[id(3), id(2), id(2), id(4)]
            ),
            vec![id(2), id(4)]
        );
        assert_eq!(
            topmost(&set, &ReferenceLibrary::default(), &[id(11), id(3)]),
            vec![id(11), id(3)]
        );
    }

    #[test]
    fn duplicates_several_nodes_at_once() {
        let mut set = plant();
        let copies = duplicate_nodes(
            &mut set,
            &ReferenceLibrary::default(),
            &[id(2), id(3), id(4)],
        )
        .unwrap();
        // Temperature は Boiler と一緒に複製されるので、別には複製しない
        assert_eq!(copies, vec![id(13), id(15)]);
        assert_eq!(
            children_names(&set, &id(1)),
            ["1:Boiler", "1:Pump", "1:Boiler_Copy", "1:Pump_Copy"]
        );
        assert_eq!(children_names(&set, &id(13)), ["1:Temperature"]);
        assert_eq!(
            duplicate_nodes(&mut set, &ReferenceLibrary::default(), &[id(4), id(99)]),
            Err(EditError::NodeNotFound(id(99)))
        );
        assert_eq!(
            duplicate_nodes(&mut set, &ReferenceLibrary::default(), &[]),
            Err(EditError::EmptySelection)
        );
    }

    #[test]
    fn moves_several_nodes_at_once() {
        let mut set = plant();
        move_nodes(
            &mut set,
            &ReferenceLibrary::default(),
            &[id(3), id(2)],
            link(id(4), "Organizes"),
        )
        .unwrap();
        // Temperature は Boiler と一緒に移り、Boiler の子のまま
        assert_eq!(children_names(&set, &id(4)), ["1:Boiler"]);
        assert_eq!(children_names(&set, &id(2)), ["1:Temperature"]);
        assert_eq!(children_names(&set, &id(1)), ["1:Pump"]);

        let mut set = plant();
        assert_eq!(
            move_nodes(
                &mut set,
                &ReferenceLibrary::default(),
                &[id(4), id(2)],
                link(id(3), "HasComponent")
            ),
            Err(EditError::MoveIntoOwnSubtree(id(2)))
        );
        assert_eq!(
            move_nodes(
                &mut set,
                &ReferenceLibrary::default(),
                &[],
                link(id(3), "HasComponent")
            ),
            Err(EditError::EmptySelection)
        );
    }

    #[test]
    fn moves_nodes_into_a_parent_keeping_how_they_were_attached() {
        let mut set = plant();
        // Pump は Plant に HasComponent でつながっていたので、Boiler の下でも HasComponent
        move_nodes_into(&mut set, &ReferenceLibrary::default(), &[id(4)], &id(2)).unwrap();
        assert_eq!(children_names(&set, &id(2)), ["1:Temperature", "1:Pump"]);
        assert!(refs(&set, &id(4)).contains(&r("HasComponent", false, "ns=1;i=2")));
        assert_eq!(parent_node_id(&set, &id(4)), Some(id(2)));
        assert_eq!(
            move_nodes_into(&mut set, &ReferenceLibrary::default(), &[id(1)], &id(4)),
            Err(EditError::MoveIntoOwnSubtree(id(1)))
        );

        let mut set = plant();
        set.nodes.push(set.find_node(&id(4)).unwrap().clone());
        let index = set.nodes.len() - 1;
        let orphan = set.nodes[index].base_mut();
        orphan.node_id = id(20);
        orphan.browse_name = QualifiedName::new(1, "Orphan");
        orphan
            .references
            .retain(|r| r.reference_type == "HasTypeDefinition");
        move_nodes_into(&mut set, &ReferenceLibrary::default(), &[id(20)], &id(4)).unwrap();
        // 親とのつながりが無かったノードは親から決める
        assert!(refs(&set, &id(20)).contains(&r("HasComponent", false, "ns=1;i=4")));
        assert_eq!(
            move_nodes_into(&mut set, &ReferenceLibrary::default(), &[], &id(4)),
            Err(EditError::EmptySelection)
        );
    }

    #[test]
    fn chooses_the_reference_to_a_new_parent_from_the_parent_and_the_child() {
        let mut set = plant();
        let pump = set.find_node(&id(4)).unwrap().clone();
        let temperature = set.find_node(&id(3)).unwrap().clone();
        assert_eq!(
            child_reference_type(&set, &NodeId::numeric(0, 85), &pump),
            "Organizes"
        );
        assert_eq!(child_reference_type(&set, &id(1), &pump), "HasComponent");
        assert_eq!(
            child_reference_type(&set, &id(99), &temperature),
            "HasComponent"
        );

        let mut property = temperature.clone();
        property.base_mut().references = vec![Reference {
            reference_type: "HasTypeDefinition".into(),
            is_forward: true,
            target: NodeId::numeric(0, 68),
        }];
        assert_eq!(child_reference_type(&set, &id(1), &property), "HasProperty");

        // フォルダー（FolderType のインスタンス）の下は Organizes
        for reference in &mut set.nodes[0].base_mut().references {
            if reference.reference_type == "HasTypeDefinition" {
                reference.target = NodeId::numeric(0, 61);
            }
        }
        assert_eq!(child_reference_type(&set, &id(1), &pump), "Organizes");
    }

    #[test]
    fn finds_how_a_node_hangs_from_its_parent_past_other_inverse_references() {
        let mut set = plant();
        assert_eq!(
            parent_reference_type(&set, &ReferenceLibrary::default(), &id(4)).as_deref(),
            Some("HasComponent")
        );
        // 階層でない逆向き参照が先にあっても、その後ろの階層参照を見つける
        set.nodes[3].base_mut().references.insert(
            0,
            Reference {
                reference_type: "GeneratesEvent".into(),
                is_forward: false,
                target: id(1),
            },
        );
        assert_eq!(
            parent_reference_type(&set, &ReferenceLibrary::default(), &id(4)).as_deref(),
            Some("HasComponent")
        );
        assert_eq!(
            parent_reference_type(&set, &ReferenceLibrary::default(), &id(12)),
            None
        );
        assert_eq!(
            parent_reference_type(&set, &ReferenceLibrary::default(), &id(99)),
            None
        );
    }

    #[test]
    fn refuses_moves_that_cannot_be_made() {
        let mut set = plant();
        let cases = [
            (
                id(99),
                link(id(1), "Organizes"),
                EditError::NodeNotFound(id(99)),
            ),
            (
                id(10),
                link(id(1), "Organizes"),
                EditError::CannotMove(id(10)),
            ),
            (id(2), link(id(1), " "), EditError::EmptyReferenceType),
            (
                id(2),
                link(id(98), "Organizes"),
                EditError::ParentNotFound(id(98)),
            ),
            (
                id(2),
                link(id(2), "Organizes"),
                EditError::MoveIntoOwnSubtree(id(2)),
            ),
            (
                id(2),
                link(id(3), "Organizes"),
                EditError::MoveIntoOwnSubtree(id(2)),
            ),
        ];
        for (node_id, parent, expected) in cases {
            assert_eq!(
                move_node(&mut set, &ReferenceLibrary::default(), &node_id, parent),
                Err(expected)
            );
        }
        assert_eq!(set, plant(), "a refused move changes nothing");
        assert_eq!(
            EditError::CannotMove(id(10)).to_string(),
            "Only Objects, Variables and Methods can be moved (ns=1;i=10)"
        );
        assert_eq!(
            EditError::MoveIntoOwnSubtree(id(2)).to_string(),
            "ns=1;i=2 cannot be moved under itself or one of its children"
        );
    }

    #[test]
    fn keeps_the_original_order_of_references_it_does_not_touch() {
        let mut set = plant();
        let extra = Reference {
            reference_type: "HasComponent".into(),
            is_forward: true,
            target: id(4),
        };
        set.nodes[1].base_mut().references.push(extra);
        // Pump の親が 2 つ（Plant と Boiler）になっても、移動すればどちらの親子関係も外れる
        move_node(
            &mut set,
            &ReferenceLibrary::default(),
            &id(4),
            link(id(3), "HasComponent"),
        )
        .unwrap();
        assert!(!refs(&set, &id(2))
            .iter()
            .any(|(_, _, target)| target == "ns=1;i=4"));
        assert_eq!(children_names(&set, &id(3)), ["1:Pump"]);
    }

    /// Plant ─┬ Server（標準ノード。NodeSet には無い）
    ///        └ Pump。Pump2 は Server の下にあると記録している
    const WITH_EXTERNAL_CHILD: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:plant</Uri></NamespaceUris>
  <UAObject NodeId="ns=1;i=1" BrowseName="1:Plant">
    <DisplayName>Plant</DisplayName>
    <References>
      <Reference ReferenceType="Organizes">i=2253</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=2</Reference>
    </References>
  </UAObject>
  <UAObject NodeId="ns=1;i=2" BrowseName="1:Pump"><DisplayName>Pump</DisplayName></UAObject>
  <UAObject NodeId="ns=1;i=3" BrowseName="1:Pump2">
    <DisplayName>Pump2</DisplayName>
    <References><Reference ReferenceType="Organizes" IsForward="false">i=2253</Reference></References>
  </UAObject>
</UANodeSet>"#;

    #[test]
    fn duplicates_a_node_that_organizes_a_node_outside_the_nodeset() {
        let mut set = crate::xml::read_nodeset(WITH_EXTERNAL_CHILD).unwrap();
        let copy = duplicate_node(&mut set, &ReferenceLibrary::default(), &id(1)).unwrap();
        // 外のノードは複製せず、参照だけを残す。外のノードを通した先の Pump2 も複製しない
        assert_eq!(set.nodes.len(), 5);
        assert_eq!(
            refs(&set, &copy),
            [
                r("Organizes", true, "i=2253"),
                r("HasComponent", true, "ns=1;i=5"),
            ]
        );
    }

    #[test]
    fn does_not_move_a_node_under_a_descendant_outside_the_nodeset() {
        let mut set = crate::xml::read_nodeset(WITH_EXTERNAL_CHILD).unwrap();
        let parent = ParentLink {
            node_id: NodeId::numeric(0, 2253),
            reference_type: "Organizes".into(),
        };
        assert_eq!(
            move_node(&mut set, &ReferenceLibrary::default(), &id(1), parent),
            Err(EditError::MoveIntoOwnSubtree(id(1)))
        );
    }

    #[test]
    fn numbers_continue_from_the_lowest_free_one_after_the_largest() {
        let mut set = plant();
        set.nodes[0].base_mut().node_id = NodeId::numeric(1, u32::MAX - 1);
        let used: HashSet<NodeId> = set.nodes.iter().map(|n| n.node_id().clone()).collect();
        let free: Vec<NodeId> = (1..)
            .map(|n| NodeId::numeric(1, n))
            .filter(|id| !used.contains(id))
            .take(2)
            .collect();
        let mut allocator = NodeIdAllocator::new(&set);
        assert_eq!(allocator.next(1), NodeId::numeric(1, u32::MAX));
        assert_eq!([allocator.next(1), allocator.next(1)], free[..]);
        assert_eq!(allocator.next(2), NodeId::numeric(2, 1));

        set.nodes[0].base_mut().node_id = NodeId::numeric(1, u32::MAX);
        assert_eq!(
            crate::domain::editor::next_numeric_node_id(&set, 1),
            free[0]
        );
    }
}
