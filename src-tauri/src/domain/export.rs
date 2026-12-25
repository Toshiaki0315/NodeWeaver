//! ノードの一覧を CSV・Markdown の表に、選んだノードを部分的な NodeSet2.xml に、
//! DataType の定義を XML Schema・JSON Schema・OPC Binary の型辞書に、または ModelDesign XML に書き出す

use std::borrow::Cow;
use std::collections::HashSet;

use serde::Deserialize;

use super::analog::AnalogItems;
use super::binary_schema::export_binary_schema;
use super::design_notes::{design_notes, DesignNotes};
use super::hierarchy::{build_tree_with_references, HierarchicalTypes, TreeItem};
use super::model_design::to_model_design;
use super::references::ReferenceLibrary;
use super::release_filter::without_release_status;
use super::schema::{json_schema, xml_schema};
use super::subset::subset_nodeset;
use super::type_attributes::modelling_rule;
use super::{NodeId, NodeSet, ReleaseStatus, UANode};
use crate::xml::variant::{array_value_items, scalar_value_text};

/// 書き出す表の形式
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ExportFormat {
    Csv,
    Markdown,
    /// 選んだノードとその依存先だけの NodeSet2.xml
    NodeSet,
    /// 選んだノードが使う DataType の XML Schema（OPC UA の XML エンコーディング）
    XmlSchema,
    /// 選んだノードが使う DataType の JSON Schema（OPC UA の JSON エンコーディング）
    JsonSchema,
    /// 選んだノードとその依存先の、UA-ModelCompiler の入力形式（ModelDesign XML）
    ModelDesign,
    /// 選んだノードが使う DataType の OPC Binary の型辞書（`.bsd`）
    BinarySchema,
}

const COLUMNS: [&str; 14] = [
    "NodeClass",
    "NodeId",
    "BrowseName",
    "DisplayName",
    "Parent",
    "TypeDefinition",
    "DataType",
    "Description",
    "ModellingRule",
    "ValueRank",
    "AccessLevel",
    "EngineeringUnits",
    "EURange",
    "Value",
];

/// `node_ids` のノードとその子孫（空ならすべてのノード）を、ツリーの順に表にする。
/// Parent はツリーの親（無ければ NodeSet の外の親）。NodeSet2.xml では依存するノードも書く。
/// ReleaseStatus が `excluded` のノードと、それに依存するノードは書かない。
/// NodeSet に無いノードを選んでいれば、その NodeId を返す
pub fn export_nodes(
    set: &NodeSet,
    node_ids: &[NodeId],
    format: ExportFormat,
    excluded: &[ReleaseStatus],
) -> Result<String, NodeId> {
    export_nodes_with_references(
        set,
        &ReferenceLibrary::default(),
        node_ids,
        format,
        excluded,
    )
}

/// [`export_nodes`] と同じ。参照用 NodeSet `library` の参照型も使って親を決め、
/// 型辞書（`.bsd`）では `library` の型も名前で書く
pub fn export_nodes_with_references(
    set: &NodeSet,
    library: &ReferenceLibrary,
    node_ids: &[NodeId],
    format: ExportFormat,
    excluded: &[ReleaseStatus],
) -> Result<String, NodeId> {
    if let Some(missing) = node_ids.iter().find(|id| set.find_node(id).is_none()) {
        return Err(missing.clone());
    }
    // 除いたノードを選んでいても、`node_ids` からは外さない（空にするとすべてのノードになるため）
    let filtered;
    let set = if excluded.is_empty() {
        set
    } else {
        filtered = without_release_status(set, library, excluded);
        &filtered
    };
    // 選んだノードとその依存先（空ならすべて）
    let chosen = || {
        if node_ids.is_empty() {
            Cow::Borrowed(set)
        } else {
            Cow::Owned(subset_nodeset(set, library, node_ids))
        }
    };
    Ok(match format {
        ExportFormat::Csv => csv(table(set, library, node_ids)),
        ExportFormat::Markdown => markdown(table(set, library, node_ids)),
        ExportFormat::NodeSet => crate::xml::write_nodeset(&chosen()),
        ExportFormat::XmlSchema => xml_schema(&chosen(), library),
        ExportFormat::JsonSchema => json_schema(&chosen(), library),
        ExportFormat::ModelDesign => {
            crate::xml::model_design::write_model_design(&to_model_design(&chosen()))
        }
        ExportFormat::BinarySchema => export_binary_schema(&chosen(), library),
    })
}

