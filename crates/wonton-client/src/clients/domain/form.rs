use super::ClientsDomainLink;
use super::helpers::lock;

/// 表单现在选中的服务商；由 `SelectDomainProvider` 改，取回设置时按已存的值重算。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Selection {
    /// 预设的服务商代码。
    Preset(String),
    /// “其他”：lego 代码和 `键=值` 凭据由壳另外填。
    Other,
}

impl ClientsDomainLink {
    /// 表单现在等于服务器上存的值吗（干净）；空选或两边都对不上算脏。
    pub(super) fn form_matches(
        &self,
        served_suffix: &Option<String>,
        served_selection: &Selection,
    ) -> bool {
        let view = self.view.borrow();
        let selection = match (&view.selected_provider, view.other_provider) {
            (Some(code), false) => Selection::Preset(code.clone()),
            (None, true) => Selection::Other,
            _ => return false,
        };
        view.suffix == *served_suffix && selection == *served_selection
    }

    /// 离开页面：丢掉没保存的表单，回到服务器上现在存的值；证书、CAA 和保存进度不动。
    pub(super) fn cancel(&self) {
        let Some((suffix, selection)) = lock(&self.served).clone() else {
            return;
        };
        let (selected_provider, other_provider, desec) = match &selection {
            Selection::Preset(code) => (Some(code.clone()), false, code == "desec"),
            Selection::Other => (None, true, false),
        };
        let credential_vars = {
            let view = self.view.borrow();
            match &selection {
                Selection::Preset(code) => view
                    .providers
                    .iter()
                    .find(|provider| provider.code.as_ref() == Some(code))
                    .map(|provider| provider.credential_vars.clone())
                    .unwrap_or_default(),
                Selection::Other => Vec::new(),
            }
        };
        self.view.send_modify(|view| {
            view.suffix = suffix;
            view.selected_provider = selected_provider;
            view.other_provider = other_provider;
            view.credential_vars = credential_vars;
            view.desec = desec;
            view.problem = None;
        });
    }

    /// 只改本机表单，不写服务器。
    pub(super) fn select(&self, code: Option<String>) {
        let selection = match code {
            Some(code) => Selection::Preset(code),
            None => Selection::Other,
        };
        let (credential_vars, desec, selected_provider, other_provider) = {
            let view = self.view.borrow();
            let credential_vars = match &selection {
                Selection::Preset(code) => view
                    .providers
                    .iter()
                    .find(|provider| provider.code.as_ref() == Some(code))
                    .map(|provider| provider.credential_vars.clone())
                    .unwrap_or_default(),
                Selection::Other => Vec::new(),
            };
            let desec = matches!(&selection, Selection::Preset(code) if code == "desec");
            let (selected_provider, other_provider) = match &selection {
                Selection::Preset(code) => (Some(code.clone()), false),
                Selection::Other => (None, true),
            };
            (credential_vars, desec, selected_provider, other_provider)
        };
        self.view.send_modify(|view| {
            view.selected_provider = selected_provider;
            view.other_provider = other_provider;
            view.credential_vars = credential_vars;
            view.desec = desec;
            view.problem = None;
        });
    }
}
