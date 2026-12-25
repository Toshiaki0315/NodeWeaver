//! ノードのコピーと貼り付け（同じ NodeSet にも、別の NodeSet にも貼り付けられる）

use super::editor::{EditError, ParentLink};
use super::import::import_nodes;
use super::subtree::{child_reference_type, parent_reference_type, topmost};
use super::{NodeId, NodeSet, ReferenceLibrary, UANode};

/// コピーしたノード。コピーした時点の NodeSet の写しを持つので、
/// コピーの後で元の NodeSet を変えたり閉じたりしても貼り付けられる
#[derive(Debug, Clone, PartialEq)]
pub struct CopiedNodes {
    source: NodeSet,
    /// コピーした最上位のノード（選んだ子孫は祖先と一緒にコピーする）
    roots: Vec<NodeId>,
}

impl CopiedNodes {
    /// `library`（参照用 NodeSet）の参照型も使って、選んだノードの祖先と子孫を見分ける
    pub fn new(
        set: &NodeSet,
        library: &ReferenceLibrary,
        node_ids: &[NodeId],
    ) -> Result<Self, EditError> {
        if node_ids.is_empty() {
            return Err(EditError::EmptySelection);
        }
        if let Some(missing) = node_ids.iter().find(|id| set.find_node(id).is_none()) {
            return Err(EditError::NodeNotFound(missing.clone()));
        }
        Ok(Self {
            source: set.clone(),
            roots: topmost(set, library, node_ids),
        })
    }

    /// コピーした最上位のノードの数
    pub fn count(&self) -> usize {
        self.roots.len()
    }
}

