//! CSV（書き出しと同じ列）からノードを一括作成する。
//! 型の子（インスタンス宣言）には ModellingRule を付け、ObjectType を子ノードごと作れる

use std::collections::{HashMap, HashSet};

use serde::Serialize;
use thiserror::Error;

use super::analog::{update_analog, AnalogUpdate};
use super::editor::{insert_node, set_type_definition, top_level_parent, ParentLink};
use super::method_arguments::data_type_id;
use super::references::defining_namespace;
use super::standard_ids::{
    ns0, HAS_COMPONENT, HAS_PROPERTY, HAS_SUBTYPE, OBJECTS_FOLDER_ID, ORGANIZES, PROPERTY_TYPE_ID,
};
use super::subtree::NodeIdAllocator;
use super::type_attributes::{modelling_rule, set_modelling_rule, ModellingRule};
use super::units::{unece_units, EuInformation, Range};
use super::{LocalizedText, NodeClass, NodeId, NodeSet, QualifiedName, UANode};
use crate::xml::variant::{array_value_xml, scalar_value_xml, SCALAR_TYPES};

/// CSV の 1 行から作るノードと、作れない理由
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CsvRow {
    /// CSV の行番号（1 始まり、見出しを含む）
    pub line: usize,
    pub node_class: String,
    /// 作るノードの NodeId（問題があって作らない行は None）
    pub node_id: Option<NodeId>,
    pub browse_name: String,
    /// 親（型なら上位の型）
    pub parent: Option<NodeId>,
    /// 付ける ModellingRule（型の子と、その子孫には、指定が無ければ Mandatory）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modelling_rule: Option<ModellingRule>,
    pub problems: Vec<CsvProblem>,
}

/// 行のノードを作れない理由
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum CsvProblem {
    UnknownNodeClass {
        value: String,
    },
    EmptyBrowseName,
    InvalidBrowseName {
        value: String,
    },
    InvalidNodeId {
        value: String,
    },
    DuplicateNodeId {
        node_id: NodeId,
    },
    InvalidParent {
        value: String,
    },
    ParentNotFound {
        node_id: NodeId,
    },
    /// 親をたどるとこの行に戻る（自分自身が親の行も）
    CircularParent,
    /// Method は親が要る
    NeedsParent,
    /// 親の行に問題があって作らない
    ParentHasProblems {
        line: usize,
    },
    InvalidTypeDefinition {
        value: String,
    },
    /// Parent の BrowseName の行が CSV に複数ある
    AmbiguousParent {
        value: String,
    },
    InvalidModellingRule {
        value: String,
    },
    /// 型には ModellingRule を付けられない
    ModellingRuleOnType,
    /// 列（ValueRank・AccessLevel・EngineeringUnits・EURange・Value）の値を読めない、
    /// またはその行のノードクラスでは使えない
    InvalidColumn {
        column: String,
        value: String,
    },
}

