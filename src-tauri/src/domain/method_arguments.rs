//! Method の引数（InputArguments / OutputArguments プロパティ）の参照と編集

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::editor::{
    delete_node, next_numeric_node_id, normalize_array_dimensions, ns0, same_reference_type,
    EditError, MIN_VALUE_RANK,
};
use super::{
    defaults, Argument, NodeBase, NodeId, NodeSet, QualifiedName, Reference, UANode, UAVariable,
};
use crate::xml::argument::{arguments_from_value, arguments_value_xml};
use crate::xml::variant::SCALAR_TYPES;

/// 参照型と標準ノード（ns=0 の数値 NodeId）
const HAS_PROPERTY: &str = "HasProperty";
const HAS_TYPE_DEFINITION: &str = "HasTypeDefinition";
const HAS_MODELLING_RULE: &str = "HasModellingRule";
const HAS_PROPERTY_ID: u32 = 46;
const HAS_MODELLING_RULE_ID: u32 = 37;
const PROPERTY_TYPE_ID: u32 = 68;
const MANDATORY_ID: u32 = 78;
const ARGUMENT_ID: u32 = 296;
/// 引数のプロパティは Argument の 1 次元配列
const ARGUMENTS_VALUE_RANK: i32 = 1;

/// 引数の向き。プロパティの BrowseName（ns=0）を決める
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ArgumentDirection {
    Input,
    Output,
}

impl ArgumentDirection {
    fn browse_name(self) -> QualifiedName {
        let name = match self {
            ArgumentDirection::Input => "InputArguments",
            ArgumentDirection::Output => "OutputArguments",
        };
        QualifiedName::new(0, name)
    }
}

/// Method の引数。プロパティが無ければ空、値を読めなければ `None`
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MethodArguments {
    pub input: Option<Vec<Argument>>,
    pub output: Option<Vec<Argument>>,
}

/// `method` の引数を読む
pub fn method_arguments(set: &NodeSet, method: &NodeId) -> MethodArguments {
    let read = |direction| match property(set, method, direction) {
        Some((_, var)) => arguments_from_value(var.value.as_deref().unwrap_or_default()),
        None => Some(Vec::new()),
    };
    MethodArguments {
        input: read(ArgumentDirection::Input),
        output: read(ArgumentDirection::Output),
    }
}

/// `method` の `direction` の引数を置き換える。プロパティが無ければ作り、引数が無くなれば削除する
pub(super) fn update_method_arguments(
    set: &mut NodeSet,
    method: &NodeId,
    direction: ArgumentDirection,
    arguments: Vec<Argument>,
) -> Result<(), EditError> {
    let Some(node) = set.find_node(method) else {
        return Err(EditError::NodeNotFound(method.clone()));
    };
    let UANode::Method(method_node) = node else {
        return Err(EditError::NotAMethod(method.clone()));
    };
    let is_declaration =
        method_node.base.references.iter().any(|r| {
            r.is_forward && is_reference_type(set, &r.reference_type, HAS_MODELLING_RULE_ID)
        });
    let arguments = normalize_arguments(set, arguments)?;
    let existing =
        property(set, method, direction).map(|(index, var)| (index, var.base.node_id.clone()));

    match existing {
        Some((_, property_id)) if arguments.is_empty() => delete_node(set, &property_id),
        None if arguments.is_empty() => Ok(()),
        Some((index, _)) => {
            if let UANode::Variable(var) = &mut set.nodes[index] {
                var.value_rank = ARGUMENTS_VALUE_RANK;
                var.array_dimensions = Some(arguments.len().to_string());
                var.value = Some(arguments_value_xml(&arguments));
            }
            Ok(())
        }
        None => {
            let property = new_property(set, method, direction, &arguments, is_declaration);
            set.nodes.push(UANode::Variable(property));
            Ok(())
        }
    }
}

fn is_reference_type(set: &NodeSet, reference_type: &str, id: u32) -> bool {
    same_reference_type(set, reference_type, &ns0(id).to_string())
}

