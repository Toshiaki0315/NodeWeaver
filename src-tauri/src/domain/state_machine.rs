//! ステートマシンの型（FiniteStateMachineType の下位の型）の State・Transition の一覧と追加。
//! State は StateType（最初の状態は InitialStateType）の Object と StateNumber、
//! Transition は TransitionType の Object と TransitionNumber、FromState・ToState の参照で表す

use std::collections::HashSet;

use serde::Serialize;

use super::editor::{
    insert_node, next_numeric_node_id, set_type_definition, EditError, ParentLink,
};
use super::instantiate::{children, Types};
use super::lookup::existing_node;
use super::members::type_chain;
use super::property::find_property;
use super::reference_type::is_reference_type;
use super::references::ReferenceLibrary;
use super::standard_ids::{alias_or_node_id, ns0, HAS_COMPONENT_ID, HAS_PROPERTY_ID};
use super::{NodeClass, NodeId, NodeSet, QualifiedName, Reference, UANode};
use crate::xml::variant::{scalar_value_text, scalar_value_xml};

const FROM_STATE_ID: u32 = 51;
const TO_STATE_ID: u32 = 52;
const UINT32_ID: u32 = 7;
const STATE_MACHINE_TYPE_ID: u32 = 2299;
const STATE_TYPE_ID: u32 = 2307;
const INITIAL_STATE_TYPE_ID: u32 = 2309;
const TRANSITION_TYPE_ID: u32 = 2310;
const CHOICE_STATE_TYPE_ID: u32 = 15109;
/// 参照用 NodeSet が無くても分かる、標準のステートマシンの型
/// （StateMachineType・FiniteStateMachineType・ProgramStateMachineType）
const STATE_MACHINE_TYPE_IDS: [u32; 3] = [STATE_MACHINE_TYPE_ID, 2771, 2391];
/// State の TypeDefinition
pub(crate) const STATE_TYPE_IDS: [u32; 3] =
    [STATE_TYPE_ID, INITIAL_STATE_TYPE_ID, CHOICE_STATE_TYPE_ID];
pub(crate) const TRANSITION_TYPE_IDS: [u32; 1] = [TRANSITION_TYPE_ID];
const STATE_NUMBER: &str = "StateNumber";
const TRANSITION_NUMBER: &str = "TransitionNumber";

/// ステートマシンの State
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StateView {
    pub node_id: NodeId,
    pub browse_name: QualifiedName,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number: Option<u32>,
    /// 最初の状態（InitialStateType）か
    pub initial: bool,
}

/// ステートマシンの Transition
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransitionView {
    pub node_id: NodeId,
    pub browse_name: QualifiedName,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<NodeId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<NodeId>,
}

/// ステートマシンの型の State と Transition（子の並び順）
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StateMachineView {
    pub states: Vec<StateView>,
    pub transitions: Vec<TransitionView>,
}

fn is_one_of(id: &NodeId, ids: &[u32]) -> bool {
    ids.iter().any(|number| *id == ns0(*number))
}

fn number(set: &NodeSet, owner: &NodeId, name: &str) -> Option<u32> {
    let (_, property) = find_property(set, owner, &QualifiedName::new(0, name))?;
    scalar_value_text(property.value.as_deref()?)?.parse().ok()
}

/// `node` が ObjectType で、ステートマシンの型（上位に StateMachineType がある）か、
/// State・Transition の子を持っていれば、その State と Transition
pub fn state_machine_view(
    set: &NodeSet,
    library: &ReferenceLibrary,
    node: &UANode,
) -> Option<StateMachineView> {
    if node.node_class() != NodeClass::ObjectType {
        return None;
    }
    let view = read(set, library, node.node_id());
    let has_elements = !view.states.is_empty() || !view.transitions.is_empty();
    (has_elements || is_state_machine_type(set, library, node.node_id())).then_some(view)
}

fn is_state_machine_type(set: &NodeSet, library: &ReferenceLibrary, type_id: &NodeId) -> bool {
    let types = Types {
        local: set,
        library,
    };
    let mut visited = HashSet::new();
    let mut chain = Vec::new();
    type_chain(&types, type_id, &mut visited, &mut chain);
    // たどれた型と、たどれなかった最後の上位の型（`visited` に入っている）のどれかが標準のステートマシンの型
    visited
        .iter()
        .any(|id| is_one_of(id, &STATE_MACHINE_TYPE_IDS))
}

