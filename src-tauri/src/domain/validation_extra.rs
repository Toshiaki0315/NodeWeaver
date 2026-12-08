//! 設計の食い違いを見つける検証（型の宣言とインスタンスの不一致、Value と DataType の不一致、
//! 範囲の上下の逆転、型の子の ModellingRule の欠落）

use std::collections::HashMap;

use super::{Model, ValidationIssue};
use crate::domain::method_arguments::data_type_id;
use crate::domain::standard_ids::ENUMERATION_ID;
use crate::domain::state_machine::{STATE_TYPE_IDS, TRANSITION_TYPE_IDS};
use crate::domain::value::SCALAR_SUBTYPES;
use crate::domain::{NodeId, QualifiedName, UANode, UAVariable};
use crate::xml::eu::range_from_value;

/// 基本モデルの組み込み型（ns=0 の数値 NodeId 1〜23）の名前。Value の要素名でもある
const BUILT_IN_NAMES: [&str; 23] = [
    "Boolean",
    "SByte",
    "Byte",
    "Int16",
    "UInt16",
    "Int32",
    "UInt32",
    "Int64",
    "UInt64",
    "Float",
    "Double",
    "String",
    "DateTime",
    "Guid",
    "ByteString",
    "XmlElement",
    "NodeId",
    "ExpandedNodeId",
    "StatusCode",
    "QualifiedName",
    "LocalizedText",
    "ExtensionObject",
    "DataValue",
];
const BASE_DATA_TYPE_ID: u32 = 24;
const NUMBER_ID: u32 = 26;
const INTEGER_ID: u32 = 27;
const UINTEGER_ID: u32 = 28;
const DECIMAL_ID: u32 = 50;
const DEFAULT_INSTANCE_BROWSE_NAME: &str = "DefaultInstanceBrowseName";
/// 上位の型をたどる回数の上限（循環した継承で止まらなくならないように）
const MAX_DEPTH: usize = 64;

/// 基本モデルの DataType（ns=0 の数値 NodeId）の直接の上位の型。知らない型は `None`
fn standard_supertype(id: u32) -> Option<u32> {
    match id {
        2 | 4 | 6 | 8 => Some(INTEGER_ID),
        3 | 5 | 7 | 9 => Some(UINTEGER_ID),
        10 | 11 | INTEGER_ID | UINTEGER_ID | DECIMAL_ID => Some(NUMBER_ID),
        1 | 12..=23 | 25 | NUMBER_ID | ENUMERATION_ID => Some(BASE_DATA_TYPE_ID),
        _ => SCALAR_SUBTYPES
            .iter()
            .find(|(subtype, _)| *subtype == id)
            .and_then(|(_, name)| BUILT_IN_NAMES.iter().position(|built_in| built_in == name))
            .map(|position| position as u32 + 1),
    }
}

fn ns0_number(id: &NodeId) -> Option<u32> {
    match id {
        NodeId {
            namespace_index: 0,
            identifier: crate::domain::Identifier::Numeric(number),
        } => Some(*number),
        _ => None,
    }
}

impl Model<'_> {
    /// DataType の直接の上位の型（NodeSet 内の HasSubtype、または基本モデルの知っている継承）
    fn data_supertype(&self, id: &NodeId) -> Option<NodeId> {
        match ns0_number(id) {
            Some(number) => standard_supertype(number).map(|parent| NodeId::numeric(0, parent)),
            None => self.supertypes.get(id).map(|parent| (*parent).clone()),
        }
    }

    /// DataType とその上位の型（派生側から）。BaseDataType までたどれたら完全（`true`）
    fn data_type_chain(&self, id: NodeId) -> (Vec<NodeId>, bool) {
        let mut chain = vec![id];
        while chain.len() < MAX_DEPTH {
            let last = &chain[chain.len() - 1];
            if ns0_number(last) == Some(BASE_DATA_TYPE_ID) {
                return (chain, true);
            }
            match self.data_supertype(last) {
                Some(parent) => chain.push(parent),
                None => break,
            }
        }
        (chain, false)
    }

    /// DataType の値を書く Value の要素名（配列の `ListOf` を除く）。決まらなければ `None`
    fn value_element(&self, data_type: &str) -> Option<&'static str> {
        let (chain, _) = self.data_type_chain(data_type_id(self.set, data_type).ok()?);
        chain.iter().find_map(|id| match ns0_number(id)? {
            ENUMERATION_ID => Some("Int32"),
            number @ 1..=23 => Some(BUILT_IN_NAMES[number as usize - 1]),
            _ => None,
        })
    }

    /// 型 `type_id` と（NodeSet 内の）上位の型が宣言している Variable（BrowseName ごとに派生側のもの）
    fn declared_variables(&self, type_id: &NodeId) -> HashMap<&QualifiedName, &UAVariable> {
        let mut declared = HashMap::new();
        let mut current = Some(type_id);
        let mut depth = 0;
        while let Some(id) = current.filter(|_| depth < MAX_DEPTH) {
            for child in self.children(id).filter_map(|child| self.find(child)) {
                if let UANode::Variable(variable) = child {
                    declared
                        .entry(&variable.base.browse_name)
                        .or_insert(variable);
                }
            }
            current = self.supertypes.get(id).copied();
            depth += 1;
        }
        declared
    }
}

