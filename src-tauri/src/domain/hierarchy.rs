//! 階層参照（HierarchicalReferences のサブタイプ）に基づくノードツリーの構築

use std::cell::RefCell;
use std::collections::HashMap;

use serde::Serialize;

use super::instantiate::supertype;
use super::reference_type::reference_type_id;
use super::standard_ids::HAS_SUBTYPE_ID;
use super::{Identifier, NodeId, NodeSet, ReferenceLibrary};

/// 標準の階層参照型（名前, ns=0 の数値 NodeId）
pub(super) const HIERARCHICAL_REFERENCE_TYPES: [(&str, u32); 11] = [
    ("HierarchicalReferences", 33),
    ("HasChild", 34),
    ("Organizes", 35),
    ("HasEventSource", 36),
    ("Aggregates", 44),
    ("HasSubtype", 45),
    ("HasProperty", 46),
    ("HasComponent", 47),
    ("HasNotifier", 48),
    ("HasOrderedComponent", 49),
    ("HasAddIn", 17604),
];

/// 階層参照だが、親が子を所有することを表さない標準の参照型
/// （HierarchicalReferences・HasEventSource・HasNotifier）
const NOT_OWNING_REFERENCE_TYPES: [u32; 3] = [33, 36, 48];
/// 上位の型をたどる回数の上限（循環した継承で止まらなくならないように）
const MAX_DEPTH: usize = 32;

/// ツリーの 1 要素。`index` は `NodeSet::nodes` 内の位置（NodeId 重複時も一意に参照できる）
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TreeItem {
    pub index: usize,
    pub children: Vec<TreeItem>,
}

/// 参照型の、階層参照としての分類
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct HierarchyKind {
    hierarchical: bool,
    /// 親から子への参照か
    child: bool,
    /// 標準の階層参照型の派生型か
    derived: bool,
}

/// 階層参照型の判定。標準の型でなければ、NodeSet と参照用 NodeSet の HasSubtype で上位の型をたどる。
/// たどるのは重いので、結果を表記（Alias 名・NodeId 文字列・標準参照型名）ごとに覚える
pub(super) struct HierarchicalTypes<'a> {
    set: &'a NodeSet,
    library: &'a ReferenceLibrary,
    known: RefCell<HashMap<String, HierarchyKind>>,
}

impl<'a> HierarchicalTypes<'a> {
    pub(super) fn new(set: &'a NodeSet, library: &'a ReferenceLibrary) -> Self {
        Self {
            set,
            library,
            known: RefCell::default(),
        }
    }

    /// 階層参照か
    pub(super) fn is_hierarchical(&self, reference_type: &str) -> bool {
        self.kind(reference_type).hierarchical
    }

    /// 親から子への参照（HasSubtype を除く階層参照）か。
    /// 標準の型の派生型は、上位の型が所有を表すものだけを子とする（つなぐだけの相手を複製しないように）
    pub(super) fn is_child(&self, reference_type: &str) -> bool {
        self.kind(reference_type).child
    }

    fn kind(&self, reference_type: &str) -> HierarchyKind {
        if let Some(kind) = self.known.borrow().get(reference_type) {
            return *kind;
        }
        let kind = self.classify(reference_type);
        self.known
            .borrow_mut()
            .insert(reference_type.to_string(), kind);
        kind
    }

    fn classify(&self, reference_type: &str) -> HierarchyKind {
        let Some(id) = reference_type_id(self.set, reference_type) else {
            return HierarchyKind::default();
        };
        if let Some(standard) = standard_hierarchical_type(&id) {
            return HierarchyKind {
                hierarchical: true,
                child: standard != HAS_SUBTYPE_ID,
                derived: false,
            };
        }
        match self.standard_supertype(id) {
            Some(standard) => HierarchyKind {
                hierarchical: true,
                child: standard != HAS_SUBTYPE_ID
                    && !NOT_OWNING_REFERENCE_TYPES.contains(&standard),
                derived: true,
            },
            None => HierarchyKind::default(),
        }
    }

    /// 上位の型をたどって最初に見つかる標準の階層参照型。
    /// 参照用 NodeSet の型の先は、その NodeSet の番号のままたどる
    fn standard_supertype(&self, type_id: NodeId) -> Option<u32> {
        let (mut set, mut current) = (self.set, type_id);
        for _ in 0..MAX_DEPTH {
            if let Some(standard) = standard_hierarchical_type(&current) {
                return Some(standard);
            }
            current = match supertype(set, &current) {
                Some(parent) => parent,
                None => {
                    let (_, mapping, node) = self.library.find(&set.namespace_uris, &current)?;
                    set = mapping.from;
                    supertype(set, node.node_id())?
                }
            };
        }
        None
    }
}

