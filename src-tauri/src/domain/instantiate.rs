//! 型（ObjectType / VariableType）からのインスタンス生成。
//! 型と、NodeSet 内にあるその上位の型が持つ Mandatory なインスタンス宣言を、子孫まで複製する

use std::collections::HashSet;

use super::editor::{next_numeric_node_id, ns0, same_reference_type, EditError, ParentLink};
use super::hierarchy::is_hierarchical_reference_type;
use super::{
    defaults, NodeBase, NodeId, NodeSet, QualifiedName, Reference, UANode, UAObject, UAVariable,
};

/// 参照型と標準ノード（ns=0 の数値 NodeId）
const ORGANIZES: &str = "Organizes";
const HAS_TYPE_DEFINITION: &str = "HasTypeDefinition";
const HAS_SUBTYPE_ID: u32 = 45;
const HAS_TYPE_DEFINITION_ID: u32 = 40;
const HAS_MODELLING_RULE_ID: u32 = 37;
const MANDATORY_ID: u32 = 78;
const OBJECTS_FOLDER_ID: u32 = 85;

/// `type_id` の型のインスタンスを作り、その NodeId を返す。`parent` が無ければ Objects フォルダの下に置く。
/// 新しいノードの NodeId は BrowseName の名前空間で空いている数値を割り当てる
pub(super) fn instantiate(
    set: &mut NodeSet,
    type_id: &NodeId,
    browse_name: QualifiedName,
    parent: Option<ParentLink>,
) -> Result<NodeId, EditError> {
    let type_node = set
        .find_node(type_id)
        .ok_or_else(|| EditError::NodeNotFound(type_id.clone()))?
        .clone();
    let is_abstract = match &type_node {
        UANode::ObjectType(object_type) => object_type.is_abstract,
        UANode::VariableType(variable_type) => variable_type.is_abstract,
        _ => return Err(EditError::NotAType(type_id.clone())),
    };
    if is_abstract {
        return Err(EditError::AbstractType(type_id.clone()));
    }
    let (link, parent_node_id) = match parent {
        Some(link) if set.find_node(&link.node_id).is_none() => {
            return Err(EditError::ParentNotFound(link.node_id));
        }
        Some(link) => {
            let parent_node_id = link.node_id.clone();
            (link, Some(parent_node_id))
        }
        None => (
            ParentLink {
                node_id: ns0(OBJECTS_FOLDER_ID),
                reference_type: ORGANIZES.into(),
            },
            None,
        ),
    };

    let members = members(set, type_id);
    let instance_id = next_numeric_node_id(set, browse_name.namespace_index);
    let mut base = NodeBase::new(instance_id.clone(), browse_name);
    base.references = vec![
        Reference {
            reference_type: link.reference_type,
            is_forward: false,
            target: link.node_id,
        },
        type_definition_reference(type_id.clone()),
    ];
    let instance = match type_node {
        UANode::VariableType(variable_type) => UANode::Variable(UAVariable {
            base,
            parent_node_id,
            data_type: variable_type.data_type,
            value_rank: variable_type.value_rank,
            array_dimensions: variable_type.array_dimensions,
            access_level: defaults::ACCESS_LEVEL,
            user_access_level: defaults::ACCESS_LEVEL,
            historizing: false,
            value: variable_type.value,
        }),
        _ => UANode::Object(UAObject {
            base,
            parent_node_id,
            event_notifier: defaults::EVENT_NOTIFIER,
        }),
    };
    set.nodes.push(instance);

    let mut copied = HashSet::new();
    for (reference_type, declaration) in members {
        copy_declaration(set, &declaration, reference_type, &instance_id, &mut copied);
    }
    Ok(instance_id)
}

fn type_definition_reference(target: NodeId) -> Reference {
    Reference {
        reference_type: HAS_TYPE_DEFINITION.into(),
        is_forward: true,
        target,
    }
}

fn is_reference_type(set: &NodeSet, reference_type: &str, id: u32) -> bool {
    same_reference_type(set, reference_type, &ns0(id).to_string())
}

/// 親から子への参照（HasSubtype 以外の階層参照）か
fn is_child_reference(set: &NodeSet, reference_type: &str) -> bool {
    is_hierarchical_reference_type(set, reference_type)
        && !is_reference_type(set, reference_type, HAS_SUBTYPE_ID)
}

fn is_mandatory(set: &NodeSet, node: &UANode) -> bool {
    node.base().references.iter().any(|r| {
        r.is_forward
            && r.target == ns0(MANDATORY_ID)
            && is_reference_type(set, &r.reference_type, HAS_MODELLING_RULE_ID)
    })
}

