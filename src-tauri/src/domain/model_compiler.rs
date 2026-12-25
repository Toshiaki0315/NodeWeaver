//! UA-ModelCompiler 形式の NodeId 一覧 CSV（`SymbolicName,番号,NodeClass`）の書き出しと、
//! その CSV に合わせた NodeId の割り当て

use std::collections::{HashMap, HashSet};

use serde::Serialize;

use super::csv_nodes::own_namespace;
use super::editor::EditError;
use super::hierarchy::is_child_reference;
use super::renumber::change_node_ids;
use super::{Identifier, NodeClass, NodeId, NodeSet};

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
    /// 合うノードが複数あり、どれか決められない行の SymbolicName
    pub ambiguous: Vec<String>,
    pub conflicts: Vec<NodeIdConflict>,
    /// 読めなかった行の番号（1 始まり）
    pub invalid_lines: Vec<usize>,
}

/// NodeSet 自身の名前空間のノードの SymbolicName（ノードの番号 → 名前）。
/// 子は、型の継承（HasSubtype）以外の階層参照の親の名前と `_` でつなぐ（例: `BoilerType_Drum_Level`）。
/// 名前は SymbolicName 属性、無ければ BrowseName で、C の識別子に使える文字だけにする。
/// それでは同じ NodeClass のほかのノードと重なるときは、日本語などの文字も残す
pub fn symbolic_names(set: &NodeSet) -> HashMap<usize, String> {
    names(set)
        .into_iter()
        .map(|(index, names)| (index, names.name))
        .collect()
}

/// ノードの SymbolicName の候補
struct Names {
    /// CSV に書く名前
    name: String,
    /// CSV に書かないほうの名前。ほかのノードと名前が重なるかどうかは編集で変わるので、
    /// 前に書き出した CSV がこの名前でも合うようにする
    other: String,
}

fn names(set: &NodeSet) -> HashMap<usize, Names> {
    let namespace = own_namespace(set);
    let parents = parents(set);
    let plain: Vec<(usize, String)> = (0..set.nodes.len())
        .filter(|&index| set.nodes[index].node_id().namespace_index == namespace)
        .map(|index| {
            let name = symbolic_name(set, &parents, index, |c| c.is_ascii_alphanumeric());
            (index, name)
        })
        .collect();
    let mut uses: HashMap<(&str, NodeClass), usize> = HashMap::new();
    for (index, name) in &plain {
        *uses
            .entry((name.as_str(), set.nodes[*index].node_class()))
            .or_default() += 1;
    }
    plain
        .iter()
        .map(|(index, plain)| {
            let lettered = symbolic_name(set, &parents, *index, char::is_alphanumeric);
            let (name, other) = if uses[&(plain.as_str(), set.nodes[*index].node_class())] > 1 {
                (lettered, plain.clone())
            } else {
                (plain.clone(), lettered)
            };
            (*index, Names { name, other })
        })
        .collect()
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
    type ByName = HashMap<(String, String), Vec<usize>>;
    let (mut by_name, mut by_other_name) = (ByName::new(), ByName::new());
    for (index, names) in names(set) {
        let class = class_name(set.nodes[index].node_class()).to_ascii_lowercase();
        by_name
            .entry((names.name, class.clone()))
            .or_default()
            .push(index);
        by_other_name
            .entry((names.other, class))
            .or_default()
            .push(index);
    }
    let mut plan = NodeIdAssignment::default();
    let mut moves: Vec<Move> = Vec::new();
    for (number, line) in csv.lines().enumerate() {
        let line = line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((name, id, class)) = parse_line(line) else {
            plan.invalid_lines.push(number + 1);
            continue;
        };
        let key = (name, class.to_ascii_lowercase());
        let candidates = by_name.get(&key).or_else(|| by_other_name.get(&key));
        let (name, _) = key;
        match candidates.map(Vec::as_slice) {
            None => plan.unmatched.push(name),
            Some([index]) => {
                let from = set.nodes[*index].node_id().clone();
                let to = NodeId::numeric(namespace, id);
                if from != to {
                    moves.push(Move { name, from, to });
                }
            }
            Some(_) => plan.ambiguous.push(name),
        }
    }

    let blocked = blocked_moves(set, &moves);
    for (Move { name, from, to }, blocked) in moves.into_iter().zip(blocked) {
        if blocked {
            plan.conflicts.push(NodeIdConflict {
                symbolic_name: name,
                node_id: to,
            });
        } else {
            plan.assigned.push(AssignedNodeId {
                symbolic_name: name,
                from,
                to,
            });
        }
    }
    plan
}

/// CSV の行が求める、NodeId の変更
struct Move {
    name: String,
    from: NodeId,
    to: NodeId,
}