/// 標準の階層参照型なら、その番号
fn standard_hierarchical_type(id: &NodeId) -> Option<u32> {
    match id {
        NodeId {
            namespace_index: 0,
            identifier: Identifier::Numeric(value),
        } => HIERARCHICAL_REFERENCE_TYPES
            .iter()
            .map(|(_, id)| *id)
            .find(|id| id == value),
        _ => None,
    }
}

/// 親から子への参照（HasSubtype を除く階層参照）か（[`HierarchicalTypes::is_child`] を 1 回だけ使う）
pub(super) fn is_child_reference(set: &NodeSet, reference_type: &str) -> bool {
    HierarchicalTypes::new(set, &ReferenceLibrary::default()).is_child(reference_type)
}

/// 参照型（Alias 名・NodeId 文字列・標準参照型名）が階層参照か判定する。
/// 独自の参照型は、NodeSet の中で上位の型をたどる
pub fn is_hierarchical_reference_type(set: &NodeSet, reference_type: &str) -> bool {
    HierarchicalTypes::new(set, &ReferenceLibrary::default()).is_hierarchical(reference_type)
}

/// [`build_tree_with_references`] と同じ。参照用 NodeSet は使わない
pub fn build_tree(set: &NodeSet) -> Vec<TreeItem> {
    build_tree_with_references(set, &ReferenceLibrary::default())
}

/// NodeSet 内の階層参照からノードツリーを構築する。
///
/// - 親が NodeSet 外（例: `i=85` Objects フォルダ）またはいないノードはルートになる
/// - 複数の親を持つノードは最初に見つかった親の下にのみ置く。標準の階層参照の親を、
///   派生した参照型の親より優先する
/// - 独自の参照型は、`library`（参照用 NodeSet）も使って上位の型をたどる
/// - 循環する親子関係は、循環を作る辺を無視して全ノードがちょうど 1 回現れるようにする
/// - 兄弟の順序は NodeSet 内の出現順
pub fn build_tree_with_references(set: &NodeSet, library: &ReferenceLibrary) -> Vec<TreeItem> {
    let types = HierarchicalTypes::new(set, library);
    let nodes = &set.nodes;
    let index_of = set.node_positions();

    let mut parent: Vec<Option<usize>> = vec![None; nodes.len()];
    for derived in [false, true] {
        for (index, node) in nodes.iter().enumerate() {
            for reference in &node.base().references {
                let kind = types.kind(&reference.reference_type);
                if !kind.hierarchical || kind.derived != derived {
                    continue;
                }
                let Some(&other) = index_of.get(&reference.target) else {
                    continue;
                };
                let (p, c) = if reference.is_forward {
                    (index, other)
                } else {
                    (other, index)
                };
                if parent[c].is_none() && !is_ancestor_or_self(&parent, c, p) {
                    parent[c] = Some(p);
                }
            }
        }
    }

    let mut children: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
    for (child, p) in parent.iter().enumerate() {
        if let Some(p) = p {
            children[*p].push(child);
        }
    }
    (0..nodes.len())
        .filter(|&index| parent[index].is_none())
        .map(|index| subtree(index, &children))
        .collect()
}

/// `candidate` が `node` 自身またはその祖先か（親子関係は常に森なので必ず停止する）
fn is_ancestor_or_self(parent: &[Option<usize>], candidate: usize, node: usize) -> bool {
    let mut current = Some(node);
    while let Some(index) = current {
        if index == candidate {
            return true;
        }
        current = parent[index];
    }
    false
}

