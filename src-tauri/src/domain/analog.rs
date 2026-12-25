//! アナログ値（AnalogItemType など）の EngineeringUnits・EURange・InstrumentRange プロパティの表示と編集

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::editor::{delete_node, next_numeric_node_id, EditError};
use super::instantiate::supertype;
use super::lookup::existing_node;
use super::property::{find_property, Properties};
use super::standard_ids::{
    alias_or_node_id, ns0, HAS_MODELLING_RULE_ID, HAS_PROPERTY_ID, HAS_TYPE_DEFINITION_ID,
    MANDATORY_ID, OPTIONAL_ID, PROPERTY_TYPE_ID,
};
use super::type_attributes::modelling_rule;
use super::units::{EuInformation, Range};
use super::{defaults, NodeBase, NodeId, NodeSet, QualifiedName, Reference, UANode, UAVariable};
use crate::xml::eu::{
    eu_information_from_value, eu_information_value_xml, range_from_value, range_value_xml,
};

const RANGE_ID: u32 = 884;
const EU_INFORMATION_ID: u32 = 887;
/// EngineeringUnits・EURange を持つ標準の VariableType
/// （AnalogItemType, BaseAnalogType, AnalogUnitType, AnalogUnitRangeType）
const ANALOG_TYPE_IDS: [u32; 4] = [2368, 15318, 17497, 17570];

const ENGINEERING_UNITS: &str = "EngineeringUnits";
const EU_RANGE: &str = "EURange";
const INSTRUMENT_RANGE: &str = "InstrumentRange";

/// アナログ値のプロパティの種類
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AnalogProperty {
    EngineeringUnits,
    EuRange,
    InstrumentRange,
}

impl AnalogProperty {
    fn name(self) -> &'static str {
        match self {
            Self::EngineeringUnits => ENGINEERING_UNITS,
            Self::EuRange => EU_RANGE,
            Self::InstrumentRange => INSTRUMENT_RANGE,
        }
    }

    fn browse_name(self) -> QualifiedName {
        QualifiedName::new(0, self.name())
    }
}

/// アナログ値のプロパティ（無いもの・読めないものは None）
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalogView {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub engineering_units: Option<EuInformation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub eu_range: Option<Range>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instrument_range: Option<Range>,
    /// ノードはあるが、値が無いか読めないプロパティ
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unreadable: Vec<AnalogProperty>,
}

/// アナログ値のプロパティの変更。None のプロパティは、`keep` に無ければ削除する
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct AnalogUpdate {
    pub engineering_units: Option<EuInformation>,
    pub eu_range: Option<Range>,
    pub instrument_range: Option<Range>,
    /// None でも削除せず、今のまま残すプロパティ
    pub keep: Vec<AnalogProperty>,
}

/// `type_id` か、その（NodeSet 内でたどれる）上位の型が標準のアナログ値の型か
fn is_analog_type(set: &NodeSet, type_id: &NodeId) -> bool {
    let mut visited = HashSet::new();
    let mut current = Some(type_id.clone());
    while let Some(id) = current.filter(|id| visited.insert(id.clone())) {
        if ANALOG_TYPE_IDS.iter().any(|analog| id == ns0(*analog)) {
            return true;
        }
        current = supertype(set, &id);
    }
    false
}

/// アナログ値のプロパティの読み取り。多くのノードを調べるので、プロパティの索引と、型の判定の結果を持つ
pub(super) struct AnalogItems<'a> {
    set: &'a NodeSet,
    properties: Properties<'a>,
    /// 型 → アナログ値の型か
    types: RefCell<HashMap<NodeId, bool>>,
}

impl<'a> AnalogItems<'a> {
    pub(super) fn new(set: &'a NodeSet) -> Self {
        Self {
            set,
            properties: Properties::new(set),
            types: RefCell::default(),
        }
    }

