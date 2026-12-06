//! NodeSet の基本バリデーション

use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use serde::Serialize;
use thiserror::Error;

use super::method_arguments::data_type_id;
use super::property::is_reference_type;
use super::{is_hierarchical_reference_type, NodeClass, NodeId, NodeSet, QualifiedName, UANode};

const HAS_MODELLING_RULE_ID: u32 = 37;
const HAS_TYPE_DEFINITION_ID: u32 = 40;
const HAS_SUBTYPE_ID: u32 = 45;
const MANDATORY_ID: u32 = 78;

/// バリデーションで検出された問題
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Error)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ValidationIssue {
    /// 同じ NodeId を持つノードが複数ある
    #[error("NodeId {node_id} is defined {count} times")]
    DuplicateNodeId { node_id: NodeId, count: usize },
    /// 参照先ノードがこの NodeSet 内に存在しない
    #[error("{node_id} has a {reference_type} reference to missing node {target}")]
    UnresolvedReference {
        node_id: NodeId,
        reference_type: String,
        target: NodeId,
    },
    /// Object・Variable に HasTypeDefinition が無い
    #[error("{node_id} has no type definition")]
    MissingTypeDefinition { node_id: NodeId },
    /// HasTypeDefinition の参照先が、ノードの種類に合う型（ObjectType・VariableType）ではない
    #[error("The type definition {type_definition} of {node_id} is not a matching type")]
    InvalidTypeDefinition {
        node_id: NodeId,
        type_definition: NodeId,
    },
    /// DataType（Variable・VariableType の属性、または定義の Field）が DataType として解決できない
    #[error("{node_id} uses the unknown DataType {data_type}{}", field_suffix(.field))]
    UnknownDataType {
        node_id: NodeId,
        data_type: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        field: Option<String>,
    },
    /// 型定義の Mandatory なインスタンス宣言に当たる子が無い
    #[error("{node_id} lacks the mandatory child {browse_name} of {type_definition}")]
    MissingMandatoryChild {
        node_id: NodeId,
        type_definition: NodeId,
        browse_name: QualifiedName,
    },
    /// 同じ親の子に同じ BrowseName が複数ある
    #[error("{node_id} has {count} children named {browse_name}")]
    DuplicateBrowseName {
        node_id: NodeId,
        browse_name: QualifiedName,
        count: usize,
    },
}

fn field_suffix(field: &Option<String>) -> String {
    field
        .as_ref()
        .map(|name| format!(" in field {name}"))
        .unwrap_or_default()
}

/// NodeSet を検査し、検出した問題を次の順で返す。
///
/// 1. 重複 NodeId（初出順）
/// 2. 未解決参照（ノード・参照順）
/// 3. ノードごとの問題（ノード順に、TypeDefinition の欠落・不一致、解決できない DataType、
///    Mandatory な子の欠落）
/// 4. 子の BrowseName の重複（親が見つかった順）
///
/// 参照先・DataType・型定義の存在チェックは、この NodeSet が 1 つ以上ノードを定義している名前空間の
/// NodeId のみを対象とする。それ以外（標準ノードセット `ns=0` や依存モデル）は外部の定義とみなし検査しない。
pub fn validate(set: &NodeSet) -> Vec<ValidationIssue> {
    let model = Model::new(set);
    let mut issues = duplicate_node_ids(set);
    issues.extend(unresolved_references(&model));
    let mut mandatory_names = HashMap::new();
    for node in &set.nodes {
        issues.extend(type_definition_issues(&model, node));
        issues.extend(data_type_issues(&model, node));
        issues.extend(missing_mandatory_children(
            &model,
            node,
            &mut mandatory_names,
        ));
    }
    issues.extend(duplicate_browse_names(&model));
    issues
}

fn duplicate_node_ids(set: &NodeSet) -> Vec<ValidationIssue> {
    repeated(set.nodes.iter().map(UANode::node_id))
        .into_iter()
        .map(|(node_id, count)| ValidationIssue::DuplicateNodeId {
            node_id: node_id.clone(),
            count,
        })
        .collect()
}

/// 2 回以上現れる要素と回数（最初に現れた順）
fn repeated<T: Eq + Hash + Copy>(items: impl Iterator<Item = T>) -> Vec<(T, usize)> {
    let mut counts: HashMap<T, usize> = HashMap::new();
    let mut order = Vec::new();
    for item in items {
        let count = counts.entry(item).or_insert(0);
        if *count == 0 {
            order.push(item);
        }
        *count += 1;
    }
    order
        .into_iter()
        .map(|item| (item, counts[&item]))
        .filter(|(_, count)| *count > 1)
        .collect()
}

