//! 設計書だけに書く項目（担当・更新周期・保持性・エラー条件・検証方法・備考）。
//! OPC UA の属性ではないので、ノードの `Extensions` に NodeWeaver の拡張として保存する

use serde::{Deserialize, Serialize};

use super::editor::EditError;
use super::{NodeId, NodeSet, UANode};
use crate::xml::element::parse_element;
use crate::xml::variant::escape;

/// 拡張の要素の名前空間
pub const DESIGN_NOTES_NAMESPACE: &str = "urn:nodeweaver:design-notes";
const ELEMENT: &str = "DesignNotes";

/// 設計書だけに書く項目。空のものは持たない
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DesignNotes {
    /// 担当（値を書き込む装置・部署など）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    /// 更新周期
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update_cycle: Option<String>,
    /// 保持性（電源を切っても値を保つか）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retention: Option<String>,
    /// エラー条件
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_condition: Option<String>,
    /// 検証方法
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verification: Option<String>,
    /// 備考
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remarks: Option<String>,
}

impl DesignNotes {
    /// 表の列の名前（XML の要素名でもある）。`values` と同じ順
    pub const COLUMNS: [&'static str; 6] = [
        "Owner",
        "UpdateCycle",
        "Retention",
        "ErrorCondition",
        "Verification",
        "Remarks",
    ];

    /// 項目の値（`COLUMNS` の順）
    pub fn values(&self) -> [Option<&str>; 6] {
        [
            self.owner.as_deref(),
            self.update_cycle.as_deref(),
            self.retention.as_deref(),
            self.error_condition.as_deref(),
            self.verification.as_deref(),
            self.remarks.as_deref(),
        ]
    }

    fn fields_mut(&mut self) -> [&mut Option<String>; 6] {
        [
            &mut self.owner,
            &mut self.update_cycle,
            &mut self.retention,
            &mut self.error_condition,
            &mut self.verification,
            &mut self.remarks,
        ]
    }

    pub fn is_empty(&self) -> bool {
        self.values().iter().all(Option::is_none)
    }

    /// 前後の空白を除き、空になった項目を無くす
    fn normalized(mut self) -> Self {
        for field in self.fields_mut() {
            *field = field
                .take()
                .map(|text| text.trim().to_string())
                .filter(|text| !text.is_empty());
        }
        self
    }

    /// `Extensions` に入れる `Extension` 要素
    fn extension_xml(&self) -> String {
        let fields: String = Self::COLUMNS
            .iter()
            .zip(self.values())
            .filter_map(|(name, value)| Some(format!("<{name}>{}</{name}>", escape(value?))))
            .collect();
        format!("<Extension>{}{fields}</{ELEMENT}></Extension>", open_tag())
    }
}

fn open_tag() -> String {
    format!("<{ELEMENT} xmlns=\"{DESIGN_NOTES_NAMESPACE}\">")
}

fn is_extensions(raw: &str) -> bool {
    let rest = raw.trim_start();
    rest.starts_with("<Extensions>")
        || rest.starts_with("<Extensions/")
        || rest.starts_with("<Extensions ")
}

/// ノードに記録した設計書の項目（無ければ None）
pub fn design_notes(node: &UANode) -> Option<DesignNotes> {
    let raw = node
        .base()
        .extras
        .elements
        .iter()
        .find(|raw| is_extensions(raw) && raw.contains(DESIGN_NOTES_NAMESPACE))?;
    let extensions = parse_element(raw)?;
    let element = extensions
        .children
        .iter()
        .flat_map(|extension| &extension.children)
        .find(|child| child.name == ELEMENT)?;
    let mut notes = DesignNotes::default();
    for (name, field) in DesignNotes::COLUMNS.iter().zip(notes.fields_mut()) {
        *field = element
            .children
            .iter()
            .find(|child| child.name == *name)
            .map(|child| child.text.clone());
    }
    let notes = notes.normalized();
    (!notes.is_empty()).then_some(notes)
}