/// `parent` の Mandatory な子（親から子への参照型, 子の NodeId）。NodeSet 内の出現順。
/// 参照は子の逆方向参照・親の順方向参照のどちらに記録されていてもよい
fn mandatory_children(set: &NodeSet, parent: &NodeId) -> Vec<(String, NodeId)> {
    let parent_references = set
        .find_node(parent)
        .map(|node| node.base().references.as_slice())
        .unwrap_or_default();
    set.nodes
        .iter()
        .filter(|node| is_mandatory(set, node))
        .filter_map(|node| {
            let child = node.node_id();
            let recorded_by_child = node.base().references.iter().find(|r| {
                !r.is_forward && &r.target == parent && is_child_reference(set, &r.reference_type)
            });
            let recorded_by_parent = parent_references.iter().find(|r| {
                r.is_forward && &r.target == child && is_child_reference(set, &r.reference_type)
            });
            recorded_by_child
                .or(recorded_by_parent)
                .map(|r| (r.reference_type.clone(), child.clone()))
        })
        .collect()
}

/// NodeSet 内に記録された直接の上位の型
pub(super) fn supertype(set: &NodeSet, type_id: &NodeId) -> Option<NodeId> {
    set.nodes.iter().find_map(|node| {
        node.base().references.iter().find_map(|r| {
            if !is_reference_type(set, &r.reference_type, HAS_SUBTYPE_ID) {
                None
            } else if node.node_id() == type_id && !r.is_forward {
                Some(r.target.clone())
            } else if &r.target == type_id && r.is_forward {
                Some(node.node_id().clone())
            } else {
                None
            }
        })
    })
}

/// 型と NodeSet 内の上位の型が持つ Mandatory なインスタンス宣言。同じ BrowseName なら派生側を使う
fn members(set: &NodeSet, type_id: &NodeId) -> Vec<(String, NodeId)> {
    let mut result = Vec::new();
    let mut names = HashSet::new();
    let mut visited = HashSet::new();
    let mut current = Some(type_id.clone());
    while let Some(type_id) = current.filter(|id| visited.insert(id.clone())) {
        for (reference_type, child) in mandatory_children(set, &type_id) {
            let name = set.find_node(&child).map(|n| n.base().browse_name.clone());
            if names.insert(name) {
                result.push((reference_type, child));
            }
        }
        current = supertype(set, &type_id);
    }
    result
}

fn type_definition(set: &NodeSet, node: &UANode) -> Option<NodeId> {
    node.base()
        .references
        .iter()
        .find(|r| r.is_forward && is_reference_type(set, &r.reference_type, HAS_TYPE_DEFINITION_ID))
        .map(|r| r.target.clone())
}