/// 表の見出しと行（ツリーの順）。設計書の項目の列は、書き出すノードのどれかに記録があるときだけ足す
fn table(
    set: &NodeSet,
    library: &ReferenceLibrary,
    node_ids: &[NodeId],
) -> (Vec<String>, Vec<Vec<String>>) {
    let types = HierarchicalTypes::new(set, library);
    let analog_items = AnalogItems::new(set);
    let chosen: HashSet<&NodeId> = node_ids.iter().collect();
    let mut rows = Vec::new();
    for item in build_tree_with_references(set, library) {
        collect(set, &item, None, chosen.is_empty(), &chosen, &mut rows);
    }
    let notes: Vec<Option<DesignNotes>> = rows
        .iter()
        .map(|(index, _)| design_notes(&set.nodes[*index]))
        .collect();
    let with_notes = notes.iter().any(Option::is_some);
    let mut header: Vec<String> = COLUMNS.iter().map(|c| c.to_string()).collect();
    if with_notes {
        header.extend(DesignNotes::COLUMNS.iter().map(|c| c.to_string()));
    }
    let rows = rows
        .into_iter()
        .zip(notes)
        .map(|((index, parent), notes)| {
            let mut cells = row(
                &types,
                &analog_items,
                set,
                &set.nodes[index],
                parent.map(|p| &set.nodes[p]),
            )
            .to_vec();
            if with_notes {
                let notes = notes.unwrap_or_default();
                cells.extend(notes.values().map(|v| v.unwrap_or_default().to_string()));
            }
            cells
        })
        .collect();
    (header, rows)
}

/// 書き出すノードの番号と、そのツリーの親の番号を、ツリーの順に集める
fn collect(
    set: &NodeSet,
    item: &TreeItem,
    parent: Option<usize>,
    included: bool,
    chosen: &HashSet<&NodeId>,
    rows: &mut Vec<(usize, Option<usize>)>,
) {
    let included = included || chosen.contains(set.nodes[item.index].node_id());
    if included {
        rows.push((item.index, parent));
    }
    for child in &item.children {
        collect(set, child, Some(item.index), included, chosen, rows);
    }
}

fn row(
    types: &HierarchicalTypes,
    analog_items: &AnalogItems,
    set: &NodeSet,
    node: &UANode,
    parent: Option<&UANode>,
) -> [String; 14] {
    let base = node.base();
    let parent = parent.map(|p| p.node_id().to_string()).or_else(|| {
        base.references
            .iter()
            .find(|r| !r.is_forward && types.is_hierarchical(&r.reference_type))
            .map(|r| r.target.to_string())
    });
    let type_definition = set.type_definition(node).map(|id| id.to_string());
    let (data_type, value_rank, access_level, value) = match node {
        UANode::Variable(v) => (
            v.data_type.clone(),
            Some(v.value_rank),
            Some(v.access_level),
            v.value.as_deref(),
        ),
        UANode::VariableType(v) => (
            v.data_type.clone(),
            Some(v.value_rank),
            None,
            v.value.as_deref(),
        ),
        _ => (String::new(), None, None, None),
    };
    let analog = analog_items.view(node);
    [
        node.node_class()
            .element_name()
            .trim_start_matches("UA")
            .to_string(),
        base.node_id.to_string(),
        base.browse_name.to_string(),
        base.display_name.text.clone(),
        parent.unwrap_or_default(),
        type_definition.unwrap_or_default(),
        data_type,
        base.description
            .as_ref()
            .map(|d| d.text.clone())
            .unwrap_or_default(),
        modelling_rule(set, node)
            .map(|rule| format!("{rule:?}"))
            .unwrap_or_default(),
        value_rank.map(|rank| rank.to_string()).unwrap_or_default(),
        access_level.map(access_level_name).unwrap_or_default(),
        analog
            .as_ref()
            .and_then(|analog| analog.engineering_units.as_ref())
            .map(|unit| unit.display_name.text.clone())
            .unwrap_or_default(),
        analog
            .and_then(|analog| analog.eu_range)
            .map(|range| format!("{}..{}", range.low, range.high))
            .unwrap_or_default(),
        value.map(value_text).unwrap_or_default(),
    ]
}

