//! イベントに関する参照（HasNotifier・HasEventSource・GeneratesEvent・AlwaysGeneratesEvent）を
//! 張るときの規則

use super::editor::EditError;
use super::reference_type::is_reference_type;
use super::{NodeClass, NodeId, NodeSet, UANode};

const HAS_EVENT_SOURCE_ID: u32 = 36;
const GENERATES_EVENT_ID: u32 = 41;
const HAS_NOTIFIER_ID: u32 = 48;
const ALWAYS_GENERATES_EVENT_ID: u32 = 3065;
/// EventNotifier の SubscribeToEvents ビット
const SUBSCRIBE_TO_EVENTS: u8 = 1;

/// 参照型 `reference_type` の参照を `source` から `target` へ（順方向として）張る前に、
/// イベントの規則を確かめる。
///
/// - HasNotifier・HasEventSource の出どころは、イベントを購読できる Object でなければならない。
///   Object でなければ拒否し、Object なら、参照を張ったあとに SubscribeToEvents を立てるべき
///   ノードとして返す
/// - GeneratesEvent・AlwaysGeneratesEvent の先はイベントの型（ObjectType）でなければならない
///
/// この NodeSet に無いノード（ほかの名前空間）は確かめない
pub(super) fn check_event_reference(
    set: &NodeSet,
    reference_type: &str,
    source: &NodeId,
    target: &NodeId,
) -> Result<Option<NodeId>, EditError> {
    let is_any = |ids: &[u32]| {
        ids.iter()
            .any(|id| is_reference_type(set, reference_type, *id))
    };
    if is_any(&[HAS_NOTIFIER_ID, HAS_EVENT_SOURCE_ID]) {
        return match set.find_node(source) {
            Some(UANode::Object(object)) if object.event_notifier & SUBSCRIBE_TO_EVENTS == 0 => {
                Ok(Some(source.clone()))
            }
            Some(UANode::Object(_)) | None => Ok(None),
            Some(_) => Err(EditError::NotAnObject(source.clone())),
        };
    }
    if is_any(&[GENERATES_EVENT_ID, ALWAYS_GENERATES_EVENT_ID]) {
        if let Some(node) = set.find_node(target) {
            if node.node_class() != NodeClass::ObjectType {
                return Err(EditError::NotAnEventType(target.clone()));
            }
        }
    }
    Ok(None)
}

/// `node_id` の Object の EventNotifier に SubscribeToEvents を立てる
pub(super) fn subscribe_to_events(set: &mut NodeSet, node_id: &NodeId) {
    if let Some(UANode::Object(object)) = set.nodes.iter_mut().find(|n| n.node_id() == node_id) {
        object.event_notifier |= SUBSCRIBE_TO_EVENTS;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Edit, NodeSetEditor};
    use crate::xml::read_nodeset;

    const MODEL: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:vendor</Uri></NamespaceUris>
  <Aliases>
    <Alias Alias="HasNotifier">i=48</Alias>
    <Alias Alias="GeneratesEvent">i=41</Alias>
  </Aliases>
  <UAObject NodeId="ns=1;i=1" BrowseName="1:Line" EventNotifier="4">
    <DisplayName>Line</DisplayName>
  </UAObject>
  <UAObject NodeId="ns=1;i=2" BrowseName="1:Pump">
    <DisplayName>Pump</DisplayName>
  </UAObject>
  <UAVariable NodeId="ns=1;i=3" BrowseName="1:Speed" DataType="Double">
    <DisplayName>Speed</DisplayName>
  </UAVariable>
  <UAObjectType NodeId="ns=1;i=4" BrowseName="1:PumpType">
    <DisplayName>PumpType</DisplayName>
  </UAObjectType>
  <UAObjectType NodeId="ns=1;i=5" BrowseName="1:OverheatEventType">
    <DisplayName>OverheatEventType</DisplayName>
  </UAObjectType>
</UANodeSet>"#;

    fn id(value: u32) -> NodeId {
        NodeId::numeric(1, value)
    }

    fn add(source: u32, reference_type: &str, is_forward: bool, target: NodeId) -> Edit {
        Edit::AddReference {
            node_id: id(source),
            reference_type: reference_type.into(),
            is_forward,
            target,
        }
    }

    fn event_notifier(editor: &NodeSetEditor, node: u32) -> u8 {
        match editor.set().find_node(&id(node)) {
            Some(UANode::Object(object)) => object.event_notifier,
            _ => unreachable!(),
        }
    }

    #[test]
    fn a_notifier_reference_makes_its_source_subscribable() {
        let mut editor = NodeSetEditor::new(read_nodeset(MODEL).unwrap());
        editor.apply(add(1, "HasNotifier", true, id(2))).unwrap();
        // ほかのビットは保つ
        assert_eq!(event_notifier(&editor, 1), 5);
        assert_eq!(event_notifier(&editor, 2), 0);
        // 逆方向に記録するときは、参照先が出どころ
        editor.apply(add(3, "i=36", false, id(2))).unwrap();
        assert_eq!(event_notifier(&editor, 2), 1);
        // 取り消すと EventNotifier も戻る
        editor.undo().unwrap();
        assert_eq!(event_notifier(&editor, 2), 0);
    }

    #[test]
    fn a_notifier_reference_needs_an_object_as_its_source() {
        let mut editor = NodeSetEditor::new(read_nodeset(MODEL).unwrap());
        assert_eq!(
            editor.apply(add(3, "HasNotifier", true, id(2))),
            Err(EditError::NotAnObject(id(3)))
        );
        assert_eq!(
            editor.apply(add(2, "HasEventSource", false, id(4))),
            Err(EditError::NotAnObject(id(4)))
        );
        // 読み込んでいない名前空間のノード（Server）は確かめない
        let server = NodeId::numeric(0, 2253);
        editor.apply(add(1, "HasNotifier", false, server)).unwrap();
        assert_eq!(event_notifier(&editor, 1), 4);
    }

    #[test]
    fn generated_events_are_object_types() {
        let mut editor = NodeSetEditor::new(read_nodeset(MODEL).unwrap());
        editor.apply(add(4, "GeneratesEvent", true, id(5))).unwrap();
        editor.apply(add(5, "i=3065", false, id(4))).unwrap();
        // 標準のイベント型は確かめずに受け入れる
        let base_event = NodeId::numeric(0, 2041);
        editor.apply(add(4, "i=41", true, base_event)).unwrap();
        assert_eq!(
            editor.apply(add(4, "GeneratesEvent", true, id(2))),
            Err(EditError::NotAnEventType(id(2)))
        );
        assert_eq!(
            editor.apply(add(2, "AlwaysGeneratesEvent", false, id(4))),
            Err(EditError::NotAnEventType(id(2)))
        );
        // ほかの参照型には関わらない
        editor.apply(add(4, "HasComponent", true, id(2))).unwrap();
    }
}