/// インスタンス宣言を `parent` の子として複製し、その Mandatory な子も複製する。
/// 名前・説明と属性を引き継ぎ、ModellingRule は付けない
fn copy_declaration(
    set: &mut NodeSet,
    declaration_id: &NodeId,
    reference_type: String,
    parent: &NodeId,
    copied: &mut HashSet<NodeId>,
) {
    if !copied.insert(declaration_id.clone()) {
        return;
    }
    let Some(declaration) = set.find_node(declaration_id).cloned() else {
        return;
    };
    let node_id = next_numeric_node_id(set, parent.namespace_index);
    let source = declaration.base();
    let mut base = NodeBase::new(node_id.clone(), source.browse_name.clone());
    base.display_name = source.display_name.clone();
    base.additional_display_names = source.additional_display_names.clone();
    base.description = source.description.clone();
    base.additional_descriptions = source.additional_descriptions.clone();
    base.references.push(Reference {
        reference_type,
        is_forward: false,
        target: parent.clone(),
    });
    if let Some(target) = type_definition(set, &declaration) {
        base.references.push(type_definition_reference(target));
    }
    let parent_node_id = Some(parent.clone());
    let copy = match declaration {
        UANode::Object(object) => UANode::Object(UAObject {
            base,
            parent_node_id,
            ..object
        }),
        UANode::Variable(variable) => UANode::Variable(UAVariable {
            base,
            parent_node_id,
            ..variable
        }),
        UANode::Method(method) => UANode::Method(super::UAMethod {
            base,
            parent_node_id,
            method_declaration_id: Some(declaration_id.clone()),
            ..method
        }),
        _ => return,
    };
    let children = mandatory_children(set, declaration_id);
    set.nodes.push(copy);
    for (child_reference, child) in children {
        copy_declaration(set, &child, child_reference, &node_id, copied);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Reference, UANode};

    const MANDATORY: &str = r#"<Reference ReferenceType="HasModellingRule">i=78</Reference>"#;
    const OPTIONAL: &str = r#"<Reference ReferenceType="HasModellingRule">i=80</Reference>"#;
    const PLACEHOLDER: &str = r#"<Reference ReferenceType="HasModellingRule">i=11510</Reference>"#;

    /// BoilerType とそのサブタイプ SteamBoilerType、抽象型、VariableType を持つ NodeSet
    fn types() -> NodeSet {
        let xml = format!(
            r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd" xmlns:uax="http://opcfoundation.org/UA/2008/02/Types.xsd">
  <NamespaceUris><Uri>urn:boiler</Uri></NamespaceUris>
  <Aliases><Alias Alias="Double">i=11</Alias><Alias Alias="HasComponent">i=47</Alias></Aliases>
  <UAObjectType NodeId="ns=1;i=1001" BrowseName="1:BoilerType">
    <DisplayName>BoilerType</DisplayName>
    <References>
      <Reference ReferenceType="HasSubtype" IsForward="false">i=58</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=1008</Reference>
    </References>
  </UAObjectType>
  <UAVariable NodeId="ns=1;i=1002" BrowseName="1:Temperature" ParentNodeId="ns=1;i=1001" DataType="Double" AccessLevel="3">
    <DisplayName>Temperature</DisplayName>
    <Description>Water temperature</Description>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=1001</Reference>
      <Reference ReferenceType="HasTypeDefinition">i=63</Reference>
      {MANDATORY}
    </References>
    <Value><uax:Double>20</uax:Double></Value>
  </UAVariable>
  <UAVariable NodeId="ns=1;i=1003" BrowseName="EngineeringUnits" ParentNodeId="ns=1;i=1002" DataType="i=887">
    <DisplayName>EngineeringUnits</DisplayName>
    <References>
      <Reference ReferenceType="HasProperty" IsForward="false">ns=1;i=1002</Reference>
      <Reference ReferenceType="HasTypeDefinition">i=68</Reference>
      {MANDATORY}
    </References>
  </UAVariable>
  <UAVariable NodeId="ns=1;i=1004" BrowseName="1:Note" ParentNodeId="ns=1;i=1002" DataType="String">
    <DisplayName>Note</DisplayName>
    <References>
      <Reference ReferenceType="HasProperty" IsForward="false">ns=1;i=1002</Reference>
      {OPTIONAL}
    </References>
  </UAVariable>
  <UAMethod NodeId="ns=1;i=1005" BrowseName="1:Start" ParentNodeId="ns=1;i=1001" UserExecutable="false">
    <DisplayName>Start</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=1001</Reference>
      {MANDATORY}
    </References>
  </UAMethod>
  <UAObject NodeId="ns=1;i=1006" BrowseName="1:Manual" ParentNodeId="ns=1;i=1001">
    <DisplayName>Manual</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=1001</Reference>
      {OPTIONAL}
    </References>
  </UAObject>
  <UAObject NodeId="ns=1;i=1007" BrowseName="1:&lt;Burner&gt;" ParentNodeId="ns=1;i=1001">
    <DisplayName>&lt;Burner&gt;</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=1001</Reference>
      {PLACEHOLDER}
    </References>
  </UAObject>
  <UAVariable NodeId="ns=1;i=1008" BrowseName="1:Level" DataType="Double">
    <DisplayName>Level</DisplayName>
    <References>
      <Reference ReferenceType="HasTypeDefinition">i=63</Reference>
      {MANDATORY}
    </References>
  </UAVariable>
  <UAObjectType NodeId="ns=1;i=1010" BrowseName="1:SteamBoilerType">
    <DisplayName>SteamBoilerType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">ns=1;i=1001</Reference></References>
  </UAObjectType>
  <UAVariable NodeId="ns=1;i=1011" BrowseName="1:Pressure" ParentNodeId="ns=1;i=1010" DataType="Double">
    <DisplayName>Pressure</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=1010</Reference>
      {MANDATORY}
    </References>
  </UAVariable>
  <UAVariable NodeId="ns=1;i=1012" BrowseName="1:Temperature" ParentNodeId="ns=1;i=1010" DataType="Float">
    <DisplayName>Temperature</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=1010</Reference>
      {MANDATORY}
    </References>
  </UAVariable>
  <UAObjectType NodeId="ns=1;i=1020" BrowseName="1:AbstractBoilerType" IsAbstract="true">
    <DisplayName>AbstractBoilerType</DisplayName>
  </UAObjectType>
  <UAVariableType NodeId="ns=1;i=1030" BrowseName="1:RangeType" DataType="Double" ValueRank="1" ArrayDimensions="2">
    <DisplayName>RangeType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=63</Reference></References>
    <Value><uax:Double>0.5</uax:Double></Value>
  </UAVariableType>
  <UAVariable NodeId="ns=1;i=1031" BrowseName="1:Low" ParentNodeId="ns=1;i=1030" DataType="Double">
    <DisplayName>Low</DisplayName>
    <References>
      <Reference ReferenceType="HasProperty" IsForward="false">ns=1;i=1030</Reference>
      {MANDATORY}
    </References>
  </UAVariable>
  <UAObject NodeId="ns=1;i=5000" BrowseName="1:Plant">
    <DisplayName>Plant</DisplayName>
    <References><Reference ReferenceType="Organizes" IsForward="false">i=85</Reference></References>
  </UAObject>
</UANodeSet>"#
        );
        crate::xml::read_nodeset(&xml).unwrap()
    }

    fn id(text: &str) -> NodeId {
        text.parse().unwrap()
    }

    fn name(text: &str) -> QualifiedName {
        QualifiedName::parse(text).unwrap()
    }

    fn node<'a>(set: &'a NodeSet, node_id: &NodeId) -> &'a UANode {
        set.find_node(node_id).unwrap()
    }

    fn reference(reference_type: &str, is_forward: bool, target: &str) -> Reference {
        Reference {
            reference_type: reference_type.into(),
            is_forward,
            target: id(target),
        }
    }

    /// `parent` の下に作られた子（BrowseName の文字列と NodeId）
    fn children(set: &NodeSet, parent: &NodeId) -> Vec<(String, NodeId)> {
        set.nodes
            .iter()
            .filter(|n| {
                n.base().references.iter().any(|r| {
                    !r.is_forward && &r.target == parent && r.reference_type != "HasTypeDefinition"
                })
            })
            .map(|n| (n.base().browse_name.to_string(), n.node_id().clone()))
            .collect()
    }

    fn child(set: &NodeSet, parent: &NodeId, browse_name: &str) -> NodeId {
        children(set, parent)
            .into_iter()
            .find(|(name, _)| name == browse_name)
            .unwrap_or_else(|| panic!("{browse_name} was not created"))
            .1
    }

    #[test]
    fn creates_an_object_with_its_type_definition_under_the_objects_folder() {
        let mut set = types();
        let instance = instantiate(&mut set, &id("ns=1;i=1001"), name("1:Boiler1"), None).unwrap();

        let UANode::Object(object) = node(&set, &instance) else {
            panic!("an Object was expected");
        };
        assert_eq!(instance.namespace_index, 1);
        assert_eq!(object.base.browse_name.to_string(), "1:Boiler1");
        assert_eq!(object.base.display_name.text, "Boiler1");
        assert_eq!(object.parent_node_id, None);
        assert_eq!(
            object.base.references[..2],
            [
                reference("Organizes", false, "i=85"),
                reference("HasTypeDefinition", true, "ns=1;i=1001"),
            ]
        );
    }

    #[test]
    fn copies_only_mandatory_instance_declarations_with_their_mandatory_children() {
        let mut set = types();
        let before = set.nodes.len();
        let instance = instantiate(&mut set, &id("ns=1;i=1001"), name("1:Boiler1"), None).unwrap();

        let names: Vec<_> = children(&set, &instance)
            .into_iter()
            .map(|(n, _)| n)
            .collect();
        assert_eq!(names, ["1:Temperature", "1:Start", "1:Level"]);
        let temperature = child(&set, &instance, "1:Temperature");
        let units: Vec<_> = children(&set, &temperature)
            .into_iter()
            .map(|(n, _)| n)
            .collect();
        assert_eq!(units, ["EngineeringUnits"]);
        // インスタンス、Temperature、EngineeringUnits、Start、Level
        assert_eq!(set.nodes.len(), before + 5);
    }

    #[test]
    fn copies_the_attributes_and_type_definitions_of_declarations() {
        let mut set = types();
        let instance = instantiate(&mut set, &id("ns=1;i=1001"), name("1:Boiler1"), None).unwrap();

        let temperature = child(&set, &instance, "1:Temperature");
        let UANode::Variable(var) = node(&set, &temperature) else {
            panic!("a Variable was expected");
        };
        assert_ne!(temperature, id("ns=1;i=1002"));
        assert_eq!(var.parent_node_id, Some(instance.clone()));
        assert_eq!(var.data_type, "Double");
        assert_eq!(var.access_level, 3);
        assert_eq!(
            var.value.as_deref().map(str::trim),
            Some("<uax:Double>20</uax:Double>")
        );
        assert_eq!(
            var.base.description.as_ref().unwrap().text,
            "Water temperature"
        );
        assert_eq!(
            var.base.references,
            [
                reference("HasComponent", false, &instance.to_string()),
                reference("HasTypeDefinition", true, "i=63"),
            ],
            "the modelling rule is not copied"
        );

        let start = child(&set, &instance, "1:Start");
        let UANode::Method(method) = node(&set, &start) else {
            panic!("a Method was expected");
        };
        assert_eq!(method.method_declaration_id, Some(id("ns=1;i=1005")));

        // 型が前方参照で記録している宣言も複製する
        let level = child(&set, &instance, "1:Level");
        assert!(matches!(node(&set, &level), UANode::Variable(_)));
    }

    #[test]
    fn inherits_members_of_supertypes_in_the_nodeset_with_the_subtype_overriding() {
        let mut set = types();
        let instance = instantiate(&mut set, &id("ns=1;i=1010"), name("1:Steam"), None).unwrap();

        let names: Vec<_> = children(&set, &instance)
            .into_iter()
            .map(|(n, _)| n)
            .collect();
        assert_eq!(names, ["1:Pressure", "1:Temperature", "1:Start", "1:Level"]);
        let temperature = child(&set, &instance, "1:Temperature");
        let UANode::Variable(var) = node(&set, &temperature) else {
            panic!("a Variable was expected");
        };
        assert_eq!(var.data_type, "Float", "the subtype's declaration wins");
    }

    #[test]
    fn creates_a_variable_from_a_variable_type() {
        let mut set = types();
        let instance = instantiate(&mut set, &id("ns=1;i=1030"), name("1:Range"), None).unwrap();

        let UANode::Variable(var) = node(&set, &instance) else {
            panic!("a Variable was expected");
        };
        assert_eq!(var.data_type, "Double");
        assert_eq!(var.value_rank, 1);
        assert_eq!(var.array_dimensions.as_deref(), Some("2"));
        assert_eq!(
            var.value.as_deref().map(str::trim),
            Some("<uax:Double>0.5</uax:Double>")
        );
        assert!(var
            .base
            .references
            .contains(&reference("HasTypeDefinition", true, "ns=1;i=1030")));
        let names: Vec<_> = children(&set, &instance)
            .into_iter()
            .map(|(n, _)| n)
            .collect();
        assert_eq!(names, ["1:Low"]);
    }

    #[test]
    fn places_the_instance_under_the_given_parent() {
        let mut set = types();
        let parent = ParentLink {
            node_id: id("ns=1;i=5000"),
            reference_type: "HasComponent".into(),
        };
        let instance = instantiate(
            &mut set,
            &id("ns=1;i=1001"),
            name("1:Boiler2"),
            Some(parent),
        )
        .unwrap();
        let UANode::Object(object) = node(&set, &instance) else {
            panic!("an Object was expected");
        };
        assert_eq!(object.parent_node_id, Some(id("ns=1;i=5000")));
        assert_eq!(
            object.base.references[0],
            reference("HasComponent", false, "ns=1;i=5000")
        );
    }

    #[test]
    fn gives_every_new_node_its_own_id() {
        let mut set = types();
        instantiate(&mut set, &id("ns=1;i=1001"), name("1:A"), None).unwrap();
        instantiate(&mut set, &id("ns=1;i=1001"), name("1:B"), None).unwrap();
        let mut ids: Vec<_> = set.nodes.iter().map(|n| n.node_id().clone()).collect();
        let count = ids.len();
        ids.sort_by_key(|id| id.to_string());
        ids.dedup();
        assert_eq!(ids.len(), count);
    }

    #[test]
    fn rejects_what_cannot_be_instantiated() {
        let mut set = types();
        let original = set.clone();
        assert_eq!(
            instantiate(&mut set, &id("ns=1;i=9999"), name("1:X"), None),
            Err(EditError::NodeNotFound(id("ns=1;i=9999")))
        );
        assert_eq!(
            instantiate(&mut set, &id("ns=1;i=5000"), name("1:X"), None),
            Err(EditError::NotAType(id("ns=1;i=5000")))
        );
        assert_eq!(
            instantiate(&mut set, &id("ns=1;i=1020"), name("1:X"), None),
            Err(EditError::AbstractType(id("ns=1;i=1020")))
        );
        let missing = ParentLink {
            node_id: id("ns=1;i=777"),
            reference_type: "HasComponent".into(),
        };
        assert_eq!(
            instantiate(&mut set, &id("ns=1;i=1001"), name("1:X"), Some(missing)),
            Err(EditError::ParentNotFound(id("ns=1;i=777")))
        );
        assert_eq!(set, original);
    }
}
