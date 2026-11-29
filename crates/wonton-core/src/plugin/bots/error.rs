//! 核心没接 Matrix 时的取用和错误转换。

use super::super::manager::{InstallError, PluginManager};
use crate::matrix::{Matrix, MatrixError};

impl PluginManager {
    pub(crate) fn matrix(&self) -> Result<&Matrix, InstallError> {
        let langs = self.owner_languages();
        self.matrix.as_deref().ok_or_else(|| {
            InstallError::MatrixUnavailable(crate::l10n::text(
                &langs,
                "plugin-settings-bot-matrix-unavailable",
                &[],
            ))
        })
    }
}

impl From<MatrixError> for InstallError {
    fn from(e: MatrixError) -> Self {
        Self::MatrixUnavailable(e.to_string())
    }
}
