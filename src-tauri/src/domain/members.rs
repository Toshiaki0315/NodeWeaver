//! インスタンスに、型のインスタンス宣言（Optional・Placeholder・欠けている Mandatory）から子を追加する。
//! 宣言は、インスタンスの型定義（とその上位の型・Interface）の子と、インスタンスの親に当たる宣言の
//! 同じ BrowseName の子（型の中の、インスタンスと同じ位置の宣言）の子から探す

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::editor::EditError;
use super::graph::node_label;
use super::hierarchy::HierarchicalTypes;
use super::instantiate::{
    children, insert, interfaces, mark_mandatory, plan, supertype, Declaration, Source, Types,
};
use super::lookup::existing_node;
use super::references::ReferenceLibrary;
use super::standard_ids::{ns0, HAS_MODELLING_RULE, OPTIONAL_ID};
use super::type_attributes::{modelling_rule, ModellingRule};
use super::{LocalizedText, NodeClass, NodeId, NodeSet, QualifiedName, Reference, UANode};

/// 親をたどる深さの上限（参照が循環していても止まるように）
const MAX_DEPTH: usize = 64;

/// インスタンスに追加できる、型のインスタンス宣言
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AvailableMember {
    /// 宣言の BrowseName（編集中の NodeSet の名前空間番号）
    pub browse_name: QualifiedName,
    pub display_name: String,
    pub node_class: NodeClass,
    pub modelling_rule: ModellingRule,
    /// 宣言を持つ型（または型の中の宣言）の名前
    pub declared_by_label: String,
}

/// 追加する宣言と、作る子の BrowseName
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberChoice {
    /// 宣言の BrowseName
    pub declaration: QualifiedName,
    /// 作る子の BrowseName。Placeholder では必須、それ以外は省略すると宣言と同じ
    #[serde(default)]
    pub browse_name: Option<QualifiedName>,
}

fn is_placeholder(rule: ModellingRule) -> bool {
    matches!(
        rule,
        ModellingRule::MandatoryPlaceholder | ModellingRule::OptionalPlaceholder
    )
}

/// 追加できる宣言 1 つ
struct Candidate<'a> {
    source: Source<'a>,
    reference_type: String,
    node: &'a UANode,
    browse_name: QualifiedName,
    rule: ModellingRule,
    declared_by: &'a UANode,
}

/// `type_id`（編集中の NodeSet の番号）の型と、その上位の型・実装する Interface（とその上位）
pub(super) fn type_chain<'a>(
    types: &Types<'a>,
    type_id: &NodeId,
    visited: &mut HashSet<NodeId>,
    chain: &mut Vec<(Source<'a>, &'a UANode)>,
) {
    let mut current = Some(type_id.clone());
    while let Some(type_id) = current.filter(|id| visited.insert(id.clone())) {
        let Some((source, type_node)) = types.find(&type_id) else {
            break;
        };
        chain.push((source, type_node));
        for interface in interfaces(source.set, type_node.node_id()) {
            if let Ok(interface) = source.node_id(&interface) {
                type_chain(types, &interface, visited, chain);
            }
        }
        current =
            supertype(source.set, type_node.node_id()).and_then(|id| source.node_id(&id).ok());
    }
}

/// 編集中の NodeSet での `node` の親（ParentNodeId、無ければ階層参照の相手）
fn parent_of<'a>(types: &Types<'a>, node: &UANode) -> Option<&'a UANode> {
    let set = types.local;
    let reference_types = HierarchicalTypes::new(set, types.library);
    let node_id = node.node_id();
    let recorded_by_child = node
        .base()
        .references
        .iter()
        .find(|r| !r.is_forward && reference_types.is_child(&r.reference_type))
        .and_then(|r| set.find_node(&r.target));
    recorded_by_child.or_else(|| {
        set.nodes.iter().find(|parent| {
            parent.base().references.iter().any(|r| {
                r.is_forward && &r.target == node_id && reference_types.is_child(&r.reference_type)
            })
        })
    })
}