fn unresolved_references<'a>(model: &'a Model) -> impl Iterator<Item = ValidationIssue> + 'a {
    model.set.nodes.iter().flat_map(move |node| {
        node.base()
            .references
            .iter()
            .filter(|reference| model.is_missing(&reference.target))
            .map(|reference| ValidationIssue::UnresolvedReference {
                node_id: node.node_id().clone(),
                reference_type: reference.reference_type.clone(),
                target: reference.target.clone(),
            })
    })
}

/// Object・Variable の TypeDefinition が無い、またはノードの種類に合う型ではない
fn type_definition_issues(model: &Model, node: &UANode) -> Option<ValidationIssue> {
    let expected = match node {
        UANode::Object(_) => NodeClass::ObjectType,
        UANode::Variable(_) => NodeClass::VariableType,
        _ => return None,
    };
    let node_id = node.node_id().clone();
    let Some(type_definition) = model.type_definition(node) else {
        return Some(ValidationIssue::MissingTypeDefinition { node_id });
    };
    let target = model.find(type_definition)?;
    (target.node_class() != expected).then(|| ValidationIssue::InvalidTypeDefinition {
        node_id,
        type_definition: type_definition.clone(),
    })
}

/// Variable・VariableType の DataType と、DataType の定義の Field の DataType
fn data_type_issues(model: &Model, node: &UANode) -> Vec<ValidationIssue> {
    let data_types: Vec<(&str, Option<&str>)> = match node {
        UANode::Variable(var) => vec![(var.data_type.as_str(), None)],
        UANode::VariableType(var_type) => vec![(var_type.data_type.as_str(), None)],
        UANode::DataType(data_type) => data_type
            .definition
            .iter()
            .flat_map(|definition| &definition.fields)
            .map(|field| (field.data_type.as_str(), Some(field.name.as_str())))
            .collect(),
        _ => Vec::new(),
    };
    data_types
        .into_iter()
        .filter(|(data_type, _)| !model.is_known_data_type(data_type))
        .map(|(data_type, field)| ValidationIssue::UnknownDataType {
            node_id: node.node_id().clone(),
            data_type: data_type.to_string(),
            field: field.map(str::to_string),
        })
        .collect()
}

/// インスタンスについて、型定義（とその上位の型）の Mandatory なインスタンス宣言のうち、
/// 同じ BrowseName の子が無いもの。インスタンス宣言（ModellingRule を持つノード）は、
/// 型定義の子を繰り返さなくてよいので検査しない。`cache` は型ごとの Mandatory な BrowseName
fn missing_mandatory_children<'a>(
    model: &Model<'a>,
    node: &'a UANode,
    cache: &mut HashMap<&'a NodeId, Vec<&'a QualifiedName>>,
) -> Vec<ValidationIssue> {
    if !matches!(node, UANode::Object(_) | UANode::Variable(_))
        || model.modelling_rule(node).is_some()
    {
        return Vec::new();
    }
    let Some(type_definition) = model.type_definition(node) else {
        return Vec::new();
    };
    let Some(type_node) = model.find(type_definition) else {
        return Vec::new();
    };
    let required = cache
        .entry(type_node.node_id())
        .or_insert_with(|| model.mandatory_names(type_node.node_id()));
    let present: HashSet<&QualifiedName> = model
        .children(node.node_id())
        .filter_map(|child| model.find(child))
        .map(|child| &child.base().browse_name)
        .collect();
    required
        .iter()
        .filter(|name| !present.contains(*name))
        .map(|name| ValidationIssue::MissingMandatoryChild {
            node_id: node.node_id().clone(),
            type_definition: type_definition.clone(),
            browse_name: (*name).clone(),
        })
        .collect()
}

fn duplicate_browse_names<'a>(model: &'a Model) -> impl Iterator<Item = ValidationIssue> + 'a {
    model.parents.iter().flat_map(move |parent| {
        let names = model
            .children(parent)
            .filter_map(|child| model.find(child))
            .map(|child| &child.base().browse_name);
        repeated(names).into_iter().map(|(browse_name, count)| {
            ValidationIssue::DuplicateBrowseName {
                node_id: (*parent).clone(),
                browse_name: browse_name.clone(),
                count,
            }
        })
    })
}