/// `method` の `direction` の引数プロパティ（位置, ノード）。
/// HasProperty は子の逆方向参照・Method の順方向参照のどちらに記録されていてもよい
fn property<'a>(
    set: &'a NodeSet,
    method: &NodeId,
    direction: ArgumentDirection,
) -> Option<(usize, &'a UAVariable)> {
    let name = direction.browse_name();
    let method_references = set
        .find_node(method)
        .map(|node| node.base().references.as_slice())
        .unwrap_or_default();
    let is_property =
        |reference: &Reference| is_reference_type(set, &reference.reference_type, HAS_PROPERTY_ID);
    set.nodes.iter().enumerate().find_map(|(index, node)| {
        let UANode::Variable(var) = node else {
            return None;
        };
        let recorded_by_child = var
            .base
            .references
            .iter()
            .any(|r| !r.is_forward && &r.target == method && is_property(r));
        let recorded_by_method = method_references
            .iter()
            .any(|r| r.is_forward && r.target == var.base.node_id && is_property(r));
        (var.base.browse_name == name && (recorded_by_child || recorded_by_method))
            .then_some((index, var))
    })
}

/// 名前・DataType などを検証し、保存する形（前後の空白なし、DataType は NodeId 文字列）にそろえる
fn normalize_arguments(
    set: &NodeSet,
    arguments: Vec<Argument>,
) -> Result<Vec<Argument>, EditError> {
    let mut names = HashSet::new();
    arguments
        .into_iter()
        .map(|argument| {
            let name = argument.name.trim().to_string();
            if name.is_empty() {
                return Err(EditError::EmptyArgumentName);
            }
            if !names.insert(name.clone()) {
                return Err(EditError::DuplicateArgumentName(name));
            }
            if argument.value_rank < MIN_VALUE_RANK {
                return Err(EditError::InvalidValueRank(argument.value_rank));
            }
            Ok(Argument {
                name,
                data_type: data_type_id(set, &argument.data_type)?.to_string(),
                value_rank: argument.value_rank,
                array_dimensions: normalize_array_dimensions(argument.array_dimensions)?,
                description: argument.description.filter(|d| !d.text.trim().is_empty()),
            })
        })
        .collect()
}

/// DataType（Alias・NodeId 文字列・組み込み型名）の NodeId
fn data_type_id(set: &NodeSet, data_type: &str) -> Result<NodeId, EditError> {
    let data_type = data_type.trim();
    if data_type.is_empty() {
        return Err(EditError::EmptyDataType);
    }
    set.resolve_node_id(data_type).or_else(|_| {
        SCALAR_TYPES
            .iter()
            .find(|(_, name)| *name == data_type)
            .map(|(id, _)| ns0(*id))
            .ok_or_else(|| EditError::InvalidDataType(data_type.to_string()))
    })
}

