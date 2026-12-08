//! 型が上位の型・Interface から継承した子ノードと、型の継承関係（HasSubtype）の一覧。
//! 型は編集中の NodeSet になければ参照用 NodeSet から探し、名前空間番号を編集中の NodeSet の番号に直す

use std::collections::{HashMap, HashSet};

use serde::Serialize;

use super::graph::{node_label, reference_type_name, standard_node_name};
use super::instantiate::{children, interfaces, supertype, Types};
use super::references::ReferenceLibrary;
use super::type_attributes::{modelling_rule, ModellingRule};
use super::{NodeClass, NodeId, NodeSet, QualifiedName, UANode};

/// 上位の型・Interface から継承した子ノード
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InheritedMember {
    pub browse_name: QualifiedName,
    pub display_name: String,
    pub node_class: NodeClass,
    /// 型から子への参照型（標準参照型なら名前）
    pub reference_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modelling_rule: Option<ModellingRule>,
    /// 子ノードを宣言している型・Interface
    pub declared_by: NodeId,
    pub declared_by_label: String,
    /// 子ノードが編集中の NodeSet にあれば、その NodeId（参照用 NodeSet の子ノードなら None）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node_id: Option<NodeId>,
}

fn is_type(node: &UANode) -> bool {
    matches!(
        node,
        UANode::ObjectType(_)
            | UANode::VariableType(_)
            | UANode::DataType(_)
            | UANode::ReferenceType(_)
    )
}

/// `type_id` の型が、上位の型と実装する Interface（とその上位）から継承した子ノード。
/// 型自身の子と同じ BrowseName のもの（上書きしたもの）は除き、近い型のものを優先する。
/// 型が見つからない・型でなければ None。名前空間を直せない子ノード・型は飛ばす
pub fn inherited_members(
    set: &NodeSet,
    library: &ReferenceLibrary,
    type_id: &NodeId,
) -> Option<Vec<InheritedMember>> {
    let types = Types {
        local: set,
        library,
    };
    match types.find(type_id) {
        Some((_, node)) if is_type(node) => Some(members(types, type_id, true)),
        _ => None,
    }
}

/// `type_id` の型の子ノード（近い型から順に、同じ BrowseName は近い型のものだけ）。
/// `inherited_only` なら型自身の子は除く
fn members(types: Types, type_id: &NodeId, inherited_only: bool) -> Vec<InheritedMember> {
    let mut collector = Collector {
        types,
        result: Vec::new(),
        names: HashSet::new(),
        visited: HashSet::new(),
    };
    collector.collect(type_id, inherited_only);
    collector.result
}

/// 型の内容（閲覧用）。参照用 NodeSet の型も見られる
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TypeDetails {
    pub node_id: NodeId,
    pub label: String,
    pub browse_name: QualifiedName,
    pub node_class: NodeClass,
    /// 編集中の NodeSet が定義する型か
    pub local: bool,
    pub is_abstract: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// 直接の上位の型
    #[serde(skip_serializing_if = "Option::is_none")]
    pub supertype: Option<NodeId>,
    /// 型自身の子と、上位の型・Interface から継承した子（近い型から順）
    pub members: Vec<InheritedMember>,
}

/// `type_id` の型（編集中の NodeSet になければ参照用 NodeSet の型）の内容。
/// 型が見つからない・型でない・名前空間を直せなければ None
pub fn type_details(
    set: &NodeSet,
    library: &ReferenceLibrary,
    type_id: &NodeId,
) -> Option<TypeDetails> {
    let types = Types {
        local: set,
        library,
    };
    let (source, node) = types.find(type_id).filter(|(_, node)| is_type(node))?;
    Some(TypeDetails {
        node_id: type_id.clone(),
        label: node_label(node),
        browse_name: source.qualified_name(&node.base().browse_name).ok()?,
        node_class: node.node_class(),
        local: source.is_local(),
        is_abstract: is_abstract(node),
        description: node
            .base()
            .description
            .as_ref()
            .map(|description| description.text.clone()),
        supertype: supertype(source.set, node.node_id())
            .and_then(|parent| source.node_id(&parent).ok()),
        members: members(types, type_id, false),
    })
}