/// インスタンス宣言を子に持つ型（ObjectType・VariableType）か
fn is_object_or_variable_type(node: &UANode) -> bool {
    matches!(node, UANode::ObjectType(_) | UANode::VariableType(_))
}

/// 型の中で `node` と同じ位置にある宣言（親の型定義・親に当たる宣言の、同じ BrowseName の子）
fn counterparts<'a>(
    types: &Types<'a>,
    node: &'a UANode,
    depth: usize,
) -> Vec<(Source<'a>, &'a UANode)> {
    let local = types.local;
    let Some(parent) = parent_of(types, node).filter(|_| depth < MAX_DEPTH) else {
        return Vec::new();
    };
    let mut containers = Vec::new();
    let mut visited = HashSet::new();
    if is_object_or_variable_type(parent) {
        // 型の直下の宣言は、上位の型・Interface の同じ名前の宣言を上書きしている
        type_chain(types, parent.node_id(), &mut visited, &mut containers);
    } else if let Some(type_id) = local.type_definition(parent) {
        type_chain(types, &type_id, &mut visited, &mut containers);
    }
    containers.extend(counterparts(types, parent, depth + 1));
    let name = &node.base().browse_name;
    containers
        .into_iter()
        .filter_map(|(source, container)| {
            children(source.set, types.library, container.node_id())
                .into_iter()
                .map(|(_, child)| child)
                .find(|child| {
                    source.qualified_name(&child.base().browse_name).as_ref() == Ok(name)
                        && !(source.is_local() && child.node_id() == node.node_id())
                })
                .map(|child| (source, child))
        })
        .collect()
}

/// `node` に追加できる宣言。同じ BrowseName なら近い型のものを使う。
/// すでに同じ BrowseName の子がある宣言は除く（Placeholder は何度でも使える）
fn candidates<'a>(types: &Types<'a>, node: &'a UANode) -> Vec<Candidate<'a>> {
    let local = types.local;
    let mut containers = Vec::new();
    if let Some(type_id) = local.type_definition(node) {
        type_chain(types, &type_id, &mut HashSet::new(), &mut containers);
    }
    containers.extend(counterparts(types, node, 0));

    let existing: HashSet<QualifiedName> = children(local, types.library, node.node_id())
        .into_iter()
        .map(|(_, child)| child.base().browse_name.clone())
        .collect();
    let mut names = HashSet::new();
    let mut result = Vec::new();
    for (source, container) in containers {
        for (reference_type, child) in children(source.set, types.library, container.node_id()) {
            let Some(rule) = modelling_rule(source.set, child) else {
                continue;
            };
            let Ok(browse_name) = source.qualified_name(&child.base().browse_name) else {
                continue;
            };
            if !names.insert(browse_name.clone())
                || (!is_placeholder(rule) && existing.contains(&browse_name))
            {
                continue;
            }
            result.push(Candidate {
                source,
                reference_type,
                node: child,
                browse_name,
                rule,
                declared_by: container,
            });
        }
    }
    result
}

fn instance<'a>(set: &'a NodeSet, node_id: &NodeId) -> Option<&'a UANode> {
    set.find_node(node_id)
        .filter(|node| matches!(node, UANode::Object(_) | UANode::Variable(_)))
}

/// Object・Variable `node_id` に追加できる、型のインスタンス宣言。
/// ノードが無い、または Object・Variable でなければ None
pub fn available_members(
    set: &NodeSet,
    library: &ReferenceLibrary,
    node_id: &NodeId,
) -> Option<Vec<AvailableMember>> {
    let node = instance(set, node_id)?;
    let types = Types {
        local: set,
        library,
    };
    Some(
        candidates(&types, node)
            .into_iter()
            .map(|candidate| AvailableMember {
                browse_name: candidate.browse_name,
                display_name: node_label(candidate.node),
                node_class: candidate.node.node_class(),
                modelling_rule: candidate.rule,
                declared_by_label: node_label(candidate.declared_by),
            })
            .collect(),
    )
}