/// 検証のために NodeSet から一度だけ組み立てる索引
struct Model<'a> {
    set: &'a NodeSet,
    /// NodeId → 最初に現れるノードの位置
    index: HashMap<&'a NodeId, usize>,
    local_namespaces: HashSet<u16>,
    /// 親 → 子（HasSubtype 以外の階層参照。親・子のどちらに記録されていてもよく、重複は除く）
    children: HashMap<&'a NodeId, Vec<&'a NodeId>>,
    /// 子を持つ親（見つかった順）
    parents: Vec<&'a NodeId>,
    /// 型 → NodeSet 内に記録された直接の上位の型
    supertypes: HashMap<&'a NodeId, &'a NodeId>,
    references: ReferenceKinds,
}

impl<'a> Model<'a> {
    fn new(set: &'a NodeSet) -> Self {
        let mut index = HashMap::new();
        for (position, node) in set.nodes.iter().enumerate() {
            index.entry(node.node_id()).or_insert(position);
        }
        let local_namespaces = index.keys().map(|id| id.namespace_index).collect();
        let mut references = ReferenceKinds::default();
        let mut children: HashMap<&NodeId, Vec<&NodeId>> = HashMap::new();
        let mut parents = Vec::new();
        let mut edges = HashSet::new();
        let mut supertypes = HashMap::new();
        for node in &set.nodes {
            for reference in &node.base().references {
                let (from, to) = if reference.is_forward {
                    (node.node_id(), &reference.target)
                } else {
                    (&reference.target, node.node_id())
                };
                let kind = references.kind(set, &reference.reference_type);
                if kind.is_child && edges.insert((from, to)) {
                    let list = children.entry(from).or_default();
                    if list.is_empty() {
                        parents.push(from);
                    }
                    list.push(to);
                }
                if kind.is_subtype {
                    supertypes.entry(to).or_insert(from);
                }
            }
        }
        Self {
            set,
            index,
            local_namespaces,
            children,
            parents,
            supertypes,
            references,
        }
    }

