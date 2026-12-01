//! 设置操作：语言跟着切作用域和回放，外观和锁屏进出本机。

use wonton_protocol::SettingsAction;

use super::super::*;

impl ClientCore {
    pub(super) fn settings_action(
        &self,
        scope: &Scope,
        action: SettingsAction,
    ) -> Result<(), CoreError> {
        match action {
            SettingsAction::SetLanguages { languages } => {
                #[cfg(feature = "test-hooks")]
                self.test_before_language_refresh();
                // The dispatch scope may already have been replaced. Take the switch lock
                // before obtaining the scope, and keep replay in the same ordering.
                let _switching = switch::lock(&self.switching);
                crate::l10n::set_languages(&languages);
                self.scope().set_languages(&languages);
                self.replay().languages = Some(languages);
                Ok(())
            }
            SettingsAction::SetThemeMode { mode } => self.appearance.set_theme_mode(mode),
            SettingsAction::SetTextSize { size } => self.appearance.set_text_size(size),
            SettingsAction::SetFont { font } => self.appearance.set_font(font),
            SettingsAction::SetLockScreenContent { category, hidden } => {
                scope.lock_screen.set(category, hidden)
            }
        }
    }
}