/// 番号がほかのノードと重なるので行えない変更か（`moves` と同じ順）。
/// 行えない変更のノードは今の番号のままなので、その番号を使う変更も行えない
fn blocked_moves(set: &NodeSet, moves: &[Move]) -> Vec<bool> {
    let positions = set.node_positions();
    let moving: HashSet<&NodeId> = moves.iter().map(|m| &m.from).collect();
    // 同じ番号を求める行のうち、最初のものだけが使える
    let mut claims: HashMap<&NodeId, usize> = HashMap::new();
    for (i, m) in moves.iter().enumerate() {
        claims.entry(&m.to).or_insert(i);
    }
    let mut blocked: Vec<bool> = moves
        .iter()
        .enumerate()
        .map(|(i, m)| {
            claims[&m.to] != i || (positions.contains_key(&m.to) && !moving.contains(&m.to))
        })
        .collect();
    let mut pending: Vec<usize> = (0..moves.len()).filter(|&i| blocked[i]).collect();
    while let Some(i) = pending.pop() {
        if let Some(&claim) = claims.get(&moves[i].from) {
            if !blocked[claim] {
                blocked[claim] = true;
                pending.push(claim);
            }
        }
    }
    blocked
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

fn class_name(class: NodeClass) -> &'static str {
    class.element_name().trim_start_matches("UA")
}

/// 各ノードの、型の継承以外の階層参照の親（ノードの番号）
pub(super) fn parents(set: &NodeSet) -> HashMap<usize, usize> {
    let index_of = set.node_positions();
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
                    .or_insert_with(|| is_child_reference(set, &r.reference_type));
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

/// 親の名前とつないだ名前。どの部分も `keep` の文字と `_` だけにする
fn symbolic_name(
    set: &NodeSet,
    parents: &HashMap<usize, usize>,
    index: usize,
    keep: fn(char) -> bool,
) -> String {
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
        let name = identifier(name, keep);
        parts.push(name);
        current = parents.get(&i).copied();
    }
    parts.reverse();
    parts.join("_")
}

/// `keep` の文字と `_` だけにした名前。残らなければ `Node`
fn identifier(name: &str, keep: fn(char) -> bool) -> String {
    let kept: String = name.chars().filter(|&c| keep(c) || c == '_').collect();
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

    /// 最上位の Object だけの NodeSet（番号, BrowseName）
    fn objects(nodes: &[(u32, &str)]) -> NodeSet {
        let nodes: String = nodes
            .iter()
            .map(|(number, name)| {
                format!(
                    r#"<UAObject NodeId="ns=1;i={number}" BrowseName="1:{name}"><DisplayName>x</DisplayName></UAObject>"#
                )
            })
            .collect();
        crate::xml::read_nodeset(&format!(
            r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd"><NamespaceUris><Uri>urn:a</Uri></NamespaceUris>{nodes}</UANodeSet>"#
        ))
        .unwrap()
    }

    fn changes(plan: &NodeIdAssignment) -> Vec<String> {
        plan.assigned
            .iter()
            .map(|a| format!("{} {}->{}", a.symbolic_name, a.from, a.to))
            .collect()
    }

    #[test]
    fn keeps_other_letters_in_names_that_would_be_the_same() {
        let set = objects(&[(1, "ポンプ"), (2, "弁"), (3, "弁 A"), (4, "Node"), (5, "B")]);
        let csv = export_node_id_csv(&set);
        assert_eq!(
            csv,
            "ポンプ,1,Object\r\n弁,2,Object\r\nA,3,Object\r\nNode,4,Object\r\nB,5,Object\r\n"
        );
        // 書き出した CSV を読み込んでも何も変わらない
        assert_eq!(
            plan_node_id_assignment(&set, &csv),
            NodeIdAssignment::default()
        );
        // 名前が重ならなくなっても（または、まだ重ならないときの CSV でも）同じノードに合う
        let alone = objects(&[(1, "ポンプ")]);
        for name in ["ポンプ", "Node"] {
            let plan = plan_node_id_assignment(&alone, &format!("{name},9,Object\n"));
            assert_eq!(changes(&plan), [format!("{name} ns=1;i=1->ns=1;i=9")]);
        }
    }

    #[test]
    fn does_not_guess_which_node_an_ambiguous_name_means() {
        let set = objects(&[(1, "Motor 1"), (2, "Motor#1"), (3, "ポンプ"), (4, "弁")]);
        let plan = plan_node_id_assignment(&set, "Motor1,10,Object\nNode,11,Object\n");
        assert_eq!(plan.ambiguous, ["Motor1", "Node"]);
        assert!(plan.assigned.is_empty());
        assert!(plan.conflicts.is_empty());
        assert!(plan.unmatched.is_empty());
    }

    #[test]
    fn does_not_assign_the_numbers_of_nodes_that_cannot_move() {
        // C は 5 のままなので B は動けず、B の 2 を使う A も、A の 1 を使う D も動けない
        let nodes = [(1, "A"), (2, "B"), (5, "C"), (6, "D"), (7, "E")];
        let csv = "D,1,Object\nA,2,Object\nB,5,Object\nE,6,Object\n";
        let plan = plan_node_id_assignment(&objects(&nodes), csv);
        assert!(plan.assigned.is_empty(), "{:?}", changes(&plan));
        let conflicts: Vec<&str> = plan
            .conflicts
            .iter()
            .map(|c| c.symbolic_name.as_str())
            .collect();
        assert_eq!(conflicts, ["D", "A", "B", "E"]);

        // CSV で今の番号のままのノードの番号も、先に書かれた行に渡さない
        let mut set = objects(&nodes);
        let csv = "A,2,Object\nB,2,Object\nE,8,Object\n";
        let plan = plan_node_id_assignment(&set, csv);
        assert_eq!(changes(&plan), ["E ns=1;i=7->ns=1;i=8"]);
        assert_eq!(plan.conflicts[0].symbolic_name, "A");
        assert_eq!(assign_node_ids(&mut set, csv), Ok(1));
    }
}
