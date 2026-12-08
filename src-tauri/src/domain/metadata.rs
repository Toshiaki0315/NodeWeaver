//! ノードの補助的な属性（SymbolicName・ReleaseStatus・Category・Documentation）と、
//! 2 つ目以降のロケールの DisplayName・Description（翻訳）の編集

use std::collections::HashSet;

use serde::Deserialize;

use super::editor::EditError;
use super::{LocalizedText, NodeId, NodeSet, ReleaseStatus};

/// ノードの補助的な属性と翻訳
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeMetadata {
    #[serde(default)]
    pub symbolic_name: Option<String>,
    #[serde(default)]
    pub release_status: ReleaseStatus,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub documentation: Option<String>,
    /// 2 つ目以降のロケールの DisplayName
    #[serde(default)]
    pub display_names: Vec<LocalizedText>,
    /// 2 つ目以降のロケールの Description（Description が無いノードでは、最初のものが Description になる）
    #[serde(default)]
    pub descriptions: Vec<LocalizedText>,
}

fn non_empty(text: Option<String>) -> Option<String> {
    text.map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}

/// 翻訳を整える。文が空のものは捨てる。ロケールは必須で、`first`（1 つ目）やほかの翻訳と重ならないこと
fn translations(
    first: Option<&LocalizedText>,
    texts: Vec<LocalizedText>,
) -> Result<Vec<LocalizedText>, EditError> {
    let mut locales: HashSet<String> = HashSet::new();
    locales.insert(first.and_then(|t| t.locale.clone()).unwrap_or_default());
    let mut result = Vec::new();
    for text in texts {
        if text.text.trim().is_empty() {
            continue;
        }
        let locale = non_empty(text.locale).ok_or(EditError::TranslationNeedsLocale)?;
        if !locales.insert(locale.clone()) {
            return Err(EditError::DuplicateLocale(locale));
        }
        result.push(LocalizedText {
            locale: Some(locale),
            text: text.text,
        });
    }
    Ok(result)
}

/// `node_id` のノードの補助的な属性と翻訳を置き換える。失敗したときは `set` を変更しない
pub(super) fn update_metadata(
    set: &mut NodeSet,
    node_id: &NodeId,
    metadata: NodeMetadata,
) -> Result<(), EditError> {
    let node = set
        .nodes
        .iter_mut()
        .find(|n| n.node_id() == node_id)
        .ok_or_else(|| EditError::NodeNotFound(node_id.clone()))?;
    let base = node.base_mut();
    let display_names = translations(Some(&base.display_name), metadata.display_names)?;
    let mut descriptions = translations(base.description.as_ref(), metadata.descriptions)?;
    if base.description.is_none() && !descriptions.is_empty() {
        base.description = Some(descriptions.remove(0));
    }
    base.additional_display_names = display_names;
    base.additional_descriptions = descriptions;
    base.symbolic_name = non_empty(metadata.symbolic_name);
    base.release_status = metadata.release_status;
    base.categories = metadata
        .categories
        .into_iter()
        .filter_map(|category| non_empty(Some(category)))
        .collect();
    base.documentation = non_empty(metadata.documentation);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Edit, NodeSetEditor};
    use crate::xml::{read_nodeset, write_nodeset};

    const MODEL: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:vendor</Uri></NamespaceUris>
  <UAObject NodeId="ns=1;i=1" BrowseName="1:Pump">
    <DisplayName Locale="en">Pump</DisplayName>
    <Description Locale="en">A pump</Description>
  </UAObject>
  <UAObject NodeId="ns=1;i=2" BrowseName="1:Valve">
    <DisplayName>Valve</DisplayName>
  </UAObject>