/// インスタンスの ValueRank `actual` が、宣言の ValueRank `declared` の範囲にあるか
fn value_rank_fits(declared: i32, actual: i32) -> bool {
    match declared {
        -2 => true,
        -3 => actual == -1 || actual == 1,
        0 => actual >= 1,
        _ => declared == actual,
    }
}

/// インスタンス（または下位の型）の Variable の DataType・ValueRank が、型の宣言と合わないもの
fn declaration_mismatches(model: &Model) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    for parent in &model.parents {
        let Some(node) = model.find(parent) else {
            continue;
        };
        let declaring_type = match node {
            UANode::Object(_) | UANode::Variable(_) => model.type_definition(node),
            UANode::ObjectType(_) | UANode::VariableType(_) => {
                model.supertypes.get(node.node_id()).copied()
            }
            _ => None,
        };
        let Some(declaring_type) = declaring_type else {
            continue;
        };
        let declared = model.declared_variables(declaring_type);
        for child in model.children(parent).filter_map(|child| model.find(child)) {
            let UANode::Variable(variable) = child else {
                continue;
            };
            let Some(declaration) = declared.get(&variable.base.browse_name) else {
                continue;
            };
            let mut mismatch = |attribute: &str, expected: String, actual: String| {
                issues.push(ValidationIssue::DeclarationMismatch {
                    node_id: variable.base.node_id.clone(),
                    declaration: declaration.base.node_id.clone(),
                    attribute: attribute.into(),
                    expected,
                    actual,
                });
            };
            if !model.data_type_fits(&declaration.data_type, &variable.data_type) {
                mismatch(
                    "DataType",
                    declaration.data_type.clone(),
                    variable.data_type.clone(),
                );
            }
            if !value_rank_fits(declaration.value_rank, variable.value_rank) {
                mismatch(
                    "ValueRank",
                    declaration.value_rank.to_string(),
                    variable.value_rank.to_string(),
                );
            }
        }
    }
    issues
}

impl Model<'_> {
    /// DataType `actual` が `declared` と同じか、その下位の型か。
    /// 継承を BaseDataType までたどれないとき（知らない型）は合うものとみなす
    fn data_type_fits(&self, declared: &str, actual: &str) -> bool {
        let (Ok(declared), Ok(actual)) = (
            data_type_id(self.set, declared),
            data_type_id(self.set, actual),
        ) else {
            return true;
        };
        let (chain, complete) = self.data_type_chain(actual);
        !complete || chain.contains(&declared)
    }
}

/// Value の最初の要素の名前（名前空間の接頭辞を除く）
fn value_root(raw: &str) -> Option<&str> {
    let rest = raw.trim_start().strip_prefix('<')?;
    let name = rest
        .split(|c: char| c.is_whitespace() || c == '>' || c == '/')
        .next()?;
    let local = name.rsplit(':').next()?;
    (!local.is_empty() && !local.starts_with(['?', '!'])).then_some(local)
}

