//! 別の NodeSet からノードを子孫ごと取り込む

use std::collections::{HashMap, HashSet};

use super::editor::{parent_node_id_mut, EditError, ParentLink};
use super::hierarchy::HierarchicalTypes;
use super::references::defining_namespace;
use super::standard_ids::{ns0, HAS_SUBTYPE, ORGANIZES};
use super::subtree::{topmost, Hierarchy, NodeIdAllocator};
use super::xml_prefixes::declare_prefixes;
use super::{Alias, NodeId, NodeSet, QualifiedName, Reference, ReferenceLibrary, UANode};
use crate::xml::value_ids::{map_value_ids, IdMapper};

const OBJECTS_FOLDER: u32 = 85;

/// `source` の `node_ids` のノードを子孫ごと `target` に取り込み、取り込んだ（最上位の）ノードの NodeId を返す。
///
/// - 取り込み元の名前空間のノードは取り込み先の名前空間に入れ、空いている数値の NodeId を割り当てる
/// - 取り込むノードの外を指す NodeId は、名前空間 URI で取り込み先の名前空間に読み替える（無ければ加える）
/// - 使っている Alias が取り込み先に無ければ加え、別のものを指していれば NodeId で書く
/// - 最上位のノードは元の親との関係を外して `parent` の下に置く。`parent` が無ければ、
///   インスタンスは Objects フォルダの下に置き、型は上位の型のサブタイプのままにする
/// - 取り込まないサブタイプへの参照は外す
/// - 子孫は `library`（参照用 NodeSet）の参照型も使ってたどる
/// - Value の XML の中の NodeId（`Identifier`）と QualifiedName の名前空間の番号も同じように読み替える
/// - RolePermissions のロールも同じように読み替える
/// - XML のまま持つ内容が使う接頭辞が取り込み先で宣言されていなければ、取り込んだノードで宣言する
pub(super) fn import_nodes(
    target: &mut NodeSet,
    source: &NodeSet,
    library: &ReferenceLibrary,
    node_ids: &[NodeId],
    parent: Option<ParentLink>,
) -> Result<Vec<NodeId>, EditError> {
    if node_ids.is_empty() {
        return Err(EditError::EmptySelection);
    }
    if let Some(missing) = node_ids.iter().find(|id| source.find_node(id).is_none()) {
        return Err(EditError::NodeNotFound(missing.clone()));
    }
    let parent_in_target = match &parent {
        Some(link) => {
            if link.reference_type.trim().is_empty() {
                return Err(EditError::EmptyReferenceType);
            }
            let in_target = target.find_node(&link.node_id).is_some();
            if !in_target && link.node_id.namespace_index != 0 {
                return Err(EditError::ParentNotFound(link.node_id.clone()));
            }
            in_target
        }
        None => false,
    };

    let roots = topmost(source, library, node_ids);
    let hierarchy = Hierarchy::new(source, library);
    let mut members: Vec<NodeId> = Vec::new();
    let mut seen = HashSet::new();
    for root in &roots {
        for id in hierarchy.subtree(root) {
            if seen.insert(id.clone()) {
                members.push(id);
            }
        }
    }

    let mut allocator = NodeIdAllocator::new(target);
    let mut importer = Importer::new(target, source, library);
    for id in &members {
        let namespace_index = importer.member_namespace(id.namespace_index);
        let new_id = allocator.next(namespace_index);
        importer.mapping.insert(id.clone(), new_id);
    }

    let mut imported = Vec::with_capacity(members.len());
    for id in &members {
        let original = source.find_node(id).expect("members are in the source");
        let is_root = roots.contains(id);
        let mut node = importer.copy(original, is_root);
        if is_root {
            attach(&mut node, parent.as_ref(), parent_in_target);
        }
        imported.push(node);
    }
    let new_roots = roots
        .iter()
        .map(|id| importer.mapping[id].clone())
        .collect();
    let aliases = std::mem::take(&mut importer.added_aliases);
    drop(importer);
    target.aliases.extend(aliases);
    target.nodes.extend(imported);
    Ok(new_roots)
}