fn read(set: &NodeSet, library: &ReferenceLibrary, owner: &NodeId) -> StateMachineView {
    let mut view = StateMachineView::default();
    for (_, child) in children(set, library, owner) {
        let Some(kind) = set.type_definition(child) else {
            continue;
        };
        let node_id = child.node_id().clone();
        let browse_name = child.base().browse_name.clone();
        if is_one_of(&kind, &STATE_TYPE_IDS) {
            view.states.push(StateView {
                number: number(set, &node_id, STATE_NUMBER),
                initial: kind == ns0(INITIAL_STATE_TYPE_ID),
                node_id,
                browse_name,
            });
        } else if is_one_of(&kind, &TRANSITION_TYPE_IDS) {
            let target = |reference_type: u32| {
                child
                    .base()
                    .references
                    .iter()
                    .find(|r| {
                        r.is_forward && is_reference_type(set, &r.reference_type, reference_type)
                    })
                    .map(|r| r.target.clone())
            };
            view.transitions.push(TransitionView {
                number: number(set, &node_id, TRANSITION_NUMBER),
                from: target(FROM_STATE_ID),
                to: target(TO_STATE_ID),
                node_id,
                browse_name,
            });
        }
    }
    view
}

/// 新しい State・Transition を足せる型か確かめ、今の State と Transition を返す
fn check_owner(
    set: &NodeSet,
    library: &ReferenceLibrary,
    owner: &NodeId,
    browse_name: &QualifiedName,
) -> Result<StateMachineView, EditError> {
    let node = existing_node(set, owner)?;
    if node.node_class() != NodeClass::ObjectType {
        return Err(EditError::NotAStateMachine(owner.clone()));
    }
    if children(set, library, owner)
        .iter()
        .any(|(_, child)| &child.base().browse_name == browse_name)
    {
        return Err(EditError::ChildNameInUse(browse_name.to_string()));
    }
    Ok(read(set, library, owner))
}

/// 指定した番号（使われていればエラー）、または最大の番号の次（無ければ空いている最小の番号）
fn pick_number(
    wanted: Option<u32>,
    used: impl Iterator<Item = Option<u32>>,
) -> Result<u32, EditError> {
    let used: Vec<u32> = used.flatten().collect();
    match wanted {
        Some(number) if used.contains(&number) => Err(EditError::NumberInUse(number)),
        Some(number) => Ok(number),
        None => Ok(used
            .iter()
            .max()
            .map_or(Some(1), |max| max.checked_add(1))
            .or_else(|| (1..=u32::MAX).find(|number| !used.contains(number)))
            .expect("a type has fewer states than there are numbers")),
    }
}

/// `owner` の子として Object（TypeDefinition は `type_id`）と、その番号のプロパティを作る
fn insert_element(
    set: &mut NodeSet,
    owner: &NodeId,
    browse_name: QualifiedName,
    type_id: u32,
    (property, number): (&str, u32),
) -> NodeId {
    let node_id = next_numeric_node_id(set, owner.namespace_index);
    let link = |set: &NodeSet, reference_type: u32, node_id: &NodeId| ParentLink {
        node_id: node_id.clone(),
        reference_type: alias_or_node_id(set, reference_type),
    };
    let parent = link(set, HAS_COMPONENT_ID, owner);
    let element = insert_node(
        set,
        NodeClass::Object,
        browse_name,
        node_id.clone(),
        Some(parent),
        Some(owner.clone()),
    );
    set_type_definition(element, ns0(type_id));
    let property_id = next_numeric_node_id(set, owner.namespace_index);
    let parent = link(set, HAS_PROPERTY_ID, &node_id);
    let data_type = alias_or_node_id(set, UINT32_ID);
    if let UANode::Variable(variable) = insert_node(
        set,
        NodeClass::Variable,
        QualifiedName::new(0, property),
        property_id,
        Some(parent),
        Some(node_id.clone()),
    ) {
        variable.data_type = data_type;
        variable.value =
            Some(scalar_value_xml("UInt32", &number.to_string()).expect("a u32 is a valid UInt32"));
    }
    node_id
}

