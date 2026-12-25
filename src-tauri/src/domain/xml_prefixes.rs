//! 別の場所に写したノードが使う XML の名前空間接頭辞の宣言

use std::collections::BTreeSet;

use super::{NodeSet, UANode, XmlExtras};
use crate::xml::prefixes::{attribute_prefix, undeclared_prefixes};
use crate::xml::ROOT_ATTRIBUTES;

/// `source` の `original` から写した `node` が XML のまま持つ内容（Value・未対応の要素と属性）の接頭辞のうち、
/// `target` のルートの宣言では意味が変わるものを `node` の属性で宣言する。
/// `source` で宣言されていない接頭辞は、そのまま残す
pub(super) fn declare_prefixes(
    node: &mut UANode,
    original: &UANode,
    source: &NodeSet,
    target: &NodeSet,
) {
    for prefix in used_prefixes(node) {
        let name = format!("xmlns:{prefix}");
        if declaration(&node.base().extras, &name).is_some() {
            continue;
        }
        let uri =
            declaration(&original.base().extras, &name).or_else(|| root_declaration(source, &name));
        if let Some(uri) = uri.filter(|uri| root_declaration(target, &name) != Some(*uri)) {
            let uri = uri.to_string();
            node.base_mut().extras.attributes.push((name, uri));
        }
    }
}

fn declaration<'a>(extras: &'a XmlExtras, name: &str) -> Option<&'a str> {
    extras
        .attributes
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, uri)| uri.as_str())
}

/// ルート要素での宣言（書き出すときに必ず付けるものを含む）
fn root_declaration<'a>(set: &'a NodeSet, name: &str) -> Option<&'a str> {
    declaration(&set.extras, name).or_else(|| {
        ROOT_ATTRIBUTES
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, uri)| *uri)
    })
}

fn used_prefixes(node: &UANode) -> BTreeSet<String> {
    let mut extras = vec![&node.base().extras];
    let value = match node {
        UANode::Variable(n) => n.value.as_deref(),
        UANode::VariableType(n) => n.value.as_deref(),
        UANode::DataType(n) => {
            if let Some(definition) = &n.definition {
                extras.push(&definition.extras);
                extras.extend(definition.fields.iter().map(|field| &field.extras));
            }
            None
        }
        _ => None,
    };
    let mut prefixes = value.map(undeclared_prefixes).unwrap_or_default();
    for extras in extras {
        for raw in &extras.elements {
            prefixes.extend(undeclared_prefixes(raw));
        }
        for (name, _) in &extras.attributes {
            prefixes.extend(attribute_prefix(name).map(String::from));
        }
    }
    prefixes
}