/// Variable・VariableType の Value が、DataType の値の書き方と合わないもの
fn value_type_mismatch(model: &Model, node: &UANode) -> Option<ValidationIssue> {
    let (data_type, value) = match node {
        UANode::Variable(variable) => (&variable.data_type, variable.value.as_deref()?),
        UANode::VariableType(variable_type) => {
            (&variable_type.data_type, variable_type.value.as_deref()?)
        }
        _ => return None,
    };
    let root = value_root(value)?;
    let value_type = root.strip_prefix("ListOf").unwrap_or(root);
    if value_type == "Matrix" {
        return None;
    }
    let expected = model.value_element(data_type)?;
    (expected != value_type).then(|| ValidationIssue::ValueTypeMismatch {
        node_id: node.node_id().clone(),
        data_type: data_type.clone(),
        value_type: value_type.to_string(),
    })
}

/// 下限が上限より大きい Range の値（EURange・InstrumentRange など）
fn invalid_range(node: &UANode) -> Option<ValidationIssue> {
    let UANode::Variable(variable) = node else {
        return None;
    };
    let range = range_from_value(variable.value.as_deref()?)?;
    (range.low > range.high).then(|| ValidationIssue::InvalidRange {
        node_id: node.node_id().clone(),
        low: range.low.to_string(),
        high: range.high.to_string(),
    })
}

/// 型（ObjectType・VariableType）やインスタンス宣言の子で、ModellingRule が無いもの。
/// 型そのものの情報である DefaultInstanceBrowseName と、ステートマシンの State・Transition は除く
fn missing_modelling_rules(model: &Model) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    for parent in &model.parents {
        let Some(node) = model.find(parent) else {
            continue;
        };
        let declares = matches!(node, UANode::ObjectType(_) | UANode::VariableType(_))
            || model.modelling_rule(node).is_some();
        if !declares {
            continue;
        }
        for child in model.children(parent).filter_map(|child| model.find(child)) {
            let is_instance = matches!(
                child,
                UANode::Object(_) | UANode::Variable(_) | UANode::Method(_)
            );
            let name = &child.base().browse_name;
            let is_type_information =
                name.namespace_index == 0 && name.name == DEFAULT_INSTANCE_BROWSE_NAME;
            // ステートマシンの State・Transition は型の一部で、インスタンスには作られない
            let is_state_machine_element = model.type_definition(child).is_some_and(|kind| {
                STATE_TYPE_IDS
                    .iter()
                    .chain(&TRANSITION_TYPE_IDS)
                    .any(|id| *kind == NodeId::numeric(0, *id))
            });
            if is_instance
                && !is_type_information
                && !is_state_machine_element
                && model.modelling_rule(child).is_none()
            {
                issues.push(ValidationIssue::MissingModellingRule {
                    node_id: child.node_id().clone(),
                    parent: (*parent).clone(),
                });
            }
        }
    }
    issues
}