/// `Extensions` の XML から、設計書の項目の `Extension` を取り除く
fn without_notes(raw: &str) -> String {
    let Some(element) = raw.find(&format!("<{ELEMENT} xmlns=\"{DESIGN_NOTES_NAMESPACE}\"")) else {
        return raw.to_string();
    };
    let close = "</Extension>";
    let (Some(start), Some(end)) = (
        raw[..element].rfind("<Extension>"),
        raw[element..].find(close),
    ) else {
        return raw.to_string();
    };
    format!("{}{}", &raw[..start], &raw[element + end + close.len()..])
}

/// `node_id` のノードの設計書の項目を置き換える（すべて空なら記録を消す）。
/// ほかのツールの `Extension` はそのまま残す
pub(super) fn set_design_notes(
    set: &mut NodeSet,
    node_id: &NodeId,
    notes: DesignNotes,
) -> Result<(), EditError> {
    let node = set
        .nodes
        .iter_mut()
        .find(|node| node.node_id() == node_id)
        .ok_or_else(|| EditError::NodeNotFound(node_id.clone()))?;
    let notes = notes.normalized();
    let elements = &mut node.base_mut().extras.elements;
    let position = elements.iter().position(|raw| is_extensions(raw));
    // ほかの拡張だけを残した Extensions（残らなければ None）
    let others = position
        .map(|position| without_notes(&elements[position]))
        .filter(|raw| parse_element(raw).is_some_and(|parsed| !parsed.children.is_empty()));
    let updated = match (others, notes.is_empty()) {
        (others, true) => others,
        (None, false) => Some(format!(
            "<Extensions>{}</Extensions>",
            notes.extension_xml()
        )),
        (Some(others), false) => {
            let end = others
                .rfind("</Extensions>")
                .expect("an Extensions element with children has an end tag");
            Some(format!(
                "{}{}{}",
                &others[..end],
                notes.extension_xml(),
                &others[end..]
            ))
        }
    };
    match (position, updated) {
        (Some(position), Some(raw)) => elements[position] = raw,
        (Some(position), None) => {
            elements.remove(position);
        }
        (None, Some(raw)) => elements.push(raw),
        (None, None) => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Edit, NodeSetEditor};
    use crate::xml::{read_nodeset, write_nodeset};

    const MODEL: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:vendor</Uri></NamespaceUris>
  <UAVariable NodeId="ns=1;i=1" BrowseName="1:Speed" DataType="Double">
    <DisplayName>Speed</DisplayName>
  </UAVariable>
  <UAObject NodeId="ns=1;i=2" BrowseName="1:Pump">
    <DisplayName>Pump</DisplayName>
    <Extensions>
      <Extension>
        <Vendor xmlns="urn:vendor">kept</Vendor>
      </Extension>
    </Extensions>
  </UAObject>
</UANodeSet>"#;

    fn id(value: u32) -> NodeId {
        NodeId::numeric(1, value)
    }

    fn notes() -> DesignNotes {
        DesignNotes {
            owner: Some(" PLC <1> ".into()),
            update_cycle: Some("100 ms".into()),
            retention: Some("  ".into()),
            verification: Some("Loop & check".into()),
            ..DesignNotes::default()
        }
    }

    fn read(set: &NodeSet, node: u32) -> Option<DesignNotes> {
        design_notes(set.find_node(&id(node)).unwrap())
    }

    #[test]
    fn records_the_notes_as_an_extension_that_survives_saving() {
        let mut set = read_nodeset(MODEL).unwrap();
        assert_eq!(read(&set, 1), None);
        set_design_notes(&mut set, &id(1), notes()).unwrap();
        let expected = DesignNotes {
            owner: Some("PLC <1>".into()),
            update_cycle: Some("100 ms".into()),
            verification: Some("Loop & check".into()),
            ..DesignNotes::default()
        };
        assert_eq!(read(&set, 1), Some(expected.clone()));

        let xml = write_nodeset(&set);
        assert!(xml.contains(
            r#"<Extensions><Extension><DesignNotes xmlns="urn:nodeweaver:design-notes"><Owner>PLC &lt;1&gt;</Owner><UpdateCycle>100 ms</UpdateCycle><Verification>Loop &amp; check</Verification></DesignNotes></Extension></Extensions>"#
        ), "{xml}");
        let reopened = read_nodeset(&xml).unwrap();
        assert_eq!(read(&reopened, 1), Some(expected));
        assert_eq!(reopened.nodes, set.nodes);
    }

    #[test]
    fn keeps_the_extensions_of_other_tools() {
        let mut set = read_nodeset(MODEL).unwrap();
        let original = set.find_node(&id(2)).unwrap().base().extras.clone();
        set_design_notes(&mut set, &id(2), notes()).unwrap();
        let elements = &set.find_node(&id(2)).unwrap().base().extras.elements;
        assert_eq!(elements.len(), 1);
        assert!(elements[0].contains(r#"<Vendor xmlns="urn:vendor">kept</Vendor>"#));
        assert!(elements[0].ends_with("</DesignNotes></Extension></Extensions>"));
        assert_eq!(read(&set, 2).unwrap().owner.as_deref(), Some("PLC <1>"));

        // 書き換えても増えない
        let changed = DesignNotes {
            remarks: Some("Spare".into()),
            ..DesignNotes::default()
        };
        set_design_notes(&mut set, &id(2), changed.clone()).unwrap();
        assert_eq!(read(&set, 2), Some(changed));
        let raw = &set.find_node(&id(2)).unwrap().base().extras.elements[0];
        assert_eq!(raw.matches("<DesignNotes").count(), 1);

        // 消すと、ほかの拡張だけの元の形に戻る
        set_design_notes(&mut set, &id(2), DesignNotes::default()).unwrap();
        assert_eq!(set.find_node(&id(2)).unwrap().base().extras, original);
        assert_eq!(read(&set, 2), None);
    }

    #[test]
    fn removes_the_extensions_element_when_nothing_is_left() {
        let mut set = read_nodeset(MODEL).unwrap();
        set_design_notes(&mut set, &id(1), notes()).unwrap();
        set_design_notes(&mut set, &id(1), DesignNotes::default()).unwrap();
        assert!(set.find_node(&id(1)).unwrap().base().extras.is_empty());
        // 何も無いノードの記録を消しても何も起きない
        set_design_notes(&mut set, &id(1), DesignNotes::default()).unwrap();
        assert_eq!(set, read_nodeset(MODEL).unwrap());
        assert_eq!(
            set_design_notes(&mut set, &id(9), notes()),
            Err(EditError::NodeNotFound(id(9)))
        );
    }

    #[test]
    fn reads_notes_written_with_other_formatting() {
        let xml = MODEL.replace(
            "<Vendor xmlns=\"urn:vendor\">kept</Vendor>\n      </Extension>",
            "<Vendor xmlns=\"urn:vendor\">kept</Vendor>\n      </Extension>\n      <Extension>\n        <n:DesignNotes xmlns:n=\"urn:nodeweaver:design-notes\">\n          <n:Owner>Line 1</n:Owner>\n        </n:DesignNotes>\n      </Extension>",
        );
        let set = read_nodeset(&xml).unwrap();
        assert_eq!(read(&set, 2).unwrap().owner.as_deref(), Some("Line 1"));
        // 拡張が無い・別の拡張だけのノード
        assert_eq!(read(&read_nodeset(MODEL).unwrap(), 2), None);
    }

    #[test]
    fn the_editor_sets_the_notes_from_json_and_undoes_it() {
        let mut editor = NodeSetEditor::new(read_nodeset(MODEL).unwrap());
        let edit: Edit = serde_json::from_value(serde_json::json!({
            "type": "setDesignNotes",
            "nodeId": "ns=1;i=1",
            "owner": "PLC 1",
            "errorCondition": "Sensor fault",
        }))
        .unwrap();
        assert_eq!(editor.apply(edit), Ok(Some(id(1))));
        let notes = read(editor.set(), 1).unwrap();
        assert_eq!(notes.error_condition.as_deref(), Some("Sensor fault"));
        assert_eq!(
            serde_json::to_value(&notes).unwrap(),
            serde_json::json!({ "owner": "PLC 1", "errorCondition": "Sensor fault" })
        );
        assert_eq!(
            notes.values(),
            [Some("PLC 1"), None, None, Some("Sensor fault"), None, None]
        );
        editor.undo().unwrap();
        assert_eq!(read(editor.set(), 1), None);
    }
}
