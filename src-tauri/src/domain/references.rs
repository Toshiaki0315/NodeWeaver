//! 参照用に読み込む NodeSet（RequiredModel の NodeSet など。編集・保存の対象にしない）

use std::collections::{HashMap, HashSet};

use serde::Serialize;

use super::{
    ModelTableEntry, NodeBase, NodeId, NodeSet, QualifiedName, UANode, OPC_UA_NAMESPACE_URI,
};

/// 参照用に読み込んだ NodeSet
#[derive(Debug, Clone)]
pub struct ReferenceNodeSet {
    /// 読み込んだファイルの名前
    pub name: String,
    /// 読み込んだファイルのパス（次の起動時に読み込み直すため）
    pub path: String,
    pub set: NodeSet,
}

/// 参照用に読み込んだ NodeSet の一覧（定義する名前空間ごとに 1 つ）
#[derive(Debug, Clone, Default)]
pub struct ReferenceLibrary {
    nodesets: Vec<ReferenceNodeSet>,
    /// `nodesets` と同じ並びで、NodeId から `set.nodes` での位置への索引
    indexes: Vec<HashMap<NodeId, usize>>,
}

/// 画面に出す、参照用 NodeSet 1 つ分の要約
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceSummary {
    pub name: String,
    /// この NodeSet が定義する名前空間（モデル）の URI
    pub namespace_uri: String,
    /// 含まれる型（ObjectType・VariableType・DataType・ReferenceType）の数
    pub type_count: usize,
    /// 編集中の NodeSet にこの名前空間があり、型を使えるか
    pub available: bool,
    /// アプリに同梱した NodeSet か（ファイルから読み込んだものではない）
    pub bundled: bool,
}

/// 編集中の NodeSet から見た参照用 NodeSet（要約と、使える型）
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceView {
    pub nodesets: Vec<ReferenceSummary>,
    /// 編集中の NodeSet の名前空間番号に直した型。参照・Value・定義は省く
    pub nodes: Vec<UANode>,
    /// 編集中の NodeSet の RequiredModel のうち、読み込んでいない（または古い）もの
    pub missing_models: Vec<MissingModel>,
}

/// 参照用に読み込まれていない（または求める版より古い）RequiredModel
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MissingModel {
    pub model_uri: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub publication_date: Option<String>,
    /// 読み込んだ NodeSet が求める版より古いときの、その PublicationDate（読み込んでいなければ None）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loaded_publication_date: Option<String>,
}

impl ReferenceNodeSet {
    /// アプリに同梱した NodeSet か（読み込んだファイルのパスが無い）
    pub fn is_bundled(&self) -> bool {
        self.path.is_empty()
    }
}

impl ReferenceLibrary {
    /// NodeSet を加える。同じ名前空間を定義する NodeSet が読み込み済みなら置き換える
    pub fn add(&mut self, nodeset: ReferenceNodeSet) {
        let uri = defining_namespace(&nodeset.set);
        let index = node_index(&nodeset.set);
        match self
            .nodesets
            .iter()
            .position(|loaded| defining_namespace(&loaded.set) == uri)
        {
            Some(position) => {
                self.nodesets[position] = nodeset;
                self.indexes[position] = index;
            }
            None => {
                self.nodesets.push(nodeset);
                self.indexes.push(index);
            }
        }
    }

    /// `namespace_uri` を定義する NodeSet を外す。読み込まれていなければ false
    pub fn remove(&mut self, namespace_uri: &str) -> bool {
        let Some(position) = self
            .nodesets
            .iter()
            .position(|loaded| defining_namespace(&loaded.set) == namespace_uri)
        else {
            return false;
        };
        self.nodesets.remove(position);
        self.indexes.remove(position);
        true
    }

    /// ファイルから読み込んだ NodeSet のパス（読み込んだ順。同梱のものは含めない）
    pub fn paths(&self) -> Vec<String> {
        self.nodesets
            .iter()
            .filter(|loaded| !loaded.is_bundled())
            .map(|loaded| loaded.path.clone())
            .collect()
    }

    /// `path` から読み込んだ NodeSet があるか
    pub fn contains_path(&self, path: &str) -> bool {
        self.nodesets.iter().any(|loaded| loaded.path == path)
    }