/// 取り込んだ最上位のノードを親の下に置く
fn attach(node: &mut UANode, parent: Option<&ParentLink>, parent_in_target: bool) {
    let is_instance = matches!(
        node,
        UANode::Object(_) | UANode::Variable(_) | UANode::Method(_)
    );
    let (link, parent_node_id) = match parent {
        Some(link) => (
            Some(link.clone()),
            parent_in_target.then(|| link.node_id.clone()),
        ),
        None if is_instance => (
            Some(ParentLink {
                node_id: ns0(OBJECTS_FOLDER),
                reference_type: ORGANIZES.into(),
            }),
            None,
        ),
        None => (None, None),
    };
    if let Some(slot) = parent_node_id_mut(node) {
        *slot = parent_node_id;
    }
    if let Some(link) = link {
        node.base_mut().references.push(Reference {
            reference_type: link.reference_type,
            is_forward: false,
            target: link.node_id,
        });
    }
}

/// 取り込み元の NodeId・名前空間・Alias を取り込み先のものに読み替える
struct Importer<'a> {
    target: &'a mut NodeSet,
    source: &'a NodeSet,
    /// 取り込み元の参照型の判定
    types: HierarchicalTypes<'a>,
    /// 取り込み元の自分の名前空間 URI と、取り込み先の自分の名前空間の番号
    own: Option<(String, u16)>,
    /// 取り込むノードの NodeId → 取り込み先の NodeId
    mapping: HashMap<NodeId, NodeId>,
    added_aliases: Vec<Alias>,
}

impl<'a> Importer<'a> {
    fn new(target: &'a mut NodeSet, source: &'a NodeSet, library: &'a ReferenceLibrary) -> Self {
        let own = if target.namespace_uris.is_empty() {
            None
        } else {
            let uri = defining_namespace(target);
            let index = namespace_index_of(target, &uri);
            Some((defining_namespace(source), index))
        };
        Self {
            target,
            source,
            types: HierarchicalTypes::new(source, library),
            own,
            mapping: HashMap::new(),
            added_aliases: Vec::new(),
        }
    }

    /// 取り込み元の名前空間の番号 → 取り込み先の、同じ URI の名前空間の番号（無ければ加える）
    fn namespace(&mut self, index: u16) -> u16 {
        match self.uri(index) {
            Some(uri) => namespace_index_of(self.target, uri),
            None => index,
        }
    }

    /// 取り込むノードの名前空間の番号。取り込み元の自分の名前空間は、取り込み先の自分の名前空間にする
    fn member_namespace(&mut self, index: u16) -> u16 {
        match (self.uri(index), &self.own) {
            (Some(uri), Some((own_uri, own_index))) if uri == own_uri => *own_index,
            _ => self.namespace(index),
        }
    }