/// AccessLevel の表記（読み・書きだけなら名前、ほかのビットがあれば数）
pub(super) fn access_level_name(level: u32) -> String {
    match level {
        1 => "Read".into(),
        2 => "Write".into(),
        3 => "ReadWrite".into(),
        other => other.to_string(),
    }
}

/// 組み込みスカラー型の Value の文字列（配列は `, ` で区切る）。ほかの値は空
fn value_text(raw: &str) -> String {
    scalar_value_text(raw)
        .or_else(|| array_value_items(raw).map(|(_, items)| items.join(", ")))
        .unwrap_or_default()
}

/// RFC 4180 の CSV（区切り・引用符・改行を含む値は引用符で囲む）
/// 表計算ソフトが数式として実行してしまう、セルの先頭の文字
pub(super) const FORMULA_STARTS: [char; 6] = ['=', '+', '-', '@', '\t', '\r'];

/// 数式として実行されないよう、数式の文字で始まるセルの先頭に `'` を付ける（数はそのまま）
fn guard_formula(cell: &str) -> String {
    let is_number = cell.parse::<f64>().is_ok_and(f64::is_finite);
    if cell.starts_with(FORMULA_STARTS) && !is_number {
        format!("'{cell}")
    } else {
        cell.to_string()
    }
}

fn csv((header, rows): (Vec<String>, Vec<Vec<String>>)) -> String {
    let line = |cells: &[String]| {
        let cells: Vec<String> = cells
            .iter()
            .map(|cell| {
                let cell = guard_formula(cell);
                if cell.contains([',', '"', '\n', '\r']) {
                    format!("\"{}\"", cell.replace('"', "\"\""))
                } else {
                    cell
                }
            })
            .collect();
        format!("{}\r\n", cells.join(","))
    };
    let mut out = line(&header);
    for cells in rows {
        out.push_str(&line(&cells));
    }
    out
}

