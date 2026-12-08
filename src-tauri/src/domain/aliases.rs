//! 保存前の Alias の補完。
//!
//! 編集操作は標準の参照型・データ型を名前（`HasProperty`, `Double` など）で書き込む。
//! NodeWeaver 自身は Alias が無くても標準の名前を解決できるが、他のツールは Alias の無い名前を
//! 解決できないため、保存する NodeSet には使っている標準の名前の Alias を必ず入れる。

use std::borrow::Cow;

use super::graph::OTHER_REFERENCE_TYPES;
use super::hierarchy::HIERARCHICAL_REFERENCE_TYPES;
use super::new_nodeset::STANDARD_ALIASES;
use super::standard_ids::ns0;
use super::{Alias, NodeSet, UANode};

/// 参照型・DataType に使われているのに Alias も NodeId 表記も無い標準の名前へ、
/// 標準の Alias を末尾に加えた NodeSet（足すものが無ければ元のまま）
pub fn with_standard_aliases(set: &NodeSet) -> Cow<'_, NodeSet> {
    let missing = missing_standard_aliases(set);
    if missing.is_empty() {
        return Cow::Borrowed(set);
    }
    let mut completed = set.clone();
    completed.aliases.extend(missing);
    Cow::Owned(completed)
}

/// 足りない標準の Alias（最初に使われた順）
fn missing_standard_aliases(set: &NodeSet) -> Vec<Alias> {
    let mut missing: Vec<Alias> = Vec::new();
    for name in alias_capable_names(set) {
        let name = name.trim();
        if set.resolve_node_id(name).is_ok() || missing.iter().any(|a| a.alias == name) {
            continue;
        }
        if let Some(id) = standard_id(name) {
            missing.push(Alias {
                alias: name.into(),
                node_id: ns0(id),
            });
        }
    }
    missing
}

/// Alias 名を書ける属性（参照型・DataType・定義の Field の DataType）の値
fn alias_capable_names(set: &NodeSet) -> impl Iterator<Item = &str> {
    set.nodes.iter().flat_map(|node| {
        let references = node
            .base()
            .references
            .iter()
            .map(|r| r.reference_type.as_str());
        let data_types: Vec<&str> = match node {
            UANode::Variable(v) => vec![&v.data_type],
            UANode::VariableType(v) => vec![&v.data_type],
            UANode::DataType(d) => d
                .definition
                .iter()
                .flat_map(|def| def.fields.iter().map(|f| f.data_type.as_str()))
                .collect(),
            _ => Vec::new(),
        };
        references.chain(data_types)
    })
}