    /// 編集中の NodeSet `target` の RequiredModel のうち、読み込んでいないものと、
    /// 読み込んだ NodeSet の PublicationDate が求めるものより古いもの（モデルの出現順、重複なし）。
    /// 基本モデルはアプリが知っているので求めない。PublicationDate が分からなければ足りているとみなす
    fn missing_models(&self, target: &NodeSet) -> Vec<MissingModel> {
        let mut missing: Vec<MissingModel> = Vec::new();
        let required = target
            .models
            .iter()
            .flat_map(|model| &model.required_models);
        for required in required {
            if required.model_uri == OPC_UA_NAMESPACE_URI
                || missing.iter().any(|m| m.model_uri == required.model_uri)
            {
                continue;
            }
            let loaded = self.loaded_model(&required.model_uri);
            let loaded_publication_date = match loaded {
                None => None,
                Some(model) => match (&model.publication_date, &required.publication_date) {
                    (Some(loaded), Some(wanted)) if is_older(loaded, wanted) => {
                        Some(loaded.clone())
                    }
                    _ => continue,
                },
            };
            missing.push(MissingModel {
                model_uri: required.model_uri.clone(),
                version: required.version.clone(),
                publication_date: required.publication_date.clone(),
                loaded_publication_date,
            });
        }
        missing
    }

    /// 読み込んだ NodeSet（読み込んだ順）
    pub(super) fn nodesets(&self) -> &[ReferenceNodeSet] {
        &self.nodesets
    }

    /// `model_uri` を定義する、読み込んだ NodeSet のモデル
    fn loaded_model(&self, model_uri: &str) -> Option<&ModelTableEntry> {
        self.nodesets
            .iter()
            .filter(|loaded| defining_namespace(&loaded.set) == model_uri)
            .find_map(|loaded| loaded.set.models.iter().find(|m| m.model_uri == model_uri))
    }

    /// 編集中の NodeSet `target` から見た要約と、使える型。
    /// 型は `target` の名前空間番号に直す。`target` 自身や先に読み込んだ NodeSet にある NodeId は出さない
    pub fn view(&self, target: &NodeSet) -> ReferenceView {
        let mut seen: HashSet<NodeId> = target.nodes.iter().map(|n| n.node_id().clone()).collect();
        let mut view = ReferenceView::default();
        for loaded in &self.nodesets {
            let namespace_uri = defining_namespace(&loaded.set);
            let types: Vec<&UANode> = loaded.set.nodes.iter().filter(|n| is_type(n)).collect();
            view.nodesets.push(ReferenceSummary {
                name: loaded.name.clone(),
                available: namespace_uri == OPC_UA_NAMESPACE_URI
                    || target.namespace_uris.contains(&namespace_uri),
                namespace_uri,
                type_count: types.len(),
                bundled: loaded.is_bundled(),
            });
            let mapping = NamespaceMapping {
                from: &loaded.set,
                to: &target.namespace_uris,
            };
            for node in types {
                if let Some(slim) = mapping.slim_node(node) {
                    if seen.insert(slim.node_id().clone()) {
                        view.nodes.push(slim);
                    }
                }
            }
        }
        view.missing_models = self.missing_models(target);
        view
    }

    /// 読み込んだ NodeSet がノードを定義している名前空間の、編集中の NodeSet（名前空間 URI が `target`）での番号
    pub(super) fn defined_namespaces(&self, target: &[String]) -> HashSet<u16> {
        let mut result = HashSet::new();
        for loaded in &self.nodesets {
            let mapping = NamespaceMapping {
                from: &loaded.set,
                to: target,
            };
            let used: HashSet<u16> = loaded
                .set
                .nodes
                .iter()
                .map(|node| node.node_id().namespace_index)
                .collect();
            result.extend(used.into_iter().filter_map(|index| mapping.index(index)));
        }
        result
    }

    /// 編集中の NodeSet（名前空間 URI が `target`）の NodeId `node_id` に当たる、参照用 NodeSet のノード。
    /// 先に読み込んだ NodeSet から探し、見つかった NodeSet の番号と名前空間の対応も返す
    pub(super) fn find<'a>(
        &'a self,
        target: &'a [String],
        node_id: &NodeId,
    ) -> Option<(usize, NamespaceMapping<'a>, &'a UANode)> {
        self.nodesets
            .iter()
            .zip(&self.indexes)
            .enumerate()
            .find_map(|(index, (loaded, nodes))| {
                let mapping = NamespaceMapping {
                    from: &loaded.set,
                    to: target,
                };
                let source_id = NodeId {
                    namespace_index: mapping.source_index(node_id.namespace_index)?,
                    identifier: node_id.identifier.clone(),
                };
                let node = &loaded.set.nodes[*nodes.get(&source_id)?];
                Some((index, mapping, node))
            })
    }
}

