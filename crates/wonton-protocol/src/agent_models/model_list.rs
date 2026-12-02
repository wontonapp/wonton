use serde::{Deserialize, Serialize};

use super::limits::{MAX_MODELS_TEXT_CHARS, MAX_PROVIDER_MODELS};
use super::validation::{ModelsOutputProblem, optional_text, text};

/// `models` 的结果。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ModelList {
    pub models: Vec<ModelOption>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ModelOption {
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    /// 插件推荐的，排第一、预选。
    #[serde(default)]
    pub recommended: bool,
}

impl ModelList {
    pub fn check(&self) -> Result<(), ModelsOutputProblem> {
        if self.models.len() > MAX_PROVIDER_MODELS {
            return Err(ModelsOutputProblem("too many models".into()));
        }
        let mut seen = std::collections::BTreeSet::new();
        for model in &self.models {
            text("models.id", &model.id, MAX_MODELS_TEXT_CHARS)?;
            optional_text("models.name", model.name.as_deref())?;
            if !seen.insert(model.id.as_str()) {
                return Err(ModelsOutputProblem(format!("duplicate model {}", model.id)));
            }
        }
        Ok(())
    }
}