    /// Variable・VariableType がアナログ値なら、そのプロパティ。
    /// アナログ値の型（の派生型）か、そのインスタンスか、いずれかのプロパティを持つものをアナログ値とする
    pub(super) fn view(&self, node: &UANode) -> Option<AnalogView> {
        let owner = node.node_id();
        if !matches!(node, UANode::Variable(_) | UANode::VariableType(_)) {
            return None;
        }
        let find = |property: AnalogProperty| self.properties.find(owner, &property.browse_name());
        let units = find(AnalogProperty::EngineeringUnits);
        let eu_range = find(AnalogProperty::EuRange);
        let instrument_range = find(AnalogProperty::InstrumentRange);
        let has_property = units.or(eu_range).or(instrument_range).is_some();
        if !has_property && !self.has_analog_type(node) {
            return None;
        }

        let mut unreadable = Vec::new();
        let view = AnalogView {
            engineering_units: read(
                units,
                eu_information_from_value,
                AnalogProperty::EngineeringUnits,
                &mut unreadable,
            ),
            eu_range: read(
                eu_range,
                range_from_value,
                AnalogProperty::EuRange,
                &mut unreadable,
            ),
            instrument_range: read(
                instrument_range,
                range_from_value,
                AnalogProperty::InstrumentRange,
                &mut unreadable,
            ),
            unreadable: Vec::new(),
        };
        Some(AnalogView { unreadable, ..view })
    }

    /// アナログ値の型（の派生型）か、そのインスタンスか
    fn has_analog_type(&self, node: &UANode) -> bool {
        let type_id = match node {
            UANode::VariableType(_) => Some(node.node_id().clone()),
            _ => self.set.type_definition(node),
        };
        type_id.is_some_and(|type_id| {
            let known = self.types.borrow().get(&type_id).copied();
            known.unwrap_or_else(|| {
                let is_analog = is_analog_type(self.set, &type_id);
                self.types.borrow_mut().insert(type_id, is_analog);
                is_analog
            })
        })
    }
}

/// プロパティの値を読む。プロパティがあるのに値を読めなければ `unreadable` に加える
fn read<T>(
    variable: Option<&UAVariable>,
    parse: fn(&str) -> Option<T>,
    property: AnalogProperty,
    unreadable: &mut Vec<AnalogProperty>,
) -> Option<T> {
    let value = variable?.value.as_deref().and_then(parse);
    if value.is_none() {
        unreadable.push(property);
    }
    value
}

/// プロパティの定義（種類, DataType, インスタンス宣言での ModellingRule）
struct PropertyKind {
    property: AnalogProperty,
    data_type: u32,
    rule: u32,
}

/// Variable・VariableType のアナログ値のプロパティを置き換える。
/// 無いプロパティは作り（型やインスタンス宣言なら ModellingRule も付ける）、
/// None にしたものは、`keep` に無ければ削除する
pub(super) fn update_analog(
    set: &mut NodeSet,
    owner: &NodeId,
    update: AnalogUpdate,
) -> Result<(), EditError> {
    let node = existing_node(set, owner)?;
    let is_declaration = match node {
        UANode::VariableType(_) => true,
        UANode::Variable(_) => modelling_rule(set, node).is_some(),
        _ => return Err(EditError::NotAVariable(owner.clone())),
    };
    for (name, range) in [
        (EU_RANGE, update.eu_range),
        (INSTRUMENT_RANGE, update.instrument_range),
    ] {
        if let Some(range) = range.filter(|range| range.low > range.high) {
            return Err(EditError::LowAboveHigh {
                name: name.into(),
                low: range.low.to_string(),
                high: range.high.to_string(),
            });
        }
    }
    let properties = [
        (
            PropertyKind {
                property: AnalogProperty::EngineeringUnits,
                data_type: EU_INFORMATION_ID,
                rule: OPTIONAL_ID,
            },
            update
                .engineering_units
                .as_ref()
                .map(eu_information_value_xml),
        ),
        (
            PropertyKind {
                property: AnalogProperty::EuRange,
                data_type: RANGE_ID,
                rule: MANDATORY_ID,
            },
            update.eu_range.as_ref().map(range_value_xml),
        ),
        (
            PropertyKind {
                property: AnalogProperty::InstrumentRange,
                data_type: RANGE_ID,
                rule: OPTIONAL_ID,
            },
            update.instrument_range.as_ref().map(range_value_xml),
        ),
    ];
    for (kind, value) in properties {
        if value.is_none() && update.keep.contains(&kind.property) {
            continue;
        }
        set_property(set, owner, &kind, value, is_declaration)?;
    }
    Ok(())
}

