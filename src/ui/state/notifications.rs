#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum NotificationKind {
    Info,
    Success,
    Warning,
    Error,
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
        state.push(NotificationKind::Info, "while open");
        assert_eq!(state.unread, 0);
        state.close();
        state.push(NotificationKind::Error, "while closed");
        assert_eq!(state.unread, 1);
        for index in 0..120 {
            state.push(NotificationKind::Info, index.to_string());
        }
        assert_eq!(state.items.len(), 100);
        assert_eq!(state.items.last().unwrap().message, "119");
    }
}