struct Collector<'a> {
    types: Types<'a>,
    result: Vec<InheritedMember>,
    names: HashSet<QualifiedName>,
    visited: HashSet<NodeId>,
}

impl Collector<'_> {
    /// `type_id` から上位の型へたどり、子ノードを集める。`own` なら最初の型の子は名前だけ記録する
    fn collect(&mut self, type_id: &NodeId, mut own: bool) {
        let mut current = Some(type_id.clone());
        while let Some(type_id) = current.filter(|id| self.visited.insert(id.clone())) {
            let Some((source, type_node)) = self.types.find(&type_id) else {
                break;
            };
            for (reference_type, child) in children(source.set, type_node.node_id()) {
                let Ok(browse_name) = source.qualified_name(&child.base().browse_name) else {
                    continue;
                };
                if !self.names.insert(browse_name.clone()) || own {
                    continue;
                }
                self.result.push(InheritedMember {
                    browse_name,
                    display_name: node_label(child),
                    node_class: child.node_class(),
                    reference_type: reference_type_name(
                        &source
                            .set
                            .resolve_node_id(&reference_type)
                            .map_or(reference_type.clone(), |id| id.to_string()),
                    ),
                    modelling_rule: modelling_rule(source.set, child),
                    declared_by: type_id.clone(),
                    declared_by_label: node_label(type_node),
                    node_id: source.is_local().then(|| child.node_id().clone()),
                });
            }
            own = false;
            for interface in interfaces(source.set, type_node.node_id()) {
                if let Ok(interface) = source.node_id(&interface) {
                    self.collect(&interface, false);
                }
            }
            current =
                supertype(source.set, type_node.node_id()).and_then(|id| source.node_id(&id).ok());
        }
    }
}

/// 型の継承関係の木の 1 項目
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TypeTreeItem {
    pub node_id: NodeId,
    pub label: String,
    /// 見つからない上位の型（参照用 NodeSet を読み込んでいない型）なら None
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node_class: Option<NodeClass>,
    /// 編集中の NodeSet が定義する型か
    pub local: bool,
    pub is_abstract: bool,
    pub children: Vec<TypeTreeItem>,
}

fn is_abstract(node: &UANode) -> bool {
    match node {
        UANode::ObjectType(n) => n.is_abstract,
        UANode::VariableType(n) => n.is_abstract,
        UANode::DataType(n) => n.is_abstract,
        UANode::ReferenceType(n) => n.is_abstract,
        _ => false,
    }
}

/// 編集中の NodeSet が定義する型と、その上位の型（参照用 NodeSet で見つかる限り）の継承関係の木。
/// `include_references` なら、参照用 NodeSet の（編集中の NodeSet から使える）型もすべて入れる。
/// 根は最上位の型（見つからない上位の型は、NodeId と分かれば標準の名前だけの項目）。兄弟は名前順
pub fn type_hierarchy(
    set: &NodeSet,
    library: &ReferenceLibrary,
    include_references: bool,
) -> Vec<TypeTreeItem> {
    let types = Types {
        local: set,
        library,
    };
    // 型ごとの項目（子は後でつなぐ）と上位の型
    let mut items: HashMap<NodeId, TypeTreeItem> = HashMap::new();
    let mut parents: HashMap<NodeId, NodeId> = HashMap::new();
    let mut pending: Vec<NodeId> = set
        .nodes
        .iter()
        .filter(|node| is_type(node))
        .map(|node| node.node_id().clone())
        .collect();
    if include_references {
        let external = library.view(set).nodes;
        pending.extend(external.into_iter().map(|node| node.node_id().clone()));
    }
    while let Some(type_id) = pending.pop() {
        if items.contains_key(&type_id) {
            continue;
        }
        let item = match types.find(&type_id) {
            Some((source, node)) => {
                let parent = supertype(source.set, node.node_id())
                    .and_then(|parent| source.node_id(&parent).ok());
                if let Some(parent) = parent {
                    pending.push(parent.clone());
                    parents.insert(type_id.clone(), parent);
                }
                TypeTreeItem {
                    node_id: type_id.clone(),
                    label: node_label(node),
                    node_class: Some(node.node_class()),
                    local: source.is_local(),
                    is_abstract: is_abstract(node),
                    children: Vec::new(),
                }
            }
            None => TypeTreeItem {
                label: standard_node_name(&type_id)
                    .map_or_else(|| type_id.to_string(), String::from),
                node_id: type_id.clone(),
                node_class: None,
                local: false,
                is_abstract: false,
                children: Vec::new(),
            },
        };
        items.insert(type_id, item);
    }
    let mut children_of: HashMap<NodeId, Vec<NodeId>> = HashMap::new();
    let mut roots = Vec::new();
    for type_id in items.keys() {
        match parents.get(type_id) {
            Some(parent) => children_of
                .entry(parent.clone())
                .or_default()
                .push(type_id.clone()),
            None => roots.push(type_id.clone()),
        }
    }
    build(roots, &mut items, &children_of)
}

