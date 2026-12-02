//! 本机 layout.json 的读写：缺文件落默认，坏文件报原因，写入走私密权限。

use std::path::Path;

use super::*;
use crate::l10n::{CATALOG, language};
use wonton_l10n::l10n;
use wonton_protocol::{
    BarProblem, CoreError, MAX_PANEL_PAGES, PagesFailure, PagesProblem, check_bar, default_bar,
};

pub(in crate::pages) const LAYOUT_FILE: &str = "layout.json";

pub(in crate::pages) fn file_problem(error: LayoutReadError) -> PagesProblem {
    PagesProblem {
        reason: Some(error.reason),
        message: error.message,
    }
}

pub(in crate::pages) fn read_file(path: &Path) -> Result<LayoutFile, LayoutReadError> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(default_file(None));
        }
        Err(error) => {
            return Err(LayoutReadError {
                reason: PagesFailure::StorageRead,
                message: l10n!(
                    CATALOG,
                    language(),
                    "tabs-config-read-failed",
                    path = path.display().to_string(),
                    reason = error.to_string()
                ),
            });
        }
    };
    let mut file: LayoutFile = serde_json::from_slice(&bytes).map_err(|error| LayoutReadError {
        reason: PagesFailure::InvalidConfig,
        message: l10n!(
            CATALOG,
            language(),
            "tabs-config-corrupt",
            path = path.display().to_string(),
            reason = error.to_string()
        ),
    })?;
    sanitize_bar(&mut file.bar);
    validate_file(&file).map_err(|message| LayoutReadError {
        reason: PagesFailure::InvalidConfig,
        message,
    })?;
    Ok(file)
}

fn validate_file(file: &LayoutFile) -> Result<(), String> {
    let mut seen = Vec::new();
    for entry in &file.my_apps {
        if seen.contains(&entry.app) {
            return Err(l10n!(CATALOG, language(), "tabs-config-duplicate-page"));
        }
        seen.push(entry.app.clone());
        if let MyAppRef::Page { tab } = &entry.app {
            if matches!(tab, TabRef::Plugin { .. }) && entry.page.is_none() {
                return Err(l10n!(
                    CATALOG,
                    language(),
                    "tabs-config-plugin-page-incomplete"
                ));
            }
            check_url(tab)?;
        }
    }
    validate_panel(&file.panel, MAX_PANEL_PAGES)?;
    check_bar(&file.bar).map_err(|problem| match problem {
        BarProblem::Empty => l10n!(CATALOG, language(), "tabs-config-empty-bar"),
        BarProblem::Full => l10n!(CATALOG, language(), "tabs-config-bar-too-many"),
        BarProblem::Duplicate => l10n!(CATALOG, language(), "tabs-config-bar-duplicate"),
        BarProblem::Other => l10n!(CATALOG, language(), "tabs-config-bar-invalid"),
    })?;
    Ok(())
}

pub(in crate::pages) fn default_file(server_id: Option<String>) -> LayoutFile {
    LayoutFile {
        server_id,
        my_apps: Vec::new(),
        my_apps_initialized: false,
        auto_add: true,
        panel: Vec::new(),
        bar: default_bar(),
    }
}

pub(in crate::pages) fn persist(path: &Path, file: &LayoutFile) -> Result<(), CoreError> {
    let bytes =
        serde_json::to_vec(file).expect("the layout settings only have serializable fields");
    crate::home::write_private(path, &bytes).map_err(|error| CoreError::Storage {
        reason: l10n!(
            CATALOG,
            language(),
            "tabs-config-write-failed",
            path = path.display().to_string(),
            reason = error.to_string()
        ),
    })
}
