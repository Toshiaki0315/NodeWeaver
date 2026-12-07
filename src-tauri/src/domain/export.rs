//! ノードの一覧を CSV・Markdown の表に、選んだノードを部分的な NodeSet2.xml に、
//! DataType の定義を XML Schema・JSON Schema に、または ModelDesign XML に書き出す

use std::borrow::Cow;
use std::collections::HashSet;

use serde::Deserialize;

use super::editor::same_reference_type;
use super::hierarchy::{build_tree, is_hierarchical_reference_type, TreeItem};
use super::model_design::to_model_design;
use super::release_filter::without_release_status;
use super::schema::{json_schema, xml_schema};
use super::subset::subset_nodeset;
use super::{NodeId, NodeSet, ReleaseStatus, UANode};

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
}

const COLUMNS: [&str; 8] = [
    "NodeClass",
    "NodeId",
    "BrowseName",
    "DisplayName",
    "Parent",
    "TypeDefinition",
    "DataType",
    "Description",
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
    if let Some(missing) = node_ids.iter().find(|id| set.find_node(id).is_none()) {
        return Err(missing.clone());
    }
    // 除いたノードを選んでいても、`node_ids` からは外さない（空にするとすべてのノードになるため）
    let filtered;
    let set = if excluded.is_empty() {
        set
    } else {
        filtered = without_release_status(set, excluded);
        &filtered
    };
    // 選んだノードとその依存先（空ならすべて）
    let chosen = || {
        if node_ids.is_empty() {
            Cow::Borrowed(set)
        } else {
            Cow::Owned(subset_nodeset(set, node_ids))
        }
    };
    Ok(match format {
        ExportFormat::Csv => csv(table_rows(set, node_ids)),
        ExportFormat::Markdown => markdown(table_rows(set, node_ids)),
        ExportFormat::NodeSet => crate::xml::write_nodeset(&chosen()),
        ExportFormat::XmlSchema => xml_schema(&chosen()),
        ExportFormat::JsonSchema => json_schema(&chosen()),
        ExportFormat::ModelDesign => {
            crate::xml::model_design::write_model_design(&to_model_design(&chosen()))
        }
    })
}

/// 表に書く行を、ツリーの順に
fn table_rows<'a>(set: &'a NodeSet, node_ids: &[NodeId]) -> impl Iterator<Item = [String; 8]> + 'a {
    let chosen: HashSet<&NodeId> = node_ids.iter().collect();
    let mut rows = Vec::new();
    for item in build_tree(set) {
        collect(set, &item, None, chosen.is_empty(), &chosen, &mut rows);
    }
    rows.into_iter()
        .map(|(index, parent)| row(set, &set.nodes[index], parent.map(|p| &set.nodes[p])))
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

fn row(set: &NodeSet, node: &UANode, parent: Option<&UANode>) -> [String; 8] {
    let base = node.base();
    let parent = parent.map(|p| p.node_id().to_string()).or_else(|| {
        base.references
            .iter()
            .find(|r| !r.is_forward && is_hierarchical_reference_type(set, &r.reference_type))
            .map(|r| r.target.to_string())
    });
    let type_definition = base
        .references
        .iter()
        .find(|r| r.is_forward && same_reference_type(set, &r.reference_type, "HasTypeDefinition"))
        .map(|r| r.target.to_string());
    let data_type = match node {
        UANode::Variable(v) => v.data_type.clone(),
        UANode::VariableType(v) => v.data_type.clone(),
        _ => String::new(),
    };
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
    ]
}

/// RFC 4180 の CSV（区切り・引用符・改行を含む値は引用符で囲む）
fn csv(rows: impl Iterator<Item = [String; 8]>) -> String {
    let line = |cells: &[String]| {
        let cells: Vec<String> = cells
            .iter()
            .map(|cell| {
                if cell.contains([',', '"', '\n', '\r']) {
                    format!("\"{}\"", cell.replace('"', "\"\""))
                } else {
                    cell.clone()
                }
            })
            .collect();
        format!("{}\r\n", cells.join(","))
    };
    let header: Vec<String> = COLUMNS.iter().map(|c| c.to_string()).collect();
    let mut out = line(&header);
    for cells in rows {
        out.push_str(&line(&cells));
    }
    out
}

/// GitHub 形式の Markdown の表（`|` はエスケープし、改行は `<br>` にする）
fn markdown(rows: impl Iterator<Item = [String; 8]>) -> String {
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
    let header: Vec<String> = COLUMNS.iter().map(|c| c.to_string()).collect();
    let mut out = line(&header);
    out.push_str(&format!("|{}\n", " --- |".repeat(COLUMNS.len())));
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
            "NodeClass,NodeId,BrowseName,DisplayName,Parent,TypeDefinition,DataType,Description\r\n\
             Object,ns=1;i=1,1:Plant,Plant,i=85,i=61,,\"Main plant, \"\"north\"\" site\"\r\n\
             Object,ns=1;i=2,1:Boiler,Boiler | A,ns=1;i=1,ns=1;i=10,,\r\n\
             Variable,ns=1;i=3,1:Temperature,Temperature,ns=1;i=2,i=63,Double,\"Water temperature\nin degrees\"\r\n\
             Object,ns=1;i=4,1:Pump,Pump,ns=1;i=1,,,\r\n\
             ObjectType,ns=1;i=10,1:BoilerType,BoilerType,i=58,,,\r\n"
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
            "| NodeClass | NodeId | BrowseName | DisplayName | Parent | TypeDefinition | DataType | Description |\n\
             | --- | --- | --- | --- | --- | --- | --- | --- |\n\
             | Object | ns=1;i=2 | 1:Boiler | Boiler \\| A | ns=1;i=1 | ns=1;i=10 |  |  |\n\
             | Variable | ns=1;i=3 | 1:Temperature | Temperature | ns=1;i=2 | i=63 | Double | Water temperature<br>in degrees |\n"
        );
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
            "modelDesign"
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
                ExportFormat::ModelDesign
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
            "NodeClass,NodeId,BrowseName,DisplayName,Parent,TypeDefinition,DataType,Description\r\n\
             Object,ns=1;i=4,1:Pump,Pump,ns=1;i=1,,,\r\n"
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
        assert_eq!(xsd, crate::domain::schema::xml_schema(&set));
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
}
