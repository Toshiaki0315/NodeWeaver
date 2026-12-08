//! 検証の項目ごとに、実行するかどうかと重要度（エラー・警告）を選ぶ設定

use serde::{Deserialize, Serialize};

use super::overview::ReportedIssue;
use super::ValidationIssue;

/// 検証の項目（`ValidationIssue` の種類ごと）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ValidationRule {
    DuplicateNodeId,
    UnresolvedReference,
    MissingTypeDefinition,
    InvalidTypeDefinition,
    UnknownDataType,
    MissingMandatoryChild,
    DuplicateBrowseName,
    DeclarationMismatch,
    ValueTypeMismatch,
    InvalidRange,
    MissingModellingRule,
}

impl ValidationRule {
    /// すべての項目（設定画面に並べる順）
    pub const ALL: [ValidationRule; 11] = [
        ValidationRule::DuplicateNodeId,
        ValidationRule::UnresolvedReference,
        ValidationRule::MissingTypeDefinition,
        ValidationRule::InvalidTypeDefinition,
        ValidationRule::UnknownDataType,
        ValidationRule::MissingMandatoryChild,
        ValidationRule::DuplicateBrowseName,
        ValidationRule::DeclarationMismatch,
        ValidationRule::ValueTypeMismatch,
        ValidationRule::InvalidRange,
        ValidationRule::MissingModellingRule,
    ];
}

/// 問題の重要度
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Severity {
    #[default]
    Error,
    Warning,
}

/// 1 つの項目の設定
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleSetting {
    pub rule: ValidationRule,
    pub enabled: bool,
    pub severity: Severity,
}

impl RuleSetting {
    /// 初めの設定（実行する・エラー）。ModellingRule の欠落は、型そのものの情報を表す子では
    /// 正しいこともあるので警告にする
    pub fn default_for(rule: ValidationRule) -> Self {
        let severity = match rule {
            ValidationRule::MissingModellingRule => Severity::Warning,
            _ => Severity::Error,
        };
        Self {
            rule,
            enabled: true,
            severity,
        }
    }
}

/// 検証の設定。書かれていない項目は初めの設定にする
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationOptions {
    pub rules: Vec<RuleSetting>,
}

impl Default for ValidationOptions {
    fn default() -> Self {
        Self {
            rules: ValidationRule::ALL
                .into_iter()
                .map(RuleSetting::default_for)
                .collect(),
        }
    }
}

impl ValidationOptions {
    /// 項目の設定（書かれていなければ初めの設定）
    pub fn setting(&self, rule: ValidationRule) -> RuleSetting {
        self.rules
            .iter()
            .rfind(|setting| setting.rule == rule)
            .copied()
            .unwrap_or_else(|| RuleSetting::default_for(rule))
    }

    /// すべての項目を 1 回ずつ、決まった順に並べ直した設定
    pub fn normalized(&self) -> Self {
        Self {
            rules: ValidationRule::ALL
                .into_iter()
                .map(|rule| self.setting(rule))
                .collect(),
        }
    }

    /// 実行しない項目の問題を除き、残りに重要度を付ける
    pub fn apply(&self, issues: Vec<ReportedIssue>) -> Vec<ReportedIssue> {
        issues
            .into_iter()
            .filter_map(|mut reported| {
                let setting = self.setting(reported.issue.rule());
                setting.enabled.then(|| {
                    reported.severity = setting.severity;
                    reported
                })
            })
            .collect()
    }
}