/// コピーしたノードを子孫ごと `target` に貼り付け、貼り付けた最上位のノードの NodeId を返す。
///
/// - インスタンス（Object・Variable・Method）は `parent` の下に置く。参照型はコピー元の親との
///   つながりを引き継ぎ、分からなければ親と子から選ぶ。`parent` が無ければ Objects フォルダの下に置く
/// - 型は `parent` によらず上位の型のサブタイプのままにする
/// - インスタンスを置けるのは Object・ObjectType・Variable・VariableType の下だけ
pub(super) fn paste_nodes(
    target: &mut NodeSet,
    copied: &CopiedNodes,
    library: &ReferenceLibrary,
    parent: Option<&NodeId>,
) -> Result<Vec<NodeId>, EditError> {
    if let Some(parent) = parent {
        if let Some(node) = target.find_node(parent) {
            if !matches!(
                node,
                UANode::Object(_)
                    | UANode::ObjectType(_)
                    | UANode::Variable(_)
                    | UANode::VariableType(_)
            ) {
                return Err(EditError::CannotPasteInto(parent.clone()));
            }
        }
    }

    // 同じ親の下に置くノードはまとめて取り込み、互いを指す参照も貼り付けたノードに読み替える
    let mut groups: Vec<(Option<ParentLink>, Vec<NodeId>)> = Vec::new();
    for root in &copied.roots {
        let node = copied
            .source
            .find_node(root)
            .expect("copied roots are in the copied NodeSet");
        let is_instance = matches!(
            node,
            UANode::Object(_) | UANode::Variable(_) | UANode::Method(_)
        );
        let link = parent.filter(|_| is_instance).map(|parent| ParentLink {
            node_id: parent.clone(),
            reference_type: parent_reference_type(&copied.source, library, root)
                .unwrap_or_else(|| child_reference_type(target, parent, node)),
        });
        match groups
            .iter_mut()
            .find(|(group_link, _)| *group_link == link)
        {
            Some((_, members)) => members.push(root.clone()),
            None => groups.push((link, vec![root.clone()])),
        }
    }

    let mut pasted = Vec::with_capacity(copied.roots.len());
    for (link, members) in groups {
        pasted.extend(import_nodes(
            target,
            &copied.source,
            library,
            &members,
            link,
        )?);
    }
    Ok(pasted)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Objects ─ Plant ─┬ Pump ─ Speed
    ///                  └ Valve
    /// と、どこにもつながっていない Spare と、BaseObjectType のサブタイプ PumpType
    const SOURCE: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:source</Uri></NamespaceUris>
  <UAObject NodeId="ns=1;i=1" BrowseName="1:Plant">
    <DisplayName>Plant</DisplayName>
    <References>
      <Reference ReferenceType="Organizes" IsForward="false">i=85</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=2</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=4</Reference>
    </References>
  </UAObject>
  <UAObject NodeId="ns=1;i=2" BrowseName="1:Pump" ParentNodeId="ns=1;i=1">
    <DisplayName>Pump</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent">ns=1;i=3</Reference>
      <Reference ReferenceType="HasEffect">ns=1;i=4</Reference>
      <Reference ReferenceType="HasTypeDefinition">i=58</Reference>
    </References>
  </UAObject>
  <UAVariable NodeId="ns=1;i=3" BrowseName="1:Speed" ParentNodeId="ns=1;i=2" DataType="Double">
    <DisplayName>Speed</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=2</Reference>
      <Reference ReferenceType="HasTypeDefinition">i=63</Reference>
    </References>
  </UAVariable>
  <UAObject NodeId="ns=1;i=4" BrowseName="1:Valve" ParentNodeId="ns=1;i=1">
    <DisplayName>Valve</DisplayName>
  </UAObject>
  <UAObject NodeId="ns=1;i=5" BrowseName="1:Spare">
    <DisplayName>Spare</DisplayName>
  </UAObject>
  <UAObjectType NodeId="ns=1;i=6" BrowseName="1:PumpType">
    <DisplayName>PumpType</DisplayName>
    <References>
      <Reference ReferenceType="HasSubtype" IsForward="false">i=58</Reference>
    </References>
  </UAObjectType>
</UANodeSet>"#;

    /// Objects ─ Line（フォルダー）と、メソッド Reset
    const TARGET: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:target</Uri></NamespaceUris>
  <UAObject NodeId="ns=1;i=1" BrowseName="1:Line">
    <DisplayName>Line</DisplayName>
    <References>
      <Reference ReferenceType="Organizes" IsForward="false">i=85</Reference>
      <Reference ReferenceType="HasTypeDefinition">i=61</Reference>
    </References>
  </UAObject>
  <UAMethod NodeId="ns=1;i=2" BrowseName="1:Reset" ParentNodeId="ns=1;i=1">
    <DisplayName>Reset</DisplayName>
  </UAMethod>
</UANodeSet>"#;

    fn read(xml: &str) -> NodeSet {
        crate::xml::read_nodeset(xml).unwrap()
    }

    fn id(text: &str) -> NodeId {
        text.parse().unwrap()
    }

    fn ids(texts: &[&str]) -> Vec<NodeId> {
        texts.iter().map(|t| id(t)).collect()
    }

    fn name(set: &NodeSet, node_id: &NodeId) -> String {
        set.find_node(node_id)
            .unwrap()
            .base()
            .browse_name
            .name
            .clone()
    }

    fn parent_links(set: &NodeSet, node_id: &NodeId) -> Vec<(String, NodeId)> {
        set.find_node(node_id)
            .unwrap()
            .base()
            .references
            .iter()
            .filter(|r| !r.is_forward)
            .map(|r| (r.reference_type.clone(), r.target.clone()))
            .collect()
    }

    #[test]
    fn copies_the_topmost_of_the_selected_nodes() {
        let source = read(SOURCE);
        let copied = CopiedNodes::new(
            &source,
            &ReferenceLibrary::default(),
            &ids(&["ns=1;i=3", "ns=1;i=2"]),
        )
        .unwrap();
        assert_eq!(copied.count(), 1);
        assert_eq!(
            CopiedNodes::new(&source, &ReferenceLibrary::default(), &[]),
            Err(EditError::EmptySelection)
        );
        assert_eq!(
            CopiedNodes::new(
                &source,
                &ReferenceLibrary::default(),
                &ids(&["ns=1;i=2", "ns=1;i=99"])
            ),
            Err(EditError::NodeNotFound(id("ns=1;i=99")))
        );
    }

    #[test]
    fn pastes_into_another_nodeset_keeping_how_the_nodes_were_attached() {
        let mut source = read(SOURCE);
        let copied = CopiedNodes::new(
            &source,
            &ReferenceLibrary::default(),
            &ids(&["ns=1;i=2", "ns=1;i=4"]),
        )
        .unwrap();
        // コピーの後で元を変えても、貼り付けるのはコピーした時点の内容
        source.nodes.clear();

        let mut target = read(TARGET);
        let pasted = paste_nodes(
            &mut target,
            &copied,
            &ReferenceLibrary::default(),
            Some(&id("ns=1;i=1")),
        )
        .unwrap();
        assert_eq!(pasted.len(), 2);
        let (pump, valve) = (&pasted[0], &pasted[1]);
        assert_eq!(name(&target, pump), "Pump");
        assert_eq!(name(&target, valve), "Valve");
        assert_eq!(
            parent_links(&target, pump),
            [("HasComponent".to_string(), id("ns=1;i=1"))]
        );
        // 親とのつながりが親の側にしか無かったノードも同じ参照型で置く
        assert_eq!(
            parent_links(&target, valve),
            [("HasComponent".to_string(), id("ns=1;i=1"))]
        );
        // 一緒に貼り付けたノードを指す参照は、貼り付けたノードを指す
        let pump_node = target.find_node(pump).unwrap();
        assert!(pump_node
            .base()
            .references
            .iter()
            .any(|r| r.reference_type == "HasEffect" && &r.target == valve));
        // 子孫も貼り付ける
        assert!(target
            .nodes
            .iter()
            .any(|n| n.base().browse_name.name == "Speed"));
        assert_eq!(target.nodes.len(), 5);
    }

    #[test]
    fn chooses_the_reference_for_nodes_without_a_parent() {
        let source = read(SOURCE);
        let copied =
            CopiedNodes::new(&source, &ReferenceLibrary::default(), &ids(&["ns=1;i=5"])).unwrap();
        let mut target = read(TARGET);
        let pasted = paste_nodes(
            &mut target,
            &copied,
            &ReferenceLibrary::default(),
            Some(&id("ns=1;i=1")),
        )
        .unwrap();
        assert_eq!(
            parent_links(&target, &pasted[0]),
            [("Organizes".to_string(), id("ns=1;i=1"))]
        );
    }

    #[test]
    fn pastes_at_the_top_level_and_keeps_types_as_subtypes() {
        let source = read(SOURCE);
        let copied = CopiedNodes::new(
            &source,
            &ReferenceLibrary::default(),
            &ids(&["ns=1;i=5", "ns=1;i=6"]),
        )
        .unwrap();

        let mut target = read(TARGET);
        let pasted = paste_nodes(&mut target, &copied, &ReferenceLibrary::default(), None).unwrap();
        assert_eq!(
            parent_links(&target, &pasted[0]),
            [("Organizes".to_string(), id("i=85"))]
        );
        assert_eq!(
            parent_links(&target, &pasted[1]),
            [("HasSubtype".to_string(), id("i=58"))]
        );

        // 型は親を選んでもサブタイプのまま
        let mut target = read(TARGET);
        let pasted = paste_nodes(
            &mut target,
            &copied,
            &ReferenceLibrary::default(),
            Some(&id("ns=1;i=1")),
        )
        .unwrap();
        assert_eq!(
            parent_links(&target, &pasted[1]),
            [("HasSubtype".to_string(), id("i=58"))]
        );
    }

    #[test]
    fn pastes_into_the_same_nodeset_as_new_nodes() {
        let mut set = read(SOURCE);
        let copied =
            CopiedNodes::new(&set, &ReferenceLibrary::default(), &ids(&["ns=1;i=2"])).unwrap();
        let first = paste_nodes(
            &mut set,
            &copied,
            &ReferenceLibrary::default(),
            Some(&id("ns=1;i=1")),
        )
        .unwrap();
        let second = paste_nodes(
            &mut set,
            &copied,
            &ReferenceLibrary::default(),
            Some(&id("ns=1;i=1")),
        )
        .unwrap();
        assert_ne!(first, second);
        assert_ne!(first[0], id("ns=1;i=2"));
        assert_eq!(set.nodes.len(), 6 + 2 * 2);
    }

    #[test]
    fn the_editor_pastes_as_one_step() {
        let copied = CopiedNodes::new(
            &read(SOURCE),
            &ReferenceLibrary::default(),
            &ids(&["ns=1;i=2", "ns=1;i=5"]),
        )
        .unwrap();
        let mut editor = crate::domain::NodeSetEditor::new(read(TARGET));
        let focus = editor
            .paste_nodes(&copied, &ReferenceLibrary::default(), Some(&id("ns=1;i=1")))
            .unwrap()
            .unwrap();
        assert_eq!(name(editor.set(), &focus), "Pump");
        assert_eq!(editor.set().nodes.len(), 2 + 3);
        editor.undo().unwrap();
        assert_eq!(editor.set(), &read(TARGET));
        assert_eq!(
            editor.paste_nodes(&copied, &ReferenceLibrary::default(), Some(&id("ns=1;i=2"))),
            Err(EditError::CannotPasteInto(id("ns=1;i=2")))
        );
        assert!(!editor.can_undo());
    }

    #[test]
    fn refuses_parents_that_cannot_hold_the_nodes() {
        let source = read(SOURCE);
        let copied =
            CopiedNodes::new(&source, &ReferenceLibrary::default(), &ids(&["ns=1;i=2"])).unwrap();
        let mut target = read(TARGET);
        let before = target.clone();
        assert_eq!(
            paste_nodes(
                &mut target,
                &copied,
                &ReferenceLibrary::default(),
                Some(&id("ns=1;i=2"))
            ),
            Err(EditError::CannotPasteInto(id("ns=1;i=2")))
        );
        assert_eq!(
            paste_nodes(
                &mut target,
                &copied,
                &ReferenceLibrary::default(),
                Some(&id("ns=1;i=99"))
            ),
            Err(EditError::ParentNotFound(id("ns=1;i=99")))
        );
        assert_eq!(target, before);
        assert_eq!(
            EditError::CannotPasteInto(id("ns=1;i=2")).to_string(),
            "Nodes cannot be pasted under ns=1;i=2"
        );
    }
}