/// xs:dateTime の `loaded` が `wanted` より前の日付か（日付の部分を比べる）
fn is_older(loaded: &str, wanted: &str) -> bool {
    let date = |text: &str| text.trim().chars().take(10).collect::<String>();
    date(loaded) < date(wanted)
}

/// NodeId から `set.nodes` での位置への索引（同じ NodeId が複数あれば最初のもの）
fn node_index(set: &NodeSet) -> HashMap<NodeId, usize> {
    let mut index = HashMap::with_capacity(set.nodes.len());
    for (position, node) in set.nodes.iter().enumerate() {
        index.entry(node.node_id().clone()).or_insert(position);
    }
    index
}

/// NodeSet が定義する名前空間の URI（最初のモデル、無ければ最初の名前空間、それも無ければ基本モデル）
pub(super) fn defining_namespace(set: &NodeSet) -> String {
    set.models
        .first()
        .map(|model| model.model_uri.clone())
        .or_else(|| set.namespace_uris.first().cloned())
        .unwrap_or_else(|| OPC_UA_NAMESPACE_URI.to_string())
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

/// 参照用 NodeSet の名前空間番号を、編集中の NodeSet の番号に直す
#[derive(Debug, Clone, Copy)]
pub(super) struct NamespaceMapping<'a> {
    /// 参照用 NodeSet
    pub(super) from: &'a NodeSet,
    /// 編集中の NodeSet の名前空間 URI（ns=1 から）
    pub(super) to: &'a [String],
}

impl<'a> NamespaceMapping<'a> {
    /// 参照用 NodeSet の名前空間番号の URI（NamespaceUris に無ければ "ns=番号"）
    pub(super) fn uri(&self, index: u16) -> String {
        match index {
            0 => OPC_UA_NAMESPACE_URI.to_string(),
            _ => self
                .from
                .namespace_uris
                .get(usize::from(index) - 1)
                .cloned()
                .unwrap_or_else(|| format!("ns={index}")),
        }
    }

    /// 編集中の NodeSet の名前空間番号を、参照用 NodeSet の番号に戻す。参照用 NodeSet に無い名前空間なら None
    fn source_index(&self, index: u16) -> Option<u16> {
        if index == 0 {
            return Some(0);
        }
        let uri = self.to.get(usize::from(index) - 1)?;
        let position = self
            .from
            .namespace_uris
            .iter()
            .position(|candidate| candidate == uri)?;
        u16::try_from(position + 1).ok()
    }

    /// 名前空間番号を直す。編集中の NodeSet に無い名前空間なら None
    pub(super) fn index(&self, index: u16) -> Option<u16> {
        if index == 0 {
            return Some(0);
        }
        let uri = self.from.namespace_uris.get(usize::from(index) - 1)?;
        if uri == OPC_UA_NAMESPACE_URI {
            return Some(0);
        }
        let position = self.to.iter().position(|candidate| candidate == uri)?;
        u16::try_from(position + 1).ok()
    }

    pub(super) fn node_id(&self, node_id: &NodeId) -> Option<NodeId> {
        Some(NodeId {
            namespace_index: self.index(node_id.namespace_index)?,
            identifier: node_id.identifier.clone(),
        })
    }