impl ValidationIssue {
    /// 問題を見つけた検証の項目
    pub fn rule(&self) -> ValidationRule {
        match self {
            ValidationIssue::DuplicateNodeId { .. } => ValidationRule::DuplicateNodeId,
            ValidationIssue::UnresolvedReference { .. } => ValidationRule::UnresolvedReference,
            ValidationIssue::MissingTypeDefinition { .. } => ValidationRule::MissingTypeDefinition,
            ValidationIssue::InvalidTypeDefinition { .. } => ValidationRule::InvalidTypeDefinition,
            ValidationIssue::UnknownDataType { .. } => ValidationRule::UnknownDataType,
            ValidationIssue::MissingMandatoryChild { .. } => ValidationRule::MissingMandatoryChild,
            ValidationIssue::DuplicateBrowseName { .. } => ValidationRule::DuplicateBrowseName,
            ValidationIssue::DeclarationMismatch { .. } => ValidationRule::DeclarationMismatch,
            ValidationIssue::ValueTypeMismatch { .. } => ValidationRule::ValueTypeMismatch,
            ValidationIssue::InvalidRange { .. } => ValidationRule::InvalidRange,
            ValidationIssue::MissingModellingRule { .. } => ValidationRule::MissingModellingRule,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{NodeId, QualifiedName};

    fn reported(issue: ValidationIssue) -> ReportedIssue {
        ReportedIssue {
            message: issue.to_string(),
            issue,
            severity: Severity::Error,
        }
    }

    fn issues() -> Vec<ReportedIssue> {
        let node_id = NodeId::numeric(1, 1);
        vec![
            reported(ValidationIssue::DuplicateNodeId {
                node_id: node_id.clone(),
                count: 2,
            }),
            reported(ValidationIssue::UnresolvedReference {
                node_id: node_id.clone(),
                reference_type: "Organizes".into(),
                target: NodeId::numeric(1, 2),
            }),
            reported(ValidationIssue::MissingTypeDefinition {
                node_id: node_id.clone(),
            }),
            reported(ValidationIssue::InvalidTypeDefinition {
                node_id: node_id.clone(),
                type_definition: NodeId::numeric(1, 3),
            }),
            reported(ValidationIssue::UnknownDataType {
                node_id: node_id.clone(),
                data_type: "Speedy".into(),
                field: None,
            }),
            reported(ValidationIssue::MissingMandatoryChild {
                node_id: node_id.clone(),
                type_definition: NodeId::numeric(1, 3),
                browse_name: QualifiedName::new(1, "Serial"),
            }),
            reported(ValidationIssue::DuplicateBrowseName {
                node_id: node_id.clone(),
                browse_name: QualifiedName::new(1, "Serial"),
                count: 2,
            }),
            reported(ValidationIssue::DeclarationMismatch {
                node_id: node_id.clone(),
                declaration: NodeId::numeric(1, 3),
                attribute: "ValueRank".into(),
                expected: "1".into(),
                actual: "-1".into(),
            }),
            reported(ValidationIssue::ValueTypeMismatch {
                node_id: node_id.clone(),
                data_type: "Double".into(),
                value_type: "String".into(),
            }),
            reported(ValidationIssue::InvalidRange {
                node_id: node_id.clone(),
                low: "1".into(),
                high: "0".into(),
            }),
            reported(ValidationIssue::MissingModellingRule {
                node_id,
                parent: NodeId::numeric(1, 3),
            }),
        ]
    }

    #[test]
    fn every_issue_belongs_to_its_own_rule() {
        let rules: Vec<ValidationRule> = issues().iter().map(|r| r.issue.rule()).collect();
        assert_eq!(rules, ValidationRule::ALL);
    }

    #[test]
    fn runs_every_rule_by_default_and_only_warns_about_missing_modelling_rules() {
        let options = ValidationOptions::default();
        let mut expected = issues();
        expected[10].severity = Severity::Warning;
        assert_eq!(options.apply(issues()), expected);
        assert!(options.rules.iter().all(|s| s.enabled));
        assert_eq!(
            RuleSetting::default_for(ValidationRule::MissingModellingRule).severity,
            Severity::Warning
        );
    }

    #[test]
    fn leaves_out_rules_that_are_off_and_marks_warnings() {
        let options = ValidationOptions {
            rules: vec![
                RuleSetting {
                    rule: ValidationRule::UnresolvedReference,
                    enabled: false,
                    severity: Severity::Error,
                },
                RuleSetting {
                    rule: ValidationRule::MissingTypeDefinition,
                    enabled: true,
                    severity: Severity::Warning,
                },
            ],
        };
        let applied = options.apply(issues());
        let summary: Vec<(ValidationRule, Severity)> = applied
            .iter()
            .map(|r| (r.issue.rule(), r.severity))
            .collect();
        assert_eq!(summary.len(), 10);
        assert_eq!(
            summary[1],
            (ValidationRule::MissingTypeDefinition, Severity::Warning)
        );
        assert!(summary
            .iter()
            .all(|(rule, _)| *rule != ValidationRule::UnresolvedReference));
    }

    #[test]
    fn fills_in_rules_that_are_not_written() {
        let options: ValidationOptions = serde_json::from_value(serde_json::json!({
            "rules": [
                { "rule": "duplicateBrowseName", "enabled": false, "severity": "warning" }
            ]
        }))
        .unwrap();
        let normalized = options.normalized();
        assert_eq!(normalized.rules.len(), 11);
        assert_eq!(
            normalized.rules[6],
            RuleSetting {
                rule: ValidationRule::DuplicateBrowseName,
                enabled: false,
                severity: Severity::Warning,
            }
        );
        assert_eq!(
            normalized.rules[0],
            RuleSetting::default_for(ValidationRule::DuplicateNodeId)
        );
    }
}
