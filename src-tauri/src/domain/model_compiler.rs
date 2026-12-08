//! UA-ModelCompiler 形式の NodeId 一覧 CSV（`SymbolicName,番号,NodeClass`）の書き出しと、
//! その CSV に合わせた NodeId の割り当て

use std::collections::HashMap;

use serde::Serialize;

use super::csv_nodes::own_namespace;
use super::editor::EditError;
use super::hierarchy::is_hierarchical_reference_type;
use super::property::is_reference_type;
use super::renumber::change_node_ids;
use super::standard_ids::HAS_SUBTYPE_ID;
use super::{Identifier, NodeId, NodeSet};

/// CSV に合わせて NodeId を変えるノード
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssignedNodeId {
    pub symbolic_name: String,
    pub from: NodeId,
    pub to: NodeId,
}

/// CSV の番号を、ほかのノードがすでに使っている
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeIdConflict {
    pub symbolic_name: String,
    /// 割り当てたい NodeId
    pub node_id: NodeId,
}

/// CSV に合わせた NodeId の割り当て（NodeSet はまだ変えない）
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeIdAssignment {
    /// NodeId を変えるノード（すでに同じ NodeId のノードは含めない）
    pub assigned: Vec<AssignedNodeId>,
    /// 同じ SymbolicName・NodeClass のノードが無い行の SymbolicName
    pub unmatched: Vec<String>,
    pub conflicts: Vec<NodeIdConflict>,
    /// 読めなかった行の番号（1 始まり）
    pub invalid_lines: Vec<usize>,
}

/// NodeSet 自身の名前空間のノードの SymbolicName（ノードの番号 → 名前）。
/// 子は、型の継承（HasSubtype）以外の階層参照の親の名前と `_` でつなぐ（例: `BoilerType_Drum_Level`）。
/// 名前は SymbolicName 属性、無ければ BrowseName で、C の識別子に使える文字だけにする
pub fn symbolic_names(set: &NodeSet) -> HashMap<usize, String> {
    let namespace = own_namespace(set);
    let parents = parents(set);
    let mut names = HashMap::new();
    for index in 0..set.nodes.len() {
        if set.nodes[index].node_id().namespace_index == namespace {
            let name = symbolic_name(set, &parents, index);
            names.insert(index, name);
        }
    }
    names
}

/// NodeSet 自身の名前空間の、数値の NodeId を持つノードを、番号の順に CSV にする
pub fn export_node_id_csv(set: &NodeSet) -> String {
    let names = symbolic_names(set);
    let mut lines: Vec<(u32, String)> = names
        .iter()
        .filter_map(|(&index, name)| {
            let node = &set.nodes[index];
            match node.node_id().identifier {
                Identifier::Numeric(number) => Some((
                    number,
                    format!("{name},{number},{}", class_name(node.node_class())),
                )),
                _ => None,
            }
        })
        .collect();
    lines.sort();
    lines.into_iter().map(|(_, line)| line + "\r\n").collect()
}

/// CSV の行と SymbolicName・NodeClass が同じノードに、その番号の NodeId を割り当てる計画
pub fn plan_node_id_assignment(set: &NodeSet, csv: &str) -> NodeIdAssignment {
    let namespace = own_namespace(set);
    let mut by_name: HashMap<(String, String), Vec<usize>> = HashMap::new();
    for (index, name) in symbolic_names(set) {
        let class = class_name(set.nodes[index].node_class()).to_ascii_lowercase();
        by_name.entry((name, class)).or_default().push(index);
    }
    let mut plan = NodeIdAssignment::default();
    let mut wanted: Vec<(String, usize, NodeId)> = Vec::new();
    for (number, line) in csv.lines().enumerate() {
        let line = line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((name, id, class)) = parse_line(line) else {
            plan.invalid_lines.push(number + 1);
            continue;
        };
        let Some(candidates) = by_name.get(&(name.clone(), class.to_ascii_lowercase())) else {
            plan.unmatched.push(name);
            continue;
        };
        for &index in candidates {
            wanted.push((name.clone(), index, NodeId::numeric(namespace, id)));
        }
    }

    // ほかのノードがそのまま使い続ける NodeId には割り当てない
    let moving: HashMap<&NodeId, ()> = wanted
        .iter()
        .map(|(_, index, _)| (set.nodes[*index].node_id(), ()))
        .collect();
    let mut taken: HashMap<NodeId, ()> = HashMap::new();
    for (name, index, to) in wanted {
        let from = set.nodes[index].node_id().clone();
        if from == to {
            taken.insert(to, ());
            continue;
        }
        let used_by_other = set
            .find_node(&to)
            .is_some_and(|other| !moving.contains_key(other.node_id()));
        if used_by_other || taken.contains_key(&to) {
            plan.conflicts.push(NodeIdConflict {
                symbolic_name: name,
                node_id: to,
            });
            continue;
        }
        taken.insert(to.clone(), ());
        plan.assigned.push(AssignedNodeId {
            symbolic_name: name,
            from,
            to,
        });
    }
    plan
}

