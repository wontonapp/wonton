//! `depends_on` 的写法与依赖条件。

use std::collections::BTreeMap;

use serde::Deserialize;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DependCondition {
    #[default]
    ServiceStarted,
    ServiceHealthy,
    ServiceCompletedSuccessfully,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DependSpec {
    #[serde(default)]
    pub condition: DependCondition,
    #[serde(default)]
    pub restart: Option<bool>,
    #[serde(default)]
    pub required: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum DependsOn {
    List(Vec<String>),
    Map(BTreeMap<String, DependSpec>),
}

impl DependsOn {
    pub fn entries(&self) -> Vec<(String, DependCondition)> {
        match self {
            Self::List(names) => names
                .iter()
                .map(|n| (n.clone(), DependCondition::ServiceStarted))
                .collect(),
            Self::Map(map) => map.iter().map(|(n, s)| (n.clone(), s.condition)).collect(),
        }
    }
}