    fn uri(&self, index: u16) -> Option<&'a str> {
        let source: &'a NodeSet = self.source;
        source.namespace_uri(index)
    }

    fn node_id(&mut self, id: &NodeId) -> NodeId {
        match self.mapping.get(id) {
            Some(mapped) => mapped.clone(),
            None => NodeId {
                namespace_index: self.namespace(id.namespace_index),
                identifier: id.identifier.clone(),
            },
        }
    }

    /// Alias・NodeId・組み込みの名前で書かれた NodeId
    fn text(&mut self, text: &str) -> String {
        let key = text.trim();
        if let Some(alias) = self.source.aliases.iter().find(|a| a.alias == key) {
            let mapped = self.node_id(&alias.node_id);
            let existing = self
                .target
                .aliases
                .iter()
                .chain(&self.added_aliases)
                .find(|a| a.alias == key);
            return match existing {
                Some(existing) if existing.node_id == mapped => text.to_string(),
                Some(_) => mapped.to_string(),
                None => {
                    self.added_aliases.push(Alias {
                        alias: key.to_string(),
                        node_id: mapped,
                    });
                    text.to_string()
                }
            };
        }
        match NodeId::parse(key) {
            Ok(id) => self.node_id(&id).to_string(),
            Err(_) => text.to_string(),
        }
    }

    fn qualified_name(&mut self, name: &QualifiedName) -> QualifiedName {
        QualifiedName::new(
            self.member_namespace(name.namespace_index),
            name.name.clone(),
        )
    }

    fn copy(&mut self, original: &UANode, is_root: bool) -> UANode {
        let mut node = original.clone();
        let kept: Vec<Reference> = original
            .base()
            .references
            .iter()
            .filter(|r| self.keeps(r, is_root))
            .cloned()
            .collect();
        let references = kept
            .iter()
            .map(|r| Reference {
                reference_type: self.text(&r.reference_type),
                is_forward: r.is_forward,
                target: self.node_id(&r.target),
            })
            .collect();
        let new_id = self.mapping[original.node_id()].clone();
        let browse_name = self.qualified_name(&original.base().browse_name);
        let base = node.base_mut();
        base.node_id = new_id;
        base.browse_name = browse_name;
        base.references = references;
        for role in &mut base.role_permissions {
            role.role_id = self.text(&role.role_id);
        }

        if let Some(slot) = parent_node_id_mut(&mut node) {
            *slot = slot
                .take()
                .and_then(|parent| self.mapping.get(&parent).cloned());
        }
        match &mut node {
            UANode::Variable(v) => {
                v.data_type = self.text(&v.data_type);
                v.value = v.value.take().map(|raw| map_value_ids(&raw, self));
            }
            UANode::VariableType(v) => {
                v.data_type = self.text(&v.data_type);
                v.value = v.value.take().map(|raw| map_value_ids(&raw, self));
            }
            UANode::Method(m) => {
                m.method_declaration_id =
                    m.method_declaration_id.take().map(|id| self.node_id(&id));
            }
            UANode::DataType(d) => {
                if let Some(definition) = &mut d.definition {
                    if let Ok(name) = QualifiedName::parse(&definition.name) {
                        definition.name = self.qualified_name(&name).to_string();
                    }
                    for field in &mut definition.fields {
                        field.data_type = self.text(&field.data_type);
                    }
                }
            }
            _ => {}
        }
        declare_prefixes(&mut node, original, self.source, self.target);
        node
    }

    /// 取り込むノードに残す参照か。取り込まないサブタイプへの参照と、最上位のノードの元の親との関係は外す
    fn keeps(&self, reference: &Reference, is_root: bool) -> bool {
        if self.mapping.contains_key(&reference.target) {
            return true;
        }
        if reference.is_forward {
            !super::reference_type::same_reference_type(
                self.source,
                &reference.reference_type,
                HAS_SUBTYPE,
            )
        } else {
            !(is_root && self.types.is_child(&reference.reference_type))
        }
    }
}

impl IdMapper for Importer<'_> {
    fn node_id(&mut self, id: &NodeId) -> NodeId {
        Importer::node_id(self, id)
    }

    fn namespace(&mut self, index: u16) -> u16 {
        Importer::namespace(self, index)
    }
}

