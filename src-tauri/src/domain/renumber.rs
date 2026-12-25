//! ノードの NodeId の変更と振り直し

use std::collections::{BTreeMap, HashMap, HashSet};

use super::editor::{parent_node_id_mut, EditError};
use super::subtree::{topmost, Hierarchy};
use super::{Identifier, NodeId, NodeSet, ReferenceLibrary, UANode};
use crate::xml::value_ids::{map_value_ids, IdMapper};

/// `changes`（今の NodeId → 新しい NodeId）のとおりにノードの NodeId を変え、
/// それを指すもの（参照の先と参照型・ParentNodeId・DataType・MethodDeclarationId・
/// Definition の Field・Alias・RolePermission・Value の中の NodeId）も書き換える
pub(super) fn change_node_ids(
    set: &mut NodeSet,
    changes: &HashMap<NodeId, NodeId>,
) -> Result<(), EditError> {
    let changes: BTreeMap<NodeId, NodeId> = changes
        .iter()
        .filter(|(from, to)| from != to)
        .map(|(from, to)| (from.clone(), to.clone()))
        .collect();
    check_changes(set, &changes)?;
    let mut renamer = Renamer {
        changes: &changes,
        aliases: set.aliases.iter().map(|a| a.alias.clone()).collect(),
    };
    for alias in &mut set.aliases {
        alias.node_id = renamer.node_id(&alias.node_id);
    }
    for node in &mut set.nodes {
        renamer.rename(node);
    }
    Ok(())
}

/// 変える前のノードがあり、新しい NodeId がモデルの名前空間にあって、ほかのノードと重ならないか
fn check_changes(set: &NodeSet, changes: &BTreeMap<NodeId, NodeId>) -> Result<(), EditError> {
    let staying: HashSet<&NodeId> = set
        .nodes
        .iter()
        .map(UANode::node_id)
        .filter(|id| !changes.contains_key(*id))
        .collect();
    let mut new_ids = HashSet::new();
    for (from, to) in changes {
        if set.find_node(from).is_none() {
            return Err(EditError::NodeNotFound(from.clone()));
        }
        if to.namespace_index != from.namespace_index && !in_model(set, to) {
            return Err(EditError::NodeIdOutsideModel(to.clone()));
        }
        if staying.contains(to) || !new_ids.insert(to) {
            return Err(EditError::DuplicateNodeId(to.clone()));
        }
    }
    Ok(())
}

/// NodeSet の名前空間（ns=1 以降）の NodeId か
fn in_model(set: &NodeSet, id: &NodeId) -> bool {
    id.namespace_index >= 1 && usize::from(id.namespace_index) <= set.namespace_uris.len()
}

/// NodeId を変えたノードを指すものを書き換える
struct Renamer<'a> {
    changes: &'a BTreeMap<NodeId, NodeId>,
    /// Alias の名前（Alias で書いたものはそのまま残し、Alias の方を書き換える）
    aliases: HashSet<String>,
}

impl Renamer<'_> {
    /// Alias・NodeId・組み込みの名前で書かれた NodeId
    fn text(&self, text: &str) -> Option<String> {
        if self.aliases.contains(text.trim()) {
            return None;
        }
        let id = NodeId::parse(text).ok()?;
        self.changes.get(&id).map(NodeId::to_string)
    }

    fn rewrite(&self, text: &mut String) {
        if let Some(changed) = self.text(text) {
            *text = changed;
        }
    }

    fn rename(&mut self, node: &mut UANode) {
        let base = node.base_mut();
        base.node_id = self.node_id(&base.node_id);
        for reference in &mut base.references {
            reference.target = self.node_id(&reference.target);
            self.rewrite(&mut reference.reference_type);
        }
        for role in &mut base.role_permissions {
            self.rewrite(&mut role.role_id);
        }
        if let Some(Some(parent)) = parent_node_id_mut(node) {
            *parent = self.node_id(parent);
        }
        match node {
            UANode::Variable(v) => {
                self.rewrite(&mut v.data_type);
                v.value = v.value.take().map(|raw| map_value_ids(&raw, self));
            }
            UANode::VariableType(v) => {
                self.rewrite(&mut v.data_type);
                v.value = v.value.take().map(|raw| map_value_ids(&raw, self));
            }
            UANode::Method(m) => {
                if let Some(declaration) = &mut m.method_declaration_id {
                    *declaration = self.node_id(declaration);
                }
            }
            UANode::DataType(d) => {
                for field in d.definition.iter_mut().flat_map(|d| &mut d.fields) {
                    self.rewrite(&mut field.data_type);
                }
            }
            _ => {}
        }
    }
}