fn set_property(
    set: &mut NodeSet,
    owner: &NodeId,
    kind: &PropertyKind,
    value: Option<String>,
    is_declaration: bool,
) -> Result<(), EditError> {
    let existing = find_property(set, owner, &kind.property.browse_name())
        .map(|(index, var)| (index, var.base.node_id.clone()));
    match (existing, value) {
        (Some((_, property_id)), None) => delete_node(set, &property_id),
        (None, None) => Ok(()),
        (Some((index, _)), Some(value)) => {
            if let UANode::Variable(var) = &mut set.nodes[index] {
                var.value = Some(value);
            }
            Ok(())
        }
        (None, Some(value)) => {
            let property = new_property(set, owner, kind, value, is_declaration);
            set.nodes.push(UANode::Variable(property));
            Ok(())
        }
    }
}

fn new_property(
    set: &NodeSet,
    owner: &NodeId,
    kind: &PropertyKind,
    value: String,
    is_declaration: bool,
) -> UAVariable {
    let node_id = next_numeric_node_id(set, owner.namespace_index);
    let mut base = NodeBase::new(node_id, kind.property.browse_name());
    base.references = vec![
        Reference {
            reference_type: alias_or_node_id(set, HAS_PROPERTY_ID),
            is_forward: false,
            target: owner.clone(),
        },
        Reference {
            reference_type: alias_or_node_id(set, HAS_TYPE_DEFINITION_ID),
            is_forward: true,
            target: ns0(PROPERTY_TYPE_ID),
        },
    ];
    if is_declaration {
        base.references.push(Reference {
            reference_type: alias_or_node_id(set, HAS_MODELLING_RULE_ID),
            is_forward: true,
            target: ns0(kind.rule),
        });
    }
    UAVariable {
        base,
        parent_node_id: Some(owner.clone()),
        data_type: alias_or_node_id(set, kind.data_type),
        value_rank: -1,
        array_dimensions: None,
        access_level: defaults::ACCESS_LEVEL,
        user_access_level: defaults::ACCESS_LEVEL,
        historizing: false,
        minimum_sampling_interval: None,
        value: Some(value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::type_attributes::ModellingRule;
    use crate::domain::units::{unece_units, UNECE_NAMESPACE_URI};
    use crate::domain::{Edit, LocalizedText, NodeSetEditor};

    const XML: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd" xmlns:uax="http://opcfoundation.org/UA/2008/02/Types.xsd">
  <NamespaceUris><Uri>urn:boiler</Uri></NamespaceUris>
  <Aliases><Alias Alias="Range">i=884</Alias><Alias Alias="HasProperty">i=46</Alias></Aliases>
  <UAVariable NodeId="ns=1;i=1" BrowseName="1:Temperature" DataType="i=11">
    <DisplayName>Temperature</DisplayName>
    <References>
      <Reference ReferenceType="HasTypeDefinition">i=2368</Reference>
      <Reference ReferenceType="HasProperty">ns=1;i=2</Reference>
    </References>
  </UAVariable>
  <UAVariable NodeId="ns=1;i=2" BrowseName="EURange" DataType="Range">
    <DisplayName>EURange</DisplayName>
    <Value><uax:ExtensionObject><uax:TypeId><uax:Identifier>i=885</uax:Identifier></uax:TypeId><uax:Body><uax:Range><uax:Low>0</uax:Low><uax:High>100</uax:High></uax:Range></uax:Body></uax:ExtensionObject></Value>
  </UAVariable>
  <UAVariable NodeId="ns=1;i=3" BrowseName="1:Name" DataType="i=12">
    <DisplayName>Name</DisplayName>
    <References><Reference ReferenceType="HasTypeDefinition">i=63</Reference></References>
  </UAVariable>
  <UAVariableType NodeId="ns=1;i=10" BrowseName="1:TemperatureType" DataType="i=11">
    <DisplayName>TemperatureType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=17497</Reference></References>
  </UAVariableType>
  <UAVariable NodeId="ns=1;i=11" BrowseName="1:Inlet" DataType="i=11">
    <DisplayName>Inlet</DisplayName>
    <References><Reference ReferenceType="HasTypeDefinition">ns=1;i=10</Reference></References>
  </UAVariable>
  <UAObject NodeId="ns=1;i=20" BrowseName="1:Boiler"><DisplayName>Boiler</DisplayName></UAObject>
</UANodeSet>"#;

    fn editor() -> NodeSetEditor {
        NodeSetEditor::new(crate::xml::read_nodeset(XML).unwrap())
    }

    fn id(raw: &str) -> NodeId {
        raw.parse().unwrap()
    }

    fn view(editor: &NodeSetEditor, raw: &str) -> Option<AnalogView> {
        let set = editor.set();
        AnalogItems::new(set).view(set.find_node(&id(raw)).unwrap())
    }

    fn celsius() -> EuInformation {
        unece_units()
            .into_iter()
            .find(|unit| unit.unit_id == 4408652)
            .unwrap()
    }

    fn range(low: f64, high: f64) -> Range {
        Range { low, high }
    }

    fn update(
        raw: &str,
        units: Option<EuInformation>,
        eu: Option<Range>,
        instrument: Option<Range>,
    ) -> Edit {
        Edit::UpdateAnalogProperties {
            node_id: id(raw),
            engineering_units: units,
            eu_range: eu,
            instrument_range: instrument,
            keep: Vec::new(),
        }
    }

    fn property<'a>(editor: &'a NodeSetEditor, owner: &str, name: &str) -> Option<&'a UAVariable> {
        find_property(editor.set(), &id(owner), &QualifiedName::new(0, name)).map(|(_, var)| var)
    }

    #[test]
    fn shows_the_properties_of_analog_variables_and_types() {
        let editor = editor();
        assert_eq!(
            view(&editor, "ns=1;i=1"),
            Some(AnalogView {
                eu_range: Some(range(0.0, 100.0)),
                ..AnalogView::default()
            })
        );
        // 標準のアナログ値の型の派生型と、そのインスタンス
        assert_eq!(view(&editor, "ns=1;i=10"), Some(AnalogView::default()));
        assert_eq!(view(&editor, "ns=1;i=11"), Some(AnalogView::default()));
        assert_eq!(view(&editor, "ns=1;i=3"), None);
        assert_eq!(view(&editor, "ns=1;i=20"), None);
    }

    #[test]
    fn creates_updates_and_deletes_the_properties() {
        let mut editor = editor();
        let focus = editor
            .apply(update(
                "ns=1;i=1",
                Some(celsius()),
                Some(range(-20.0, 120.0)),
                Some(range(-50.0, 200.0)),
            ))
            .unwrap();
        assert_eq!(focus, Some(id("ns=1;i=1")));
        assert_eq!(
            view(&editor, "ns=1;i=1"),
            Some(AnalogView {
                engineering_units: Some(celsius()),
                eu_range: Some(range(-20.0, 120.0)),
                instrument_range: Some(range(-50.0, 200.0)),
                unreadable: Vec::new(),
            })
        );
        // 今のプロパティは値だけ変え、新しいプロパティは Alias の DataType で作る
        assert_eq!(
            property(&editor, "ns=1;i=1", EU_RANGE)
                .unwrap()
                .base
                .node_id,
            id("ns=1;i=2")
        );
        let units = property(&editor, "ns=1;i=1", ENGINEERING_UNITS).unwrap();
        assert_eq!(units.data_type, "i=887");
        assert_eq!(units.parent_node_id, Some(id("ns=1;i=1")));
        assert_eq!(
            property(&editor, "ns=1;i=1", INSTRUMENT_RANGE)
                .unwrap()
                .data_type,
            "Range"
        );
        assert!(editor.set().find_node(&id("ns=1;i=21")).is_some());
        // 参照型は Alias があれば Alias で、無ければ NodeId で書く（名前だけでは他のツールが解決できない）
        let reference_types: Vec<&str> = units
            .base
            .references
            .iter()
            .map(|r| r.reference_type.as_str())
            .collect();
        assert_eq!(reference_types, ["HasProperty", "i=40"]);

        editor
            .apply(update("ns=1;i=1", None, Some(range(0.0, 0.0)), None))
            .unwrap();
        assert_eq!(
            view(&editor, "ns=1;i=1"),
            Some(AnalogView {
                eu_range: Some(range(0.0, 0.0)),
                ..AnalogView::default()
            })
        );
        assert!(property(&editor, "ns=1;i=1", ENGINEERING_UNITS).is_none());

        editor.undo().unwrap();
        assert_eq!(
            view(&editor, "ns=1;i=1").unwrap().engineering_units,
            Some(celsius())
        );
    }

    /// Value の無い EURange と、有限の数でない InstrumentRange を持つ Variable
    fn editor_with_unreadable_ranges() -> NodeSetEditor {
        let xml = XML
            .replace("<uax:Low>0</uax:Low>", "<uax:Low>-INF</uax:Low>")
            .replace(r#"BrowseName="EURange""#, r#"BrowseName="InstrumentRange""#)
            .replace(
                r#"<Reference ReferenceType="HasProperty">ns=1;i=2</Reference>"#,
                r#"<Reference ReferenceType="HasProperty">ns=1;i=2</Reference>
      <Reference ReferenceType="HasProperty">ns=1;i=4</Reference>"#,
            )
            .replace(
                "</UANodeSet>",
                r#"<UAVariable NodeId="ns=1;i=4" BrowseName="EURange" DataType="Range"><DisplayName>EURange</DisplayName></UAVariable></UANodeSet>"#,
            );
        NodeSetEditor::new(crate::xml::read_nodeset(&xml).unwrap())
    }

    #[test]
    fn reports_properties_whose_value_is_missing_or_unreadable() {
        let editor = editor_with_unreadable_ranges();
        assert_eq!(
            view(&editor, "ns=1;i=1"),
            Some(AnalogView {
                unreadable: vec![AnalogProperty::EuRange, AnalogProperty::InstrumentRange],
                ..AnalogView::default()
            })
        );
    }

    #[test]
    fn keeps_the_properties_it_is_told_to_keep() {
        let mut editor = editor_with_unreadable_ranges();
        let before = editor.set().clone();
        let mut edit = update("ns=1;i=1", Some(celsius()), None, None);
        if let Edit::UpdateAnalogProperties { keep, .. } = &mut edit {
            *keep = vec![AnalogProperty::EuRange, AnalogProperty::InstrumentRange];
        }
        editor.apply(edit).unwrap();
        for raw in ["ns=1;i=2", "ns=1;i=4"] {
            assert_eq!(
                editor.set().find_node(&id(raw)),
                before.find_node(&id(raw)),
                "{raw}"
            );
        }
        assert_eq!(
            view(&editor, "ns=1;i=1").unwrap().engineering_units,
            Some(celsius())
        );

        // 残すと言われなければ、値の無いプロパティも削除し、値を渡せば設定する
        editor
            .apply(update("ns=1;i=1", None, Some(range(0.0, 1.0)), None))
            .unwrap();
        assert_eq!(
            view(&editor, "ns=1;i=1"),
            Some(AnalogView {
                eu_range: Some(range(0.0, 1.0)),
                ..AnalogView::default()
            })
        );
        assert!(editor.set().find_node(&id("ns=1;i=2")).is_none());
        assert!(editor.set().find_node(&id("ns=1;i=4")).is_some());
    }

    #[test]
    fn properties_of_types_are_instance_declarations() {
        let mut editor = editor();
        editor
            .apply(update(
                "ns=1;i=10",
                Some(celsius()),
                Some(range(0.0, 1.0)),
                None,
            ))
            .unwrap();
        let set = editor.set();
        let rule = |name| {
            let property = property(&editor, "ns=1;i=10", name).unwrap();
            modelling_rule(set, &UANode::Variable(property.clone()))
        };
        assert_eq!(rule(EU_RANGE), Some(ModellingRule::Mandatory));
        assert_eq!(rule(ENGINEERING_UNITS), Some(ModellingRule::Optional));
        // インスタンスのプロパティには ModellingRule を付けない
        let mut editor = self::editor();
        editor
            .apply(update("ns=1;i=11", Some(celsius()), None, None))
            .unwrap();
        let property = property(&editor, "ns=1;i=11", ENGINEERING_UNITS).unwrap();
        assert_eq!(
            modelling_rule(editor.set(), &UANode::Variable(property.clone())),
            None
        );
    }

    #[test]
    fn rejects_ranges_whose_low_is_above_high_and_other_nodes() {
        let mut editor = editor();
        assert_eq!(
            editor.apply(update("ns=1;i=1", None, None, Some(range(5.0, 1.0)))),
            Err(EditError::LowAboveHigh {
                name: INSTRUMENT_RANGE.into(),
                low: "5".into(),
                high: "1".into(),
            })
        );
        assert_eq!(
            editor.apply(update("ns=1;i=20", None, None, None)),
            Err(EditError::NotAVariable(id("ns=1;i=20")))
        );
        assert_eq!(
            editor.apply(update("ns=1;i=99", None, None, None)),
            Err(EditError::NodeNotFound(id("ns=1;i=99")))
        );
        assert!(!editor.can_undo());
    }

    #[test]
    fn analog_edits_are_read_from_json() {
        let edit: Edit = serde_json::from_str(&format!(
            r#"{{"type":"updateAnalogProperties","nodeId":"ns=1;i=1",
                "engineeringUnits":{{"namespaceUri":"{UNECE_NAMESPACE_URI}","unitId":4408652,
                  "displayName":{{"locale":"en","text":"°C"}},"description":{{"text":"degree Celsius"}}}},
                "euRange":{{"low":0,"high":100}}}}"#
        ))
        .unwrap();
        let mut units = celsius();
        units.description = LocalizedText::new("degree Celsius");
        assert_eq!(
            edit,
            update("ns=1;i=1", Some(units), Some(range(0.0, 100.0)), None)
        );
        let edit: Edit = serde_json::from_str(
            r#"{"type":"updateAnalogProperties","nodeId":"ns=1;i=1","keep":["engineeringUnits","euRange"]}"#,
        )
        .unwrap();
        assert_eq!(
            edit,
            Edit::UpdateAnalogProperties {
                node_id: id("ns=1;i=1"),
                engineering_units: None,
                eu_range: None,
                instrument_range: None,
                keep: vec![AnalogProperty::EngineeringUnits, AnalogProperty::EuRange],
            }
        );
        let json = serde_json::to_value(AnalogView {
            eu_range: Some(range(0.0, 1.5)),
            ..AnalogView::default()
        })
        .unwrap();
        assert_eq!(
            json,
            serde_json::json!({"euRange": {"low": 0.0, "high": 1.5}})
        );
        let json = serde_json::to_value(AnalogView {
            unreadable: vec![AnalogProperty::InstrumentRange],
            ..AnalogView::default()
        })
        .unwrap();
        assert_eq!(json, serde_json::json!({"unreadable": ["instrumentRange"]}));
    }
}