    /// 選択肢と表示名に使う分だけを残した型（NodeId・BrowseName・DisplayName と型の属性）
    fn slim_node(&self, node: &UANode) -> Option<UANode> {
        let base = node.base();
        let mut slim_base = NodeBase::new(
            self.node_id(&base.node_id)?,
            QualifiedName::new(
                self.index(base.browse_name.namespace_index)?,
                base.browse_name.name.clone(),
            ),
        );
        slim_base.display_name = base.display_name.clone();
        let mut slim = node.clone();
        *slim.base_mut() = slim_base;
        match &mut slim {
            UANode::VariableType(var_type) => {
                var_type.value = None;
                // DataType は Alias を解決して、編集中の NodeSet の NodeId で表す
                if let Some(id) = self
                    .from
                    .resolve_node_id(&var_type.data_type)
                    .ok()
                    .and_then(|id| self.node_id(&id))
                {
                    var_type.data_type = id.to_string();
                }
            }
            UANode::DataType(data_type) => data_type.definition = None,
            _ => {}
        }
        Some(slim)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::OPC_UA_NAMESPACE_URI;

    const DI: &str = "http://opcfoundation.org/UA/DI/";

    /// DI の一部（DI の名前空間が ns=1）
    const DI_XML: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>http://opcfoundation.org/UA/DI/</Uri></NamespaceUris>
  <Models><Model ModelUri="http://opcfoundation.org/UA/DI/" Version="1.04.0"/></Models>
  <Aliases><Alias Alias="String">i=12</Alias><Alias Alias="DeviceHealth">ns=1;i=6244</Alias></Aliases>
  <UAObjectType NodeId="ns=1;i=1001" BrowseName="1:TopologyElementType" IsAbstract="true">
    <DisplayName>TopologyElementType</DisplayName>
    <Description>Base of devices</Description>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=58</Reference></References>
  </UAObjectType>
  <UAObjectType NodeId="ns=1;i=1002" BrowseName="1:DeviceType">
    <DisplayName>DeviceType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">ns=1;i=1001</Reference></References>
  </UAObjectType>
  <UAVariableType NodeId="ns=1;i=2001" BrowseName="1:HealthType" DataType="DeviceHealth">
    <DisplayName>HealthType</DisplayName>
    <Value><Int32 xmlns="http://opcfoundation.org/UA/2008/02/Types.xsd">0</Int32></Value>
  </UAVariableType>
  <UADataType NodeId="ns=1;i=6244" BrowseName="1:DeviceHealthEnumeration">
    <DisplayName>DeviceHealthEnumeration</DisplayName>
    <Definition Name="1:DeviceHealthEnumeration"><Field Name="NORMAL" Value="0"/></Definition>
  </UADataType>
  <UAReferenceType NodeId="ns=1;i=6031" BrowseName="1:ConnectsTo"><DisplayName>ConnectsTo</DisplayName></UAReferenceType>
  <UAObject NodeId="ns=1;i=5001" BrowseName="1:DeviceSet"><DisplayName>DeviceSet</DisplayName></UAObject>
</UANodeSet>"#;

    /// 基本モデルの一部（ns=0 を定義する）
    const BASE_XML: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <Models><Model ModelUri="http://opcfoundation.org/UA/" Version="1.05.07"/></Models>
  <UAObjectType NodeId="i=58" BrowseName="BaseObjectType"><DisplayName>BaseObjectType</DisplayName></UAObjectType>
  <UAObjectType NodeId="i=61" BrowseName="FolderType"><DisplayName>FolderType</DisplayName></UAObjectType>
</UANodeSet>"#;

    fn reference(name: &str, xml: &str) -> ReferenceNodeSet {
        ReferenceNodeSet {
            name: name.into(),
            path: format!("/models/{name}"),
            set: crate::xml::read_nodeset(xml).unwrap(),
        }
    }

    #[test]
    fn bundled_nodesets_have_no_path_to_remember() {
        let mut library = ReferenceLibrary::default();
        library.add(ReferenceNodeSet {
            name: "Opc.Ua.NodeSet2.xml".into(),
            path: String::new(),
            set: crate::xml::read_nodeset(BASE_XML).unwrap(),
        });
        library.add(reference("Opc.Ua.Di.NodeSet2.xml", DI_XML));
        assert_eq!(library.paths(), ["/models/Opc.Ua.Di.NodeSet2.xml"]);
        let view = library.view(&target(&[]));
        let bundled: Vec<bool> = view.nodesets.iter().map(|n| n.bundled).collect();
        assert_eq!(bundled, [true, false]);
    }

    /// DI を ns=2 に持つ編集中の NodeSet
    fn target(namespace_uris: &[&str]) -> NodeSet {
        NodeSet {
            namespace_uris: namespace_uris.iter().map(|uri| uri.to_string()).collect(),
            ..NodeSet::default()
        }
    }

    fn ids(view: &ReferenceView) -> Vec<String> {
        view.nodes
            .iter()
            .map(|node| node.node_id().to_string())
            .collect()
    }

    fn required(uri: &str, publication_date: Option<&str>) -> ModelTableEntry {
        ModelTableEntry {
            publication_date: publication_date.map(str::to_string),
            ..ModelTableEntry::new(uri)
        }
    }

    fn missing(uri: &str, publication_date: Option<&str>, loaded: Option<&str>) -> MissingModel {
        MissingModel {
            model_uri: uri.into(),
            version: None,
            publication_date: publication_date.map(str::to_string),
            loaded_publication_date: loaded.map(str::to_string),
        }
    }

    #[test]
    fn lists_required_models_that_are_not_loaded_or_older() {
        let mut set = target(&["urn:boiler", DI, "urn:other"]);
        set.models = vec![ModelTableEntry {
            required_models: vec![
                // 基本モデルはアプリが知っているので求めない
                required(OPC_UA_NAMESPACE_URI, None),
                required(DI, Some("2022-01-01T00:00:00Z")),
                required("urn:other", None),
            ],
            ..ModelTableEntry::new("urn:boiler")
        }];
        // 2 つ目のモデルも同じ DI を求める（重ねて出さない）
        set.models.push(ModelTableEntry {
            required_models: vec![required(DI, Some("2022-01-01T00:00:00Z"))],
            ..ModelTableEntry::new("urn:boiler:extra")
        });
        let mut library = ReferenceLibrary::default();
        assert_eq!(
            library.view(&set).missing_models,
            vec![
                missing(DI, Some("2022-01-01T00:00:00Z"), None),
                missing("urn:other", None, None)
            ]
        );

        // PublicationDate が分からなければ足りているとみなす
        library.add(reference("Opc.Ua.Di.NodeSet2.xml", DI_XML));
        assert_eq!(
            library.view(&set).missing_models,
            vec![missing("urn:other", None, None)]
        );

        let older = DI_XML.replace(
            r#"Version="1.04.0"/>"#,
            r#"Version="1.04.0" PublicationDate="2021-03-09T00:00:00Z"/>"#,
        );
        library.add(reference("Opc.Ua.Di.NodeSet2.xml", &older));
        assert_eq!(
            library.view(&set).missing_models,
            vec![
                missing(
                    DI,
                    Some("2022-01-01T00:00:00Z"),
                    Some("2021-03-09T00:00:00Z")
                ),
                missing("urn:other", None, None)
            ]
        );

        let newer = older.replace("2021-03-09", "2022-01-01");
        library.add(reference("Opc.Ua.Di.NodeSet2.xml", &newer));
        assert_eq!(
            library.view(&set).missing_models,
            vec![missing("urn:other", None, None)]
        );
    }

    #[test]
    fn remembers_the_paths_of_loaded_nodesets() {
        let mut library = ReferenceLibrary::default();
        library.add(reference("Opc.Ua.Di.NodeSet2.xml", DI_XML));
        library.add(reference("Opc.Ua.NodeSet2.xml", BASE_XML));
        // 同じ名前空間を定義する NodeSet は、元の位置で置き換わる
        library.add(ReferenceNodeSet {
            path: "/other/Opc.Ua.Di.NodeSet2.xml".into(),
            ..reference("Opc.Ua.Di.NodeSet2.xml", DI_XML)
        });
        assert_eq!(
            library.paths(),
            vec![
                "/other/Opc.Ua.Di.NodeSet2.xml",
                "/models/Opc.Ua.NodeSet2.xml"
            ]
        );
        assert!(library.contains_path("/models/Opc.Ua.NodeSet2.xml"));
        assert!(!library.contains_path("/models/Opc.Ua.Di.NodeSet2.xml"));
    }

    #[test]
    fn lists_the_types_in_the_namespaces_of_the_target() {
        let mut library = ReferenceLibrary::default();
        library.add(reference("Opc.Ua.Di.NodeSet2.xml", DI_XML));
        let view = library.view(&target(&["urn:boiler", DI]));

        assert_eq!(
            view.nodesets,
            vec![ReferenceSummary {
                name: "Opc.Ua.Di.NodeSet2.xml".into(),
                namespace_uri: DI.into(),
                type_count: 5,
                available: true,
                bundled: false,
            }]
        );
        assert_eq!(
            ids(&view),
            [
                "ns=2;i=1001",
                "ns=2;i=1002",
                "ns=2;i=2001",
                "ns=2;i=6244",
                "ns=2;i=6031"
            ]
        );
        let base = view.nodes[0].base();
        assert_eq!(base.browse_name.to_string(), "2:TopologyElementType");
        assert_eq!(base.display_name.text, "TopologyElementType");
        // 選択肢と表示名に要らない内容は省く
        assert!(base.references.is_empty());
        assert_eq!(base.description, None);
        assert!(matches!(&view.nodes[0], UANode::ObjectType(t) if t.is_abstract));
        match &view.nodes[2] {
            UANode::VariableType(var_type) => {
                assert_eq!(var_type.data_type, "ns=2;i=6244");
                assert_eq!(var_type.value, None);
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(&view.nodes[3], UANode::DataType(d) if d.definition.is_none()));
    }

    #[test]
    fn types_of_unregistered_namespaces_are_not_available() {
        let mut library = ReferenceLibrary::default();
        library.add(reference("di.xml", DI_XML));
        let view = library.view(&target(&["urn:boiler"]));
        assert!(!view.nodesets[0].available);
        assert!(view.nodes.is_empty());
    }

    #[test]
    fn the_base_model_keeps_its_node_ids() {
        let mut library = ReferenceLibrary::default();
        library.add(reference("Opc.Ua.NodeSet2.xml", BASE_XML));
        let view = library.view(&target(&["urn:boiler"]));
        assert_eq!(view.nodesets[0].namespace_uri, OPC_UA_NAMESPACE_URI);
        assert!(view.nodesets[0].available);
        assert_eq!(ids(&view), ["i=58", "i=61"]);
    }

    #[test]
    fn nodes_of_the_target_and_earlier_nodesets_come_first() {
        let mut library = ReferenceLibrary::default();
        library.add(reference("base.xml", BASE_XML));
        library.add(reference("di.xml", DI_XML));
        // 同じ名前空間の NodeSet を読み込み直すと置き換える
        library.add(reference("di-new.xml", DI_XML));
        let mut target = target(&[DI]);
        target.nodes = crate::xml::read_nodeset(DI_XML).unwrap().nodes[..1].to_vec();

        let view = library.view(&target);
        let names: Vec<_> = view.nodesets.iter().map(|n| n.name.as_str()).collect();
        assert_eq!(names, ["base.xml", "di-new.xml"]);
        // 編集中の NodeSet にあるノード（ns=1;i=1001）は参照側から出さない
        assert_eq!(
            ids(&view),
            [
                "i=58",
                "i=61",
                "ns=1;i=1002",
                "ns=1;i=2001",
                "ns=1;i=6244",
                "ns=1;i=6031"
            ]
        );

        assert!(library.remove(DI));
        assert!(!library.remove(DI));
        assert_eq!(library.view(&target).nodesets.len(), 1);
    }

    #[test]
    fn finds_nodes_by_the_node_ids_of_the_target() {
        let mut library = ReferenceLibrary::default();
        library.add(reference("base.xml", BASE_XML));
        library.add(reference("di.xml", DI_XML));
        let uris = vec!["urn:boiler".to_string(), DI.to_string()];
        let id = |text: &str| text.parse::<NodeId>().unwrap();

        let (index, mapping, node) = library.find(&uris, &id("ns=2;i=1002")).unwrap();
        assert_eq!(index, 1);
        assert_eq!(node.base().browse_name.to_string(), "1:DeviceType");
        assert_eq!(mapping.index(1), Some(2));
        assert_eq!(mapping.uri(1), DI);
        assert_eq!(mapping.uri(0), OPC_UA_NAMESPACE_URI);
        assert_eq!(mapping.uri(5), "ns=5");
        // ns=0 は基本モデルから探す
        assert_eq!(library.find(&uris, &id("i=58")).unwrap().0, 0);
        // ns=1 は DI ではない
        assert!(library.find(&uris, &id("ns=1;i=1002")).is_none());
        assert!(library.find(&uris, &id("ns=9;i=1002")).is_none());
    }

    #[test]
    fn serializes_as_camel_case_json() {
        let mut library = ReferenceLibrary::default();
        library.add(reference("base.xml", BASE_XML));
        let json = serde_json::to_value(library.view(&target(&[]))).unwrap();
        assert_eq!(json["nodesets"][0]["namespaceUri"], OPC_UA_NAMESPACE_URI);
        assert_eq!(json["nodesets"][0]["typeCount"], 2);
        assert_eq!(json["nodes"][0]["nodeId"], "i=58");
        assert_eq!(NodeId::numeric(0, 58).to_string(), "i=58");
    }
}