/// 項目に子をつなぎ、名前順に並べる（循環した継承は、先に出てきたところで打ち切る）
fn build(
    ids: Vec<NodeId>,
    items: &mut HashMap<NodeId, TypeTreeItem>,
    children_of: &HashMap<NodeId, Vec<NodeId>>,
) -> Vec<TypeTreeItem> {
    let mut result: Vec<TypeTreeItem> = ids
        .into_iter()
        .filter_map(|id| {
            let mut item = items.remove(&id)?;
            let children = children_of.get(&id).cloned().unwrap_or_default();
            item.children = build(children, items, children_of);
            Some(item)
        })
        .collect();
    result.sort_by(|a, b| {
        a.label
            .cmp(&b.label)
            .then_with(|| a.node_id.cmp(&b.node_id))
    });
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::references::ReferenceNodeSet;

    const DI: &str = "http://opcfoundation.org/UA/DI/";

    /// 参照用 NodeSet（DI）: DeviceType は Interface の ProductCode を持ち、Pressure・SerialNumber を宣言する
    fn library() -> ReferenceLibrary {
        let xml = format!(
            r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>{DI}</Uri></NamespaceUris>
  <Aliases><Alias Alias="HasInterface">i=17603</Alias><Alias Alias="HasProperty">i=46</Alias></Aliases>
  <UAObjectType NodeId="ns=1;i=15035" BrowseName="1:IVendorNameplateType" IsAbstract="true">
    <DisplayName>IVendorNameplateType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=17602</Reference></References>
  </UAObjectType>
  <UAVariable NodeId="ns=1;i=15036" BrowseName="1:ProductCode" ParentNodeId="ns=1;i=15035" DataType="String">
    <DisplayName>ProductCode</DisplayName>
    <References>
      <Reference ReferenceType="HasProperty" IsForward="false">ns=1;i=15035</Reference>
      <Reference ReferenceType="HasModellingRule">i=80</Reference>
    </References>
  </UAVariable>
  <UAObjectType NodeId="ns=1;i=1002" BrowseName="1:DeviceType" IsAbstract="true">
    <DisplayName>DeviceType</DisplayName>
    <References>
      <Reference ReferenceType="HasSubtype" IsForward="false">i=58</Reference>
      <Reference ReferenceType="HasInterface">ns=1;i=15035</Reference>
      <Reference ReferenceType="i=46">ns=1;i=1003</Reference>
    </References>
  </UAObjectType>
  <UAVariable NodeId="ns=1;i=1003" BrowseName="1:SerialNumber" DataType="String">
    <DisplayName>SerialNumber</DisplayName>
    <References><Reference ReferenceType="HasModellingRule">i=78</Reference></References>
  </UAVariable>
  <UAVariable NodeId="ns=1;i=1004" BrowseName="1:Pressure" ParentNodeId="ns=1;i=1002" DataType="Double">
    <DisplayName>Pressure (DI)</DisplayName>
    <References><Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=1002</Reference></References>
  </UAVariable>
</UANodeSet>"#
        );
        let mut library = ReferenceLibrary::default();
        library.add(ReferenceNodeSet {
            path: "/models/Opc.Ua.Di.NodeSet2.xml".into(),
            name: "Opc.Ua.Di.NodeSet2.xml".into(),
            set: crate::xml::read_nodeset(&xml).unwrap(),
        });
        library
    }

    /// 編集中の NodeSet: BoilerType ← DeviceType（DI）、PumpType ← BoilerType。Pressure を上書きする
    fn set() -> NodeSet {
        let xml = format!(
            r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:boiler</Uri><Uri>{DI}</Uri></NamespaceUris>
  <UAObjectType NodeId="ns=1;i=3000" BrowseName="1:BoilerType">
    <DisplayName>BoilerType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">ns=2;i=1002</Reference></References>
  </UAObjectType>
  <UAVariable NodeId="ns=1;i=3001" BrowseName="1:Pressure" ParentNodeId="ns=1;i=3000" DataType="Double">
    <DisplayName>Pressure</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=3000</Reference>
      <Reference ReferenceType="HasModellingRule">i=78</Reference>
    </References>
  </UAVariable>
  <UAObjectType NodeId="ns=1;i=4000" BrowseName="1:PumpType">
    <DisplayName>PumpType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">ns=1;i=3000</Reference></References>
  </UAObjectType>
  <UAObject NodeId="ns=1;i=5000" BrowseName="1:Boiler1"><DisplayName>Boiler1</DisplayName></UAObject>
  <UAReferenceType NodeId="ns=1;i=6000" BrowseName="1:Feeds">
    <DisplayName>Feeds</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=32</Reference></References>
  </UAReferenceType>
</UANodeSet>"#
        );
        crate::xml::read_nodeset(&xml).unwrap()
    }

    fn id(raw: &str) -> NodeId {
        raw.parse().unwrap()
    }

    fn names(members: &[InheritedMember]) -> Vec<String> {
        members.iter().map(|m| m.browse_name.to_string()).collect()
    }

    #[test]
    fn lists_members_inherited_from_supertypes_and_interfaces() {
        let members = inherited_members(&set(), &library(), &id("ns=1;i=4000")).unwrap();
        // 近い型から順に。DI の Pressure は 2:Pressure なので BoilerType の 1:Pressure とは別の名前
        assert_eq!(
            names(&members),
            [
                "1:Pressure",
                "2:SerialNumber",
                "2:Pressure",
                "2:ProductCode"
            ]
        );
        assert_eq!(
            members[0],
            InheritedMember {
                browse_name: QualifiedName::new(1, "Pressure"),
                display_name: "Pressure".into(),
                node_class: NodeClass::Variable,
                reference_type: "HasComponent".into(),
                modelling_rule: Some(ModellingRule::Mandatory),
                declared_by: id("ns=1;i=3000"),
                declared_by_label: "BoilerType".into(),
                node_id: Some(id("ns=1;i=3001")),
            }
        );
        // 参照用 NodeSet の子ノードは NodeId を持たず、参照型は名前で表す
        assert_eq!(members[1].reference_type, "HasProperty");
        assert_eq!(members[1].declared_by, id("ns=2;i=1002"));
        assert_eq!(members[1].node_id, None);
        assert_eq!(members[3].declared_by_label, "IVendorNameplateType");
        assert_eq!(members[3].modelling_rule, Some(ModellingRule::Optional));
    }

    #[test]
    fn leaves_out_members_the_type_declares_itself() {
        let members = inherited_members(&set(), &library(), &id("ns=1;i=3000")).unwrap();
        assert_eq!(
            names(&members),
            ["2:SerialNumber", "2:Pressure", "2:ProductCode"]
        );
        // 参照用 NodeSet が無ければ、継承したものは分からない
        let members =
            inherited_members(&set(), &ReferenceLibrary::default(), &id("ns=1;i=3000")).unwrap();
        assert!(members.is_empty());
    }

    #[test]
    fn only_types_have_inherited_members() {
        let library = library();
        assert_eq!(
            inherited_members(&set(), &library, &id("ns=1;i=5000")),
            None
        );
        assert_eq!(
            inherited_members(&set(), &library, &id("ns=1;i=9999")),
            None
        );
    }

    fn summary(items: &[TypeTreeItem]) -> Vec<String> {
        fn walk(items: &[TypeTreeItem], depth: usize, out: &mut Vec<String>) {
            for item in items {
                let marks = format!(
                    "{}{}",
                    if item.local { "*" } else { "" },
                    if item.is_abstract { "~" } else { "" }
                );
                out.push(format!("{}{}{}", "  ".repeat(depth), item.label, marks));
                walk(&item.children, depth + 1, out);
            }
        }
        let mut out = Vec::new();
        walk(items, 0, &mut out);
        out
    }

    #[test]
    fn builds_the_hierarchy_of_the_types_with_their_supertypes() {
        let tree = type_hierarchy(&set(), &library(), false);
        assert_eq!(
            summary(&tree),
            [
                "BaseObjectType",
                "  DeviceType~",
                "    BoilerType*",
                "      PumpType*",
                "NonHierarchicalReferences",
                "  Feeds*",
            ]
        );
        assert_eq!(tree[0].node_class, None);
        assert_eq!(tree[0].node_id, id("i=58"));
        assert_eq!(tree[0].children[0].node_class, Some(NodeClass::ObjectType));
        assert_eq!(tree[0].children[0].node_id, id("ns=2;i=1002"));
    }

    #[test]
    fn the_hierarchy_can_include_the_types_of_reference_nodesets() {
        let tree = type_hierarchy(&set(), &library(), true);
        assert_eq!(
            summary(&tree),
            [
                "BaseInterfaceType",
                "  IVendorNameplateType~",
                "BaseObjectType",
                "  DeviceType~",
                "    BoilerType*",
                "      PumpType*",
                "NonHierarchicalReferences",
                "  Feeds*",
            ]
        );
    }

    #[test]
    fn details_of_a_type_list_its_own_and_inherited_members() {
        // 参照用 NodeSet の型
        let details = type_details(&set(), &library(), &id("ns=2;i=1002")).unwrap();
        assert_eq!(details.node_id, id("ns=2;i=1002"));
        assert_eq!(details.label, "DeviceType");
        assert_eq!(details.node_class, NodeClass::ObjectType);
        assert!(details.is_abstract && !details.local);
        assert_eq!(details.supertype, Some(id("i=58")));
        assert_eq!(
            names(&details.members),
            ["2:SerialNumber", "2:Pressure", "2:ProductCode"]
        );
        assert_eq!(details.members[0].declared_by, id("ns=2;i=1002"));
        assert_eq!(details.members[2].declared_by_label, "IVendorNameplateType");

        // 編集中の NodeSet の型は、自分の子も並べる
        let details = type_details(&set(), &library(), &id("ns=1;i=4000")).unwrap();
        assert!(details.local && !details.is_abstract);
        assert_eq!(details.supertype, Some(id("ns=1;i=3000")));
        assert_eq!(names(&details.members)[0], "1:Pressure");

        assert_eq!(type_details(&set(), &library(), &id("ns=1;i=5000")), None);
        assert_eq!(type_details(&set(), &library(), &id("i=58")), None);
        let json = serde_json::to_value(&details).unwrap();
        assert_eq!(json["nodeClass"], "ObjectType");
        assert_eq!(json["isAbstract"], false);
        assert_eq!(json["members"][0]["browseName"], "1:Pressure");
    }

    #[test]
    fn labels_unknown_supertypes_by_their_node_id() {
        let tree = type_hierarchy(&set(), &ReferenceLibrary::default(), false);
        assert_eq!(
            summary(&tree),
            [
                "NonHierarchicalReferences",
                "  Feeds*",
                "ns=2;i=1002",
                "  BoilerType*",
                "    PumpType*",
            ]
        );
    }

    #[test]
    fn serializes_the_hierarchy_for_the_frontend() {
        let tree = type_hierarchy(&set(), &ReferenceLibrary::default(), false);
        let json = serde_json::to_value(&tree[1]).unwrap();
        assert_eq!(json["nodeId"], "ns=2;i=1002");
        assert_eq!(json.get("nodeClass"), None);
        assert_eq!(json["children"][0]["nodeClass"], "ObjectType");
        assert_eq!(json["children"][0]["local"], true);
        assert_eq!(json["children"][0]["isAbstract"], false);
    }
}