impl IdMapper for Renamer<'_> {
    fn node_id(&mut self, id: &NodeId) -> NodeId {
        self.changes.get(id).unwrap_or(id).clone()
    }

    fn namespace(&mut self, index: u16) -> u16 {
        index
    }
}

/// `node_ids` のノードを子孫ごと（親のすぐ後にその子孫が続く順で）、`first` から順に番号を振り直す。
/// 振り直さないノードが使っている番号は飛ばす。最初のノードの新しい NodeId を返す
pub(super) fn renumber_nodes(
    set: &mut NodeSet,
    library: &ReferenceLibrary,
    node_ids: &[NodeId],
    first: &NodeId,
) -> Result<NodeId, EditError> {
    if node_ids.is_empty() {
        return Err(EditError::EmptySelection);
    }
    if let Some(missing) = node_ids.iter().find(|id| set.find_node(id).is_none()) {
        return Err(EditError::NodeNotFound(missing.clone()));
    }
    let Identifier::Numeric(start) = first.identifier else {
        return Err(EditError::NotNumericNodeId(first.clone()));
    };
    if !in_model(set, first) {
        return Err(EditError::NodeIdOutsideModel(first.clone()));
    }

    let order = renumbering_order(set, library, node_ids);
    let renumbered: HashSet<&NodeId> = order.iter().collect();
    let taken: HashSet<u32> = set
        .nodes
        .iter()
        .map(UANode::node_id)
        .filter(|id| id.namespace_index == first.namespace_index && !renumbered.contains(id))
        .filter_map(|id| match id.identifier {
            Identifier::Numeric(value) => Some(value),
            _ => None,
        })
        .collect();

    let mut changes = HashMap::new();
    let mut numbers = (start..=u32::MAX).filter(|n| !taken.contains(n));
    for id in &order {
        let number = numbers
            .next()
            .ok_or_else(|| EditError::NoFreeNumbers(first.clone()))?;
        changes.insert(id.clone(), NodeId::numeric(first.namespace_index, number));
    }
    change_node_ids(set, &changes)?;
    Ok(changes[&order[0]].clone())
}