</UANodeSet>"#;

    fn id(value: u32) -> NodeId {
        NodeId::numeric(1, value)
    }

    fn text(locale: &str, text: &str) -> LocalizedText {
        LocalizedText {
            locale: Some(locale.into()).filter(|l: &String| !l.is_empty()),
            text: text.into(),
        }
    }

    #[test]
    fn replaces_the_metadata_and_translations_and_writes_them() {
        let mut set = read_nodeset(MODEL).unwrap();
        let metadata = NodeMetadata {
            symbolic_name: Some(" MainPump ".into()),
            release_status: ReleaseStatus::Draft,
            categories: vec!["Pumps".into(), " ".into(), " Rotating ".into()],
            documentation: Some("https://example.com/pump".into()),
            display_names: vec![text("ja", "ポンプ"), text("de", ""), text("de", "Pumpe")],
            descriptions: vec![text("ja", "ポンプです")],
        };
        update_metadata(&mut set, &id(1), metadata).unwrap();
        let base = set.find_node(&id(1)).unwrap().base();
        assert_eq!(base.symbolic_name.as_deref(), Some("MainPump"));
        assert_eq!(base.release_status, ReleaseStatus::Draft);
        assert_eq!(base.categories, ["Pumps", "Rotating"]);
        assert_eq!(
            base.additional_display_names,
            [text("ja", "ポンプ"), text("de", "Pumpe")]
        );
        assert_eq!(base.additional_descriptions, [text("ja", "ポンプです")]);

        let xml = write_nodeset(&set);
        assert!(xml.contains(r#"SymbolicName="MainPump""#), "{xml}");
        assert!(xml.contains(r#"ReleaseStatus="Draft""#));
        assert!(xml.contains(r#"<DisplayName Locale="de">Pumpe</DisplayName>"#));
        assert!(xml.contains("<Category>Rotating</Category>"));
        assert!(xml.contains("<Documentation>https://example.com/pump</Documentation>"));
        assert_eq!(read_nodeset(&xml).unwrap().nodes, set.nodes);

        // 空にすると取り除く
        update_metadata(&mut set, &id(1), NodeMetadata::default()).unwrap();
        let base = set.find_node(&id(1)).unwrap().base();
        assert_eq!(base.symbolic_name, None);
        assert_eq!(base.release_status, ReleaseStatus::Released);
        assert!(base.categories.is_empty() && base.additional_display_names.is_empty());
        assert_eq!(base.documentation, None);
        assert_eq!(base.description, Some(text("en", "A pump")));
    }

    #[test]
    fn the_first_translation_becomes_the_description_of_a_node_without_one() {
        let mut set = read_nodeset(MODEL).unwrap();
        let metadata = NodeMetadata {
            descriptions: vec![text("en", "A valve"), text("ja", "バルブです")],
            ..NodeMetadata::default()
        };
        update_metadata(&mut set, &id(2), metadata).unwrap();
        let base = set.find_node(&id(2)).unwrap().base();
        assert_eq!(base.description, Some(text("en", "A valve")));
        assert_eq!(base.additional_descriptions, [text("ja", "バルブです")]);
    }

    #[test]
    fn rejects_translations_without_a_locale_or_with_a_repeated_locale() {
        let mut set = read_nodeset(MODEL).unwrap();
        let before = set.clone();
        let with = |display_names: Vec<LocalizedText>| NodeMetadata {
            display_names,
            ..NodeMetadata::default()
        };
        assert_eq!(
            update_metadata(&mut set, &id(1), with(vec![text("", "ポンプ")])),
            Err(EditError::TranslationNeedsLocale)
        );
        // 1 つ目の DisplayName と同じロケール、翻訳どうしで同じロケール
        assert_eq!(
            update_metadata(&mut set, &id(1), with(vec![text("en", "Pump 2")])),
            Err(EditError::DuplicateLocale("en".into()))
        );
        assert_eq!(
            update_metadata(
                &mut set,
                &id(1),
                with(vec![text("ja", "ポンプ"), text("ja", "ぽんぷ")])
            ),
            Err(EditError::DuplicateLocale("ja".into()))
        );
        assert_eq!(
            update_metadata(&mut set, &id(9), NodeMetadata::default()),
            Err(EditError::NodeNotFound(id(9)))
        );
        assert_eq!(set, before);
    }

    #[test]
    fn the_editor_applies_the_edit_and_undoes_it() {
        let mut editor = NodeSetEditor::new(read_nodeset(MODEL).unwrap());
        let edit: Edit = serde_json::from_value(serde_json::json!({
            "type": "updateNodeMetadata",
            "nodeId": "ns=1;i=1",
            "symbolicName": "MainPump",
            "releaseStatus": "Deprecated",
            "displayNames": [{ "locale": "ja", "text": "ポンプ" }],
        }))
        .unwrap();
        assert_eq!(editor.apply(edit), Ok(Some(id(1))));
        let base = editor.set().find_node(&id(1)).unwrap().base();
        assert_eq!(base.release_status, ReleaseStatus::Deprecated);
        assert_eq!(base.additional_display_names, [text("ja", "ポンプ")]);
        editor.undo().unwrap();
        let base = editor.set().find_node(&id(1)).unwrap().base();
        assert_eq!(base.symbolic_name, None);
    }
}
