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
    fn severity(self) -> u8 {
        match self {
            Self::Notice => 0,
            Self::Warning => 1,
            Self::Error => 2,
        }
    }
}

#[derive(Clone, Debug)]
pub(in crate::ui) struct NotificationItem {
    pub kind: NotificationKind,
    pub message: String,
    pub downloads: Vec<NotificationDownload>,
}

#[derive(Clone, Debug)]
pub(in crate::ui) struct NotificationDownload {
    pub label: String,
    pub entries: Vec<crate::download::Entry>,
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
        self.push_with_downloads(kind, message, Vec::new());
    }

    pub(in crate::ui) fn push_with_downloads(
        &mut self,
        kind: NotificationKind,
        message: impl Into<String>,
        downloads: Vec<NotificationDownload>,
    ) {
        let message = message.into();
        if message.trim().is_empty() {
            return;
        }
        self.items.push(NotificationItem {
            kind,
            message,
            downloads,
        });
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
    /// Highest severity among the current notifications, used for the bell tone.
    pub(in crate::ui) fn highest_kind(&self) -> Option<NotificationKind> {
        self.items
            .iter()
            .map(|item| item.kind)
            .max_by_key(|kind| kind.severity())
    }
}

#[cfg(test)]
mod tests {
    use super::{NotificationDownload, NotificationKind, NotificationsState};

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

    #[test]
    fn highest_notification_kind_follows_severity() {
        let mut state = NotificationsState::default();
        assert_eq!(state.highest_kind(), None);
        state.push(NotificationKind::Notice, "notice");
        assert_eq!(state.highest_kind(), Some(NotificationKind::Notice));
        state.push(NotificationKind::Warning, "warning");
        assert_eq!(state.highest_kind(), Some(NotificationKind::Warning));
        state.push(NotificationKind::Notice, "another notice");
        assert_eq!(state.highest_kind(), Some(NotificationKind::Warning));
        state.push(NotificationKind::Error, "error");
        assert_eq!(state.highest_kind(), Some(NotificationKind::Error));
    }

    #[test]
    fn download_actions_are_attached_to_error_notifications() {
        let entry = crate::download::catalog().into_iter().next().unwrap();
        let mut state = NotificationsState::default();
        state.push_with_downloads(
            NotificationKind::Error,
            "missing".to_string(),
            vec![NotificationDownload {
                label: "download".into(),
                entries: vec![entry],
            }],
        );
        assert_eq!(state.items.len(), 1);
        assert_eq!(state.items[0].downloads.len(), 1);
        assert_eq!(state.items[0].downloads[0].label, "download");
        assert_eq!(state.items[0].downloads[0].entries.len(), 1);
    }
}