/// 振り直すノード: 選んだノード（ほかに選んだノードの子孫を除く）ごとに、そのノードと NodeSet 内の子孫を深さ優先で
fn renumbering_order(
    set: &NodeSet,
    library: &ReferenceLibrary,
    node_ids: &[NodeId],
) -> Vec<NodeId> {
    let hierarchy = Hierarchy::new(set, library);
    let in_set: HashSet<&NodeId> = set.nodes.iter().map(UANode::node_id).collect();
    let mut seen = HashSet::new();
    let mut order = Vec::new();
    for root in topmost(set, library, node_ids) {
        for id in hierarchy.depth_first(&root) {
            if in_set.contains(&id) && seen.insert(id.clone()) {
                order.push(id);
            }
        }
    }
    order
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::UANode;

    /// Objects ─ Plant ─┬ Boiler ─┬ Temperature（DataType は Alias の Mode）
    ///                  │         ├ Target（Value に Boiler の NodeId）
    ///                  │         └ Start（BoilerType の Start の宣言から）
    ///                  └ Pump
    /// BoilerType ─ Start、Mode（列挙型）、Settings（Field が Mode）、FeedsInto（参照型）、Operator（ロール）、
    /// ModeType（DataType が Mode）、Spare（文字列の NodeId）
    const PLANT: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:plant</Uri></NamespaceUris>
  <Aliases><Alias Alias="Mode">ns=1;i=20</Alias><Alias Alias="HasComponent">i=47</Alias></Aliases>
  <UAObject NodeId="ns=1;i=1" BrowseName="1:Plant">
    <DisplayName>Plant</DisplayName>
    <References>
      <Reference ReferenceType="Organizes" IsForward="false">i=85</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=2</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=5</Reference>
    </References>
  </UAObject>
  <UAObject NodeId="ns=1;i=2" BrowseName="1:Boiler" ParentNodeId="ns=1;i=1">
    <DisplayName>Boiler</DisplayName>
    <RolePermissions><RolePermission Permissions="1">ns=1;i=40</RolePermission></RolePermissions>
    <References>
      <Reference ReferenceType="HasComponent">ns=1;i=3</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=4</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=6</Reference>
      <Reference ReferenceType="ns=1;i=30">ns=1;i=5</Reference>
    </References>
  </UAObject>
  <UAVariable NodeId="ns=1;i=3" BrowseName="1:Temperature" ParentNodeId="ns=1;i=2" DataType="Mode">
    <DisplayName>Temperature</DisplayName>
  </UAVariable>
  <UAVariable NodeId="ns=1;i=4" BrowseName="1:Target" ParentNodeId="ns=1;i=2" DataType="NodeId">
    <DisplayName>Target</DisplayName>
    <Value><NodeId xmlns="http://opcfoundation.org/UA/2008/02/Types.xsd"><Identifier>ns=1;i=2</Identifier></NodeId></Value>
  </UAVariable>
  <UAObject NodeId="ns=1;i=5" BrowseName="1:Pump" ParentNodeId="ns=1;i=1">
    <DisplayName>Pump</DisplayName>
    <References><Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=1</Reference></References>
  </UAObject>
  <UAMethod NodeId="ns=1;i=6" BrowseName="1:Start" ParentNodeId="ns=1;i=2" MethodDeclarationId="ns=1;i=11">
    <DisplayName>Start</DisplayName>
  </UAMethod>
  <UAObjectType NodeId="ns=1;i=10" BrowseName="1:BoilerType">
    <DisplayName>BoilerType</DisplayName>
    <References>
      <Reference ReferenceType="HasSubtype" IsForward="false">i=58</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=11</Reference>
    </References>
  </UAObjectType>
  <UAMethod NodeId="ns=1;i=11" BrowseName="1:Start" ParentNodeId="ns=1;i=10">
    <DisplayName>Start</DisplayName>
    <References><Reference ReferenceType="HasModellingRule">i=78</Reference></References>
  </UAMethod>
  <UADataType NodeId="ns=1;i=20" BrowseName="1:Mode">
    <DisplayName>Mode</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=29</Reference></References>
  </UADataType>
  <UADataType NodeId="ns=1;i=21" BrowseName="1:Settings">
    <DisplayName>Settings</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=22</Reference></References>
    <Definition Name="1:Settings"><Field Name="Mode" DataType="ns=1;i=20"/></Definition>
  </UADataType>
  <UAReferenceType NodeId="ns=1;i=30" BrowseName="1:FeedsInto">
    <DisplayName>FeedsInto</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=32</Reference></References>
  </UAReferenceType>
  <UAObject NodeId="ns=1;i=40" BrowseName="1:Operator">
    <DisplayName>Operator</DisplayName>
  </UAObject>
  <UAVariableType NodeId="ns=1;i=50" BrowseName="1:ModeType" DataType="ns=1;i=20">
    <DisplayName>ModeType</DisplayName>
    <Value><QualifiedName xmlns="http://opcfoundation.org/UA/2008/02/Types.xsd"><NamespaceIndex>1</NamespaceIndex><Name>Auto</Name></QualifiedName></Value>
  </UAVariableType>
  <UAObject NodeId="ns=1;s=Spare" BrowseName="1:Spare">
    <DisplayName>Spare</DisplayName>
  </UAObject>
</UANodeSet>"#;

    fn plant() -> NodeSet {
        crate::xml::read_nodeset(PLANT).unwrap()
    }

    fn id(text: &str) -> NodeId {
        NodeId::parse(text).unwrap()
    }

    fn changes(pairs: &[(&str, &str)]) -> HashMap<NodeId, NodeId> {
        pairs.iter().map(|(from, to)| (id(from), id(to))).collect()
    }

    fn node<'a>(set: &'a NodeSet, text: &str) -> &'a UANode {
        set.find_node(&id(text))
            .unwrap_or_else(|| panic!("{text} is missing"))
    }

    fn targets(set: &NodeSet, text: &str) -> Vec<String> {
        node(set, text)
            .base()
            .references
            .iter()
            .map(|r| r.target.to_string())
            .collect()
    }

    fn parent(set: &NodeSet, text: &str) -> Option<String> {
        match node(set, text) {
            UANode::Object(n) => n.parent_node_id.as_ref().map(NodeId::to_string),
            UANode::Variable(n) => n.parent_node_id.as_ref().map(NodeId::to_string),
            UANode::Method(n) => n.parent_node_id.as_ref().map(NodeId::to_string),
            _ => None,
        }
    }

    fn node_ids(set: &NodeSet) -> Vec<String> {
        set.nodes.iter().map(|n| n.node_id().to_string()).collect()
    }

    #[test]
    fn changes_a_node_id_and_everything_that_points_to_it() {
        let mut set = plant();
        change_node_ids(&mut set, &changes(&[("ns=1;i=2", "ns=1;i=200")])).unwrap();

        assert!(set.find_node(&id("ns=1;i=2")).is_none());
        assert_eq!(node(&set, "ns=1;i=200").base().browse_name.name, "Boiler");
        // 親からの参照、子の ParentNodeId と逆参照、Value の中の NodeId が新しい NodeId を指す
        assert_eq!(
            targets(&set, "ns=1;i=1"),
            ["i=85", "ns=1;i=200", "ns=1;i=5"]
        );
        assert_eq!(parent(&set, "ns=1;i=3").as_deref(), Some("ns=1;i=200"));
        assert_eq!(parent(&set, "ns=1;i=6").as_deref(), Some("ns=1;i=200"));
        let UANode::Variable(target) = node(&set, "ns=1;i=4") else {
            panic!("Target is a Variable");
        };
        assert!(target
            .value
            .as_deref()
            .unwrap()
            .contains("<Identifier>ns=1;i=200</Identifier>"));
        // 自分の参照と、ほかのノードの順番はそのまま
        assert_eq!(
            targets(&set, "ns=1;i=200"),
            ["ns=1;i=3", "ns=1;i=4", "ns=1;i=6", "ns=1;i=5"]
        );
        assert_eq!(node_ids(&set)[1], "ns=1;i=200");
    }

    #[test]
    fn follows_aliases_data_types_declarations_reference_types_and_roles() {
        let mut set = plant();
        change_node_ids(
            &mut set,
            &changes(&[
                ("ns=1;i=20", "ns=1;s=Mode"),
                ("ns=1;i=11", "ns=1;i=111"),
                ("ns=1;i=30", "ns=1;i=300"),
                ("ns=1;i=40", "ns=1;i=400"),
            ]),
        )
        .unwrap();

        // Alias は新しい NodeId を指し、Alias で書いた DataType はそのまま
        let mode = set.aliases.iter().find(|a| a.alias == "Mode").unwrap();
        assert_eq!(mode.node_id, id("ns=1;s=Mode"));
        let UANode::Variable(temperature) = node(&set, "ns=1;i=3") else {
            panic!("Temperature is a Variable");
        };
        assert_eq!(temperature.data_type, "Mode");
        // NodeId で書いた Field の DataType、MethodDeclarationId、参照型、ロールは書き換わる
        let UANode::DataType(settings) = node(&set, "ns=1;i=21") else {
            panic!("Settings is a DataType");
        };
        assert_eq!(
            settings.definition.as_ref().unwrap().fields[0].data_type,
            "ns=1;s=Mode"
        );
        let UANode::Method(start) = node(&set, "ns=1;i=6") else {
            panic!("Start is a Method");
        };
        assert_eq!(start.method_declaration_id, Some(id("ns=1;i=111")));
        let boiler = node(&set, "ns=1;i=2").base();
        assert_eq!(boiler.references[3].reference_type, "ns=1;i=300");
        assert_eq!(boiler.role_permissions[0].role_id, "ns=1;i=400");
        assert_eq!(targets(&set, "ns=1;i=10"), ["i=58", "ns=1;i=111"]);
        // 変数型の DataType も書き換わり、Value の名前空間の番号はそのまま
        let UANode::VariableType(mode_type) = node(&set, "ns=1;i=50") else {
            panic!("ModeType is a VariableType");
        };
        assert_eq!(mode_type.data_type, "ns=1;s=Mode");
        assert!(mode_type
            .value
            .as_deref()
            .unwrap()
            .contains("<NamespaceIndex>1</NamespaceIndex>"));
    }

    #[test]
    fn nodes_can_trade_node_ids() {
        let mut set = plant();
        change_node_ids(
            &mut set,
            &changes(&[("ns=1;i=3", "ns=1;i=4"), ("ns=1;i=4", "ns=1;i=3")]),
        )
        .unwrap();

        assert_eq!(node(&set, "ns=1;i=3").base().browse_name.name, "Target");
        assert_eq!(
            node(&set, "ns=1;i=4").base().browse_name.name,
            "Temperature"
        );
        assert_eq!(
            targets(&set, "ns=1;i=2"),
            ["ns=1;i=4", "ns=1;i=3", "ns=1;i=6", "ns=1;i=5"]
        );
    }

    #[test]
    fn refuses_changes_that_cannot_be_made() {
        let attempts = [
            (
                vec![("ns=1;i=99", "ns=1;i=100")],
                EditError::NodeNotFound(id("ns=1;i=99")),
            ),
            (
                vec![("ns=1;i=2", "ns=1;i=5")],
                EditError::DuplicateNodeId(id("ns=1;i=5")),
            ),
            (
                vec![("ns=1;i=2", "ns=1;i=100"), ("ns=1;i=3", "ns=1;i=100")],
                EditError::DuplicateNodeId(id("ns=1;i=100")),
            ),
            (
                vec![("ns=1;i=2", "i=2")],
                EditError::NodeIdOutsideModel(id("i=2")),
            ),
            (
                vec![("ns=1;i=2", "ns=2;i=2")],
                EditError::NodeIdOutsideModel(id("ns=2;i=2")),
            ),
        ];
        for (pairs, error) in attempts {
            let mut set = plant();
            assert_eq!(change_node_ids(&mut set, &changes(&pairs)), Err(error));
            assert_eq!(set, plant());
        }
    }

    #[test]
    fn renumbers_nodes_with_their_children_from_a_number() {
        let mut set = plant();
        let first = renumber_nodes(
            &mut set,
            &ReferenceLibrary::default(),
            &[id("ns=1;i=1")],
            &id("ns=1;i=1000"),
        )
        .unwrap();

        assert_eq!(first, id("ns=1;i=1000"));
        let names: Vec<(String, String)> = set
            .nodes
            .iter()
            .map(|n| (n.node_id().to_string(), n.base().browse_name.name.clone()))
            .filter(|(node_id, _)| node_id.starts_with("ns=1;i=100"))
            .collect();
        // 親のすぐ後にその子孫が続く順
        let expected = [
            ("ns=1;i=1000", "Plant"),
            ("ns=1;i=1001", "Boiler"),
            ("ns=1;i=1002", "Temperature"),
            ("ns=1;i=1003", "Target"),
            ("ns=1;i=1005", "Pump"),
            ("ns=1;i=1004", "Start"),
        ];
        let expected: Vec<(String, String)> = expected
            .iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect();
        assert_eq!(names, expected);
        assert_eq!(parent(&set, "ns=1;i=1002").as_deref(), Some("ns=1;i=1001"));
        assert_eq!(parent(&set, "ns=1;i=1005").as_deref(), Some("ns=1;i=1000"));
        assert_eq!(parent(&set, "ns=1;i=50"), None);
    }

    #[test]
    fn skips_numbers_that_other_nodes_use() {
        let mut set = plant();
        renumber_nodes(
            &mut set,
            &ReferenceLibrary::default(),
            &[id("ns=1;i=2"), id("ns=1;i=5")],
            &id("ns=1;i=9"),
        )
        .unwrap();

        // 10・11 は BoilerType とその Start が使っている。振り直すノード同士は番号を譲り合える
        let names = |text: &str| node(&set, text).base().browse_name.name.clone();
        assert_eq!(names("ns=1;i=9"), "Boiler");
        assert_eq!(names("ns=1;i=12"), "Temperature");
        assert_eq!(names("ns=1;i=13"), "Target");
        assert_eq!(names("ns=1;i=14"), "Start");
        assert_eq!(names("ns=1;i=15"), "Pump");

        let mut set = plant();
        renumber_nodes(
            &mut set,
            &ReferenceLibrary::default(),
            &[id("ns=1;i=1")],
            &id("ns=1;i=2"),
        )
        .unwrap();
        let names = |text: &str| node(&set, text).base().browse_name.name.clone();
        assert_eq!(names("ns=1;i=2"), "Plant");
        assert_eq!(names("ns=1;i=3"), "Boiler");
        assert_eq!(names("ns=1;i=7"), "Pump");
    }

    #[test]
    fn refuses_renumbering_that_cannot_be_done() {
        let attempts = [
            (vec![], "ns=1;i=1000", EditError::EmptySelection),
            (
                vec!["ns=1;i=99"],
                "ns=1;i=1000",
                EditError::NodeNotFound(id("ns=1;i=99")),
            ),
            (
                vec!["ns=1;i=1"],
                "ns=1;s=Plant",
                EditError::NotNumericNodeId(id("ns=1;s=Plant")),
            ),
            (
                vec!["ns=1;i=1"],
                "ns=3;i=1",
                EditError::NodeIdOutsideModel(id("ns=3;i=1")),
            ),
            (
                vec!["ns=1;i=1"],
                "ns=1;i=4294967294",
                EditError::NoFreeNumbers(id("ns=1;i=4294967294")),
            ),
        ];
        for (selected, first, error) in attempts {
            let mut set = plant();
            let selected: Vec<NodeId> = selected.into_iter().map(id).collect();
            assert_eq!(
                renumber_nodes(
                    &mut set,
                    &ReferenceLibrary::default(),
                    &selected,
                    &id(first)
                ),
                Err(error)
            );
            assert_eq!(set, plant());
        }
    }

    #[test]
    fn errors_have_messages() {
        assert_eq!(
            EditError::NodeIdOutsideModel(id("ns=3;i=1")).to_string(),
            "NodeId ns=3;i=1 is not in a namespace of the model"
        );
        assert_eq!(
            EditError::NotNumericNodeId(id("ns=1;s=A")).to_string(),
            "Renumbering starts from a numeric NodeId such as ns=1;i=1000, not ns=1;s=A"
        );
        assert_eq!(
            EditError::NoFreeNumbers(id("ns=1;i=4294967294")).to_string(),
            "There are not enough free numbers after ns=1;i=4294967294"
        );
    }
}