/// 設計の食い違い。宣言との不一致（親順）、ノードごとの Value・Range（ノード順）、
/// ModellingRule の欠落（親順）の順
pub(super) fn design_issues(model: &Model) -> Vec<ValidationIssue> {
    let mut issues = declaration_mismatches(model);
    for node in &model.set.nodes {
        issues.extend(value_type_mismatch(model, node));
        issues.extend(invalid_range(node));
    }
    issues.extend(missing_modelling_rules(model));
    issues
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::validate;
    use crate::xml::read_nodeset;

    fn issues(nodes: &str) -> Vec<ValidationIssue> {
        let xml = format!(
            r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd"
  xmlns:uax="http://opcfoundation.org/UA/2008/02/Types.xsd">
  <NamespaceUris><Uri>urn:vendor</Uri></NamespaceUris>
  <Aliases>
    <Alias Alias="Double">i=11</Alias>
    <Alias Alias="Int32">i=6</Alias>
    <Alias Alias="String">i=12</Alias>
    <Alias Alias="HasModellingRule">i=37</Alias>
    <Alias Alias="HasTypeDefinition">i=40</Alias>
    <Alias Alias="HasSubtype">i=45</Alias>
    <Alias Alias="HasProperty">i=46</Alias>
    <Alias Alias="HasComponent">i=47</Alias>
  </Aliases>
  {nodes}
</UANodeSet>"#
        );
        validate(&read_nodeset(&xml).unwrap())
    }

    fn id(value: u32) -> NodeId {
        NodeId::numeric(1, value)
    }

    /// PumpType（Speed: Number のスカラー、Tags: String の配列）と、そのインスタンス Pump。
    /// `speed`・`tags` はインスタンスの Speed・Tags の属性
    fn pump(speed: &str, tags: &str) -> String {
        format!(
            r#"<UAObjectType NodeId="ns=1;i=1" BrowseName="1:PumpType">
    <DisplayName>PumpType</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent">ns=1;i=2</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=3</Reference>
    </References>
  </UAObjectType>
  <UAVariable NodeId="ns=1;i=2" BrowseName="1:Speed" DataType="i=26">
    <DisplayName>Speed</DisplayName>
    <References>
      <Reference ReferenceType="HasTypeDefinition">i=63</Reference>
      <Reference ReferenceType="HasModellingRule">i=78</Reference>
    </References>
  </UAVariable>
  <UAVariable NodeId="ns=1;i=3" BrowseName="1:Tags" DataType="String" ValueRank="1">
    <DisplayName>Tags</DisplayName>
    <References>
      <Reference ReferenceType="HasTypeDefinition">i=63</Reference>
      <Reference ReferenceType="HasModellingRule">i=78</Reference>
    </References>
  </UAVariable>
  <UAObject NodeId="ns=1;i=10" BrowseName="1:Pump">
    <DisplayName>Pump</DisplayName>
    <References>
      <Reference ReferenceType="HasTypeDefinition">ns=1;i=1</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=11</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=12</Reference>
    </References>
  </UAObject>
  <UAVariable NodeId="ns=1;i=11" BrowseName="1:Speed" {speed}>
    <DisplayName>Speed</DisplayName>
    <References><Reference ReferenceType="HasTypeDefinition">i=63</Reference></References>
  </UAVariable>
  <UAVariable NodeId="ns=1;i=12" BrowseName="1:Tags" {tags}>
    <DisplayName>Tags</DisplayName>
    <References><Reference ReferenceType="HasTypeDefinition">i=63</Reference></References>
  </UAVariable>"#
        )
    }

    fn mismatch(
        node: u32,
        declaration: u32,
        attribute: &str,
        expected: &str,
        actual: &str,
    ) -> ValidationIssue {
        ValidationIssue::DeclarationMismatch {
            node_id: id(node),
            declaration: id(declaration),
            attribute: attribute.into(),
            expected: expected.into(),
            actual: actual.into(),
        }
    }

    #[test]
    fn instances_may_narrow_the_data_type_of_their_declaration() {
        // Double は Number の下位の型、Duration（i=290）は Double の下位の型
        for speed in [
            r#"DataType="Double""#,
            r#"DataType="i=290""#,
            r#"DataType="i=26""#,
        ] {
            assert_eq!(
                issues(&pump(speed, r#"DataType="String" ValueRank="1""#)),
                []
            );
        }
        // 継承を知らない型は調べない
        assert_eq!(
            issues(&pump(
                r#"DataType="i=884""#,
                r#"DataType="String" ValueRank="1""#
            )),
            []
        );
    }

    #[test]
    fn reports_instances_that_differ_from_their_declaration() {
        assert_eq!(
            issues(&pump(r#"DataType="String""#, r#"DataType="Int32""#)),
            [
                mismatch(11, 2, "DataType", "i=26", "String"),
                mismatch(12, 3, "DataType", "String", "Int32"),
                mismatch(12, 3, "ValueRank", "1", "-1"),
            ]
        );
        let message = mismatch(12, 3, "ValueRank", "1", "-1").to_string();
        assert_eq!(
            message,
            "The ValueRank -1 of ns=1;i=12 does not match 1 of its declaration ns=1;i=3"
        );
    }

    #[test]
    fn follows_data_types_and_declarations_of_the_nodeset() {
        // Speed を上書きする下位の型と、Number の独自の下位の型
        let nodes = format!(
            r#"{}
  <UADataType NodeId="ns=1;i=20" BrowseName="1:Rpm">
    <DisplayName>Rpm</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=11</Reference></References>
  </UADataType>
  <UAObjectType NodeId="ns=1;i=21" BrowseName="1:FastPumpType">
    <DisplayName>FastPumpType</DisplayName>
    <References>
      <Reference ReferenceType="HasSubtype" IsForward="false">ns=1;i=1</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=22</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=23</Reference>
    </References>
  </UAObjectType>
  <UAVariable NodeId="ns=1;i=22" BrowseName="1:Speed" DataType="ns=1;i=20">
    <DisplayName>Speed</DisplayName>
    <References>
      <Reference ReferenceType="HasTypeDefinition">i=63</Reference>
      <Reference ReferenceType="HasModellingRule">i=78</Reference>
    </References>
  </UAVariable>
  <UAVariable NodeId="ns=1;i=23" BrowseName="1:Tags" DataType="String" ValueRank="2">
    <DisplayName>Tags</DisplayName>
    <References>
      <Reference ReferenceType="HasTypeDefinition">i=63</Reference>
      <Reference ReferenceType="HasModellingRule">i=78</Reference>
    </References>
  </UAVariable>"#,
            pump(r#"DataType="Double""#, r#"DataType="String" ValueRank="1""#)
        );
        assert_eq!(issues(&nodes), [mismatch(23, 3, "ValueRank", "1", "2")]);
    }

    #[test]
    fn value_ranks_of_declarations_may_leave_the_dimensions_open() {
        assert!(value_rank_fits(-2, 3));
        assert!(value_rank_fits(-3, -1) && value_rank_fits(-3, 1) && !value_rank_fits(-3, 2));
        assert!(value_rank_fits(0, 2) && !value_rank_fits(0, -1));
        assert!(value_rank_fits(1, 1) && !value_rank_fits(-1, 1));
    }

    fn variable(attributes: &str, value: &str) -> String {
        format!(
            r#"<UAVariable NodeId="ns=1;i=1" BrowseName="1:V" {attributes}>
    <DisplayName>V</DisplayName>
    <References><Reference ReferenceType="HasTypeDefinition">i=63</Reference></References>
    <Value>{value}</Value>
  </UAVariable>"#
        )
    }

    #[test]
    fn reports_values_written_as_another_type() {
        let ok = [
            (r#"DataType="Double""#, "<uax:Double>1.5</uax:Double>"),
            (r#"DataType="i=290""#, "<uax:Double>1.5</uax:Double>"),
            (
                r#"DataType="String" ValueRank="1""#,
                "<uax:ListOfString><uax:String>a</uax:String></uax:ListOfString>",
            ),
            // Number はどの数の型でも書ける。知らない型は調べない
            (r#"DataType="i=26""#, "<uax:Int32>1</uax:Int32>"),
            (r#"DataType="i=884""#, "<uax:ExtensionObject/>"),
            (r#"DataType="Double" ValueRank="2""#, "<uax:Matrix/>"),
        ];
        for (attributes, value) in ok {
            assert_eq!(issues(&variable(attributes, value)), [], "{attributes}");
        }
        assert_eq!(
            issues(&variable(
                r#"DataType="Double""#,
                "<uax:String>fast</uax:String>"
            )),
            [ValidationIssue::ValueTypeMismatch {
                node_id: id(1),
                data_type: "Double".into(),
                value_type: "String".into(),
            }]
        );
        assert_eq!(
            issues(&variable(
                r#"DataType="Int32" ValueRank="1""#,
                "<ListOfDouble xmlns=\"http://opcfoundation.org/UA/2008/02/Types.xsd\"/>"
            ))[0]
                .to_string(),
            "The Value of ns=1;i=1 is written as Double, which does not match its DataType Int32"
        );
    }

    #[test]
    fn enumerations_are_written_as_int32_and_structures_as_extension_objects() {
        let types = r#"<UADataType NodeId="ns=1;i=30" BrowseName="1:Mode">
    <DisplayName>Mode</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=29</Reference></References>
  </UADataType>
  <UADataType NodeId="ns=1;i=31" BrowseName="1:Setpoint">
    <DisplayName>Setpoint</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=22</Reference></References>
  </UADataType>"#;
        let with = |data_type: &str, value: &str| {
            issues(&format!(
                "{types}{}",
                variable(&format!(r#"DataType="{data_type}""#), value)
            ))
        };
        assert_eq!(with("ns=1;i=30", "<uax:Int32>1</uax:Int32>"), []);
        assert_eq!(with("ns=1;i=31", "<uax:ExtensionObject/>"), []);
        assert_eq!(
            with("ns=1;i=30", "<uax:String>Auto</uax:String>"),
            [ValidationIssue::ValueTypeMismatch {
                node_id: id(1),
                data_type: "ns=1;i=30".into(),
                value_type: "String".into(),
            }]
        );
    }

    #[test]
    fn reads_the_first_element_of_a_value() {
        assert_eq!(value_root(" <uax:Double>1</uax:Double>"), Some("Double"));
        assert_eq!(
            value_root("<Int32 xmlns=\"urn:x\">1</Int32>"),
            Some("Int32")
        );
        assert_eq!(value_root("<Null/>"), Some("Null"));
        assert_eq!(value_root("text"), None);
        assert_eq!(value_root("<!-- comment -->"), None);
        assert_eq!(value_root("<>"), None);
    }

    fn range(low: &str, high: &str) -> String {
        variable(
            r#"DataType="i=884""#,
            &format!(
                "<uax:ExtensionObject><uax:TypeId><uax:Identifier>i=885</uax:Identifier></uax:TypeId><uax:Body><uax:Range><uax:Low>{low}</uax:Low><uax:High>{high}</uax:High></uax:Range></uax:Body></uax:ExtensionObject>"
            ),
        )
    }

    #[test]
    fn reports_ranges_whose_low_is_above_high() {
        assert_eq!(issues(&range("0", "100")), []);
        assert_eq!(issues(&range("5", "5")), []);
        let found = issues(&range("100", "-20.5"));
        assert_eq!(
            found,
            [ValidationIssue::InvalidRange {
                node_id: id(1),
                low: "100".into(),
                high: "-20.5".into(),
            }]
        );
        assert_eq!(
            found[0].to_string(),
            "The range of ns=1;i=1 has a low limit 100 above its high limit -20.5"
        );
    }

    #[test]
    fn reports_children_of_types_without_a_modelling_rule() {
        let nodes = r#"<UAObjectType NodeId="ns=1;i=1" BrowseName="1:PumpType">
    <DisplayName>PumpType</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent">ns=1;i=2</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=3</Reference>
      <Reference ReferenceType="HasProperty">ns=1;i=5</Reference>
    </References>
  </UAObjectType>
  <UAObject NodeId="ns=1;i=2" BrowseName="1:Motor">
    <DisplayName>Motor</DisplayName>
    <References>
      <Reference ReferenceType="HasTypeDefinition">i=58</Reference>
      <Reference ReferenceType="HasModellingRule">i=80</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=4</Reference>
    </References>
  </UAObject>
  <UAMethod NodeId="ns=1;i=3" BrowseName="1:Start">
    <DisplayName>Start</DisplayName>
  </UAMethod>
  <UAVariable NodeId="ns=1;i=4" BrowseName="1:Speed" DataType="Double">
    <DisplayName>Speed</DisplayName>
    <References><Reference ReferenceType="HasTypeDefinition">i=63</Reference></References>
  </UAVariable>
  <UAVariable NodeId="ns=1;i=5" BrowseName="DefaultInstanceBrowseName" DataType="i=20">
    <DisplayName>DefaultInstanceBrowseName</DisplayName>
    <References><Reference ReferenceType="HasTypeDefinition">i=68</Reference></References>
  </UAVariable>
  <UAObject NodeId="ns=1;i=6" BrowseName="1:Plant">
    <DisplayName>Plant</DisplayName>
    <References>
      <Reference ReferenceType="HasTypeDefinition">i=58</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=7</Reference>
    </References>
  </UAObject>
  <UAObject NodeId="ns=1;i=7" BrowseName="1:Tank">
    <DisplayName>Tank</DisplayName>
    <References><Reference ReferenceType="HasTypeDefinition">i=58</Reference></References>
  </UAObject>"#;
        let missing = |node: u32, parent: u32| ValidationIssue::MissingModellingRule {
            node_id: id(node),
            parent: id(parent),
        };
        // 型の子（Start）と、インスタンス宣言の子（Speed）。インスタンスの子（Tank）は対象外
        assert_eq!(issues(nodes), [missing(3, 1), missing(4, 2)]);
        assert_eq!(
            missing(3, 1).to_string(),
            "ns=1;i=3 is a child of the type or instance declaration ns=1;i=1 but has no ModellingRule"
        );
    }
}