/// CSV に合わせて NodeId を変え、変えたノードの数を返す
pub(super) fn assign_node_ids(set: &mut NodeSet, csv: &str) -> Result<usize, EditError> {
    let plan = plan_node_id_assignment(set, csv);
    if plan.assigned.is_empty() {
        return Err(EditError::NoNodeIdsToAssign);
    }
    let changes: HashMap<NodeId, NodeId> = plan
        .assigned
        .iter()
        .map(|a| (a.from.clone(), a.to.clone()))
        .collect();
    change_node_ids(set, &changes)?;
    Ok(plan.assigned.len())
}

/// `SymbolicName,番号,NodeClass`
fn parse_line(line: &str) -> Option<(String, u32, String)> {
    let fields: Vec<&str> = line.split(',').map(str::trim).collect();
    match fields.as_slice() {
        [name, number, class] if !name.is_empty() && !class.is_empty() => {
            Some((name.to_string(), number.parse().ok()?, class.to_string()))
        }
        _ => None,
    }
}

fn class_name(class: super::NodeClass) -> &'static str {
    class.element_name().trim_start_matches("UA")
}

/// 各ノードの、型の継承以外の階層参照の親（ノードの番号）
pub(super) fn parents(set: &NodeSet) -> HashMap<usize, usize> {
    let index_of: HashMap<&NodeId, usize> = set
        .nodes
        .iter()
        .enumerate()
        .map(|(i, node)| (node.node_id(), i))
        .collect();
    let mut is_parent_link: HashMap<&str, bool> = HashMap::new();
    let mut parents: HashMap<usize, usize> = HashMap::new();
    // ノード自身が書いた親への逆参照を先に、親が書いた子への参照を後に使う
    for forward in [false, true] {
        for (index, node) in set.nodes.iter().enumerate() {
            for r in node
                .base()
                .references
                .iter()
                .filter(|r| r.is_forward == forward)
            {
                let Some(&other) = index_of.get(&r.target) else {
                    continue;
                };
                let link = *is_parent_link
                    .entry(r.reference_type.as_str())
                    .or_insert_with(|| {
                        is_hierarchical_reference_type(set, &r.reference_type)
                            && !is_reference_type(set, &r.reference_type, HAS_SUBTYPE_ID)
                    });
                if !link {
                    continue;
                }
                let (child, parent) = if forward {
                    (other, index)
                } else {
                    (index, other)
                };
                parents.entry(child).or_insert(parent);
            }
        }
    }
    parents
}

fn symbolic_name(set: &NodeSet, parents: &HashMap<usize, usize>, index: usize) -> String {
    let mut parts = Vec::new();
    let mut current = Some(index);
    let mut seen = Vec::new();
    while let Some(i) = current {
        if seen.contains(&i) {
            break;
        }
        seen.push(i);
        let base = set.nodes[i].base();
        let name = base
            .symbolic_name
            .as_deref()
            .unwrap_or(&base.browse_name.name);
        let name = identifier(name);
        parts.push(name);
        current = parents.get(&i).copied();
    }
    parts.reverse();
    parts.join("_")
}