/// `node_id` に、選んだ宣言の複製（Mandatory な子孫ごと）を子として加える。
/// `node_id` 自身がインスタンス宣言なら、加えた子にも ModellingRule を付ける。
/// 失敗したときは `set` を変更しない
pub(super) fn add_members(
    set: &mut NodeSet,
    library: &ReferenceLibrary,
    node_id: &NodeId,
    choices: Vec<MemberChoice>,
) -> Result<(), EditError> {
    if choices.is_empty() {
        return Err(EditError::EmptySelection);
    }
    let declarations = {
        let node = existing_node(set, node_id)?;
        if instance(set, node_id).is_none() {
            return Err(EditError::NotAnInstance(node_id.clone()));
        }
        let in_type = modelling_rule(set, node).is_some();
        let types = Types {
            local: set,
            library,
        };
        let candidates = candidates(&types, node);
        let mut taken: HashSet<QualifiedName> = children(set, library, node_id)
            .into_iter()
            .map(|(_, child)| child.base().browse_name.clone())
            .collect();
        let mut declarations = Vec::new();
        for choice in choices {
            let candidate = candidates
                .iter()
                .find(|candidate| candidate.browse_name == choice.declaration)
                .ok_or_else(|| EditError::MemberNotFound {
                    node_id: node_id.clone(),
                    browse_name: choice.declaration.to_string(),
                })?;
            let browse_name = match choice.browse_name {
                Some(name) => name,
                None if is_placeholder(candidate.rule) => {
                    return Err(EditError::PlaceholderNeedsName(
                        choice.declaration.to_string(),
                    ));
                }
                None => choice.declaration,
            };
            if !taken.insert(browse_name.clone()) {
                return Err(EditError::MemberAlreadyExists {
                    node_id: node_id.clone(),
                    browse_name: browse_name.to_string(),
                });
            }
            let planned = plan(
                &types,
                candidate.source,
                candidate.node,
                &candidate.reference_type,
                &mut HashSet::new(),
            )?;
            let Some(mut declaration) = planned else {
                continue;
            };
            let base = declaration.node.base_mut();
            if base.browse_name != browse_name {
                base.display_name = LocalizedText::new(browse_name.name.clone());
                base.additional_display_names.clear();
                base.browse_name = browse_name;
            }
            if in_type {
                mark(&mut declaration, candidate.rule);
            }
            declarations.push(declaration);
        }
        declarations
    };
    for declaration in declarations {
        insert(set, declaration, node_id);
    }
    Ok(())
}

