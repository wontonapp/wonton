//! 给 App 看的来源视图。

use wonton_protocol::SourceKind;

use super::AddedPlugin;
use super::AddedView;
use super::entry::{Contents, Source};
use super::saved::SavedKind;
use super::target::Target;
use crate::plugin::languages::Languages;

pub(super) fn view(source: &Source) -> AddedView {
    let saved = &source.saved;
    let target = Target::of(saved, &Languages::default()).ok();
    let provider = match &target {
        Some(Target::Repo(s)) => format!("github.com/{}", s.repo),
        Some(Target::Index(location)) => location.provider(),
        None => saved.address.clone(),
    };
    let (name, plugins) = match source.section.value.as_ref() {
        None => (None, Vec::new()),
        Some(Contents::Repo { manifest, icon }) => (
            None,
            vec![AddedPlugin {
                source: saved.address.clone(),
                provider: provider.clone(),
                via_index: None,
                manifest: (**manifest).clone(),
                icon: icon.clone(),
            }],
        ),
        Some(Contents::Index { index, icons }) => {
            let location = match &target {
                Some(Target::Index(location)) => Some(location),
                _ => None,
            };
            let plugins = index
                .plugins
                .iter()
                .filter_map(|listed| {
                    let id = listed.manifest.id.to_string();
                    Some(AddedPlugin {
                        source: location?.item_source(&id),
                        provider: format!("github.com/{}", listed.repo),
                        via_index: Some(provider.clone()),
                        manifest: listed.manifest.clone(),
                        icon: icons.get(&id).cloned(),
                    })
                })
                .collect();
            (index.name.clone(), plugins)
        }
    };
    AddedView {
        address: saved.address.clone(),
        kind: match saved.kind {
            SavedKind::Repo => SourceKind::Repo,
            SavedKind::Index => SourceKind::Index,
        },
        provider,
        name,
        repo: match target {
            Some(Target::Repo(s)) => Some(s.repo),
            _ => None,
        },
        plugins,
        fetched_at_ms: source.section.fetched_at_ms,
        problem: source.section.problem.clone(),
        unreadable: match &source.section.value {
            Some(Contents::Index { index, .. }) => index.skipped.clone(),
            _ => Vec::new(),
        },
    }
}