/// C の識別子に使える文字（英数字と `_`）だけにした名前。残らなければ `Node`
fn identifier(name: &str) -> String {
    let kept: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    if kept.is_empty() {
        "Node".into()
    } else {
        kept
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// BoilerType ─ Drum ─ Level、BoilerType の子型 SuperBoilerType、Objects ─ Plant 1 ─ Drum
    const XML: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:boiler</Uri></NamespaceUris>
  <Aliases><Alias Alias="HasComponent">i=47</Alias></Aliases>
  <UAObjectType NodeId="ns=1;i=1" BrowseName="1:BoilerType">
    <DisplayName>BoilerType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=58</Reference></References>
  </UAObjectType>
  <UAObject NodeId="ns=1;i=2" BrowseName="1:Drum" ParentNodeId="ns=1;i=1">
    <DisplayName>Drum</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=1</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=3</Reference>
    </References>
  </UAObject>
  <UAVariable NodeId="ns=1;i=3" BrowseName="1:Level" DataType="Double">
    <DisplayName>Level</DisplayName>
  </UAVariable>
  <UAObjectType NodeId="ns=1;i=4" BrowseName="1:SuperBoilerType">
    <DisplayName>SuperBoilerType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">ns=1;i=1</Reference></References>
  </UAObjectType>
  <UAObject NodeId="ns=1;s=Plant" BrowseName="1:Plant 1">
    <DisplayName>Plant 1</DisplayName>
    <References><Reference ReferenceType="Organizes" IsForward="false">i=85</Reference></References>
  </UAObject>
  <UAObject NodeId="ns=1;i=6" BrowseName="1:Drum">
    <DisplayName>Drum</DisplayName>
    <References><Reference ReferenceType="HasComponent" IsForward="false">ns=1;s=Plant</Reference></References>
  </UAObject>
</UANodeSet>"#;

    fn set() -> NodeSet {
        crate::xml::read_nodeset(XML).unwrap()
    }

    fn id(text: &str) -> NodeId {
        NodeId::parse(text).unwrap()
    }

    #[test]
    fn names_children_after_their_parents_but_not_subtypes() {
        let set = set();
        let names = symbolic_names(&set);
        let mut listed: Vec<(usize, String)> = names.into_iter().collect();
        listed.sort();
        assert_eq!(
            listed,
            [
                (0, "BoilerType".to_string()),
                (1, "BoilerType_Drum".into()),
                // 親が書いた子への参照からも親を決める
                (2, "BoilerType_Drum_Level".into()),
                (3, "SuperBoilerType".into()),
                // 空白は除く
                (4, "Plant1".into()),
                (5, "Plant1_Drum".into()),
            ]
        );
    }

    #[test]
    fn writes_numeric_node_ids_in_order() {
        assert_eq!(
            export_node_id_csv(&set()),
            "BoilerType,1,ObjectType\r\n\
             BoilerType_Drum,2,Object\r\n\
             BoilerType_Drum_Level,3,Variable\r\n\
             SuperBoilerType,4,ObjectType\r\n\
             Plant1_Drum,6,Object\r\n"
        );
    }

    /// SymbolicName を持つノードと、C の識別子に使えない文字を含む BrowseName のノード
    const NAMES: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:names</Uri></NamespaceUris>
  <UAObject NodeId="ns=1;i=1" BrowseName="1:urn:vendor:pump/" SymbolicName="NamespaceMetadata">
    <DisplayName>urn:vendor:pump/</DisplayName>
  </UAObject>
  <UAVariable NodeId="ns=1;i=2" BrowseName="NamespaceUri" DataType="String">
    <DisplayName>NamespaceUri</DisplayName>
    <References><Reference ReferenceType="HasProperty" IsForward="false">ns=1;i=1</Reference></References>
  </UAVariable>
  <UAObject NodeId="ns=1;i=3" BrowseName="1:http://example.com/UA/Pump-2/">
    <DisplayName>x</DisplayName>
  </UAObject>
  <UAObject NodeId="ns=1;i=4" BrowseName="1:&lt;Motor #1&gt;">
    <DisplayName>x</DisplayName>
    <References><Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=3</Reference></References>
  </UAObject>
  <UAObject NodeId="ns=1;i=5" BrowseName="1:温度">
    <DisplayName>x</DisplayName>
  </UAObject>
</UANodeSet>"#;

    #[test]
    fn uses_the_symbolic_name_attribute_and_only_identifier_characters() {
        // SymbolicName 属性があれば BrowseName より優先する。英数字と _ 以外は除き、
        // 使える文字が残らない名前は Node にする
        let set = crate::xml::read_nodeset(NAMES).unwrap();
        assert_eq!(
            export_node_id_csv(&set),
            "NamespaceMetadata,1,Object\r\n\
             NamespaceMetadata_NamespaceUri,2,Variable\r\n\
             httpexamplecomUAPump2,3,Object\r\n\
             httpexamplecomUAPump2_Motor1,4,Object\r\n\
             Node,5,Object\r\n"
        );
    }

    #[test]
    fn plans_node_ids_from_an_existing_csv() {
        let csv = "\u{feff}# from the previous release\n\
            BoilerType,1,ObjectType\n\
            BoilerType_Drum,20,object\n\
            BoilerType_Drum_Level,21,Variable\n\
            Plant1,30,Object\n\
            Plant1_Drum,4,Object\n\
            SuperBoilerType,40,Variable\n\
            Gone,50,Object\n\
            \n\
            Broken,x,Object\n\
            OnlyTwo,1\n";
        let plan = plan_node_id_assignment(&set(), csv);
        assert_eq!(
            plan.assigned,
            [
                AssignedNodeId {
                    symbolic_name: "BoilerType_Drum".into(),
                    from: id("ns=1;i=2"),
                    to: id("ns=1;i=20"),
                },
                AssignedNodeId {
                    symbolic_name: "BoilerType_Drum_Level".into(),
                    from: id("ns=1;i=3"),
                    to: id("ns=1;i=21"),
                },
                AssignedNodeId {
                    symbolic_name: "Plant1".into(),
                    from: id("ns=1;s=Plant"),
                    to: id("ns=1;i=30"),
                },
            ]
        );
        // SuperBoilerType は NodeClass が違う
        assert_eq!(plan.unmatched, ["SuperBoilerType", "Gone"]);
        // 4 は SuperBoilerType がそのまま使い続ける
        assert_eq!(
            plan.conflicts,
            [NodeIdConflict {
                symbolic_name: "Plant1_Drum".into(),
                node_id: id("ns=1;i=4"),
            }]
        );
        assert_eq!(plan.invalid_lines, [10, 11]);
    }

    #[test]
    fn swaps_node_ids_and_refuses_the_same_number_twice() {
        let plan = plan_node_id_assignment(
            &set(),
            "BoilerType,2,ObjectType\nBoilerType_Drum,1,Object\nSuperBoilerType,2,ObjectType\n",
        );
        // 動かすノード同士は入れ替えられる
        assert_eq!(
            plan.assigned
                .iter()
                .map(|a| a.to.to_string())
                .collect::<Vec<_>>(),
            ["ns=1;i=2", "ns=1;i=1"]
        );
        assert_eq!(plan.conflicts[0].symbolic_name, "SuperBoilerType");

        let mut set = set();
        assign_node_ids(
            &mut set,
            "BoilerType,2,ObjectType\nBoilerType_Drum,1,Object\n",
        )
        .unwrap();
        assert_eq!(set.nodes[0].base().browse_name.name, "BoilerType");
        assert_eq!(set.nodes[0].node_id(), &id("ns=1;i=2"));
        assert_eq!(set.nodes[1].node_id(), &id("ns=1;i=1"));
        assert_eq!(set.nodes[1].base().references[0].target, id("ns=1;i=2"));
    }

    #[test]
    fn assigns_node_ids_and_rewrites_references() {
        let mut set = set();
        let count = assign_node_ids(
            &mut set,
            "BoilerType_Drum,20,Object\nBoilerType_Drum_Level,21,Variable\n",
        )
        .unwrap();
        assert_eq!(count, 2);
        let drum = set.find_node(&id("ns=1;i=20")).unwrap();
        assert_eq!(drum.base().references[1].target, id("ns=1;i=21"));
        assert!(set.find_node(&id("ns=1;i=2")).is_none());

        assert_eq!(
            assign_node_ids(&mut set, "BoilerType,1,ObjectType\n"),
            Err(EditError::NoNodeIdsToAssign)
        );
    }
}