/// CSV 全体を読めない理由
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CsvError {
    #[error("The CSV file has no header row")]
    Empty,
    #[error("The CSV file has no {0} column")]
    MissingColumn(&'static str),
    #[error("A quoted value starting on line {0} is not closed")]
    UnterminatedQuote(usize),
}

/// CSV の各行から作るノードを決める（NodeSet は変えない）
pub fn plan_csv_nodes(set: &NodeSet, csv: &str) -> Result<Vec<CsvRow>, CsvError> {
    Ok(plan(set, csv)?.into_iter().map(|row| row.row).collect())
}

/// 問題の無い行のノードを作り、作ったノードの NodeId を返す
pub(super) fn add_csv_nodes(set: &mut NodeSet, csv: &str) -> Result<Vec<NodeId>, CsvError> {
    let planned = plan(set, csv)?;
    let mut added = Vec::new();
    let mut analog = Vec::new();
    for row in planned {
        let (Some(node_id), Some(mut node)) = (row.row.node_id, row.node) else {
            continue;
        };
        let inserted = insert_node(
            set,
            node.node_class,
            node.browse_name,
            node_id.clone(),
            Some(node.link),
            node.parent_node_id,
        );
        if let Some(type_definition) = node.type_definition {
            set_type_definition(inserted, type_definition);
        }
        let base = inserted.base_mut();
        if let Some(text) = node.display_name {
            base.display_name = LocalizedText::new(text);
        }
        base.description = node.description.map(LocalizedText::new);
        if let Some(data_type) = node.data_type {
            match inserted {
                UANode::Variable(v) => v.data_type = data_type,
                UANode::VariableType(v) => v.data_type = data_type,
                _ => {}
            }
        }
        match inserted {
            UANode::Variable(v) => {
                v.value_rank = node.design.value_rank.unwrap_or(v.value_rank);
                v.access_level = node.design.access_level.unwrap_or(v.access_level);
                v.value = node.design.value.take();
            }
            UANode::VariableType(v) => {
                v.value_rank = node.design.value_rank.unwrap_or(v.value_rank);
                v.value = node.design.value.take();
            }
            _ => {}
        }
        if let Some(rule) = row.row.modelling_rule {
            set_modelling_rule(set, &node_id, Some(rule))
                .expect("the inserted node is an Object, a Variable or a Method");
        }
        if node.design.unit.is_some() || node.design.range.is_some() {
            analog.push((
                node_id.clone(),
                AnalogUpdate {
                    engineering_units: node.design.unit,
                    eu_range: node.design.range,
                    instrument_range: None,
                    keep: Vec::new(),
                },
            ));
        }
        added.push(node_id);
    }
    // 単位・範囲のプロパティは、行のノードをすべて作ってから足す（行に決めた NodeId と重ならないように）
    for (node_id, update) in analog {
        update_analog(set, &node_id, update)
            .expect("the inserted node is a Variable or a VariableType with a valid range");
    }
    Ok(added)
}

/// 作るノードの中身（問題の無い行だけ）
struct NewNode {
    node_class: NodeClass,
    browse_name: QualifiedName,
    link: ParentLink,
    parent_node_id: Option<NodeId>,
    display_name: Option<String>,
    description: Option<String>,
    type_definition: Option<NodeId>,
    data_type: Option<String>,
    design: Design,
}

/// Variable・VariableType の設計の列（ValueRank・AccessLevel・EngineeringUnits・EURange・Value）
#[derive(Default)]
struct Design {
    value_rank: Option<i32>,
    access_level: Option<u32>,
    /// Value の XML
    value: Option<String>,
    unit: Option<EuInformation>,
    range: Option<Range>,
}

struct Planned {
    row: CsvRow,
    node: Option<NewNode>,
}

/// ModellingRule 列の値
#[derive(Clone, Copy)]
enum RuleColumn {
    /// 空（型の子なら Mandatory）
    Unset,
    /// `None` と書いた
    Nothing,
    Rule(ModellingRule),
}

/// 1 行の値を読んだ結果（親はまだ確かめていない）
struct Parsed {
    line: usize,
    node_class: Option<NodeClass>,
    browse_name: Option<QualifiedName>,
    node_id: Option<NodeId>,
    parent: Option<NodeId>,
    /// NodeId として読めなかった Parent（CSV の行の BrowseName として探す）
    parent_name: Option<String>,
    /// Parent の BrowseName の行
    parent_row: Option<usize>,
    modelling_rule: RuleColumn,
    reference_type: Option<String>,
    type_definition: Option<NodeId>,
    display_name: Option<String>,
    description: Option<String>,
    data_type: Option<String>,
    design: Design,
    row: CsvRow,
}

fn plan(set: &NodeSet, csv: &str) -> Result<Vec<Planned>, CsvError> {
    let mut records = records(csv)?.into_iter();
    let (_, header) = records.next().ok_or(CsvError::Empty)?;
    let columns = Columns::new(&header)?;
    let default_namespace = own_namespace(set);

    // 1. 値を読む
    let mut taken: HashSet<NodeId> = set.nodes.iter().map(|n| n.node_id().clone()).collect();
    let mut parsed: Vec<Parsed> = records
        .map(|(line, fields)| {
            parse_row(set, &columns, line, &fields, default_namespace, &mut taken)
        })
        .collect();

    // 2. BrowseName で書いた親の行を探す
    resolve_parent_names(&mut parsed, default_namespace);

    // 3. NodeId の無い行に空いている番号を割り当てる
    let mut allocator = NodeIdAllocator::new(set);
    for row in parsed.iter_mut() {
        if row.node_id.is_some() || !row.row.problems.is_empty() {
            continue;
        }
        let namespace = row
            .browse_name
            .as_ref()
            .map_or(0, |name| name.namespace_index);
        let node_id = loop {
            let candidate = allocator.next(namespace);
            if !taken.contains(&candidate) {
                break candidate;
            }
        };
        taken.insert(node_id.clone());
        row.node_id = Some(node_id);
    }

    // 4. 親を確かめる（親の行に問題があれば、子の行も作らない）
    for i in 0..parsed.len() {
        if let Some(parent_row) = parsed[i].parent_row {
            parsed[i].parent = parsed[parent_row].node_id.clone();
        }
    }
    let line_of: HashMap<NodeId, usize> = parsed
        .iter()
        .enumerate()
        .filter_map(|(i, row)| row.node_id.clone().map(|id| (id, i)))
        .collect();
    for row in parsed.iter_mut() {
        if let Some(problem) = parent_problem(set, row, &line_of) {
            row.row.problems.push(problem);
        }
    }
    let parent_row = |row: &Parsed| line_of.get(row.parent.as_ref()?).copied();
    reject_circular_rows(&mut parsed, parent_row);
    reject_children_of_rejected_rows(&mut parsed, parent_row);

    // 5. 型の子とその子孫には ModellingRule を付ける
    let rules = modelling_rules(set, &parsed, &line_of);
    Ok(parsed
        .into_iter()
        .zip(rules)
        .map(|(row, rule)| finish(set, row, rule, &line_of))
        .collect())
}

/// Parent を CSV の行の BrowseName で書いた行の、親の行を決める
fn resolve_parent_names(parsed: &mut [Parsed], default_namespace: u16) {
    let mut rows_named: HashMap<QualifiedName, Vec<usize>> = HashMap::new();
    for (i, row) in parsed.iter().enumerate() {
        if let Some(name) = &row.browse_name {
            rows_named.entry(name.clone()).or_default().push(i);
        }
    }
    for row in parsed.iter_mut() {
        let Some(text) = row.parent_name.clone() else {
            continue;
        };
        let matches = browse_name(&text, default_namespace)
            .and_then(|name| rows_named.get(&name))
            .map_or(&[][..], Vec::as_slice);
        match matches {
            [parent_row] => row.parent_row = Some(*parent_row),
            [] => row
                .row
                .problems
                .push(CsvProblem::InvalidParent { value: text }),
            _ => row
                .row
                .problems
                .push(CsvProblem::AmbiguousParent { value: text }),
        }
    }
    // 親の行に問題があれば、子の行も作らない（番号を割り当てる前に）
    reject_circular_rows(parsed, |row| row.parent_row);
    reject_children_of_rejected_rows(parsed, |row| row.parent_row);
}

/// 親の行（`parent_of`）をたどると自分に戻る行に、CircularParent を付ける
fn reject_circular_rows(parsed: &mut [Parsed], parent_of: impl Fn(&Parsed) -> Option<usize>) {
    let parents: Vec<Option<usize>> = parsed
        .iter()
        .map(|row| parent_of(row).filter(|_| row.row.problems.is_empty()))
        .collect();
    // 各行を最初に通ったときの、たどり始めの行
    let mut visited_from: Vec<Option<usize>> = vec![None; parsed.len()];
    for start in 0..parsed.len() {
        let mut current = Some(start);
        while let Some(i) = current.filter(|&i| visited_from[i].is_none()) {
            visited_from[i] = Some(start);
            current = parents[i];
        }
        // 今回通った行に戻ったら、そこから先は循環している
        let Some(first) = current.filter(|&i| visited_from[i] == Some(start)) else {
            continue;
        };
        let mut member = first;
        loop {
            parsed[member].row.problems.push(CsvProblem::CircularParent);
            member = parents[member].expect("rows of a cycle have a parent row");
            if member == first {
                break;
            }
        }
    }
}

/// 親の行（`parent_of`）に問題がある行に、ParentHasProblems を付ける（孫の行まで）
fn reject_children_of_rejected_rows(
    parsed: &mut [Parsed],
    parent_of: impl Fn(&Parsed) -> Option<usize>,
) {
    loop {
        let failed: Vec<(usize, usize)> = parsed
            .iter()
            .enumerate()
            .filter(|(_, row)| row.row.problems.is_empty())
            .filter_map(|(i, row)| {
                let parent = &parsed[parent_of(row)?];
                (!parent.row.problems.is_empty()).then_some((i, parent.line))
            })
            .collect();
        if failed.is_empty() {
            return;
        }
        for (i, line) in failed {
            parsed[i]
                .row
                .problems
                .push(CsvProblem::ParentHasProblems { line });
        }
    }
}

/// 各行に付ける ModellingRule。指定が無い行は、親が型かインスタンス宣言なら Mandatory
fn modelling_rules(
    set: &NodeSet,
    parsed: &[Parsed],
    line_of: &HashMap<NodeId, usize>,
) -> Vec<Option<ModellingRule>> {
    let mut rules: Vec<Option<ModellingRule>> = parsed
        .iter()
        .map(|row| match row.modelling_rule {
            RuleColumn::Rule(rule) => Some(rule),
            RuleColumn::Unset | RuleColumn::Nothing => None,
        })
        .collect();
    loop {
        let mut changed = false;
        for (i, row) in parsed.iter().enumerate() {
            let is_instance = matches!(
                row.node_class,
                Some(NodeClass::Object | NodeClass::Variable | NodeClass::Method)
            );
            if rules[i].is_some()
                || !matches!(row.modelling_rule, RuleColumn::Unset)
                || !is_instance
            {
                continue;
            }
            let Some(parent) = &row.parent else {
                continue;
            };
            let declares = match line_of.get(parent) {
                Some(&p) => {
                    rules[p].is_some()
                        || matches!(
                            parsed[p].node_class,
                            Some(NodeClass::ObjectType | NodeClass::VariableType)
                        )
                }
                None => set.find_node(parent).is_some_and(|node| {
                    matches!(node, UANode::ObjectType(_) | UANode::VariableType(_))
                        || modelling_rule(set, node).is_some()
                }),
            };
            if declares {
                rules[i] = Some(ModellingRule::Mandatory);
                changed = true;
            }
        }
        if !changed {
            return rules;
        }
    }
}

fn parse_row(
    set: &NodeSet,
    columns: &Columns,
    line: usize,
    fields: &[String],
    default_namespace: u16,
    taken: &mut HashSet<NodeId>,
) -> Parsed {
    let value = |column: Option<usize>| {
        column
            .and_then(|i| fields.get(i))
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
    };
    let text = |column: Option<usize>| {
        column
            .and_then(|i| fields.get(i))
            .map(|v| v.to_string())
            .filter(|v| !v.is_empty())
    };
    let mut problems = Vec::new();

    let class_text = value(Some(columns.node_class)).unwrap_or_default();
    // Property は PropertyType の Variable
    let is_property = class_text.eq_ignore_ascii_case("Property");
    let node_class = if is_property {
        Some(NodeClass::Variable)
    } else {
        NodeClass::from_element_name(&format!("UA{class_text}"))
    };
    if node_class.is_none() {
        problems.push(CsvProblem::UnknownNodeClass {
            value: class_text.clone(),
        });
    }

    let name_text = value(Some(columns.browse_name)).unwrap_or_default();
    let browse_name = browse_name(&name_text, default_namespace);
    match &browse_name {
        _ if name_text.is_empty() => problems.push(CsvProblem::EmptyBrowseName),
        None => problems.push(CsvProblem::InvalidBrowseName {
            value: name_text.clone(),
        }),
        Some(_) => {}
    }

    let mut node_id = None;
    if let Some(raw) = value(columns.node_id) {
        match NodeId::parse(&raw) {
            Ok(id) if taken.contains(&id) => {
                problems.push(CsvProblem::DuplicateNodeId { node_id: id })
            }
            Ok(id) => {
                taken.insert(id.clone());
                node_id = Some(id);
            }
            Err(_) => problems.push(CsvProblem::InvalidNodeId { value: raw }),
        }
    }

    let mut parent = None;
    let mut parent_name = None;
    if let Some(raw) = value(columns.parent) {
        match set.resolve_node_id(&raw) {
            Ok(id) => parent = Some(id),
            Err(_) => parent_name = Some(raw),
        }
    }

    let mut type_definition = None;
    if let Some(raw) = value(columns.type_definition) {
        match set.resolve_node_id(&raw) {
            Ok(id) => type_definition = Some(id),
            Err(_) => problems.push(CsvProblem::InvalidTypeDefinition { value: raw }),
        }
    }
    if is_property && type_definition.is_none() {
        type_definition = Some(ns0(PROPERTY_TYPE_ID));
    }

    let is_type = node_class.is_some_and(|class| {
        !matches!(
            class,
            NodeClass::Object | NodeClass::Variable | NodeClass::Method
        )
    });
    let modelling_rule = match value(columns.modelling_rule) {
        None => RuleColumn::Unset,
        Some(raw) if raw.eq_ignore_ascii_case("None") => RuleColumn::Nothing,
        Some(raw) => match ModellingRule::from_name(&raw) {
            Some(_) if is_type => {
                problems.push(CsvProblem::ModellingRuleOnType);
                RuleColumn::Unset
            }
            Some(rule) => RuleColumn::Rule(rule),
            None => {
                problems.push(CsvProblem::InvalidModellingRule { value: raw });
                RuleColumn::Unset
            }
        },
    };

    let data_type = value(columns.data_type);
    let design = read_design(
        set,
        node_class,
        data_type.as_deref(),
        [
            ("ValueRank", value(columns.value_rank)),
            ("AccessLevel", value(columns.access_level)),
            ("EngineeringUnits", value(columns.engineering_units)),
            ("EURange", value(columns.eu_range)),
            ("Value", value(columns.value)),
        ],
        &mut problems,
    );

    let shown_name = browse_name
        .as_ref()
        .map_or(name_text, |name| name.to_string());
    Parsed {
        line,
        node_class,
        browse_name,
        node_id: if problems.is_empty() { node_id } else { None },
        parent,
        parent_name,
        parent_row: None,
        modelling_rule,
        reference_type: value(columns.reference_type),
        type_definition,
        display_name: value(columns.display_name),
        description: text(columns.description),
        data_type,
        design,
        row: CsvRow {
            line,
            node_class: class_text,
            node_id: None,
            browse_name: shown_name,
            parent: None,
            modelling_rule: None,
            problems,
        },
    }
}

/// 名前空間の番号の無い BrowseName は `default_namespace` にする
/// 設計の列を読む。読めない値と、その行のノードクラスでは使えない列は `problems` に加える。
/// 列は ValueRank・AccessLevel・EngineeringUnits・EURange・Value の順
fn read_design(
    set: &NodeSet,
    node_class: Option<NodeClass>,
    data_type: Option<&str>,
    columns: [(&str, Option<String>); 5],
    problems: &mut Vec<CsvProblem>,
) -> Design {
    let is_variable = node_class == Some(NodeClass::Variable);
    let has_value = is_variable || node_class == Some(NodeClass::VariableType);
    let mut design = Design::default();
    for (column, raw) in columns {
        let Some(raw) = raw else {
            continue;
        };
        let read = match column {
            "ValueRank" if has_value => raw
                .parse()
                .ok()
                .filter(|rank| *rank >= -3)
                .map(|rank| design.value_rank = Some(rank)),
            "AccessLevel" if is_variable => {
                access_level(&raw).map(|level| design.access_level = Some(level))
            }
            "EngineeringUnits" if has_value => unit(&raw).map(|unit| design.unit = Some(unit)),
            "EURange" if has_value => range(&raw).map(|range| design.range = Some(range)),
            "Value" if has_value => {
                let is_array = design.value_rank.is_some_and(|rank| rank >= 1);
                value_xml(set, data_type, is_array, &raw).map(|xml| design.value = Some(xml))
            }
            _ => None,
        };
        if read.is_none() {
            problems.push(CsvProblem::InvalidColumn {
                column: column.into(),
                value: raw,
            });
        }
    }
    design
}

/// AccessLevel の列の値（Read・Write・ReadWrite、R・W・RW、またはビットの数）
fn access_level(text: &str) -> Option<u32> {
    match text.to_ascii_lowercase().as_str() {
        "read" | "r" => Some(1),
        "write" | "w" => Some(2),
        "readwrite" | "rw" => Some(3),
        number => number.parse().ok(),
    }
}

/// EngineeringUnits の列の値（UNECE の Common Code、記号、または名前）の単位
fn unit(text: &str) -> Option<EuInformation> {
    let code = text.to_ascii_uppercase();
    let units = unece_units();
    units
        .iter()
        .find(|unit| unit.unit_id == super::units::unece_unit_id(&code))
        .or_else(|| units.iter().find(|unit| unit.display_name.text == text))
        .or_else(|| {
            units
                .iter()
                .find(|unit| unit.description.text.eq_ignore_ascii_case(text))
        })
        .cloned()
}

/// EURange の列の値（`下限..上限`）
fn range(text: &str) -> Option<Range> {
    let (low, high) = text.split_once("..")?;
    let number = |text: &str| text.trim().parse::<f64>().ok().filter(|n| n.is_finite());
    let range = Range {
        low: number(low)?,
        high: number(high)?,
    };
    (range.low <= range.high).then_some(range)
}

/// Value の列の値を、DataType（組み込みスカラー型）の Value の XML にする。配列は `,` で区切る
fn value_xml(set: &NodeSet, data_type: Option<&str>, is_array: bool, text: &str) -> Option<String> {
    let id = data_type_id(set, data_type?).ok()?;
    let (_, type_name) = SCALAR_TYPES.iter().find(|(scalar, _)| ns0(*scalar) == id)?;
    if is_array {
        let items: Vec<String> = text
            .split(',')
            .map(|item| item.trim().to_string())
            .collect();
        array_value_xml(type_name, &items).ok()
    } else {
        scalar_value_xml(type_name, text).ok()
    }
}

fn browse_name(text: &str, default_namespace: u16) -> Option<QualifiedName> {
    if text.is_empty() {
        return None;
    }
    let has_namespace = text
        .split_once(':')
        .is_some_and(|(ns, _)| !ns.is_empty() && ns.bytes().all(|b| b.is_ascii_digit()));
    if has_namespace {
        QualifiedName::parse(text).ok()
    } else {
        Some(QualifiedName::new(default_namespace, text))
    }
}

/// NodeSet 自身の名前空間の番号（名前空間が無ければ 0）
pub(super) fn own_namespace(set: &NodeSet) -> u16 {
    if set.namespace_uris.is_empty() {
        return 0;
    }
    let uri = defining_namespace(set);
    let position = set
        .namespace_uris
        .iter()
        .position(|u| *u == uri)
        .unwrap_or(0);
    u16::try_from(position + 1).unwrap_or(u16::MAX)
}

/// 親が見つからない・親が要るのに無い、という問題
fn parent_problem(
    set: &NodeSet,
    row: &Parsed,
    line_of: &HashMap<NodeId, usize>,
) -> Option<CsvProblem> {
    if !row.row.problems.is_empty() {
        return None;
    }
    match &row.parent {
        None if row.node_class == Some(NodeClass::Method) => Some(CsvProblem::NeedsParent),
        None => None,
        Some(parent) => {
            let known = line_of.contains_key(parent)
                || set.find_node(parent).is_some()
                || parent.namespace_index == 0;
            (!known).then(|| CsvProblem::ParentNotFound {
                node_id: parent.clone(),
            })
        }
    }
}

/// 問題の無い行は、親への参照と作るノードの中身を決める
fn finish(
    set: &NodeSet,
    row: Parsed,
    modelling_rule: Option<ModellingRule>,
    line_of: &HashMap<NodeId, usize>,
) -> Planned {
    let mut csv_row = row.row;
    let (Some(node_class), Some(browse_name), Some(node_id), true) = (
        row.node_class,
        row.browse_name,
        row.node_id,
        csv_row.problems.is_empty(),
    ) else {
        return Planned {
            row: csv_row,
            node: None,
        };
    };
    let is_type = !matches!(
        node_class,
        NodeClass::Object | NodeClass::Variable | NodeClass::Method
    );
    let (parent, default_reference) = match row.parent {
        Some(parent) if is_type => (parent, HAS_SUBTYPE),
        Some(parent) if parent == ns0(OBJECTS_FOLDER_ID) => (parent, ORGANIZES),
        Some(parent)
            if node_class == NodeClass::Variable
                && row.type_definition == Some(ns0(PROPERTY_TYPE_ID)) =>
        {
            (parent, HAS_PROPERTY)
        }
        Some(parent) => (parent, HAS_COMPONENT),
        None => {
            let (reference, id) = top_level_parent(node_class).expect("Methods have a parent");
            (ns0(id), reference)
        }
    };
    let parent_node_id = (!is_type
        && (line_of.contains_key(&parent) || set.find_node(&parent).is_some()))
    .then(|| parent.clone());
    csv_row.node_id = Some(node_id);
    csv_row.parent = Some(parent.clone());
    csv_row.modelling_rule = modelling_rule;
    Planned {
        row: csv_row,
        node: Some(NewNode {
            node_class,
            browse_name,
            link: ParentLink {
                node_id: parent,
                reference_type: row
                    .reference_type
                    .unwrap_or_else(|| default_reference.to_string()),
            },
            parent_node_id,
            display_name: row.display_name,
            description: row.description,
            type_definition: row.type_definition,
            data_type: row.data_type,
            design: row.design,
        }),
    }
}

/// 見出しの列の位置（大文字・小文字は問わない）
struct Columns {
    node_class: usize,
    browse_name: usize,
    node_id: Option<usize>,
    display_name: Option<usize>,
    parent: Option<usize>,
    reference_type: Option<usize>,
    type_definition: Option<usize>,
    data_type: Option<usize>,
    description: Option<usize>,
    modelling_rule: Option<usize>,
    value_rank: Option<usize>,
    access_level: Option<usize>,
    engineering_units: Option<usize>,
    eu_range: Option<usize>,
    value: Option<usize>,
}

impl Columns {
    fn new(header: &[String]) -> Result<Self, CsvError> {
        let find = |name: &str| {
            header
                .iter()
                .position(|column| column.trim().eq_ignore_ascii_case(name))
        };
        Ok(Self {
            node_class: find("NodeClass").ok_or(CsvError::MissingColumn("NodeClass"))?,
            browse_name: find("BrowseName").ok_or(CsvError::MissingColumn("BrowseName"))?,
            node_id: find("NodeId"),
            display_name: find("DisplayName"),
            parent: find("Parent"),
            reference_type: find("ReferenceType"),
            type_definition: find("TypeDefinition"),
            data_type: find("DataType"),
            description: find("Description"),
            modelling_rule: find("ModellingRule"),
            value_rank: find("ValueRank"),
            access_level: find("AccessLevel"),
            engineering_units: find("EngineeringUnits"),
            eu_range: find("EURange"),
            value: find("Value"),
        })
    }
}

/// RFC 4180 の CSV を、始まりの行番号と値の並びに分ける（空行は飛ばす）
/// CSV の書き出しで数式を止めるために付けた、先頭の `'` を外す
fn unguard_formula(field: String) -> String {
    match field.strip_prefix('\'') {
        Some(rest) if rest.starts_with(super::export::FORMULA_STARTS) => rest.to_string(),
        _ => field,
    }
}

fn records(csv: &str) -> Result<Vec<(usize, Vec<String>)>, CsvError> {
    let text = csv.strip_prefix('\u{feff}').unwrap_or(csv);
    let mut result = Vec::new();
    let mut fields: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut line = 1;
    let mut start = 1;
    let mut chars = text.chars().peekable();
    let mut push_record = |fields: &mut Vec<String>, field: &mut String, start: usize| {
        fields.push(unguard_formula(std::mem::take(field)));
        let record = std::mem::take(fields);
        if !(record.len() == 1 && record[0].trim().is_empty()) {
            result.push((start, record));
        }
    };
    while let Some(c) = chars.next() {
        match c {
            '"' if field.is_empty() => {
                let quote_line = line;
                loop {
                    match chars.next() {
                        Some('"') if chars.peek() == Some(&'"') => {
                            chars.next();
                            field.push('"');
                        }
                        Some('"') => break,
                        Some(c) => {
                            if c == '\n' {
                                line += 1;
                            }
                            field.push(c);
                        }
                        None => return Err(CsvError::UnterminatedQuote(quote_line)),
                    }
                }
            }
            ',' => fields.push(unguard_formula(std::mem::take(&mut field))),
            '\r' | '\n' => {
                if c == '\r' && chars.peek() == Some(&'\n') {
                    chars.next();
                }
                push_record(&mut fields, &mut field, start);
                line += 1;
                start = line;
            }
            c => field.push(c),
        }
    }
    if !field.is_empty() || !fields.is_empty() {
        push_record(&mut fields, &mut field, start);
    }
    if result.is_empty() {
        return Err(CsvError::Empty);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Objects ─ Area
    const TARGET: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:target</Uri></NamespaceUris>
  <Models><Model ModelUri="urn:target"/></Models>
  <Aliases><Alias Alias="PropertyType">i=68</Alias></Aliases>
  <UAObject NodeId="ns=1;i=7" BrowseName="1:Area">
    <DisplayName>Area</DisplayName>
    <References><Reference ReferenceType="Organizes" IsForward="false">i=85</Reference></References>
  </UAObject>
</UANodeSet>"#;

    /// 書き出しと同じ列（大文字・小文字は問わない）。値の無い列は省いてよい
    const CSV: &str = "\u{feff}nodeclass,NodeId,BrowseName,DisplayName,Parent,TypeDefinition,DataType,Description\r\n\
        Object,ns=1;i=100,1:Line,Line 1,i=85,i=58,,\"Main, \"\"north\"\" line\"\r\n\
        Variable,,Speed,,ns=1;i=100,,Double,\r\n\
        \r\n\
        Variable,,1:Serial,,ns=1;i=100,PropertyType,String,\r\n\
        Method,,1:Start,,ns=1;i=7,,,\r\n\
        ObjectType,,1:LineType,,,,,\r\n\
        Object,ns=1;i=200,1:Orphan,,ns=1;i=999,,,\r\n\
        Object,,1:Child,,ns=1;i=200,,,\r\n\
        Method,,1:Lonely,,,,,\r\n\
        Gadget,,1:X,,,,,\r\n\
        Object,ns=1;i=7,1:Dup,,,,,\r\n\
        Object,bad,1:Y,,not a node,ns=1;x=1,,\r\n\
        Object,,,,,,,\r\n";

    fn target() -> NodeSet {
        crate::xml::read_nodeset(TARGET).unwrap()
    }

    fn id(text: &str) -> NodeId {
        NodeId::parse(text).unwrap()
    }

    fn summary(row: &CsvRow) -> String {
        format!(
            "{} {} {} {} {:?}",
            row.line,
            row.node_id.as_ref().map_or("-".into(), |id| id.to_string()),
            row.browse_name,
            row.parent.as_ref().map_or("-".into(), |id| id.to_string()),
            row.problems,
        )
    }

    #[test]
    fn plans_the_nodes_of_each_row_and_why_some_cannot_be_made() {
        let set = target();
        let rows = plan_csv_nodes(&set, CSV).unwrap();
        let summaries: Vec<String> = rows.iter().map(summary).collect();
        assert_eq!(
            summaries,
            [
                "2 ns=1;i=100 1:Line i=85 []",
                // 名前空間の無い BrowseName は NodeSet の名前空間にする。NodeId は空いている番号
                "3 ns=1;i=8 1:Speed ns=1;i=100 []",
                "5 ns=1;i=9 1:Serial ns=1;i=100 []",
                "6 ns=1;i=10 1:Start ns=1;i=7 []",
                // 親の無い型は標準の基底型のサブタイプ
                "7 ns=1;i=11 1:LineType i=58 []",
                "8 - 1:Orphan - [ParentNotFound { node_id: NodeId { namespace_index: 1, identifier: Numeric(999) } }]",
                "9 - 1:Child - [ParentHasProblems { line: 8 }]",
                "10 - 1:Lonely - [NeedsParent]",
                "11 - 1:X - [UnknownNodeClass { value: \"Gadget\" }]",
                "12 - 1:Dup - [DuplicateNodeId { node_id: NodeId { namespace_index: 1, identifier: Numeric(7) } }]",
                "13 - 1:Y - [InvalidNodeId { value: \"bad\" }, InvalidTypeDefinition { value: \"ns=1;x=1\" }, InvalidParent { value: \"not a node\" }]",
                "14 -  - [EmptyBrowseName]",
            ]
        );
        assert_eq!(rows[0].node_class, "Object");
        assert_eq!(set, target(), "planning does not change the NodeSet");
    }

    #[test]
    fn reads_the_value_rank_access_level_unit_range_and_value_of_variables() {
        let csv = "NodeClass,BrowseName,Parent,DataType,ValueRank,AccessLevel,EngineeringUnits,EURange,Value\r\n\
            Variable,1:Level,ns=1;i=7,Double,,rw,CEL,-10..100,12.5\r\n\
            Variable,1:Counts,ns=1;i=7,Int32,1,3,,,\"1, 2\"\r\n\
            Variable,1:Bad,ns=1;i=7,Double,x,7x,parsec,9..1,fast\r\n\
            Object,1:Obj,ns=1;i=7,,1,,,,\r\n\
            Variable,1:NoType,ns=1;i=7,ns=1;i=999,,,,..,1\r\n\
            VariableType,1:LevelType,,Double,-3,R,,,\r\n";
        let mut set = target();
        let rows = plan_csv_nodes(&set, csv).unwrap();
        let invalid = |column: &str, value: &str| CsvProblem::InvalidColumn {
            column: column.into(),
            value: value.into(),
        };
        assert_eq!(rows[0].problems, []);
        assert_eq!(rows[1].problems, []);
        assert_eq!(
            rows[2].problems,
            [
                invalid("ValueRank", "x"),
                invalid("AccessLevel", "7x"),
                invalid("EngineeringUnits", "parsec"),
                invalid("EURange", "9..1"),
                invalid("Value", "fast"),
            ]
        );
        // Variable・VariableType だけの列。AccessLevel は Variable だけ
        assert_eq!(rows[3].problems, [invalid("ValueRank", "1")]);
        assert_eq!(
            rows[4].problems,
            [invalid("EURange", ".."), invalid("Value", "1")]
        );
        assert_eq!(rows[5].problems, [invalid("AccessLevel", "R")]);

        let added = add_csv_nodes(&mut set, csv).unwrap();
        assert_eq!(added.len(), 2);
        let Some(UANode::Variable(level)) = set.find_node(&added[0]) else {
            unreachable!()
        };
        assert_eq!((level.value_rank, level.access_level), (-1, 3));
        assert_eq!(
            level.value.as_deref(),
            Some(r#"<Double xmlns="http://opcfoundation.org/UA/2008/02/Types.xsd">12.5</Double>"#)
        );
        let analog = crate::domain::analog::AnalogItems::new(&set)
            .view(set.find_node(&added[0]).unwrap())
            .unwrap();
        assert_eq!(analog.engineering_units.unwrap().display_name.text, "°C");
        let range = analog.eu_range.unwrap();
        assert_eq!((range.low, range.high), (-10.0, 100.0));
        let Some(UANode::Variable(counts)) = set.find_node(&added[1]) else {
            unreachable!()
        };
        assert_eq!(counts.value_rank, 1);
        assert!(counts
            .value
            .as_deref()
            .unwrap()
            .contains("<Int32>2</Int32>"));
    }

    #[test]
    fn reads_cells_guarded_against_formulas_back() {
        // 書き出しで付けた先頭の ' を外す（数式の文字が続かなければ残す）
        let rows = records("A,B,C,D\r\n'=x,'-1..2,\"'@y, z\",'plain\r\n").unwrap();
        assert_eq!(rows[1].1, ["=x", "-1..2", "@y, z", "'plain"]);
    }

    #[test]
    fn reads_access_levels_units_and_ranges() {
        assert_eq!(access_level("Read"), Some(1));
        assert_eq!(access_level("w"), Some(2));
        assert_eq!(access_level("ReadWrite"), Some(3));
        assert_eq!(access_level("15"), Some(15));
        assert_eq!(access_level("1025"), Some(1025));
        assert_eq!(access_level("4294967296"), None);
        assert_eq!(unit("cel").unwrap().display_name.text, "°C");
        assert_eq!(unit("%").unwrap().description.text, "percent");
        assert_eq!(unit("Metre").unwrap().display_name.text, "m");
        assert_eq!(unit("furlong"), None);
        assert_eq!(range("0..1").map(|r| (r.low, r.high)), Some((0.0, 1.0)));
        assert_eq!(range(" -5.5 .. 5 ").map(|r| r.low), Some(-5.5));
        for bad in ["1", "a..b", "2..1", "0..inf"] {
            assert_eq!(range(bad), None, "{bad}");
        }
    }

    fn refs(set: &NodeSet, text: &str) -> Vec<String> {
        set.find_node(&id(text))
            .unwrap()
            .base()
            .references
            .iter()
            .map(|r| format!("{} {} {}", r.reference_type, r.is_forward, r.target))
            .collect()
    }

    #[test]
    fn adds_the_nodes_of_the_rows_without_problems() {
        let mut set = target();
        let added = add_csv_nodes(&mut set, CSV).unwrap();
        assert_eq!(
            added,
            [
                "ns=1;i=100",
                "ns=1;i=8",
                "ns=1;i=9",
                "ns=1;i=10",
                "ns=1;i=11"
            ]
            .map(id)
        );
        assert_eq!(set.nodes.len(), 6);

        let line = set.find_node(&id("ns=1;i=100")).unwrap();
        assert_eq!(line.base().display_name.text, "Line 1");
        assert_eq!(
            line.base().description.as_ref().unwrap().text,
            "Main, \"north\" line"
        );
        assert_eq!(
            refs(&set, "ns=1;i=100"),
            ["Organizes false i=85", "HasTypeDefinition true i=58"]
        );
        assert!(matches!(line, UANode::Object(o) if o.parent_node_id.is_none()));

        assert_eq!(
            refs(&set, "ns=1;i=8"),
            [
                "HasComponent false ns=1;i=100",
                "HasTypeDefinition true i=63"
            ]
        );
        assert!(matches!(
            set.find_node(&id("ns=1;i=8")).unwrap(),
            UANode::Variable(v) if v.data_type == "Double" && v.parent_node_id == Some(id("ns=1;i=100"))
        ));
        // PropertyType の Variable はプロパティにする
        assert_eq!(
            refs(&set, "ns=1;i=9"),
            [
                "HasProperty false ns=1;i=100",
                "HasTypeDefinition true i=68"
            ]
        );
        assert_eq!(refs(&set, "ns=1;i=10"), ["HasComponent false ns=1;i=7"]);
        assert_eq!(refs(&set, "ns=1;i=11"), ["HasSubtype false i=58"]);
    }

    #[test]
    fn uses_the_reference_type_column_and_types_of_other_rows() {
        let mut set = target();
        let csv = "NodeClass,BrowseName,Parent,ReferenceType,NodeId\n\
            ObjectType,1:MachineType,,,ns=1;i=50\n\
            ObjectType,1:MixerType,ns=1;i=50,,\n\
            Object,1:Panel,ns=1;i=7,Organizes,\n\
            VariableType,1:LevelType,,,\n";
        add_csv_nodes(&mut set, csv).unwrap();
        // NodeId の無い行は、NodeSet で空いている番号を順に使う
        assert_eq!(refs(&set, "ns=1;i=8"), ["HasSubtype false ns=1;i=50"]);
        assert_eq!(
            refs(&set, "ns=1;i=9"),
            ["Organizes false ns=1;i=7", "HasTypeDefinition true i=58"]
        );
        assert_eq!(refs(&set, "ns=1;i=10"), ["HasSubtype false i=63"]);
    }

    /// ObjectType を子ノードごと作る CSV（親は NodeId の代わりに、CSV の行の BrowseName でもよい）
    const TYPE_CSV: &str = "NodeClass,BrowseName,Parent,DataType,ModellingRule\n\
        ObjectType,PumpType,,,\n\
        Property,SerialNumber,PumpType,String,\n\
        Variable,Speed,1:PumpType,Double,optional\n\
        Method,Start,PumpType,,\n\
        Object,Motor,PumpType,,OptionalPlaceholder\n\
        Variable,Current,Motor,Double,\n\
        Variable,Rpm,Motor,Double,None\n\
        ObjectType,BadType,,,Mandatory\n\
        Variable,X,PumpType,,Sometimes\n\
        Variable,Y,BadType,,\n\
        Object,Dup,,,\n\
        Object,Dup,,,\n\
        Variable,W,Dup,,\n\
        Variable,V,Nowhere,,\n";

    #[test]
    fn plans_object_types_with_their_children() {
        let set = target();
        let rows = plan_csv_nodes(&set, TYPE_CSV).unwrap();
        let summaries: Vec<String> = rows
            .iter()
            .map(|row| format!("{} {:?}", summary(row), row.modelling_rule))
            .collect();
        assert_eq!(
            summaries,
            [
                "2 ns=1;i=8 1:PumpType i=58 [] None",
                // 型の子は、ModellingRule が無ければ Mandatory
                "3 ns=1;i=9 1:SerialNumber ns=1;i=8 [] Some(Mandatory)",
                "4 ns=1;i=10 1:Speed ns=1;i=8 [] Some(Optional)",
                "5 ns=1;i=11 1:Start ns=1;i=8 [] Some(Mandatory)",
                "6 ns=1;i=12 1:Motor ns=1;i=8 [] Some(OptionalPlaceholder)",
                // インスタンス宣言の子も Mandatory。None と書けば付けない
                "7 ns=1;i=13 1:Current ns=1;i=12 [] Some(Mandatory)",
                "8 ns=1;i=14 1:Rpm ns=1;i=12 [] None",
                "9 - 1:BadType - [ModellingRuleOnType] None",
                "10 - 1:X - [InvalidModellingRule { value: \"Sometimes\" }] None",
                "11 - 1:Y - [ParentHasProblems { line: 9 }] None",
                "12 ns=1;i=15 1:Dup i=85 [] None",
                "13 ns=1;i=16 1:Dup i=85 [] None",
                "14 - 1:W - [AmbiguousParent { value: \"Dup\" }] None",
                "15 - 1:V - [InvalidParent { value: \"Nowhere\" }] None",
            ]
        );
        assert_eq!(rows[1].node_class, "Property");
    }

    #[test]
    fn adds_object_types_with_their_children() {
        let mut set = target();
        add_csv_nodes(&mut set, TYPE_CSV).unwrap();
        assert_eq!(refs(&set, "ns=1;i=8"), ["HasSubtype false i=58"]);
        // Property は PropertyType の Variable
        assert_eq!(
            refs(&set, "ns=1;i=9"),
            [
                "HasProperty false ns=1;i=8",
                "HasTypeDefinition true i=68",
                "i=37 true i=78"
            ]
        );
        assert!(matches!(
            set.find_node(&id("ns=1;i=9")).unwrap(),
            UANode::Variable(v) if v.data_type == "String" && v.parent_node_id == Some(id("ns=1;i=8"))
        ));
        assert_eq!(
            refs(&set, "ns=1;i=10"),
            [
                "HasComponent false ns=1;i=8",
                "HasTypeDefinition true i=63",
                "i=37 true i=80"
            ]
        );
        assert_eq!(
            refs(&set, "ns=1;i=11"),
            ["HasComponent false ns=1;i=8", "i=37 true i=78"]
        );
        assert_eq!(
            refs(&set, "ns=1;i=12"),
            [
                "HasComponent false ns=1;i=8",
                "HasTypeDefinition true i=58",
                "i=37 true i=11508"
            ]
        );
        assert_eq!(
            refs(&set, "ns=1;i=14"),
            [
                "HasComponent false ns=1;i=12",
                "HasTypeDefinition true i=63"
            ]
        );
    }

    #[test]
    fn gives_children_of_existing_types_and_declarations_a_modelling_rule() {
        let mut set = target();
        add_csv_nodes(
            &mut set,
            "NodeClass,BrowseName,Parent,NodeId\n\
             ObjectType,DeviceType,,ns=1;i=50\n\
             Object,Panel,ns=1;i=50,ns=1;i=51\n",
        )
        .unwrap();
        // 別の CSV で、すでにある型・インスタンス宣言の下に作る
        let rows = plan_csv_nodes(
            &set,
            "NodeClass,BrowseName,Parent\n\
             Property,Model,ns=1;i=50\n\
             Variable,Lamp,ns=1;i=51\n\
             Variable,Level,ns=1;i=7\n",
        )
        .unwrap();
        let rules: Vec<_> = rows.iter().map(|row| row.modelling_rule).collect();
        assert_eq!(
            rules,
            [
                Some(ModellingRule::Mandatory),
                Some(ModellingRule::Mandatory),
                None
            ]
        );
    }

    #[test]
    fn reports_files_that_cannot_be_read() {
        let set = target();
        assert_eq!(plan_csv_nodes(&set, " \n"), Err(CsvError::Empty));
        assert_eq!(
            plan_csv_nodes(&set, "NodeClass,NodeId\nObject,ns=1;i=1\n"),
            Err(CsvError::MissingColumn("BrowseName"))
        );
        assert_eq!(
            plan_csv_nodes(&set, "BrowseName\n1:A\n"),
            Err(CsvError::MissingColumn("NodeClass"))
        );
        assert_eq!(
            plan_csv_nodes(&set, "NodeClass,BrowseName\nObject,\"1:A\n"),
            Err(CsvError::UnterminatedQuote(2))
        );
        // 値の中の改行も 1 つの値として読む
        let rows = plan_csv_nodes(
            &set,
            "NodeClass,BrowseName,Description\nObject,1:A,\"x\ny\"\nObject,1:B\n",
        )
        .unwrap();
        assert_eq!(rows.iter().map(|r| r.line).collect::<Vec<_>>(), [2, 4]);
    }

    #[test]
    fn uses_namespace_zero_when_the_nodeset_has_no_namespace() {
        let set = crate::xml::read_nodeset(
            r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd"></UANodeSet>"#,
        )
        .unwrap();
        let rows = plan_csv_nodes(&set, "NodeClass,BrowseName\nObject,Pump\n").unwrap();
        assert_eq!(rows[0].browse_name, "Pump");
        assert_eq!(rows[0].node_id, Some(id("i=1")));
    }

    #[test]
    fn serializes_problems_with_their_kind() {
        let value = serde_json::to_value(CsvProblem::ParentHasProblems { line: 3 }).unwrap();
        assert_eq!(
            value,
            serde_json::json!({ "kind": "parentHasProblems", "line": 3 })
        );
        let row = &plan_csv_nodes(
            &target(),
            "NodeClass,BrowseName,Parent\nObjectType,T,\nProperty,P,T\n",
        )
        .unwrap()[1];
        assert_eq!(
            serde_json::to_value(row).unwrap()["modellingRule"],
            "Mandatory"
        );
    }

    #[test]
    fn rejects_rows_whose_parents_lead_back_to_themselves() {
        let rows = plan_csv_nodes(
            &target(),
            "NodeClass,NodeId,BrowseName,Parent\n\
             Object,,A,B\n\
             Object,,B,A\n\
             Object,,Self,Self\n\
             Object,ns=1;i=50,ById,ns=1;i=51\n\
             Object,ns=1;i=51,ByName,ById\n\
             Object,,Child,A\n\
             Object,,Fine,ns=1;i=7\n\
             Object,,Below,Fine\n",
        )
        .unwrap();
        let summaries: Vec<String> = rows.iter().map(summary).collect();
        assert_eq!(
            summaries,
            [
                "2 - 1:A - [CircularParent]",
                "3 - 1:B - [CircularParent]",
                "4 - 1:Self - [CircularParent]",
                "5 - 1:ById - [CircularParent]",
                "6 - 1:ByName - [CircularParent]",
                "7 - 1:Child - [ParentHasProblems { line: 2 }]",
                "8 ns=1;i=8 1:Fine ns=1;i=7 []",
                "9 ns=1;i=9 1:Below ns=1;i=8 []",
            ]
        );
    }
}