/// 引数のプロパティを新しく作る。インスタンス宣言の Method なら Mandatory にする
fn new_property(
    set: &NodeSet,
    method: &NodeId,
    direction: ArgumentDirection,
    arguments: &[Argument],
    is_declaration: bool,
) -> UAVariable {
    let node_id = next_numeric_node_id(set, method.namespace_index);
    let mut base = NodeBase::new(node_id, direction.browse_name());
    base.references = vec![
        Reference {
            reference_type: HAS_PROPERTY.into(),
            is_forward: false,
            target: method.clone(),
        },
        Reference {
            reference_type: HAS_TYPE_DEFINITION.into(),
            is_forward: true,
            target: ns0(PROPERTY_TYPE_ID),
        },
    ];
    if is_declaration {
        base.references.push(Reference {
            reference_type: HAS_MODELLING_RULE.into(),
            is_forward: true,
            target: ns0(MANDATORY_ID),
        });
    }
    // NodeSet に Argument の Alias があればそれを使う
    let argument_type = ns0(ARGUMENT_ID);
    let data_type = set
        .aliases
        .iter()
        .find(|alias| alias.node_id == argument_type)
        .map(|alias| alias.alias.clone())
        .unwrap_or_else(|| argument_type.to_string());
    UAVariable {
        base,
        parent_node_id: Some(method.clone()),
        data_type,
        value_rank: ARGUMENTS_VALUE_RANK,
        array_dimensions: Some(arguments.len().to_string()),
        access_level: defaults::ACCESS_LEVEL,
        user_access_level: defaults::ACCESS_LEVEL,
        historizing: false,
        value: Some(arguments_value_xml(arguments)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{LocalizedText, QualifiedName, Reference, UANode, UAVariable};
    use crate::xml::argument::arguments_value_xml;

    /// 引数のある Method（InputArguments は子側、OutputArguments は親側に参照を記録）と、
    /// 引数の無い Method、値を読めない InputArguments を持つ Method
    const XML: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd" xmlns:uax="http://opcfoundation.org/UA/2008/02/Types.xsd">
  <NamespaceUris><Uri>urn:pump</Uri></NamespaceUris>
  <Aliases><Alias Alias="Argument">i=296</Alias><Alias Alias="Double">i=11</Alias><Alias Alias="HasProperty">i=46</Alias></Aliases>
  <UAObjectType NodeId="ns=1;i=1" BrowseName="1:PumpType">
    <DisplayName>PumpType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=58</Reference></References>
  </UAObjectType>
  <UAMethod NodeId="ns=1;i=10" BrowseName="1:SetSpeed" ParentNodeId="ns=1;i=1">
    <DisplayName>SetSpeed</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=1</Reference>
      <Reference ReferenceType="HasModellingRule">i=78</Reference>
      <Reference ReferenceType="i=46">ns=1;i=12</Reference>
    </References>
  </UAMethod>
  <UAVariable NodeId="ns=1;i=11" BrowseName="InputArguments" ParentNodeId="ns=1;i=10" DataType="Argument" ValueRank="1" ArrayDimensions="1">
    <DisplayName>InputArguments</DisplayName>
    <References>
      <Reference ReferenceType="HasProperty" IsForward="false">ns=1;i=10</Reference>
      <Reference ReferenceType="HasTypeDefinition">i=68</Reference>
    </References>
    <Value>
      <uax:ListOfExtensionObject>
        <uax:ExtensionObject><uax:Body><uax:Argument>
          <uax:Name>Speed</uax:Name><uax:DataType><uax:Identifier>i=11</uax:Identifier></uax:DataType>
        </uax:Argument></uax:Body></uax:ExtensionObject>
      </uax:ListOfExtensionObject>
    </Value>
  </UAVariable>
  <UAVariable NodeId="ns=1;i=12" BrowseName="OutputArguments" ParentNodeId="ns=1;i=10" DataType="Argument" ValueRank="1">
    <DisplayName>OutputArguments</DisplayName>
  </UAVariable>
  <UAVariable NodeId="ns=1;i=13" BrowseName="1:InputArguments" ParentNodeId="ns=1;i=10" DataType="String">
    <DisplayName>Not the property (namespace 1)</DisplayName>
    <References><Reference ReferenceType="HasProperty" IsForward="false">ns=1;i=10</Reference></References>
  </UAVariable>
  <UAMethod NodeId="ns=1;i=20" BrowseName="1:Stop">
    <DisplayName>Stop</DisplayName>
  </UAMethod>
  <UAMethod NodeId="ns=1;i=30" BrowseName="1:Calibrate">
    <DisplayName>Calibrate</DisplayName>
  </UAMethod>
  <UAVariable NodeId="ns=1;i=31" BrowseName="InputArguments" ParentNodeId="ns=1;i=30" DataType="Argument" ValueRank="1">
    <DisplayName>InputArguments</DisplayName>
    <References><Reference ReferenceType="HasProperty" IsForward="false">ns=1;i=30</Reference></References>
    <Value><uax:ListOfExtensionObject><uax:ExtensionObject><uax:Body><uax:Range/></uax:Body></uax:ExtensionObject></uax:ListOfExtensionObject></Value>
  </UAVariable>
</UANodeSet>"#;

    fn set() -> NodeSet {
        crate::xml::read_nodeset(XML).unwrap()
    }

    fn id(raw: &str) -> NodeId {
        raw.parse().unwrap()
    }

    fn variable<'a>(set: &'a NodeSet, raw: &str) -> &'a UAVariable {
        match set.find_node(&id(raw)) {
            Some(UANode::Variable(var)) => var,
            other => panic!("{raw} is not a Variable: {other:?}"),
        }
    }

    #[test]
    fn reads_the_arguments_of_a_method() {
        let set = set();
        assert_eq!(
            method_arguments(&set, &id("ns=1;i=10")),
            MethodArguments {
                input: Some(vec![Argument::new("Speed", "i=11")]),
                // 親側の HasProperty（NodeId 表記）でつながったプロパティ。値が無ければ引数なし
                output: Some(vec![]),
            }
        );
        assert_eq!(
            method_arguments(&set, &id("ns=1;i=20")),
            MethodArguments {
                input: Some(vec![]),
                output: Some(vec![]),
            }
        );
        assert_eq!(
            method_arguments(&set, &id("ns=1;i=30")).input,
            None,
            "a value that is not a list of Arguments cannot be read"
        );
    }

    #[test]
    fn replaces_the_arguments_of_an_existing_property() {
        let mut set = set();
        let mut level = Argument::new(" Level ", "Double");
        level.value_rank = 1;
        level.array_dimensions = Some(" 3 ".into());
        level.description = Some(LocalizedText::new("Target levels"));
        let arguments = vec![Argument::new("Speed", "i=11"), level];
        update_method_arguments(
            &mut set,
            &id("ns=1;i=10"),
            ArgumentDirection::Input,
            arguments,
        )
        .unwrap();

        let mut expected_level = Argument::new("Level", "i=11");
        expected_level.value_rank = 1;
        expected_level.array_dimensions = Some("3".into());
        expected_level.description = Some(LocalizedText::new("Target levels"));
        let expected = vec![Argument::new("Speed", "i=11"), expected_level];
        let property = variable(&set, "ns=1;i=11");
        assert_eq!(
            property.value.as_deref(),
            Some(arguments_value_xml(&expected).as_str())
        );
        assert_eq!(property.value_rank, 1);
        assert_eq!(property.array_dimensions.as_deref(), Some("2"));
        assert_eq!(
            method_arguments(&set, &id("ns=1;i=10")).input,
            Some(expected)
        );
    }

    #[test]
    fn creates_the_property_for_the_first_argument() {
        let mut set = set();
        update_method_arguments(
            &mut set,
            &id("ns=1;i=10"),
            ArgumentDirection::Output,
            vec![],
        )
        .unwrap();
        assert!(
            set.find_node(&id("ns=1;i=12")).is_none(),
            "no arguments, no property"
        );
        assert!(
            set.find_node(&id("ns=1;i=10"))
                .unwrap()
                .base()
                .references
                .iter()
                .all(|r| r.target != id("ns=1;i=12")),
            "references to the removed property are removed"
        );

        let arguments = vec![Argument::new("Result", "Boolean")];
        update_method_arguments(
            &mut set,
            &id("ns=1;i=10"),
            ArgumentDirection::Output,
            arguments,
        )
        .unwrap();
        let created = variable(&set, "ns=1;i=32");
        assert_eq!(
            created.base.browse_name,
            QualifiedName::new(0, "OutputArguments")
        );
        assert_eq!(created.base.display_name.text, "OutputArguments");
        assert_eq!(created.parent_node_id, Some(id("ns=1;i=10")));
        assert_eq!(created.data_type, "Argument", "the NodeSet's alias is used");
        assert_eq!(created.value_rank, 1);
        assert_eq!(created.array_dimensions.as_deref(), Some("1"));
        assert_eq!(
            created.base.references,
            [
                Reference {
                    reference_type: "HasProperty".into(),
                    is_forward: false,
                    target: id("ns=1;i=10"),
                },
                Reference {
                    reference_type: "HasTypeDefinition".into(),
                    is_forward: true,
                    target: id("i=68"),
                },
                // インスタンス宣言の Method の引数は Mandatory
                Reference {
                    reference_type: "HasModellingRule".into(),
                    is_forward: true,
                    target: id("i=78"),
                },
            ]
        );
        assert_eq!(
            method_arguments(&set, &id("ns=1;i=10")).output,
            Some(vec![Argument::new("Result", "i=1")])
        );
    }

    #[test]
    fn a_property_of_a_method_without_modelling_rule_has_none() {
        let mut set = set();
        set.aliases.clear();
        update_method_arguments(
            &mut set,
            &id("ns=1;i=20"),
            ArgumentDirection::Input,
            vec![Argument::new("Force", "ns=1;s=Force")],
        )
        .unwrap();
        let created = variable(&set, "ns=1;i=32");
        assert_eq!(
            created.base.browse_name,
            QualifiedName::new(0, "InputArguments")
        );
        assert_eq!(
            created.data_type, "i=296",
            "without an alias the NodeId is written"
        );
        assert_eq!(created.base.references.len(), 2);
        assert_eq!(
            method_arguments(&set, &id("ns=1;i=20")).input,
            Some(vec![Argument::new("Force", "ns=1;s=Force")])
        );
        // 引数が無いまま空にしても何も変わらない
        let before = set.clone();
        update_method_arguments(
            &mut set,
            &id("ns=1;i=20"),
            ArgumentDirection::Output,
            vec![],
        )
        .unwrap();
        assert_eq!(set, before);
    }

    #[test]
    fn rejects_invalid_arguments() {
        let method = id("ns=1;i=10");
        let with = |change: fn(&mut Argument)| {
            let mut argument = Argument::new("Speed", "Double");
            change(&mut argument);
            vec![argument]
        };
        let cases = [
            (with(|a| a.name = "  ".into()), EditError::EmptyArgumentName),
            (
                vec![
                    Argument::new("Speed", "Double"),
                    Argument::new(" Speed", "i=6"),
                ],
                EditError::DuplicateArgumentName("Speed".into()),
            ),
            (with(|a| a.data_type = " ".into()), EditError::EmptyDataType),
            (
                with(|a| a.data_type = "Speedy".into()),
                EditError::InvalidDataType("Speedy".into()),
            ),
            (with(|a| a.value_rank = -4), EditError::InvalidValueRank(-4)),
            (
                with(|a| a.array_dimensions = Some("x".into())),
                EditError::InvalidArrayDimensions("x".into()),
            ),
        ];
        for (arguments, expected) in cases {
            let mut set = set();
            let before = set.clone();
            assert_eq!(
                update_method_arguments(&mut set, &method, ArgumentDirection::Input, arguments),
                Err(expected)
            );
            assert_eq!(set, before);
        }

        let mut set = set();
        assert_eq!(
            update_method_arguments(&mut set, &id("ns=1;i=99"), ArgumentDirection::Input, vec![]),
            Err(EditError::NodeNotFound(id("ns=1;i=99")))
        );
        assert_eq!(
            update_method_arguments(&mut set, &id("ns=1;i=1"), ArgumentDirection::Input, vec![]),
            Err(EditError::NotAMethod(id("ns=1;i=1")))
        );
    }

    #[test]
    fn blank_descriptions_and_dimensions_are_dropped() {
        let mut set = set();
        let mut argument = Argument::new("Speed", "Double");
        argument.description = Some(LocalizedText::new(" "));
        argument.array_dimensions = Some("".into());
        update_method_arguments(
            &mut set,
            &id("ns=1;i=10"),
            ArgumentDirection::Input,
            vec![argument],
        )
        .unwrap();
        assert_eq!(
            method_arguments(&set, &id("ns=1;i=10")).input,
            Some(vec![Argument::new("Speed", "i=11")])
        );
    }

    #[test]
    fn deserializes_directions_and_serializes_unreadable_lists_as_null() {
        let direction: ArgumentDirection = serde_json::from_str("\"output\"").unwrap();
        assert_eq!(direction, ArgumentDirection::Output);
        let json = serde_json::to_value(MethodArguments {
            input: None,
            output: Some(vec![]),
        })
        .unwrap();
        assert_eq!(json, serde_json::json!({"input": null, "output": []}));
    }
}