/// ステートマシンの型 `owner` に State を足す。`number` を省くと空いている次の番号にする。
/// `initial` なら最初の状態（InitialStateType）で、型に 1 つだけ置ける
pub(super) fn add_state(
    set: &mut NodeSet,
    library: &ReferenceLibrary,
    owner: &NodeId,
    browse_name: QualifiedName,
    number: Option<u32>,
    initial: bool,
) -> Result<NodeId, EditError> {
    let view = check_owner(set, library, owner, &browse_name)?;
    if let Some(existing) = view.states.iter().find(|state| initial && state.initial) {
        return Err(EditError::InitialStateExists(existing.node_id.clone()));
    }
    let number = pick_number(number, view.states.iter().map(|state| state.number))?;
    let type_id = if initial {
        INITIAL_STATE_TYPE_ID
    } else {
        STATE_TYPE_ID
    };
    Ok(insert_element(
        set,
        owner,
        browse_name,
        type_id,
        (STATE_NUMBER, number),
    ))
}

/// ステートマシンの型 `owner` に、State `from` から `to` への Transition を足す
pub(super) fn add_transition(
    set: &mut NodeSet,
    library: &ReferenceLibrary,
    owner: &NodeId,
    browse_name: QualifiedName,
    number: Option<u32>,
    from: NodeId,
    to: NodeId,
) -> Result<NodeId, EditError> {
    let view = check_owner(set, library, owner, &browse_name)?;
    for state in [&from, &to] {
        if !view.states.iter().any(|known| &known.node_id == state) {
            return Err(EditError::NotAState(state.clone()));
        }
    }
    let number = pick_number(number, view.transitions.iter().map(|t| t.number))?;
    let node_id = insert_element(
        set,
        owner,
        browse_name,
        TRANSITION_TYPE_ID,
        (TRANSITION_NUMBER, number),
    );
    let references: Vec<Reference> = [(FROM_STATE_ID, from), (TO_STATE_ID, to)]
        .into_iter()
        .map(|(reference_type, target)| Reference {
            reference_type: alias_or_node_id(set, reference_type),
            is_forward: true,
            target,
        })
        .collect();
    let transition = set
        .nodes
        .iter_mut()
        .find(|node| node.node_id() == &node_id)
        .expect("the transition was just inserted");
    transition.base_mut().references.extend(references);
    Ok(node_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{validate, Edit, NodeSetEditor};
    use crate::xml::{read_nodeset, write_nodeset};

    const MODEL: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:vendor</Uri></NamespaceUris>
  <Aliases>
    <Alias Alias="UInt32">i=7</Alias>
    <Alias Alias="HasTypeDefinition">i=40</Alias>
    <Alias Alias="HasSubtype">i=45</Alias>
    <Alias Alias="HasProperty">i=46</Alias>
    <Alias Alias="HasComponent">i=47</Alias>
    <Alias Alias="FromState">i=51</Alias>
  </Aliases>
  <UAObjectType NodeId="ns=1;i=1" BrowseName="1:PumpStateMachineType">
    <DisplayName>PumpStateMachineType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=2771</Reference></References>
  </UAObjectType>
  <UAObjectType NodeId="ns=1;i=2" BrowseName="1:FastPumpStateMachineType">
    <DisplayName>FastPumpStateMachineType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">ns=1;i=1</Reference></References>
  </UAObjectType>
  <UAObjectType NodeId="ns=1;i=3" BrowseName="1:PumpType">
    <DisplayName>PumpType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=58</Reference></References>
  </UAObjectType>
  <UAObject NodeId="ns=1;i=4" BrowseName="1:Pump">
    <DisplayName>Pump</DisplayName>
    <References><Reference ReferenceType="HasTypeDefinition">ns=1;i=3</Reference></References>
  </UAObject>
</UANodeSet>"#;

    fn id(value: u32) -> NodeId {
        NodeId::numeric(1, value)
    }

    fn name(text: &str) -> QualifiedName {
        QualifiedName::new(1, text)
    }

    fn view(set: &NodeSet, node: u32) -> Option<StateMachineView> {
        state_machine_view(
            set,
            &ReferenceLibrary::default(),
            set.find_node(&id(node)).unwrap(),
        )
    }

    /// Idle（最初の状態）→ Running の 2 状態と、その間の Transition を足した NodeSet
    fn machine() -> (NodeSet, NodeId, NodeId, NodeId) {
        let mut set = read_nodeset(MODEL).unwrap();
        let idle = add_state(
            &mut set,
            &ReferenceLibrary::default(),
            &id(1),
            name("Idle"),
            None,
            true,
        )
        .unwrap();
        let running = add_state(
            &mut set,
            &ReferenceLibrary::default(),
            &id(1),
            name("Running"),
            None,
            false,
        )
        .unwrap();
        let start = add_transition(
            &mut set,
            &ReferenceLibrary::default(),
            &id(1),
            name("IdleToRunning"),
            None,
            idle.clone(),
            running.clone(),
        )
        .unwrap();
        (set, idle, running, start)
    }

    #[test]
    fn only_state_machine_types_have_a_view() {
        let set = read_nodeset(MODEL).unwrap();
        assert_eq!(view(&set, 1), Some(StateMachineView::default()));
        // 上位の型をたどって分かるもの
        assert_eq!(view(&set, 2), Some(StateMachineView::default()));
        assert_eq!(view(&set, 3), None);
        assert_eq!(view(&set, 4), None);
    }

    #[test]
    fn adds_states_and_transitions_with_their_numbers() {
        let (set, idle, running, start) = machine();
        assert_eq!(
            view(&set, 1).unwrap(),
            StateMachineView {
                states: vec![
                    StateView {
                        node_id: idle.clone(),
                        browse_name: name("Idle"),
                        number: Some(1),
                        initial: true,
                    },
                    StateView {
                        node_id: running.clone(),
                        browse_name: name("Running"),
                        number: Some(2),
                        initial: false,
                    },
                ],
                transitions: vec![TransitionView {
                    node_id: start,
                    browse_name: name("IdleToRunning"),
                    number: Some(1),
                    from: Some(idle),
                    to: Some(running),
                }],
            }
        );
        let xml = write_nodeset(&set);
        assert!(xml.contains(
            r#"<UAObject NodeId="ns=1;i=5" BrowseName="1:Idle" ParentNodeId="ns=1;i=1">"#
        ));
        assert!(xml.contains(r#"<Reference ReferenceType="HasTypeDefinition">i=2309</Reference>"#));
        assert!(xml.contains(
            r#"<UAVariable NodeId="ns=1;i=6" BrowseName="StateNumber" ParentNodeId="ns=1;i=5" DataType="UInt32">"#
        ));
        assert!(xml.contains(r#"<Reference ReferenceType="FromState">ns=1;i=5</Reference>"#));
        // Alias の無い参照型は NodeId で書く
        assert!(xml.contains(r#"<Reference ReferenceType="i=52">ns=1;i=7</Reference>"#));
        // State・Transition は ModellingRule を持たないが、検証では問題にしない
        assert_eq!(validate(&set), []);
        assert_eq!(read_nodeset(&xml).unwrap().nodes, set.nodes);
    }

    #[test]
    fn takes_given_numbers_and_refuses_used_ones() {
        let (mut set, idle, running, _) = machine();
        let before = set.clone();
        assert_eq!(
            add_state(
                &mut set,
                &ReferenceLibrary::default(),
                &id(1),
                name("Error"),
                Some(2),
                false
            ),
            Err(EditError::NumberInUse(2))
        );
        assert_eq!(
            add_transition(
                &mut set,
                &ReferenceLibrary::default(),
                &id(1),
                name("Stop"),
                Some(1),
                running.clone(),
                idle.clone()
            ),
            Err(EditError::NumberInUse(1))
        );
        assert_eq!(set, before);
        let error = add_state(
            &mut set,
            &ReferenceLibrary::default(),
            &id(1),
            name("Error"),
            Some(10),
            false,
        )
        .unwrap();
        let stop = add_transition(
            &mut set,
            &ReferenceLibrary::default(),
            &id(1),
            name("Stop"),
            Some(5),
            running,
            error.clone(),
        )
        .unwrap();
        let view = view(&set, 1).unwrap();
        assert_eq!(view.states[2].number, Some(10));
        assert_eq!(view.transitions[1].node_id, stop);
        assert_eq!(view.transitions[1].number, Some(5));
        // 次の番号は最大の次
        let next = add_state(
            &mut set,
            &ReferenceLibrary::default(),
            &id(1),
            name("Maintenance"),
            None,
            false,
        )
        .unwrap();
        assert_eq!(number(&set, &next, STATE_NUMBER), Some(11));
    }

    #[test]
    fn rejects_what_does_not_fit_a_state_machine() {
        let (mut set, idle, running, start) = machine();
        let before = set.clone();
        assert_eq!(
            add_state(
                &mut set,
                &ReferenceLibrary::default(),
                &id(1),
                name("Ready"),
                None,
                true
            ),
            Err(EditError::InitialStateExists(idle.clone()))
        );
        assert_eq!(
            add_state(
                &mut set,
                &ReferenceLibrary::default(),
                &id(1),
                name("Idle"),
                None,
                false
            ),
            Err(EditError::ChildNameInUse("1:Idle".into()))
        );
        assert_eq!(
            add_state(
                &mut set,
                &ReferenceLibrary::default(),
                &id(4),
                name("Idle"),
                None,
                false
            ),
            Err(EditError::NotAStateMachine(id(4)))
        );
        assert_eq!(
            add_state(
                &mut set,
                &ReferenceLibrary::default(),
                &id(99),
                name("Idle"),
                None,
                false
            ),
            Err(EditError::NodeNotFound(id(99)))
        );
        // Transition や、ほかの型の State は遷移の端にできない
        assert_eq!(
            add_transition(
                &mut set,
                &ReferenceLibrary::default(),
                &id(1),
                name("Stop"),
                None,
                running.clone(),
                start.clone()
            ),
            Err(EditError::NotAState(start))
        );
        assert_eq!(
            add_transition(
                &mut set,
                &ReferenceLibrary::default(),
                &id(2),
                name("Stop"),
                None,
                running.clone(),
                idle
            ),
            Err(EditError::NotAState(running))
        );
        assert_eq!(set, before);
    }

    #[test]
    fn the_editor_adds_states_and_transitions_from_json() {
        let mut editor = NodeSetEditor::new(read_nodeset(MODEL).unwrap());
        let state = |name: &str, initial: bool| -> Edit {
            serde_json::from_value(serde_json::json!({
                "type": "addState",
                "nodeId": "ns=1;i=1",
                "browseName": name,
                "initial": initial,
            }))
            .unwrap()
        };
        let idle = editor.apply(state("1:Idle", true)).unwrap().unwrap();
        let running = editor.apply(state("1:Running", false)).unwrap().unwrap();
        let transition: Edit = serde_json::from_value(serde_json::json!({
            "type": "addTransition",
            "nodeId": "ns=1;i=1",
            "browseName": "1:Start",
            "number": 7,
            "from": idle.to_string(),
            "to": running.to_string(),
        }))
        .unwrap();
        let start = editor.apply(transition).unwrap().unwrap();
        let view = view(editor.set(), 1).unwrap();
        assert_eq!(view.transitions[0].node_id, start);
        assert_eq!(view.transitions[0].number, Some(7));
        let json = serde_json::to_value(&view).unwrap();
        assert_eq!(json["states"][0]["initial"], true);
        assert_eq!(json["transitions"][0]["from"], idle.to_string());
        editor.undo().unwrap();
        assert!(self::view(editor.set(), 1).unwrap().transitions.is_empty());
    }

    #[test]
    fn picks_the_lowest_free_number_after_the_largest() {
        let used = [Some(1), None, Some(u32::MAX)];
        assert_eq!(pick_number(None, used.into_iter()), Ok(2));
        assert_eq!(pick_number(None, [Some(4)].into_iter()), Ok(5));
        assert_eq!(pick_number(None, std::iter::empty()), Ok(1));
    }
}