/// NodeWeaver が Alias 無しでも解決する標準の名前の、ns=0 の数値 NodeId
fn standard_id(name: &str) -> Option<u32> {
    STANDARD_ALIASES
        .iter()
        .chain(HIERARCHICAL_REFERENCE_TYPES.iter())
        .chain(OTHER_REFERENCE_TYPES.iter())
        .find(|(standard, _)| *standard == name)
        .map(|(_, id)| *id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        Alias, Argument, ArgumentDirection, DataTypeDefinition, DataTypeField, Edit, NodeBase,
        NodeClass, NodeId, NodeSetEditor, ParentLink, QualifiedName, Reference, UADataType,
        UAMethod, UANode, UAObject, UAVariable, UAVariableType,
    };
    use crate::xml::{read_nodeset, write_nodeset};

    fn id(raw: &str) -> NodeId {
        NodeId::parse(raw).unwrap()
    }

    fn reference(reference_type: &str, is_forward: bool, target: &str) -> Reference {
        Reference {
            reference_type: reference_type.into(),
            is_forward,
            target: id(target),
        }
    }

    fn alias(name: &str, node_id: &str) -> Alias {
        Alias {
            alias: name.into(),
            node_id: id(node_id),
        }
    }

    fn object(raw: &str, name: &str, references: Vec<Reference>) -> UANode {
        let mut base = NodeBase::new(id(raw), QualifiedName::new(1, name));
        base.references = references;
        UANode::Object(UAObject {
            base,
            parent_node_id: None,
            event_notifier: 0,
        })
    }

    /// Alias も NodeId 表記も無く、NodeSet だけでは解決できない参照型・DataType の名前
    fn unresolved_names(set: &NodeSet) -> Vec<String> {
        let mut names: Vec<&str> = Vec::new();
        for node in &set.nodes {
            names.extend(
                node.base()
                    .references
                    .iter()
                    .map(|r| r.reference_type.as_str()),
            );
            match node {
                UANode::Variable(v) => names.push(&v.data_type),
                UANode::VariableType(v) => names.push(&v.data_type),
                UANode::DataType(d) => names.extend(
                    d.definition
                        .iter()
                        .flat_map(|def| def.fields.iter().map(|f| f.data_type.as_str())),
                ),
                _ => {}
            }
        }
        let mut unresolved: Vec<String> = names
            .into_iter()
            .filter(|name| set.resolve_node_id(name).is_err())
            .map(String::from)
            .collect();
        unresolved.sort();
        unresolved.dedup();
        unresolved
    }

    /// 保存して読み直した NodeSet（保存するファイルの中身そのもの）
    fn saved(set: &NodeSet) -> NodeSet {
        read_nodeset(&write_nodeset(&with_standard_aliases(set))).unwrap()
    }

    /// Alias の無い NodeSet: Plant（Object）と、その Method の Start
    fn without_aliases() -> NodeSet {
        let mut method = NodeBase::new(id("ns=1;i=2"), QualifiedName::new(1, "Start"));
        method.references = vec![reference("i=47", false, "ns=1;i=1")];
        NodeSet {
            namespace_uris: vec!["urn:test".into()],
            nodes: vec![
                object(
                    "ns=1;i=1",
                    "Plant",
                    vec![
                        reference("i=35", false, "i=85"),
                        reference("i=40", true, "i=58"),
                    ],
                ),
                UANode::Method(UAMethod {
                    base: method,
                    parent_node_id: Some(id("ns=1;i=1")),
                    executable: true,
                    method_declaration_id: None,
                }),
            ],
            ..NodeSet::default()
        }
    }

    #[test]
    fn method_arguments_are_saved_with_the_aliases_of_their_reference_types() {
        let mut editor = NodeSetEditor::new(without_aliases());
        editor
            .apply(Edit::UpdateMethodArguments {
                node_id: id("ns=1;i=2"),
                direction: ArgumentDirection::Input,
                arguments: vec![Argument::new("Speed", "Double")],
            })
            .unwrap();
        assert!(
            !unresolved_names(editor.set()).is_empty(),
            "the edit writes standard names without aliases"
        );

        let saved = saved(editor.set());
        assert_eq!(unresolved_names(&saved), Vec::<String>::new());
        assert!(saved.aliases.contains(&alias("HasProperty", "i=46")));
        assert!(saved.aliases.contains(&alias("HasTypeDefinition", "i=40")));
    }

    #[test]
    fn every_edit_that_writes_standard_names_is_saved_resolvable() {
        let mut editor = NodeSetEditor::new(without_aliases());
        let edits = vec![
            Edit::AddNode {
                node_class: NodeClass::Variable,
                browse_name: QualifiedName::new(1, "Level"),
                node_id: None,
                parent: Some(ParentLink {
                    node_id: id("ns=1;i=1"),
                    reference_type: "HasComponent".into(),
                }),
            },
            Edit::AddTopLevelNode {
                node_class: NodeClass::ObjectType,
                browse_name: QualifiedName::new(1, "PumpType"),
                supertype: None,
            },
            Edit::AddTopLevelNode {
                node_class: NodeClass::Object,
                browse_name: QualifiedName::new(1, "Line"),
                supertype: None,
            },
            Edit::AddReference {
                node_id: id("ns=1;i=1"),
                reference_type: "GeneratesEvent".into(),
                is_forward: true,
                target: id("i=2041"),
            },
            Edit::Instantiate {
                type_id: id("ns=1;i=4"),
                browse_name: Some(QualifiedName::new(1, "Pump1")),
                parent: None,
            },
            Edit::DuplicateNode {
                node_id: id("ns=1;i=1"),
            },
        ];
        for edit in edits {
            editor.apply(edit).unwrap();
        }
        editor
            .add_csv_nodes("NodeClass,BrowseName,Parent,DataType\nVariable,1:Flow,ns=1;i=1,Float\n")
            .unwrap();
        assert!(!unresolved_names(editor.set()).is_empty());

        assert_eq!(unresolved_names(&saved(editor.set())), Vec::<String>::new());
    }

    #[test]
    fn adds_aliases_for_reference_types_and_data_types_in_order_of_first_use() {
        let mut data_type_base = NodeBase::new(id("ns=1;i=20"), QualifiedName::new(1, "Point"));
        data_type_base.references = vec![reference("HasSubtype", false, "i=22")];
        let mut definition = DataTypeDefinition::new("1:Point");
        let mut field = DataTypeField::new("X");
        field.data_type = "Float".into();
        definition.fields = vec![field];
        let set = NodeSet {
            namespace_uris: vec!["urn:test".into()],
            nodes: vec![
                object(
                    "ns=1;i=1",
                    "A",
                    vec![
                        // 階層参照の表にだけある名前・それ以外の参照型の表にだけある名前・標準 Alias にだけある名前
                        reference("HierarchicalReferences", true, "ns=1;i=2"),
                        reference("HasDescription", true, "ns=1;i=2"),
                        reference("HasInterface", true, "i=17602"),
                        reference("HierarchicalReferences", true, "ns=1;i=3"),
                    ],
                ),
                UANode::Variable(UAVariable {
                    base: NodeBase::new(id("ns=1;i=2"), QualifiedName::new(1, "B")),
                    parent_node_id: None,
                    data_type: "Double".into(),
                    value_rank: -1,
                    array_dimensions: None,
                    access_level: 1,
                    user_access_level: 1,
                    historizing: false,
                    minimum_sampling_interval: None,
                    value: None,
                }),
                UANode::VariableType(UAVariableType {
                    base: NodeBase::new(id("ns=1;i=3"), QualifiedName::new(1, "C")),
                    data_type: "LocalizedText".into(),
                    value_rank: -1,
                    array_dimensions: None,
                    is_abstract: false,
                    value: None,
                }),
                UANode::DataType(UADataType {
                    base: data_type_base,
                    is_abstract: false,
                    definition: Some(definition),
                }),
            ],
            ..NodeSet::default()
        };

        assert_eq!(
            with_standard_aliases(&set).aliases,
            [
                alias("HierarchicalReferences", "i=33"),
                alias("HasDescription", "i=39"),
                alias("HasInterface", "i=17603"),
                alias("Double", "i=11"),
                alias("LocalizedText", "i=21"),
                alias("HasSubtype", "i=45"),
                alias("Float", "i=10"),
            ]
        );
    }

    #[test]
    fn keeps_a_nodeset_whose_names_already_resolve() {
        let mut set = without_aliases();
        set.aliases = vec![alias("HasComponent", "i=47"), alias("Motion", "ns=1;i=9")];
        set.nodes.push(object(
            "ns=1;i=3",
            "B",
            vec![
                // Alias・NodeId 表記・標準でない名前（直せないので触らない）
                reference(" HasComponent ", false, "ns=1;i=1"),
                reference("Motion", true, "ns=1;i=1"),
                reference("Speedy", true, "ns=1;i=1"),
            ],
        ));

        let completed = with_standard_aliases(&set);
        assert!(matches!(completed, Cow::Borrowed(_)));
        assert_eq!(completed.aliases, set.aliases);
    }

    #[test]
    fn appends_after_the_existing_aliases() {
        let mut set = without_aliases();
        set.aliases = vec![alias("Motion", "ns=1;i=9")];
        set.nodes.push(object(
            "ns=1;i=3",
            "B",
            vec![reference("Organizes", false, "ns=1;i=1")],
        ));

        assert_eq!(
            with_standard_aliases(&set).aliases,
            [alias("Motion", "ns=1;i=9"), alias("Organizes", "i=35")]
        );
    }
}
