#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum NotificationKind {
    Notice,
    Warning,
    Error,
}

impl NotificationKind {
    pub(in crate::ui) fn label_key(self) -> &'static str {
        match self {
            Self::Notice => "ui.notification_notice",
            Self::Warning => "ui.notification_warning",
            Self::Error => "ui.notification_error",
        }
    }
}

#[derive(Clone, Debug)]
pub(in crate::ui) struct NotificationItem {
    pub kind: NotificationKind,
    pub message: String,
}

#[derive(Default)]
pub(in crate::ui) struct NotificationsState {
    pub open: bool,
    pub unread: usize,
    pub items: Vec<NotificationItem>,
}

impl NotificationsState {
    pub(in crate::ui) fn with_error(message: String) -> Self {
        let mut state = Self::default();
        if !message.trim().is_empty() {
            state.push(NotificationKind::Error, message);
        }
        state
    }

    pub(in crate::ui) fn push(&mut self, kind: NotificationKind, message: impl Into<String>) {
        let message = message.into();
        if message.trim().is_empty() {
            return;
        }
        self.items.push(NotificationItem { kind, message });
        if !self.open {
            self.unread += 1;
        }
        const MAX_ITEMS: usize = 100;
        if self.items.len() > MAX_ITEMS {
            self.items.drain(..self.items.len() - MAX_ITEMS);
        }
    }

    pub(in crate::ui) fn toggle(&mut self) {
        self.open = !self.open;
        if self.open {
            self.unread = 0;
        }
    }

    pub(in crate::ui) fn close(&mut self) {
        self.open = false;
    }
}

#[cfg(test)]
mod tests {
    use super::{NotificationKind, NotificationsState};

    #[test]
    fn opening_the_panel_clears_unread_and_notifications_are_bounded() {
        let mut state = NotificationsState::with_error("startup".into());
        assert_eq!(state.unread, 1);
        state.toggle();
        assert!(state.open);
        assert_eq!(state.unread, 0);
        state.push(NotificationKind::Notice, "while open");
        assert_eq!(state.unread, 0);
        state.close();
        state.push(NotificationKind::Error, "while closed");
        assert_eq!(state.unread, 1);
        for index in 0..120 {
            state.push(NotificationKind::Notice, index.to_string());
        }
        assert_eq!(state.items.len(), 100);
        assert_eq!(state.items.last().unwrap().message, "119");
    }

    #[test]
    fn notification_levels_have_distinct_label_keys() {
        assert_eq!(
            NotificationKind::Notice.label_key(),
            "ui.notification_notice"
        );
        assert_eq!(
            NotificationKind::Warning.label_key(),
            "ui.notification_warning"
        );
        assert_eq!(NotificationKind::Error.label_key(), "ui.notification_error");
    }
}