    fn find(&self, node_id: &NodeId) -> Option<&'a UANode> {
        self.index
            .get(node_id)
            .map(|&position| &self.set.nodes[position])
    }

    /// この NodeSet が定義するはずの名前空間にあるのに見つからない
    fn is_missing(&self, node_id: &NodeId) -> bool {
        self.local_namespaces.contains(&node_id.namespace_index)
            && !self.index.contains_key(node_id)
    }

    fn children(&self, parent: &NodeId) -> impl Iterator<Item = &'a NodeId> + '_ {
        self.children.get(parent).into_iter().flatten().copied()
    }

    fn type_definition(&self, node: &'a UANode) -> Option<&'a NodeId> {
        node.base()
            .references
            .iter()
            .find(|r| r.is_forward && self.references.peek(&r.reference_type).is_type_definition)
            .map(|r| &r.target)
    }

    fn modelling_rule(&self, node: &'a UANode) -> Option<&'a NodeId> {
        node.base()
            .references
            .iter()
            .find(|r| r.is_forward && self.references.peek(&r.reference_type).is_modelling_rule)
            .map(|r| &r.target)
    }

    fn is_mandatory(&self, node: &'a UANode) -> bool {
        self.modelling_rule(node) == Some(&NodeId::numeric(0, MANDATORY_ID))
    }

    /// 型と NodeSet 内の上位の型が持つ Mandatory なインスタンス宣言の BrowseName（派生側から順に、重複なし）
    fn mandatory_names(&self, type_id: &'a NodeId) -> Vec<&'a QualifiedName> {
        let mut names = Vec::new();
        let mut visited = HashSet::new();
        let mut current = Some(type_id);
        while let Some(type_id) = current.filter(|id| visited.insert(*id)) {
            for child in self.children(type_id).filter_map(|child| self.find(child)) {
                let name = &child.base().browse_name;
                if self.is_mandatory(child) && !names.contains(&name) {
                    names.push(name);
                }
            }
            current = self.supertypes.get(type_id).copied();
        }
        names
    }

    /// Alias・NodeId・組み込み型名として解決でき、外部の名前空間か、NodeSet 内の DataType を指す
    fn is_known_data_type(&self, data_type: &str) -> bool {
        match data_type_id(self.set, data_type) {
            Err(_) => false,
            Ok(id) => match self.find(&id) {
                Some(node) => matches!(node, UANode::DataType(_)),
                None => !self.local_namespaces.contains(&id.namespace_index),
            },
        }
    }
}

/// 参照型の表記ごとの分類（Alias の解決結果を表記ごとに覚えておく）
#[derive(Default)]
struct ReferenceKinds(HashMap<String, ReferenceKind>);

#[derive(Debug, Clone, Copy, Default)]
struct ReferenceKind {
    /// 親から子への参照（HasSubtype 以外の階層参照）
    is_child: bool,
    is_subtype: bool,
    is_type_definition: bool,
    is_modelling_rule: bool,
}

impl ReferenceKinds {
    fn kind(&mut self, set: &NodeSet, reference_type: &str) -> ReferenceKind {
        *self.0.entry(reference_type.to_string()).or_insert_with(|| {
            let is_subtype = is_reference_type(set, reference_type, HAS_SUBTYPE_ID);
            ReferenceKind {
                is_child: !is_subtype && is_hierarchical_reference_type(set, reference_type),
                is_subtype,
                is_type_definition: is_reference_type(set, reference_type, HAS_TYPE_DEFINITION_ID),
                is_modelling_rule: is_reference_type(set, reference_type, HAS_MODELLING_RULE_ID),
            }
        })
    }

    /// `Model::new` で分類済みの参照型（NodeSet 内のすべての参照型を分類してある）
    fn peek(&self, reference_type: &str) -> ReferenceKind {
        self.0.get(reference_type).copied().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{NodeBase, Reference, UANode, UAObject};

    fn object(id: NodeId, references: &[(&str, NodeId)]) -> UANode {
        let mut base = NodeBase::new(id, QualifiedName::new(1, "N"));
        base.references = [("HasTypeDefinition", NodeId::numeric(0, 58))]
            .iter()
            .chain(references)
            .map(|(reference_type, target)| Reference {
                reference_type: (*reference_type).into(),
                is_forward: true,
                target: target.clone(),
            })
            .collect();
        UANode::Object(UAObject {
            base,
            parent_node_id: None,
            event_notifier: 0,
        })
    }

    fn set(nodes: Vec<UANode>) -> NodeSet {
        NodeSet {
            nodes,
            ..NodeSet::default()
        }
    }

    fn ns1(id: u32) -> NodeId {
        NodeId::numeric(1, id)
    }

    #[test]
    fn valid_nodeset_has_no_issues() {
        let set = set(vec![
            object(ns1(1), &[("Organizes", NodeId::numeric(0, 85))]),
            object(ns1(2), &[("HasComponent", ns1(1))]),
        ]);
        assert_eq!(validate(&set), vec![]);
        assert_eq!(validate(&NodeSet::default()), vec![]);
    }

    #[test]
    fn minimal_fixture_is_valid() {
        let xml = include_str!("../../tests/fixtures/minimal_nodeset2.xml");
        let set = crate::xml::read_nodeset(xml).unwrap();
        assert_eq!(validate(&set), vec![]);
    }

    #[test]
    fn reports_each_duplicate_node_id_once_in_first_appearance_order() {
        let set = set(vec![
            object(ns1(2), &[]),
            object(ns1(1), &[]),
            object(ns1(2), &[]),
            object(ns1(3), &[]),
            object(ns1(1), &[]),
            object(ns1(2), &[]),
        ]);
        assert_eq!(
            validate(&set),
            vec![
                ValidationIssue::DuplicateNodeId {
                    node_id: ns1(2),
                    count: 3
                },
                ValidationIssue::DuplicateNodeId {
                    node_id: ns1(1),
                    count: 2
                },
            ]
        );
    }

    #[test]
    fn reports_missing_targets_in_namespaces_defined_by_the_nodeset() {
        let set = set(vec![
            object(
                ns1(1),
                &[
                    ("HasComponent", ns1(99)),
                    ("Organizes", NodeId::numeric(0, 12345)),
                    ("HasComponent", NodeId::numeric(2, 1)),
                ],
            ),
            object(ns1(2), &[("HasProperty", NodeId::string(1, "Missing"))]),
        ]);
        assert_eq!(
            validate(&set),
            vec![
                ValidationIssue::UnresolvedReference {
                    node_id: ns1(1),
                    reference_type: "HasComponent".into(),
                    target: ns1(99),
                },
                ValidationIssue::UnresolvedReference {
                    node_id: ns1(2),
                    reference_type: "HasProperty".into(),
                    target: NodeId::string(1, "Missing"),
                },
            ]
        );
    }

    #[test]
    fn checks_namespace_zero_when_the_nodeset_defines_it() {
        // 標準ノードセット自体を編集している場合は ns=0 も検査対象
        let set = set(vec![object(
            NodeId::numeric(0, 85),
            &[("Organizes", NodeId::numeric(0, 84))],
        )]);
        let unresolved = |reference_type: &str, target: u32| ValidationIssue::UnresolvedReference {
            node_id: NodeId::numeric(0, 85),
            reference_type: reference_type.into(),
            target: NodeId::numeric(0, target),
        };
        assert_eq!(
            validate(&set),
            vec![
                unresolved("HasTypeDefinition", 58),
                unresolved("Organizes", 84)
            ]
        );
    }

    #[test]
    fn duplicates_are_listed_before_unresolved_references() {
        let set = set(vec![
            object(ns1(1), &[("HasComponent", ns1(9))]),
            object(ns1(1), &[]),
        ]);
        let kinds: Vec<_> = validate(&set)
            .iter()
            .map(|issue| matches!(issue, ValidationIssue::DuplicateNodeId { .. }))
            .collect();
        assert_eq!(kinds, [true, false]);
    }

    #[test]
    fn issues_have_messages_and_tagged_json() {
        let duplicate = ValidationIssue::DuplicateNodeId {
            node_id: ns1(1),
            count: 2,
        };
        assert_eq!(duplicate.to_string(), "NodeId ns=1;i=1 is defined 2 times");
        assert_eq!(
            serde_json::to_value(&duplicate).unwrap(),
            serde_json::json!({"kind": "duplicateNodeId", "nodeId": "ns=1;i=1", "count": 2})
        );

        let unresolved = ValidationIssue::UnresolvedReference {
            node_id: ns1(1),
            reference_type: "HasComponent".into(),
            target: ns1(2),
        };
        assert_eq!(
            unresolved.to_string(),
            "ns=1;i=1 has a HasComponent reference to missing node ns=1;i=2"
        );
        assert_eq!(
            serde_json::to_value(&unresolved).unwrap(),
            serde_json::json!({
                "kind": "unresolvedReference",
                "nodeId": "ns=1;i=1",
                "referenceType": "HasComponent",
                "target": "ns=1;i=2"
            })
        );
    }

    const ALIASES: &str = r#"<Aliases>
    <Alias Alias="Double">i=11</Alias>
    <Alias Alias="HasComponent">i=47</Alias>
    <Alias Alias="HasProperty">i=46</Alias>
    <Alias Alias="HasSubtype">i=45</Alias>
    <Alias Alias="HasTypeDefinition">i=40</Alias>
    <Alias Alias="HasModellingRule">i=37</Alias>
    <Alias Alias="Organizes">i=35</Alias>
  </Aliases>"#;

    /// `nodes` を NodeSet にして検証する
    fn check(nodes: &str) -> Vec<ValidationIssue> {
        let xml = format!(
            r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:check</Uri></NamespaceUris>
  {ALIASES}
  {nodes}
</UANodeSet>"#
        );
        validate(&crate::xml::read_nodeset(&xml).unwrap())
    }

    fn id(raw: &str) -> NodeId {
        raw.parse().unwrap()
    }

    fn name(raw: &str) -> QualifiedName {
        QualifiedName::parse(raw).unwrap()
    }

    #[test]
    fn reports_objects_and_variables_without_type_definitions() {
        let issues = check(
            r#"<UAObject NodeId="ns=1;i=1" BrowseName="1:Plain"><DisplayName>Plain</DisplayName></UAObject>
  <UAVariable NodeId="ns=1;i=2" BrowseName="1:Value" DataType="Double"><DisplayName>Value</DisplayName></UAVariable>
  <UAMethod NodeId="ns=1;i=3" BrowseName="1:Run"><DisplayName>Run</DisplayName></UAMethod>
  <UAObjectType NodeId="ns=1;i=4" BrowseName="1:T"><DisplayName>T</DisplayName></UAObjectType>
  <UAObject NodeId="ns=1;i=5" BrowseName="1:Typed"><DisplayName>Typed</DisplayName>
    <References><Reference ReferenceType="i=40">i=58</Reference></References></UAObject>"#,
        );
        assert_eq!(
            issues,
            vec![
                ValidationIssue::MissingTypeDefinition {
                    node_id: id("ns=1;i=1")
                },
                ValidationIssue::MissingTypeDefinition {
                    node_id: id("ns=1;i=2")
                },
            ]
        );
    }

    #[test]
    fn reports_type_definitions_that_do_not_match_the_node() {
        let issues = check(
            r#"<UAObjectType NodeId="ns=1;i=1" BrowseName="1:MachineType"><DisplayName>MachineType</DisplayName></UAObjectType>
  <UAVariableType NodeId="ns=1;i=2" BrowseName="1:SpeedType" DataType="Double"><DisplayName>SpeedType</DisplayName></UAVariableType>
  <UAObject NodeId="ns=1;i=10" BrowseName="1:Machine"><DisplayName>Machine</DisplayName>
    <References><Reference ReferenceType="HasTypeDefinition">ns=1;i=1</Reference></References></UAObject>
  <UAObject NodeId="ns=1;i=11" BrowseName="1:Wrong"><DisplayName>Wrong</DisplayName>
    <References><Reference ReferenceType="HasTypeDefinition">ns=1;i=2</Reference></References></UAObject>
  <UAVariable NodeId="ns=1;i=12" BrowseName="1:Speed" DataType="Double"><DisplayName>Speed</DisplayName>
    <References><Reference ReferenceType="HasTypeDefinition">ns=1;i=2</Reference></References></UAVariable>
  <UAVariable NodeId="ns=1;i=13" BrowseName="1:Odd" DataType="Double"><DisplayName>Odd</DisplayName>
    <References><Reference ReferenceType="HasTypeDefinition">ns=1;i=10</Reference></References></UAVariable>"#,
        );
        assert_eq!(
            issues,
            vec![
                ValidationIssue::InvalidTypeDefinition {
                    node_id: id("ns=1;i=11"),
                    type_definition: id("ns=1;i=2"),
                },
                ValidationIssue::InvalidTypeDefinition {
                    node_id: id("ns=1;i=13"),
                    type_definition: id("ns=1;i=10"),
                },
            ]
        );
    }

    #[test]
    fn reports_data_types_that_cannot_be_resolved() {
        let typed = r#"<References><Reference ReferenceType="HasTypeDefinition">i=63</Reference></References>"#;
        let issues = check(&format!(
            r#"<UAVariable NodeId="ns=1;i=1" BrowseName="1:A" DataType="Double"><DisplayName>A</DisplayName>{typed}</UAVariable>
  <UAVariable NodeId="ns=1;i=2" BrowseName="1:B" DataType="Int32"><DisplayName>B</DisplayName>{typed}</UAVariable>
  <UAVariable NodeId="ns=1;i=3" BrowseName="1:C" DataType="ns=2;i=5"><DisplayName>C</DisplayName>{typed}</UAVariable>
  <UAVariable NodeId="ns=1;i=4" BrowseName="1:D" DataType="Nope"><DisplayName>D</DisplayName>{typed}</UAVariable>
  <UAVariable NodeId="ns=1;i=5" BrowseName="1:E" DataType="ns=1;i=99"><DisplayName>E</DisplayName>{typed}</UAVariable>
  <UAVariable NodeId="ns=1;i=6" BrowseName="1:F" DataType="ns=1;i=1"><DisplayName>F</DisplayName>{typed}</UAVariable>
  <UAVariable NodeId="ns=1;i=7" BrowseName="1:G" DataType="ns=1;i=20"><DisplayName>G</DisplayName>{typed}</UAVariable>
  <UAVariableType NodeId="ns=1;i=8" BrowseName="1:H" DataType="Nope"><DisplayName>H</DisplayName></UAVariableType>
  <UADataType NodeId="ns=1;i=20" BrowseName="1:PointType"><DisplayName>PointType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=22</Reference></References>
    <Definition Name="1:PointType"><Field Name="X" DataType="Double"/><Field Name="Y" DataType="Nope"/></Definition>
  </UADataType>"#
        ));
        let unknown =
            |node: &str, data_type: &str, field: Option<&str>| ValidationIssue::UnknownDataType {
                node_id: id(node),
                data_type: data_type.into(),
                field: field.map(Into::into),
            };
        assert_eq!(
            issues,
            vec![
                unknown("ns=1;i=4", "Nope", None),
                unknown("ns=1;i=5", "ns=1;i=99", None),
                unknown("ns=1;i=6", "ns=1;i=1", None),
                unknown("ns=1;i=8", "Nope", None),
                unknown("ns=1;i=20", "Nope", Some("Y")),
            ]
        );
    }

    const PUMP_TYPES: &str = r#"<UAObjectType NodeId="ns=1;i=1" BrowseName="1:MachineType"><DisplayName>MachineType</DisplayName>
    <References>
      <Reference ReferenceType="HasSubtype" IsForward="false">i=58</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=2</Reference>
    </References>
  </UAObjectType>
  <UAVariable NodeId="ns=1;i=2" BrowseName="1:Speed" DataType="Double"><DisplayName>Speed</DisplayName>
    <References>
      <Reference ReferenceType="HasTypeDefinition">i=63</Reference>
      <Reference ReferenceType="HasModellingRule">i=78</Reference>
    </References>
  </UAVariable>
  <UAObjectType NodeId="ns=1;i=10" BrowseName="1:PumpType"><DisplayName>PumpType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">ns=1;i=1</Reference></References>
  </UAObjectType>
  <UAVariable NodeId="ns=1;i=11" BrowseName="1:Pressure" DataType="Double"><DisplayName>Pressure</DisplayName>
    <References>
      <Reference ReferenceType="HasProperty" IsForward="false">ns=1;i=10</Reference>
      <Reference ReferenceType="HasTypeDefinition">i=68</Reference>
      <Reference ReferenceType="HasModellingRule">i=78</Reference>
    </References>
  </UAVariable>
  <UAVariable NodeId="ns=1;i=12" BrowseName="1:Flow" DataType="Double"><DisplayName>Flow</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=10</Reference>
      <Reference ReferenceType="HasTypeDefinition">i=63</Reference>
      <Reference ReferenceType="HasModellingRule">i=80</Reference>
    </References>
  </UAVariable>"#;

    fn instance_child(node_id: &str, browse_name: &str, parent: &str) -> String {
        format!(
            r#"<UAVariable NodeId="{node_id}" BrowseName="{browse_name}" DataType="Double"><DisplayName>x</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">{parent}</Reference>
      <Reference ReferenceType="HasTypeDefinition">i=63</Reference>
    </References>
  </UAVariable>"#
        )
    }

    #[test]
    fn reports_mandatory_children_missing_from_instances() {
        // インスタンス宣言（ns=1;i=21）は型定義の子を繰り返さなくてよい
        let issues = check(&format!(
            r#"{PUMP_TYPES}
  <UAObject NodeId="ns=1;i=100" BrowseName="1:Pump1"><DisplayName>Pump1</DisplayName>
    <References><Reference ReferenceType="HasTypeDefinition">ns=1;i=10</Reference></References></UAObject>
  {}
  <UAObject NodeId="ns=1;i=200" BrowseName="1:Pump2"><DisplayName>Pump2</DisplayName>
    <References>
      <Reference ReferenceType="HasTypeDefinition">ns=1;i=10</Reference>
      <Reference ReferenceType="HasProperty">ns=1;i=202</Reference>
    </References>
  </UAObject>
  {}
  <UAVariable NodeId="ns=1;i=202" BrowseName="1:Pressure" DataType="Double"><DisplayName>Pressure</DisplayName>
    <References><Reference ReferenceType="HasTypeDefinition">i=68</Reference></References></UAVariable>
  <UAObject NodeId="ns=1;i=300" BrowseName="1:Machine"><DisplayName>Machine</DisplayName>
    <References><Reference ReferenceType="HasTypeDefinition">ns=1;i=1</Reference></References></UAObject>
  <UAObjectType NodeId="ns=1;i=20" BrowseName="1:StationType"><DisplayName>StationType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=58</Reference></References>
  </UAObjectType>
  <UAObject NodeId="ns=1;i=21" BrowseName="1:Pump"><DisplayName>Pump</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=20</Reference>
      <Reference ReferenceType="HasTypeDefinition">ns=1;i=10</Reference>
      <Reference ReferenceType="HasModellingRule">i=78</Reference>
    </References>
  </UAObject>"#,
            instance_child("ns=1;i=101", "1:Speed", "ns=1;i=100"),
            instance_child("ns=1;i=201", "1:Speed", "ns=1;i=200"),
        ));
        assert_eq!(
            issues,
            vec![
                ValidationIssue::MissingMandatoryChild {
                    node_id: id("ns=1;i=100"),
                    type_definition: id("ns=1;i=10"),
                    browse_name: name("1:Pressure"),
                },
                ValidationIssue::MissingMandatoryChild {
                    node_id: id("ns=1;i=300"),
                    type_definition: id("ns=1;i=1"),
                    browse_name: name("1:Speed"),
                },
            ]
        );
    }

    #[test]
    fn reports_children_that_share_a_browse_name() {
        let issues = check(&format!(
            r#"<UAObject NodeId="ns=1;i=1" BrowseName="1:Line"><DisplayName>Line</DisplayName>
    <References>
      <Reference ReferenceType="HasTypeDefinition">i=58</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=2</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=4</Reference>
      <Reference ReferenceType="HasSubtype">ns=1;i=6</Reference>
    </References>
  </UAObject>
  {}
  {}
  {}
  {}
  {}
  <UAObject NodeId="ns=1;i=6" BrowseName="1:Speed"><DisplayName>Speed</DisplayName>
    <References><Reference ReferenceType="HasTypeDefinition">i=58</Reference></References></UAObject>"#,
            // ns=1;i=2 は親と子の両方に記録されている（1 つと数える）
            instance_child("ns=1;i=2", "1:Speed", "ns=1;i=1"),
            instance_child("ns=1;i=3", "1:Speed", "ns=1;i=1"),
            instance_child("ns=1;i=4", "1:Mode", "ns=1;i=1"),
            instance_child("ns=1;i=5", "2:Mode", "ns=1;i=1"),
            instance_child("ns=1;i=7", "1:Speed", "ns=1;i=100"),
        ));
        assert_eq!(
            issues,
            vec![
                ValidationIssue::UnresolvedReference {
                    node_id: id("ns=1;i=7"),
                    reference_type: "HasComponent".into(),
                    target: id("ns=1;i=100"),
                },
                ValidationIssue::DuplicateBrowseName {
                    node_id: id("ns=1;i=1"),
                    browse_name: name("1:Speed"),
                    count: 2,
                },
            ]
        );
    }

    #[test]
    fn model_issues_have_messages_and_tagged_json() {
        let cases = [
            (
                ValidationIssue::MissingTypeDefinition {
                    node_id: id("ns=1;i=1"),
                },
                "ns=1;i=1 has no type definition",
                serde_json::json!({"kind": "missingTypeDefinition", "nodeId": "ns=1;i=1"}),
            ),
            (
                ValidationIssue::InvalidTypeDefinition {
                    node_id: id("ns=1;i=1"),
                    type_definition: id("ns=1;i=2"),
                },
                "The type definition ns=1;i=2 of ns=1;i=1 is not a matching type",
                serde_json::json!({
                    "kind": "invalidTypeDefinition",
                    "nodeId": "ns=1;i=1",
                    "typeDefinition": "ns=1;i=2"
                }),
            ),
            (
                ValidationIssue::UnknownDataType {
                    node_id: id("ns=1;i=1"),
                    data_type: "Nope".into(),
                    field: None,
                },
                "ns=1;i=1 uses the unknown DataType Nope",
                serde_json::json!({"kind": "unknownDataType", "nodeId": "ns=1;i=1", "dataType": "Nope"}),
            ),
            (
                ValidationIssue::UnknownDataType {
                    node_id: id("ns=1;i=1"),
                    data_type: "Nope".into(),
                    field: Some("X".into()),
                },
                "ns=1;i=1 uses the unknown DataType Nope in field X",
                serde_json::json!({
                    "kind": "unknownDataType",
                    "nodeId": "ns=1;i=1",
                    "dataType": "Nope",
                    "field": "X"
                }),
            ),
            (
                ValidationIssue::MissingMandatoryChild {
                    node_id: id("ns=1;i=1"),
                    type_definition: id("ns=1;i=2"),
                    browse_name: name("1:Speed"),
                },
                "ns=1;i=1 lacks the mandatory child 1:Speed of ns=1;i=2",
                serde_json::json!({
                    "kind": "missingMandatoryChild",
                    "nodeId": "ns=1;i=1",
                    "typeDefinition": "ns=1;i=2",
                    "browseName": "1:Speed"
                }),
            ),
            (
                ValidationIssue::DuplicateBrowseName {
                    node_id: id("ns=1;i=1"),
                    browse_name: name("1:Speed"),
                    count: 2,
                },
                "ns=1;i=1 has 2 children named 1:Speed",
                serde_json::json!({
                    "kind": "duplicateBrowseName",
                    "nodeId": "ns=1;i=1",
                    "browseName": "1:Speed",
                    "count": 2
                }),
            ),
        ];
        for (issue, message, json) in cases {
            assert_eq!(issue.to_string(), message);
            assert_eq!(serde_json::to_value(&issue).unwrap(), json);
        }
    }
}