fn subtree(index: usize, children: &[Vec<usize>]) -> TreeItem {
    TreeItem {
        index,
        children: children[index]
            .iter()
            .map(|&child| subtree(child, children))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Alias, NodeBase, NodeId, QualifiedName, Reference, UANode, UAObject};

    fn node(id: u32, references: &[(&str, bool, NodeId)]) -> UANode {
        let mut base = NodeBase::new(NodeId::numeric(1, id), QualifiedName::new(1, "N"));
        base.references = references
            .iter()
            .map(|(reference_type, is_forward, target)| Reference {
                reference_type: (*reference_type).into(),
                is_forward: *is_forward,
                target: target.clone(),
            })
            .collect();
        UANode::Object(UAObject {
            base,
            parent_node_id: None,
            event_notifier: 0,
        })
    }

    fn ns1(id: u32) -> NodeId {
        NodeId::numeric(1, id)
    }

    fn leaf(index: usize) -> TreeItem {
        TreeItem {
            index,
            children: vec![],
        }
    }

    fn branch(index: usize, children: Vec<TreeItem>) -> TreeItem {
        TreeItem { index, children }
    }

    fn set_with(nodes: Vec<UANode>) -> NodeSet {
        NodeSet {
            nodes,
            ..NodeSet::default()
        }
    }

    #[test]
    fn child_references_are_hierarchical_but_not_subtypes() {
        let set = NodeSet::default();
        for child in ["HasComponent", "HasProperty", "Organizes", "i=47"] {
            assert!(is_child_reference(&set, child), "{child}");
        }
        for other in ["HasSubtype", "i=45", "HasTypeDefinition", "i=40"] {
            assert!(!is_child_reference(&set, other), "{other}");
        }
    }

    #[test]
    fn puts_add_ins_under_the_node_they_are_added_to() {
        let set = set_with(vec![
            node(1, &[("HasAddIn", true, ns1(2))]),
            node(2, &[]),
            node(3, &[("i=17604", false, ns1(1))]),
        ]);
        assert!(is_hierarchical_reference_type(&set, "HasAddIn"));
        assert!(is_hierarchical_reference_type(&set, "i=17604"));
        assert_eq!(build_tree(&set), vec![branch(0, vec![leaf(1), leaf(2)])]);
    }

    #[test]
    fn recognizes_standard_hierarchical_reference_types_by_name_id_and_alias() {
        let set = NodeSet {
            aliases: vec![
                Alias {
                    alias: "Comp".into(),
                    node_id: NodeId::numeric(0, 47),
                },
                Alias {
                    alias: "HasTypeDefinition".into(),
                    node_id: NodeId::numeric(0, 40),
                },
            ],
            ..NodeSet::default()
        };
        for hierarchical in [
            "HierarchicalReferences",
            "HasChild",
            "Organizes",
            "HasEventSource",
            "Aggregates",
            "HasSubtype",
            "HasProperty",
            "HasComponent",
            "HasNotifier",
            "HasOrderedComponent",
            "i=35",
            "i=49",
            "Comp",
        ] {
            assert!(
                is_hierarchical_reference_type(&set, hierarchical),
                "{hierarchical}"
            );
        }
        for other in [
            "HasTypeDefinition",
            "HasModellingRule",
            "i=40",
            "ns=1;i=35",
            "ns=1;s=Organizes",
            "GeneratesEvent",
        ] {
            assert!(!is_hierarchical_reference_type(&set, other), "{other}");
        }
    }

    #[test]
    fn builds_tree_from_forward_and_inverse_references() {
        let set = set_with(vec![
            // 0: ルート（親は NodeSet 外の Objects フォルダ）
            node(1, &[("Organizes", false, NodeId::numeric(0, 85))]),
            // 1, 2: 逆方向参照で 0 を親として指す
            node(2, &[("HasComponent", false, ns1(1))]),
            node(3, &[("HasProperty", false, ns1(1))]),
            // 3: 順方向参照で 4 を子に持つ
            node(4, &[("Organizes", true, ns1(5))]),
            node(5, &[]),
            // 5: 非階層参照のみ → ルート
            node(6, &[("HasTypeDefinition", true, ns1(1))]),
        ]);
        assert_eq!(
            build_tree(&set),
            vec![
                branch(0, vec![leaf(1), leaf(2)]),
                branch(3, vec![leaf(4)]),
                leaf(5),
            ]
        );
    }

    #[test]
    fn places_node_with_multiple_parents_under_first_found_parent_only() {
        let set = set_with(vec![
            node(1, &[("HasComponent", true, ns1(3))]),
            node(2, &[("Organizes", true, ns1(3))]),
            node(3, &[]),
        ]);
        assert_eq!(build_tree(&set), vec![branch(0, vec![leaf(2)]), leaf(1)]);
    }

    #[test]
    fn ignores_edges_that_would_create_cycles_and_self_references() {
        let set = set_with(vec![
            node(
                1,
                &[("HasComponent", true, ns1(2)), ("Organizes", true, ns1(1))],
            ),
            node(2, &[("HasComponent", true, ns1(3))]),
            // 3 → 1 は循環になるため無視
            node(3, &[("HasComponent", true, ns1(1))]),
        ]);
        assert_eq!(
            build_tree(&set),
            vec![branch(0, vec![branch(1, vec![leaf(2)])])]
        );
    }

    #[test]
    fn keeps_duplicate_node_ids_as_separate_items() {
        let set = set_with(vec![
            node(1, &[]),
            node(1, &[]),
            node(2, &[("HasComponent", false, ns1(1))]),
        ]);
        // 参照先 NodeId は最初に定義されたノードに解決される
        assert_eq!(build_tree(&set), vec![branch(0, vec![leaf(2)]), leaf(1)]);
    }

    #[test]
    fn builds_tree_for_minimal_fixture() {
        let xml = include_str!("../../tests/fixtures/minimal_nodeset2.xml");
        let set = crate::xml::read_nodeset(xml).unwrap();
        assert_eq!(build_tree(&set), vec![branch(0, vec![leaf(1)])]);
        assert_eq!(build_tree(&NodeSet::default()), vec![]);
    }

    #[test]
    fn serializes_as_camel_case_json() {
        let json = serde_json::to_value(branch(0, vec![leaf(1)])).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"index": 0, "children": [{"index": 1, "children": []}]})
        );
    }

    /// Holds は HasComponent の派生型 Carries の派生型、Wires は HierarchicalReferences の派生型、
    /// Watches は NonHierarchicalReferences の派生型。LoopA と LoopB は互いの上位の型になっている
    const CUSTOM: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:plant</Uri></NamespaceUris>
  <Aliases><Alias Alias="Holds">ns=1;i=101</Alias></Aliases>
  <UAReferenceType NodeId="ns=1;i=100" BrowseName="1:Carries">
    <DisplayName>Carries</DisplayName>
    <References>
      <Reference ReferenceType="HasSubtype" IsForward="false">i=47</Reference>
      <Reference ReferenceType="HasSubtype">ns=1;i=101</Reference>
    </References>
  </UAReferenceType>
  <UAReferenceType NodeId="ns=1;i=101" BrowseName="1:Holds"><DisplayName>Holds</DisplayName></UAReferenceType>
  <UAReferenceType NodeId="ns=1;i=102" BrowseName="1:Wires">
    <DisplayName>Wires</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=33</Reference></References>
  </UAReferenceType>
  <UAReferenceType NodeId="ns=1;i=103" BrowseName="1:Watches">
    <DisplayName>Watches</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=32</Reference></References>
  </UAReferenceType>
  <UAReferenceType NodeId="ns=1;i=104" BrowseName="1:LoopA">
    <DisplayName>LoopA</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">ns=1;i=105</Reference></References>
  </UAReferenceType>
  <UAReferenceType NodeId="ns=1;i=105" BrowseName="1:LoopB">
    <DisplayName>LoopB</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">ns=1;i=104</Reference></References>
  </UAReferenceType>