/// `uri` の名前空間の番号（無ければ加える）
fn namespace_index_of(set: &mut NodeSet, uri: &str) -> u16 {
    let position = match set.namespace_uris.iter().position(|u| u == uri) {
        Some(position) => position,
        None => {
            set.namespace_uris.push(uri.to_string());
            set.namespace_uris.len() - 1
        }
    };
    u16::try_from(position + 1).unwrap_or(u16::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 取り込み元: Objects ─ Plant ─ Boiler ─ Temperature, Level と Pump、BoilerType ─ Rate（宣言）とサブタイプ。
    /// DI の名前空間（ns=2）の型と、Alias で指す DataType も使う
    const SOURCE: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:source</Uri><Uri>http://opcfoundation.org/UA/DI/</Uri></NamespaceUris>
  <Models><Model ModelUri="urn:source"/></Models>
  <Aliases><Alias Alias="Health">ns=1;i=20</Alias><Alias Alias="HasComponent">i=47</Alias></Aliases>
  <UAObject NodeId="ns=1;i=1" BrowseName="1:Plant">
    <DisplayName>Plant</DisplayName>
    <References>
      <Reference ReferenceType="Organizes" IsForward="false">i=85</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=2</Reference>
    </References>
  </UAObject>
  <UAObject NodeId="ns=1;i=2" BrowseName="1:Boiler" ParentNodeId="ns=1;i=1">
    <DisplayName>Boiler</DisplayName>
    <References>
      <Reference ReferenceType="HasTypeDefinition">ns=2;i=1002</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=3</Reference>
    </References>
  </UAObject>
  <UAVariable NodeId="ns=1;i=3" BrowseName="1:Temperature" ParentNodeId="ns=1;i=2" DataType="Double">
    <DisplayName>Temperature</DisplayName>
    <References><Reference ReferenceType="HasTypeDefinition">i=63</Reference></References>
  </UAVariable>
  <UAVariable NodeId="ns=1;i=4" BrowseName="1:Level" ParentNodeId="ns=1;i=2" DataType="Health">
    <DisplayName>Level</DisplayName>
    <References><Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=2</Reference></References>
  </UAVariable>
  <UAObject NodeId="ns=1;i=5" BrowseName="1:Pump" ParentNodeId="ns=1;i=1">
    <DisplayName>Pump</DisplayName>
    <References><Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=1</Reference></References>
  </UAObject>
  <UAObjectType NodeId="ns=1;i=10" BrowseName="1:BoilerType">
    <DisplayName>BoilerType</DisplayName>
    <References>
      <Reference ReferenceType="HasSubtype" IsForward="false">i=58</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=11</Reference>
      <Reference ReferenceType="HasSubtype">ns=1;i=12</Reference>
    </References>
  </UAObjectType>
  <UAVariable NodeId="ns=1;i=11" BrowseName="1:Rate" ParentNodeId="ns=1;i=10" DataType="ns=1;i=20">
    <DisplayName>Rate</DisplayName>
    <References><Reference ReferenceType="HasModellingRule">i=78</Reference></References>
  </UAVariable>
  <UAObjectType NodeId="ns=1;i=12" BrowseName="1:SteamBoilerType"><DisplayName>SteamBoilerType</DisplayName></UAObjectType>
  <UADataType NodeId="ns=1;i=20" BrowseName="1:HealthEnumeration"><DisplayName>HealthEnumeration</DisplayName></UADataType>
</UANodeSet>"#;

    /// 取り込み先: Objects ─ Area
    const TARGET: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:target</Uri></NamespaceUris>
  <Models><Model ModelUri="urn:target"/></Models>
  <UAObject NodeId="ns=1;i=7" BrowseName="1:Area">
    <DisplayName>Area</DisplayName>
    <References><Reference ReferenceType="Organizes" IsForward="false">i=85</Reference></References>
  </UAObject>
</UANodeSet>"#;

    fn read(xml: &str) -> NodeSet {
        crate::xml::read_nodeset(xml).unwrap()
    }

    fn id(text: &str) -> NodeId {
        NodeId::parse(text).unwrap()
    }

    fn ids(texts: &[&str]) -> Vec<NodeId> {
        texts.iter().map(|text| id(text)).collect()
    }

    fn node<'a>(set: &'a NodeSet, text: &str) -> &'a UANode {
        set.find_node(&id(text)).unwrap()
    }

    fn refs(set: &NodeSet, text: &str) -> Vec<String> {
        node(set, text)
            .base()
            .references
            .iter()
            .map(|r| format!("{} {} {}", r.reference_type, r.is_forward, r.target))
            .collect()
    }

    fn under(parent: &str, reference_type: &str) -> Option<ParentLink> {
        Some(ParentLink {
            node_id: id(parent),
            reference_type: reference_type.into(),
        })
    }

    #[test]
    fn imports_nodes_with_their_children_under_a_parent() {
        let source = read(SOURCE);
        let mut target = read(TARGET);
        // Temperature は Boiler と一緒に取り込まれる
        let imported = import_nodes(
            &mut target,
            &source,
            &ReferenceLibrary::default(),
            &ids(&["ns=1;i=3", "ns=1;i=2"]),
            under("ns=1;i=7", "Organizes"),
        )
        .unwrap();

        assert_eq!(imported, ids(&["ns=1;i=8"]));
        // 取り込み元の名前空間のノードは取り込み先の名前空間に入り、新しい NodeId になる。
        // 指す先の名前空間は、取り込み先に無ければ加える
        assert_eq!(
            target.namespace_uris,
            [
                "urn:target",
                "http://opcfoundation.org/UA/DI/",
                "urn:source"
            ]
        );
        let names: Vec<String> = target.nodes[1..]
            .iter()
            .map(|n| format!("{} {}", n.node_id(), n.base().browse_name))
            .collect();
        assert_eq!(
            names,
            [
                "ns=1;i=8 1:Boiler",
                "ns=1;i=9 1:Temperature",
                "ns=1;i=10 1:Level"
            ]
        );
        // 元の親（Plant）との関係は外し、新しい親を指す
        assert_eq!(
            refs(&target, "ns=1;i=8"),
            [
                "HasTypeDefinition true ns=2;i=1002",
                "HasComponent true ns=1;i=9",
                "Organizes false ns=1;i=7",
            ]
        );
        assert!(matches!(
            node(&target, "ns=1;i=8"),
            UANode::Object(o) if o.parent_node_id == Some(id("ns=1;i=7"))
        ));
        assert!(matches!(
            node(&target, "ns=1;i=10"),
            UANode::Variable(v) if v.parent_node_id == Some(id("ns=1;i=8")) && v.data_type == "Health"
        ));
        assert_eq!(refs(&target, "ns=1;i=10"), ["HasComponent false ns=1;i=8"]);
        // Alias は取り込み先に無ければ、名前空間を直して加える
        assert_eq!(
            target.aliases,
            [
                Alias {
                    alias: "HasComponent".into(),
                    node_id: id("i=47"),
                },
                Alias {
                    alias: "Health".into(),
                    node_id: id("ns=3;i=20"),
                },
            ]
        );
    }

    #[test]
    fn maps_node_ids_inside_values() {
        let source = read(
            r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:source</Uri><Uri>http://opcfoundation.org/UA/DI/</Uri></NamespaceUris>
  <UAObject NodeId="ns=1;i=1" BrowseName="1:Plant">
    <DisplayName>Plant</DisplayName>
    <References><Reference ReferenceType="HasComponent">ns=1;i=2</Reference></References>
  </UAObject>
  <UAVariable NodeId="ns=1;i=2" BrowseName="1:Target" ParentNodeId="ns=1;i=1" DataType="NodeId">
    <DisplayName>Target</DisplayName>
    <Value><NodeId xmlns="http://opcfoundation.org/UA/2008/02/Types.xsd"><Identifier>ns=1;i=1</Identifier></NodeId></Value>
  </UAVariable>
  <UAVariableType NodeId="ns=1;i=3" BrowseName="1:DeviceRefType" DataType="QualifiedName">
    <DisplayName>DeviceRefType</DisplayName>
    <Value><QualifiedName xmlns="http://opcfoundation.org/UA/2008/02/Types.xsd"><NamespaceIndex>2</NamespaceIndex><Name>Device</Name></QualifiedName></Value>
  </UAVariableType>
</UANodeSet>"#,
        );
        let mut target = read(TARGET);
        import_nodes(
            &mut target,
            &source,
            &ReferenceLibrary::default(),
            &ids(&["ns=1;i=1", "ns=1;i=3"]),
            None,
        )
        .unwrap();
        let value = |text: &str| match node(&target, text) {
            UANode::Variable(v) => v.value.clone().unwrap(),
            UANode::VariableType(v) => v.value.clone().unwrap(),
            _ => panic!("not a variable"),
        };
        // 取り込んだノードは新しい NodeId に、ほかの名前空間は取り込み先の番号に読み替える
        assert!(value("ns=1;i=9").contains("<Identifier>ns=1;i=8</Identifier>"));
        assert!(value("ns=1;i=10").contains("<NamespaceIndex>2</NamespaceIndex>"));
        assert_eq!(
            target.namespace_uris,
            ["urn:target", "http://opcfoundation.org/UA/DI/"]
        );
    }

    #[test]
    fn imports_instances_under_objects_and_types_under_their_supertype() {
        let source = read(SOURCE);
        let mut target = read(TARGET);
        let imported = import_nodes(
            &mut target,
            &source,
            &ReferenceLibrary::default(),
            &ids(&["ns=1;i=5", "ns=1;i=10"]),
            None,
        )
        .unwrap();
        assert_eq!(imported, ids(&["ns=1;i=8", "ns=1;i=9"]));
        // インスタンスは Objects フォルダの下に置く
        assert_eq!(refs(&target, "ns=1;i=8"), ["Organizes false i=85"]);
        assert!(matches!(
            node(&target, "ns=1;i=8"),
            UANode::Object(o) if o.parent_node_id.is_none()
        ));
        // 型は上位の型のサブタイプのまま。取り込まないサブタイプへの参照は外す
        assert_eq!(
            refs(&target, "ns=1;i=9"),
            ["HasSubtype false i=58", "HasComponent true ns=1;i=10"]
        );
        // 宣言の DataType（NodeId 表記）は取り込み元の名前空間を指すように直す
        assert!(matches!(
            node(&target, "ns=1;i=10"),
            UANode::Variable(v) if v.data_type == "ns=2;i=20"
        ));
        assert_eq!(target.namespace_uris, ["urn:target", "urn:source"]);
    }

    #[test]
    fn writes_the_node_id_when_the_alias_means_something_else_here() {
        let source = read(SOURCE);
        let mut target = read(TARGET);
        target.aliases.push(Alias {
            alias: "Health".into(),
            node_id: id("i=6"),
        });
        // 取り込むノードを指す Alias は、取り込んだノードを指す
        import_nodes(
            &mut target,
            &source,
            &ReferenceLibrary::default(),
            &ids(&["ns=1;i=4", "ns=1;i=20"]),
            under("ns=1;i=7", "HasComponent"),
        )
        .unwrap();
        assert!(matches!(
            node(&target, "ns=1;i=8"),
            UANode::Variable(v) if v.data_type == "ns=1;i=9"
        ));
        assert_eq!(target.aliases.len(), 1);
    }

    #[test]
    fn rewrites_definitions_methods_and_variable_types() {
        let source = read(
            r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:source</Uri></NamespaceUris>
  <Aliases><Alias Alias="Int32">i=6</Alias><Alias Alias="Mode">ns=1;i=1</Alias></Aliases>
  <UADataType NodeId="ns=1;i=1" BrowseName="1:Mode">
    <DisplayName>Mode</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=29</Reference></References>
    <Definition Name="1:Mode"><Field Name="Auto" Value="0"/><Field Name="Next" DataType="Mode"/></Definition>
  </UADataType>
  <UAVariableType NodeId="ns=1;i=2" BrowseName="1:ModeType" DataType="Int32">
    <DisplayName>ModeType</DisplayName>
  </UAVariableType>
  <UAMethod NodeId="ns=1;i=3" BrowseName="1:Start" MethodDeclarationId="ns=1;i=4">
    <DisplayName>Start</DisplayName>
  </UAMethod>
  <UAObject NodeId="ns=5;i=6" BrowseName="5:Stray"><DisplayName>Stray</DisplayName></UAObject>
</UANodeSet>"#,
        );
        // 名前空間も Alias も持たない取り込み先では、取り込み元の名前空間 URI を加える
        let mut target = read(
            r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <Aliases><Alias Alias="Int32">i=6</Alias></Aliases>
</UANodeSet>"#,
        );
        let imported = import_nodes(
            &mut target,
            &source,
            &ReferenceLibrary::default(),
            &ids(&["ns=1;i=1", "ns=1;i=2", "ns=1;i=3", "ns=5;i=6"]),
            None,
        )
        .unwrap();
        assert_eq!(
            imported,
            ids(&["ns=1;i=1", "ns=1;i=2", "ns=1;i=3", "ns=5;i=1"])
        );
        assert_eq!(target.namespace_uris, ["urn:source"]);
        let UANode::DataType(mode) = node(&target, "ns=1;i=1") else {
            panic!("Mode is a DataType");
        };
        let definition = mode.definition.as_ref().unwrap();
        assert_eq!(definition.name, "1:Mode");
        assert_eq!(definition.fields[1].data_type, "Mode");
        assert!(matches!(
            node(&target, "ns=1;i=2"),
            UANode::VariableType(v) if v.data_type == "Int32"
        ));
        assert!(matches!(
            node(&target, "ns=1;i=3"),
            UANode::Method(m) if m.method_declaration_id == Some(id("ns=1;i=4"))
        ));
        // 名前空間表に無い番号はそのまま
        assert_eq!(
            node(&target, "ns=5;i=1").base().browse_name.namespace_index,
            5
        );
        assert_eq!(
            target
                .aliases
                .iter()
                .map(|a| a.alias.as_str())
                .collect::<Vec<_>>(),
            ["Int32", "Mode"]
        );
    }

    #[test]
    fn refuses_imports_that_cannot_be_made() {
        let source = read(SOURCE);
        let mut target = read(TARGET);
        let before = target.clone();
        assert_eq!(
            import_nodes(
                &mut target,
                &source,
                &ReferenceLibrary::default(),
                &[],
                None
            ),
            Err(EditError::EmptySelection)
        );
        assert_eq!(
            import_nodes(
                &mut target,
                &source,
                &ReferenceLibrary::default(),
                &ids(&["ns=1;i=99"]),
                None
            ),
            Err(EditError::NodeNotFound(id("ns=1;i=99")))
        );
        assert_eq!(
            import_nodes(
                &mut target,
                &source,
                &ReferenceLibrary::default(),
                &ids(&["ns=1;i=5"]),
                under("ns=1;i=99", "Organizes")
            ),
            Err(EditError::ParentNotFound(id("ns=1;i=99")))
        );
        assert_eq!(
            import_nodes(
                &mut target,
                &source,
                &ReferenceLibrary::default(),
                &ids(&["ns=1;i=5"]),
                under("i=85", " ")
            ),
            Err(EditError::EmptyReferenceType)
        );
        assert_eq!(target, before);
    }

    #[test]
    fn imports_a_node_that_organizes_a_node_outside_the_source() {
        let source = read(
            r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:source</Uri></NamespaceUris>
  <UAObject NodeId="ns=1;i=1" BrowseName="1:Plant">
    <DisplayName>Plant</DisplayName>
    <References><Reference ReferenceType="Organizes">i=2253</Reference></References>
  </UAObject>
</UANodeSet>"#,
        );
        let mut target = read(TARGET);
        let before = target.nodes.len();
        let imported = import_nodes(
            &mut target,
            &source,
            &ReferenceLibrary::default(),
            &ids(&["ns=1;i=1"]),
            None,
        )
        .unwrap();
        assert_eq!(target.nodes.len(), before + 1);
        assert!(
            refs(&target, &imported[0].to_string()).contains(&"Organizes true i=2253".to_string())
        );
    }

    #[test]
    fn rewrites_the_roles_of_role_permissions() {
        let source = read(
            r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:source</Uri><Uri>urn:roles</Uri></NamespaceUris>
  <Aliases><Alias Alias="Operator">ns=2;i=8</Alias></Aliases>
  <UAObject NodeId="ns=1;i=1" BrowseName="1:Plant">
    <DisplayName>Plant</DisplayName>
    <RolePermissions>
      <RolePermission Permissions="1">ns=2;i=9</RolePermission>
      <RolePermission Permissions="3">Operator</RolePermission>
      <RolePermission Permissions="5">i=15644</RolePermission>
      <RolePermission Permissions="7">ns=1;i=1</RolePermission>
    </RolePermissions>
  </UAObject>
</UANodeSet>"#,
        );
        let mut target = read(TARGET);
        target.namespace_uris.push("urn:other".into());
        let imported = import_nodes(
            &mut target,
            &source,
            &ReferenceLibrary::default(),
            &ids(&["ns=1;i=1"]),
            None,
        )
        .unwrap();
        assert_eq!(
            target.namespace_uris,
            ["urn:target", "urn:other", "urn:roles"]
        );
        let roles: Vec<(&str, u32)> = target
            .find_node(&imported[0])
            .unwrap()
            .base()
            .role_permissions
            .iter()
            .map(|role| (role.role_id.as_str(), role.permissions))
            .collect();
        assert_eq!(
            roles,
            [
                ("ns=3;i=9", 1),
                ("Operator", 3),
                ("i=15644", 5),
                ("ns=1;i=8", 7)
            ]
        );
        assert_eq!(target.aliases.last().unwrap().node_id, id("ns=3;i=8"));
    }

    const TYPES_XSD: &str = "http://opcfoundation.org/UA/2008/02/Types.xsd";

    fn with_prefixes(root_attributes: &str) -> NodeSet {
        read(&format!(
            r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd" {root_attributes}>
  <NamespaceUris><Uri>urn:source</Uri></NamespaceUris>
  <UAVariable NodeId="ns=1;i=1" BrowseName="1:V" v:note="x" xmlns:own="urn:own">
    <DisplayName>V</DisplayName>
    <Extensions><Extension><own:E/><e:E/></Extension></Extensions>
    <Value><uax:String>hi</uax:String></Value>
  </UAVariable>
  <UADataType NodeId="ns=1;i=2" BrowseName="1:D">
    <DisplayName>D</DisplayName>
    <Definition Name="1:D" d:a="1"><Field Name="F" f:a="1"/></Definition>
  </UADataType>
</UANodeSet>"#
        ))
    }

    fn declarations<'a>(set: &'a NodeSet, node_id: &NodeId) -> Vec<(&'a str, &'a str)> {
        set.find_node(node_id)
            .unwrap()
            .base()
            .extras
            .attributes
            .iter()
            .filter(|(name, _)| name.starts_with("xmlns:"))
            .map(|(name, uri)| (name.as_str(), uri.as_str()))
            .collect()
    }

    #[test]
    fn declares_the_xml_prefixes_that_imported_nodes_use() {
        let source = with_prefixes(&format!(
            r#"xmlns:uax="{TYPES_XSD}" xmlns:v="urn:v" xmlns:e="urn:e" xmlns:d="urn:d" xmlns:f="urn:f" xmlns:unused="urn:u""#
        ));
        // 取り込み先に同じ宣言があれば加えず、別の URI の宣言なら加える
        let mut target = read(&TARGET.replacen(
            "<UANodeSet ",
            r#"<UANodeSet xmlns:e="urn:e" xmlns:v="urn:different" "#,
            1,
        ));
        let imported = import_nodes(
            &mut target,
            &source,
            &ReferenceLibrary::default(),
            &ids(&["ns=1;i=1", "ns=1;i=2"]),
            None,
        )
        .unwrap();
        assert_eq!(
            declarations(&target, &imported[0]),
            [
                ("xmlns:own", "urn:own"),
                ("xmlns:uax", TYPES_XSD),
                ("xmlns:v", "urn:v")
            ]
        );
        assert_eq!(
            declarations(&target, &imported[1]),
            [("xmlns:d", "urn:d"), ("xmlns:f", "urn:f")]
        );
        let written = crate::xml::write_nodeset(&target);
        assert_eq!(read(&written), target);
    }

    #[test]
    fn leaves_xml_prefixes_that_the_source_does_not_declare() {
        let source = with_prefixes("");
        let mut target = read(TARGET);
        let imported = import_nodes(
            &mut target,
            &source,
            &ReferenceLibrary::default(),
            &ids(&["ns=1;i=1"]),
            None,
        )
        .unwrap();
        assert_eq!(
            declarations(&target, &imported[0]),
            [("xmlns:own", "urn:own")]
        );
    }
}