/// 型の中に加える子に ModellingRule を付ける。Optional の宣言から作った子は Optional、
/// それ以外（Placeholder から作った名前のある子を含む）と、その子孫は Mandatory
fn mark(declaration: &mut Declaration, rule: ModellingRule) {
    if rule == ModellingRule::Optional {
        declaration.node.base_mut().references.push(Reference {
            reference_type: HAS_MODELLING_RULE.into(),
            is_forward: true,
            target: ns0(OPTIONAL_ID),
        });
        for child in &mut declaration.children {
            mark_mandatory(child);
        }
    } else {
        mark_mandatory(declaration);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::references::ReferenceNodeSet;
    use crate::xml::read_nodeset;

    const MANDATORY: &str = r#"<Reference ReferenceType="HasModellingRule">i=78</Reference>"#;
    const OPTIONAL: &str = r#"<Reference ReferenceType="HasModellingRule">i=80</Reference>"#;
    const PLACEHOLDER: &str = r#"<Reference ReferenceType="HasModellingRule">i=11508</Reference>"#;

    /// MachineType（Identification の下に Optional な Model、Optional な Notes、Placeholder の <Axis>）、
    /// そのサブタイプ PumpType（Optional な Flow）、DI の型を使う DeviceType、
    /// PumpType のインスタンス Pump1（Identification だけ持つ）
    fn model() -> NodeSet {
        let xml = format!(
            r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:vendor</Uri><Uri>urn:di</Uri></NamespaceUris>
  <Aliases><Alias Alias="HasComponent">i=47</Alias><Alias Alias="HasProperty">i=46</Alias></Aliases>
  <UAObjectType NodeId="ns=1;i=1" BrowseName="1:MachineType">
    <DisplayName>MachineType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=58</Reference></References>
  </UAObjectType>
  <UAObject NodeId="ns=1;i=2" BrowseName="1:Identification" ParentNodeId="ns=1;i=1">
    <DisplayName>Identification</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=1</Reference>
      <Reference ReferenceType="HasTypeDefinition">i=61</Reference>
      {MANDATORY}
    </References>
  </UAObject>
  <UAVariable NodeId="ns=1;i=3" BrowseName="1:Model" ParentNodeId="ns=1;i=2" DataType="String">
    <DisplayName>Model</DisplayName>
    <References>
      <Reference ReferenceType="HasProperty" IsForward="false">ns=1;i=2</Reference>
      <Reference ReferenceType="HasTypeDefinition">i=68</Reference>
      {OPTIONAL}
    </References>
  </UAVariable>
  <UAObject NodeId="ns=1;i=4" BrowseName="1:Notes" ParentNodeId="ns=1;i=1">
    <DisplayName>Notes</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=1</Reference>
      <Reference ReferenceType="HasTypeDefinition">i=61</Reference>
      {OPTIONAL}
    </References>
  </UAObject>
  <UAVariable NodeId="ns=1;i=5" BrowseName="1:Author" ParentNodeId="ns=1;i=4" DataType="String">
    <DisplayName>Author</DisplayName>
    <References>
      <Reference ReferenceType="HasProperty" IsForward="false">ns=1;i=4</Reference>
      {MANDATORY}
    </References>
  </UAVariable>
  <UAObject NodeId="ns=1;i=6" BrowseName="1:&lt;Axis&gt;" ParentNodeId="ns=1;i=1">
    <DisplayName>&lt;Axis&gt;</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=1</Reference>
      {PLACEHOLDER}
    </References>
  </UAObject>
  <UAObjectType NodeId="ns=1;i=10" BrowseName="1:PumpType">
    <DisplayName>PumpType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">ns=1;i=1</Reference></References>
  </UAObjectType>
  <UAVariable NodeId="ns=1;i=11" BrowseName="1:Flow" ParentNodeId="ns=1;i=10" DataType="Double">
    <DisplayName>Flow</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=10</Reference>
      <Reference ReferenceType="HasTypeDefinition">i=63</Reference>
      {OPTIONAL}
    </References>
  </UAVariable>
  <UAObject NodeId="ns=1;i=12" BrowseName="1:Identification" ParentNodeId="ns=1;i=10">
    <DisplayName>Identification</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=10</Reference>
      <Reference ReferenceType="HasTypeDefinition">i=61</Reference>
      {MANDATORY}
    </References>
  </UAObject>
  <UAObject NodeId="ns=1;i=20" BrowseName="1:Pump1">
    <DisplayName>Pump1</DisplayName>
    <References>
      <Reference ReferenceType="Organizes" IsForward="false">i=85</Reference>
      <Reference ReferenceType="HasTypeDefinition">ns=1;i=10</Reference>
    </References>
  </UAObject>
  <UAObject NodeId="ns=1;i=21" BrowseName="1:Identification" ParentNodeId="ns=1;i=20">
    <DisplayName>Identification</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=20</Reference>
      <Reference ReferenceType="HasTypeDefinition">i=61</Reference>
    </References>
  </UAObject>
  <UAObject NodeId="ns=1;i=30" BrowseName="1:Device1">
    <DisplayName>Device1</DisplayName>
    <References>
      <Reference ReferenceType="Organizes" IsForward="false">i=85</Reference>
      <Reference ReferenceType="HasTypeDefinition">ns=2;i=1002</Reference>
    </References>
  </UAObject>
  <UAMethod NodeId="ns=1;i=40" BrowseName="1:Reset" ParentNodeId="ns=1;i=20">
    <DisplayName>Reset</DisplayName>
    <References><Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=20</Reference></References>
  </UAMethod>
</UANodeSet>"#
        );
        read_nodeset(&xml).unwrap()
    }

    /// DI（参照用 NodeSet では ns=1）。DeviceType に Optional な SerialNumber
    fn di() -> ReferenceLibrary {
        let xml = format!(
            r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:di</Uri></NamespaceUris>
  <UAObjectType NodeId="ns=1;i=1002" BrowseName="1:DeviceType">
    <DisplayName>DeviceType</DisplayName>
  </UAObjectType>
  <UAVariable NodeId="ns=1;i=6001" BrowseName="1:SerialNumber" ParentNodeId="ns=1;i=1002" DataType="String">
    <DisplayName>SerialNumber</DisplayName>
    <References>
      <Reference ReferenceType="HasProperty" IsForward="false">ns=1;i=1002</Reference>
      <Reference ReferenceType="HasTypeDefinition">i=68</Reference>
      {OPTIONAL}
    </References>
  </UAVariable>
</UANodeSet>"#
        );
        let mut library = ReferenceLibrary::default();
        library.add(ReferenceNodeSet {
            name: "di.xml".into(),
            path: "/di.xml".into(),
            set: read_nodeset(&xml).unwrap(),
        });
        library
    }

    fn id(value: u32) -> NodeId {
        NodeId::numeric(1, value)
    }

    fn name(raw: &str) -> QualifiedName {
        QualifiedName::parse(raw).unwrap()
    }

    fn choice(declaration: &str) -> MemberChoice {
        MemberChoice {
            declaration: name(declaration),
            browse_name: None,
        }
    }

    fn summary(members: &[AvailableMember]) -> Vec<(String, ModellingRule, &str)> {
        members
            .iter()
            .map(|m| {
                (
                    m.browse_name.to_string(),
                    m.modelling_rule,
                    m.declared_by_label.as_str(),
                )
            })
            .collect()
    }

    fn child_names(set: &NodeSet, parent: &NodeId) -> Vec<String> {
        children(set, &ReferenceLibrary::default(), parent)
            .into_iter()
            .map(|(_, child)| child.base().browse_name.to_string())
            .collect()
    }

    fn child<'a>(set: &'a NodeSet, parent: &NodeId, browse_name: &str) -> &'a UANode {
        children(set, &ReferenceLibrary::default(), parent)
            .into_iter()
            .map(|(_, child)| child)
            .find(|child| child.base().browse_name.to_string() == browse_name)
            .unwrap()
    }

    #[test]
    fn lists_the_declarations_of_the_type_and_its_supertypes_that_are_missing() {
        let set = model();
        let members = available_members(&set, &ReferenceLibrary::default(), &id(20)).unwrap();
        // Identification はすでにあるので出さない。近い型（PumpType）の宣言が先
        assert_eq!(
            summary(&members),
            vec![
                ("1:Flow".to_string(), ModellingRule::Optional, "PumpType"),
                (
                    "1:Notes".to_string(),
                    ModellingRule::Optional,
                    "MachineType"
                ),
                (
                    "1:<Axis>".to_string(),
                    ModellingRule::OptionalPlaceholder,
                    "MachineType"
                ),
            ]
        );
        assert_eq!(members[0].node_class, NodeClass::Variable);
        assert_eq!(members[0].display_name, "Flow");
    }

    #[test]
    fn lists_the_declarations_at_the_same_place_inside_the_type_of_the_parent() {
        let set = model();
        // Pump1.Identification の型定義は FolderType だが、MachineType.Identification に Model がある
        let members = available_members(&set, &ReferenceLibrary::default(), &id(21)).unwrap();
        assert_eq!(
            summary(&members),
            vec![(
                "1:Model".to_string(),
                ModellingRule::Optional,
                "Identification"
            )]
        );
        // 型の直下の宣言（PumpType.Identification）にも、上書きした宣言の子を出す
        let members = available_members(&set, &ReferenceLibrary::default(), &id(12)).unwrap();
        assert_eq!(
            summary(&members),
            vec![(
                "1:Model".to_string(),
                ModellingRule::Optional,
                "Identification"
            )]
        );
    }

    #[test]
    fn lists_the_declarations_of_types_of_reference_nodesets() {
        let set = model();
        assert_eq!(
            available_members(&set, &ReferenceLibrary::default(), &id(30)),
            Some(vec![])
        );
        let members = available_members(&set, &di(), &id(30)).unwrap();
        assert_eq!(
            summary(&members),
            vec![(
                "2:SerialNumber".to_string(),
                ModellingRule::Optional,
                "DeviceType"
            )]
        );
    }

    #[test]
    fn has_no_members_for_missing_nodes_types_and_methods() {
        let set = model();
        let library = ReferenceLibrary::default();
        assert_eq!(available_members(&set, &library, &id(99)), None);
        assert_eq!(available_members(&set, &library, &id(10)), None);
        assert_eq!(available_members(&set, &library, &id(40)), None);
    }

    #[test]
    fn adds_the_chosen_members_with_their_mandatory_children() {
        let mut set = model();
        add_members(
            &mut set,
            &ReferenceLibrary::default(),
            &id(20),
            vec![choice("1:Notes"), choice("1:Flow")],
        )
        .unwrap();
        assert_eq!(
            child_names(&set, &id(20)),
            vec!["1:Identification", "1:Reset", "1:Notes", "1:Flow"]
        );
        let notes = child(&set, &id(20), "1:Notes");
        assert_eq!(child_names(&set, notes.node_id()), vec!["1:Author"]);
        // インスタンスには ModellingRule を付けない
        assert_eq!(modelling_rule(&set, notes), None);
        assert_eq!(
            set.type_definition(child(&set, &id(20), "1:Flow")),
            Some(NodeId::numeric(0, 63))
        );
        // 追加したものは候補から消える
        let members = available_members(&set, &ReferenceLibrary::default(), &id(20)).unwrap();
        assert_eq!(summary(&members).len(), 1);
    }

    #[test]
    fn adds_members_of_reference_nodesets_in_the_namespaces_of_the_model() {
        let mut set = model();
        add_members(&mut set, &di(), &id(30), vec![choice("2:SerialNumber")]).unwrap();
        let serial = child(&set, &id(30), "2:SerialNumber");
        assert_eq!(serial.node_id().namespace_index, 1);
        assert_eq!(serial.node_class(), NodeClass::Variable);
    }

    #[test]
    fn adds_named_children_from_placeholders_any_number_of_times() {
        let mut set = model();
        let library = ReferenceLibrary::default();
        let axis = |browse_name: &str| MemberChoice {
            declaration: name("1:<Axis>"),
            browse_name: Some(name(browse_name)),
        };
        add_members(
            &mut set,
            &library,
            &id(20),
            vec![axis("1:AxisX"), axis("1:AxisY")],
        )
        .unwrap();
        add_members(&mut set, &library, &id(20), vec![axis("1:AxisZ")]).unwrap();
        assert_eq!(
            child_names(&set, &id(20)),
            vec![
                "1:Identification",
                "1:Reset",
                "1:AxisX",
                "1:AxisY",
                "1:AxisZ"
            ]
        );
        let x = child(&set, &id(20), "1:AxisX");
        assert_eq!(x.base().display_name.text, "AxisX");
        // Placeholder は名前が要り、同じ名前の子は作れない
        assert_eq!(
            add_members(&mut set, &library, &id(20), vec![choice("1:<Axis>")]),
            Err(EditError::PlaceholderNeedsName("1:<Axis>".into()))
        );
        assert_eq!(
            add_members(&mut set, &library, &id(20), vec![axis("1:AxisX")]),
            Err(EditError::MemberAlreadyExists {
                node_id: id(20),
                browse_name: "1:AxisX".into()
            })
        );
    }

    #[test]
    fn gives_members_added_inside_a_type_a_modelling_rule() {
        let mut set = model();
        let library = ReferenceLibrary::default();
        // PumpType.Identification（インスタンス宣言）に Optional な Model を加える
        add_members(&mut set, &library, &id(12), vec![choice("1:Model")]).unwrap();
        let model = child(&set, &id(12), "1:Model");
        assert_eq!(modelling_rule(&set, model), Some(ModellingRule::Optional));

        // Mandatory な子を持つ Optional な宣言と、Placeholder から作った子
        let mut set = self::model();
        let mandatory = r#"<UAObject NodeId="ns=1;i=50" BrowseName="1:Skid" ParentNodeId="ns=1;i=1">
    <DisplayName>Skid</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=1</Reference>
      <Reference ReferenceType="HasTypeDefinition">ns=1;i=10</Reference>
      <Reference ReferenceType="HasModellingRule">i=78</Reference>
    </References>
  </UAObject>"#;
        let extra = read_nodeset(&format!(
            r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd"><NamespaceUris><Uri>urn:vendor</Uri></NamespaceUris>{mandatory}</UANodeSet>"#
        ))
        .unwrap();
        set.nodes.extend(extra.nodes);
        add_members(
            &mut set,
            &library,
            &id(50),
            vec![
                choice("1:Notes"),
                MemberChoice {
                    declaration: name("1:<Axis>"),
                    browse_name: Some(name("1:AxisX")),
                },
            ],
        )
        .unwrap();
        let notes = child(&set, &id(50), "1:Notes");
        assert_eq!(modelling_rule(&set, notes), Some(ModellingRule::Optional));
        let author = child(&set, notes.node_id(), "1:Author");
        assert_eq!(modelling_rule(&set, author), Some(ModellingRule::Mandatory));
        let axis = child(&set, &id(50), "1:AxisX");
        assert_eq!(modelling_rule(&set, axis), Some(ModellingRule::Mandatory));
    }

    #[test]
    fn rejects_unknown_members_and_nodes_that_are_not_instances() {
        let mut set = model();
        let before = set.clone();
        let library = ReferenceLibrary::default();
        assert_eq!(
            add_members(&mut set, &library, &id(20), vec![]),
            Err(EditError::EmptySelection)
        );
        assert_eq!(
            add_members(&mut set, &library, &id(99), vec![choice("1:Flow")]),
            Err(EditError::NodeNotFound(id(99)))
        );
        assert_eq!(
            add_members(&mut set, &library, &id(10), vec![choice("1:Flow")]),
            Err(EditError::NotAnInstance(id(10)))
        );
        assert_eq!(
            add_members(
                &mut set,
                &library,
                &id(20),
                vec![choice("1:Flow"), choice("1:Identification")]
            ),
            Err(EditError::MemberNotFound {
                node_id: id(20),
                browse_name: "1:Identification".into()
            })
        );
        assert_eq!(set, before);
    }

    #[test]
    fn deserializes_choices() {
        let choice: MemberChoice =
            serde_json::from_value(serde_json::json!({ "declaration": "1:Flow" })).unwrap();
        assert_eq!(choice, self::choice("1:Flow"));
        let named: MemberChoice = serde_json::from_value(
            serde_json::json!({ "declaration": "1:<Axis>", "browseName": "1:AxisX" }),
        )
        .unwrap();
        assert_eq!(named.browse_name, Some(name("1:AxisX")));
    }
}