</UANodeSet>"#;

    #[test]
    fn follows_the_supertypes_of_custom_reference_types() {
        let set = crate::xml::read_nodeset(CUSTOM).unwrap();
        for (reference_type, hierarchical, child) in [
            ("ns=1;i=100", true, true),
            ("Holds", true, true),
            // 所有を表さない階層参照なので、複製や移動では子として扱わない
            ("ns=1;i=102", true, false),
            ("ns=1;i=103", false, false),
            ("ns=1;i=104", false, false),
            ("ns=1;i=999", false, false),
        ] {
            assert_eq!(
                (
                    is_hierarchical_reference_type(&set, reference_type),
                    is_child_reference(&set, reference_type)
                ),
                (hierarchical, child),
                "{reference_type}"
            );
        }
    }

    #[test]
    fn puts_nodes_under_parents_linked_by_custom_reference_types() {
        let mut set = crate::xml::read_nodeset(CUSTOM).unwrap();
        set.nodes.truncate(3);
        set.nodes.extend([
            // Wires は先に見つかっても、標準の階層参照の親を優先する
            node(1, &[("ns=1;i=102", true, ns1(3)), ("Holds", true, ns1(2))]),
            node(2, &[("HasComponent", true, ns1(3))]),
            node(3, &[]),
        ]);
        assert_eq!(
            build_tree(&set),
            vec![
                branch(0, vec![leaf(1)]),
                leaf(2),
                branch(3, vec![branch(4, vec![leaf(5)])])
            ]
        );
    }
}