/// GitHub 形式の Markdown の表（`|` はエスケープし、改行は `<br>` にする）
fn markdown((header, rows): (Vec<String>, Vec<Vec<String>>)) -> String {
    let line = |cells: &[String]| {
        let cells: Vec<String> = cells
            .iter()
            .map(|cell| {
                cell.replace('|', "\\|")
                    .replace("\r\n", "<br>")
                    .replace(['\n', '\r'], "<br>")
            })
            .collect();
        format!("| {} |\n", cells.join(" | "))
    };
    let mut out = line(&header);
    out.push_str(&format!("|{}\n", " --- |".repeat(header.len())));
    for cells in rows {
        out.push_str(&line(&cells));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ReleaseStatus;

    /// Objects ─ Plant ─┬ Boiler ─ Temperature
    ///                  └ Pump
    /// と BoilerType
    const PLANT: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:plant</Uri></NamespaceUris>
  <Aliases><Alias Alias="HasComponent">i=47</Alias></Aliases>
  <UAObject NodeId="ns=1;i=1" BrowseName="1:Plant">
    <DisplayName>Plant</DisplayName>
    <Description>Main plant, "north" site</Description>
    <References>
      <Reference ReferenceType="Organizes" IsForward="false">i=85</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=2</Reference>
      <Reference ReferenceType="HasTypeDefinition">i=61</Reference>
    </References>
  </UAObject>
  <UAObject NodeId="ns=1;i=2" BrowseName="1:Boiler">
    <DisplayName>Boiler | A</DisplayName>
    <References>
      <Reference ReferenceType="i=40">ns=1;i=10</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=3</Reference>
    </References>
  </UAObject>
  <UAVariable NodeId="ns=1;i=3" BrowseName="1:Temperature" DataType="Double">
    <DisplayName>Temperature</DisplayName>
    <Description>Water temperature
in degrees</Description>
    <References><Reference ReferenceType="HasTypeDefinition">i=63</Reference></References>
  </UAVariable>
  <UAObject NodeId="ns=1;i=4" BrowseName="1:Pump">
    <DisplayName>Pump</DisplayName>
    <References><Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=1</Reference></References>
  </UAObject>
  <UAObjectType NodeId="ns=1;i=10" BrowseName="1:BoilerType">
    <DisplayName>BoilerType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=58</Reference></References>
  </UAObjectType>
</UANodeSet>"#;

    fn plant() -> NodeSet {
        crate::xml::read_nodeset(PLANT).unwrap()
    }

    fn ids(texts: &[&str]) -> Vec<NodeId> {
        texts.iter().map(|t| NodeId::parse(t).unwrap()).collect()
    }

    #[test]
    fn writes_every_node_as_csv_in_tree_order() {
        let csv = export_nodes(&plant(), &[], ExportFormat::Csv, &[]).unwrap();
        assert_eq!(
            csv,
            "NodeClass,NodeId,BrowseName,DisplayName,Parent,TypeDefinition,DataType,Description,ModellingRule,ValueRank,AccessLevel,EngineeringUnits,EURange,Value\r\n\
             Object,ns=1;i=1,1:Plant,Plant,i=85,i=61,,\"Main plant, \"\"north\"\" site\",,,,,,\r\n\
             Object,ns=1;i=2,1:Boiler,Boiler | A,ns=1;i=1,ns=1;i=10,,,,,,,,\r\n\
             Variable,ns=1;i=3,1:Temperature,Temperature,ns=1;i=2,i=63,Double,\"Water temperature\nin degrees\",,-1,Read,,,\r\n\
             Object,ns=1;i=4,1:Pump,Pump,ns=1;i=1,,,,,,,,,\r\n\
             ObjectType,ns=1;i=10,1:BoilerType,BoilerType,i=58,,,,,,,,,\r\n"
        );
    }

    #[test]
    fn writes_the_chosen_nodes_with_their_descendants_as_markdown() {
        // 選んだ子孫は祖先と一緒に、ツリーの順に 1 回だけ書く
        let markdown = export_nodes(
            &plant(),
            &ids(&["ns=1;i=3", "ns=1;i=2"]),
            ExportFormat::Markdown,
            &[],
        )
        .unwrap();
        assert_eq!(
            markdown,
            "| NodeClass | NodeId | BrowseName | DisplayName | Parent | TypeDefinition | DataType | Description | ModellingRule | ValueRank | AccessLevel | EngineeringUnits | EURange | Value |\n\
             | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |\n\
             | Object | ns=1;i=2 | 1:Boiler | Boiler \\| A | ns=1;i=1 | ns=1;i=10 |  |  |  |  |  |  |  |  |\n\
             | Variable | ns=1;i=3 | 1:Temperature | Temperature | ns=1;i=2 | i=63 | Double | Water temperature<br>in degrees |  | -1 | Read |  |  |  |\n"
        );
    }

    #[test]
    fn writes_the_design_columns_and_reads_them_back_from_csv() {
        // CSV から作ったノードを書き出すと、同じ値が同じ列に出る
        let mut set = plant();
        let source = "NodeClass,BrowseName,Parent,DataType,ModellingRule,ValueRank,AccessLevel,EngineeringUnits,EURange,Value\r\n\
            Variable,1:Level,ns=1;i=10,Double,Optional,,ReadWrite,°C,0..100.5,12.5\r\n\
            Variable,1:Tags,ns=1;i=2,String,,1,2,,,\"a, b\"\r\n\
            VariableType,1:LevelType,,Double,,-2,,,,\r\n";
        let added = crate::domain::csv_nodes::add_csv_nodes(&mut set, source).unwrap();
        assert_eq!(added.len(), 3);
        let csv = export_nodes(&set, &added, ExportFormat::Csv, &[]).unwrap();
        let lines: Vec<&str> = csv.lines().collect();
        assert_eq!(
            lines[1..],
            [
                // ツリーの順（Boiler の子が BoilerType の子より先）
                "Variable,ns=1;i=12,1:Tags,Tags,ns=1;i=2,i=63,String,,,1,Write,,,\"a, b\"",
                "Variable,ns=1;i=11,1:Level,Level,ns=1;i=10,i=63,Double,,Optional,-1,ReadWrite,°C,0..100.5,12.5",
                // 型の子（インスタンス宣言）のプロパティには ModellingRule が付く
                "Variable,ns=1;i=14,EngineeringUnits,EngineeringUnits,ns=1;i=11,i=68,i=887,,Optional,-1,Read,,,",
                "Variable,ns=1;i=15,EURange,EURange,ns=1;i=11,i=68,i=884,,Mandatory,-1,Read,,,",
                "VariableType,ns=1;i=13,1:LevelType,LevelType,i=63,,Double,,,-2,,,,",
            ]
        );
    }

    #[test]
    fn keeps_spreadsheets_from_running_cells_as_formulas() {
        // 表計算ソフトが数式として実行する =, +, -, @ で始まる文字は ' で止める（数は止めない）
        let mut set = plant();
        let source = "NodeClass,BrowseName,Parent,DisplayName,Description,DataType,ValueRank,EURange,Value\r\n\
            Variable,1:Level,ns=1;i=1,@SUM(1),\"=HYPERLINK(\"\"http://x\"\")\",Double,-2,-10..10,-2.5\r\n";
        let added = crate::domain::csv_nodes::add_csv_nodes(&mut set, source).unwrap();
        let csv = export_nodes(&set, &added, ExportFormat::Csv, &[]).unwrap();
        let line = csv.lines().find(|line| line.contains("1:Level")).unwrap();
        assert!(line.contains(",'@SUM(1),"), "{line}");
        assert!(
            line.contains(",\"'=HYPERLINK(\"\"http://x\"\")\","),
            "{line}"
        );
        assert!(line.contains(",-2,"), "{line}");
        assert!(line.ends_with(",'-10..10,-2.5"), "{line}");
    }

    #[test]
    fn adds_the_design_note_columns_when_a_node_has_notes() {
        let mut editor = crate::domain::NodeSetEditor::new(plant());
        let edit = serde_json::from_value(serde_json::json!({
            "type": "setDesignNotes",
            "nodeId": "ns=1;i=3",
            "owner": "PLC 1",
            "updateCycle": "100 ms",
            "remarks": "a | b",
        }))
        .unwrap();
        editor.apply(edit).unwrap();
        let markdown = export_nodes(
            editor.set(),
            &ids(&["ns=1;i=3", "ns=1;i=4"]),
            ExportFormat::Markdown,
            &[],
        )
        .unwrap();
        let lines: Vec<&str> = markdown.lines().collect();
        assert!(lines[0].ends_with(
            "| Value | Owner | UpdateCycle | Retention | ErrorCondition | Verification | Remarks |"
        ));
        assert_eq!(lines[1].matches("---").count(), 20);
        assert!(lines[2].ends_with("| -1 | Read |  |  |  | PLC 1 | 100 ms |  |  |  | a \\| b |"));
        assert!(lines[3].ends_with("|  |  |  |  |  |  |  |  |  |  |  |  |"));
        // 記録の無いノードだけなら列を足さない
        let csv = export_nodes(editor.set(), &ids(&["ns=1;i=4"]), ExportFormat::Csv, &[]).unwrap();
        assert!(csv.starts_with("NodeClass,") && csv.lines().next().unwrap().ends_with(",Value"));
    }

    #[test]
    fn names_the_access_levels() {
        let names: Vec<String> = [0, 1, 2, 3, 5, 1025]
            .into_iter()
            .map(access_level_name)
            .collect();
        assert_eq!(names, ["0", "Read", "Write", "ReadWrite", "5", "1025"]);
    }

    #[test]
    fn refuses_nodes_that_are_not_in_the_nodeset() {
        assert_eq!(
            export_nodes(
                &plant(),
                &ids(&["ns=1;i=1", "ns=1;i=99"]),
                ExportFormat::Csv,
                &[]
            ),
            Err(NodeId::numeric(1, 99))
        );
    }

    #[test]
    fn reads_the_format_from_its_name() {
        let formats: Vec<ExportFormat> = serde_json::from_value(serde_json::json!([
            "csv",
            "markdown",
            "nodeSet",
            "xmlSchema",
            "jsonSchema",
            "modelDesign",
            "binarySchema"
        ]))
        .unwrap();
        assert_eq!(
            formats,
            [
                ExportFormat::Csv,
                ExportFormat::Markdown,
                ExportFormat::NodeSet,
                ExportFormat::XmlSchema,
                ExportFormat::JsonSchema,
                ExportFormat::ModelDesign,
                ExportFormat::BinarySchema
            ]
        );
    }

    #[test]
    fn writes_the_chosen_nodes_with_their_dependencies_as_a_nodeset() {
        let xml = export_nodes(&plant(), &ids(&["ns=1;i=2"]), ExportFormat::NodeSet, &[]).unwrap();
        let subset = crate::xml::read_nodeset(&xml).unwrap();
        let written: Vec<String> = subset
            .nodes
            .iter()
            .map(|n| n.node_id().to_string())
            .collect();
        assert_eq!(written, ["ns=1;i=2", "ns=1;i=3", "ns=1;i=10"]);
        assert_eq!(subset.namespace_uris, plant().namespace_uris);
    }

    #[test]
    fn leaves_out_nodes_by_release_status() {
        let mut set = plant();
        set.nodes[1].base_mut().release_status = ReleaseStatus::Draft;
        // 選んだノードが除かれても、ほかのノードは書く
        let csv = export_nodes(
            &set,
            &ids(&["ns=1;i=2", "ns=1;i=4"]),
            ExportFormat::Csv,
            &[ReleaseStatus::Draft],
        )
        .unwrap();
        assert_eq!(
            csv,
            "NodeClass,NodeId,BrowseName,DisplayName,Parent,TypeDefinition,DataType,Description,ModellingRule,ValueRank,AccessLevel,EngineeringUnits,EURange,Value\r\n\
             Object,ns=1;i=4,1:Pump,Pump,ns=1;i=1,,,,,,,,,\r\n"
        );
        let xml = export_nodes(&set, &[], ExportFormat::NodeSet, &[ReleaseStatus::Draft]).unwrap();
        let written: Vec<String> = crate::xml::read_nodeset(&xml)
            .unwrap()
            .nodes
            .iter()
            .map(|n| n.node_id().to_string())
            .collect();
        assert_eq!(written, ["ns=1;i=1", "ns=1;i=4", "ns=1;i=10"]);
        // 選んだノードがすべて除かれたら、何も書かない（すべてのノードにはしない）
        let xml = export_nodes(
            &set,
            &ids(&["ns=1;i=2"]),
            ExportFormat::NodeSet,
            &[ReleaseStatus::Draft],
        )
        .unwrap();
        assert!(crate::xml::read_nodeset(&xml).unwrap().nodes.is_empty());
    }

    #[test]
    fn writes_schemas_of_the_data_types_the_chosen_nodes_use() {
        let xml = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:boiler</Uri></NamespaceUris>
  <UADataType NodeId="ns=1;i=1" BrowseName="1:Mode">
    <DisplayName>Mode</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=29</Reference></References>
    <Definition Name="1:Mode"><Field Name="Off" Value="0"/></Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=2" BrowseName="1:Settings">
    <DisplayName>Settings</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=22</Reference></References>
    <Definition Name="1:Settings"><Field Name="Mode" DataType="ns=1;i=1"/></Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=3" BrowseName="1:Other">
    <DisplayName>Other</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=29</Reference></References>
    <Definition Name="1:Other"><Field Name="A" Value="0"/></Definition>
  </UADataType>
</UANodeSet>"#;
        let set = crate::xml::read_nodeset(xml).unwrap();
        let xsd = export_nodes(&set, &[], ExportFormat::XmlSchema, &[]).unwrap();
        assert_eq!(
            xsd,
            crate::domain::schema::xml_schema(&set, &ReferenceLibrary::default())
        );
        // 選んだ DataType と、そのフィールドの DataType だけ
        let json = export_nodes(&set, &ids(&["ns=1;i=2"]), ExportFormat::JsonSchema, &[]).unwrap();
        let schema: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            schema["$defs"]
                .as_object()
                .unwrap()
                .keys()
                .collect::<Vec<_>>(),
            ["Mode", "Settings"]
        );
        // OPC Binary の型辞書（.bsd）も同じ範囲の DataType を書く
        let bsd = export_nodes(&set, &ids(&["ns=1;i=2"]), ExportFormat::BinarySchema, &[]).unwrap();
        assert!(bsd.contains(r#"<opc:EnumeratedType Name="Mode" LengthInBits="32">"#));
        assert!(bsd.contains(r#"<opc:Field Name="Mode" TypeName="tns:Mode"/>"#));
        assert!(!bsd.contains("Other"), "{bsd}");
    }

    #[test]
    fn writes_the_chosen_nodes_as_a_model_design() {
        use crate::domain::model_design::to_model_design;
        use crate::xml::model_design::{read_model_design, write_model_design};
        let all = export_nodes(&plant(), &[], ExportFormat::ModelDesign, &[]).unwrap();
        assert_eq!(all, write_model_design(&to_model_design(&plant())));
        let chosen = export_nodes(
            &plant(),
            &ids(&["ns=1;i=10"]),
            ExportFormat::ModelDesign,
            &[],
        )
        .unwrap();
        let design = read_model_design(&chosen).unwrap();
        let names: Vec<&str> = design
            .nodes
            .iter()
            .map(|n| n.symbolic_name.as_str())
            .collect();
        assert_eq!(names, ["BoilerType"]);
    }

    #[test]
    fn writes_every_node_as_a_nodeset() {
        let xml = export_nodes(&plant(), &[], ExportFormat::NodeSet, &[]).unwrap();
        assert_eq!(xml, crate::xml::write_nodeset(&plant()));
    }

    #[test]
    fn leaves_control_characters_out_of_every_xml_format() {
        let source = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:plant</Uri></NamespaceUris>
  <UADataType NodeId="ns=1;i=1" BrowseName="1:Mode"><DisplayName>Mode</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=29</Reference></References>
    <Definition Name="1:Mode"><Field Name="Off" Value="0"/></Definition></UADataType>
</UANodeSet>"#;
        let mut set = crate::xml::read_nodeset(source).unwrap();
        let UANode::DataType(data_type) = &mut set.nodes[0] else {
            unreachable!()
        };
        data_type.base.browse_name.name = "Mo\u{b}de".into();
        data_type.definition.as_mut().unwrap().fields[0].name = "O\u{0}ff".into();
        for format in [
            ExportFormat::NodeSet,
            ExportFormat::XmlSchema,
            ExportFormat::BinarySchema,
            ExportFormat::ModelDesign,
        ] {
            let written = export_nodes(&set, &[], format, &[]).unwrap();
            assert!(written.contains("Mode"), "{format:?}: {written}");
            assert!(!written.contains(['\u{b}', '\u{0}']), "{format:?}");
        }
    }
}
