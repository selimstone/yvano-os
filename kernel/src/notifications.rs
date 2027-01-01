//! Fixed-capacity desktop notification service.
//!
//! Notifications are stored in kernel-owned memory. The service deliberately
//! avoids heap allocation so it remains available after ExitBootServices.

const CAPACITY: usize = 8;

#[derive(Clone, Copy)]
pub(super) struct Notification {
    pub(super) message: &'static str,
    pub(super) unread: bool,
}

pub(super) struct NotificationCenter {
    entries: [Option<Notification>; CAPACITY],
    len: usize,
    unread: usize,
}

impl NotificationCenter {
    pub(super) const fn new() -> Self {
        Self {
            entries: [None; CAPACITY],
            len: 0,
            unread: 0,
        }
    }

    pub(super) fn push(&mut self, message: &'static str) {
        if self.len == CAPACITY {
            for index in 1..CAPACITY {
                self.entries[index - 1] = self.entries[index];
            }
            self.len -= 1;
            self.unread = self.entries[..self.len]
                .iter()
                .flatten()
                .filter(|entry| entry.unread)
                .count();
        }

        self.entries[self.len] = Some(Notification {
            message,
            unread: true,
        });
        self.len += 1;
        self.unread = self.unread.saturating_add(1);
    }

    pub(super) fn len(&self) -> usize {
        self.len
    }

    pub(super) fn unread_count(&self) -> usize {
        self.unread
    }

    pub(super) fn get(&self, index: usize) -> Option<Notification> {
        if index >= self.len {
            return None;
        }
        self.entries[index]
    }

    pub(super) fn mark_all_read(&mut self) {
        for entry in self.entries[..self.len].iter_mut().flatten() {
            entry.unread = false;
        }
        self.unread = 0;
    }

    pub(super) fn clear(&mut self) {
        self.entries = [None; CAPACITY];
        self.len = 0;
        self.unread = 0;
    }
}
