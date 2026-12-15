use std::{
    future::poll_fn,
    sync::{Arc, Mutex},
    task::{Poll, Waker},
};

pub const JOBS: u8 = 1;
pub const GALLERY: u8 = 2;
pub const MODELS: u8 = 4;
pub const PROGRESS: u8 = 8;

/// One UI consumer; concurrent producers merge updates until it wakes.
#[derive(Clone, Default)]
pub struct Changes(Arc<Mutex<(u8, Option<Waker>)>>);

impl Changes {
    pub fn mark(&self, pages: u8) {
        let waker = {
            let mut state = crate::storage::lock(&self.0);
            state.0 |= pages;
            state.1.take()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }

    pub async fn next(&self) -> u8 {
        struct ClearWaker<'a>(&'a Changes);
        impl Drop for ClearWaker<'_> {
            fn drop(&mut self) {
                let Changes(state) = self.0;
                let waker = crate::storage::lock(state).1.take();
                drop(waker);
            }
        }
        let _clear = ClearWaker(self);
        poll_fn(|cx| {
            let mut state = crate::storage::lock(&self.0);
            match std::mem::take(&mut state.0) {
                0 => {
                    state.1 = Some(cx.waker().clone());
                    Poll::Pending
                }
                pages => Poll::Ready(pages),
            }
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        future::Future,
        sync::atomic::{AtomicUsize, Ordering},
        task::{Context, Wake},
    };

    #[test]
    fn idle_waits_and_changes_coalesce_into_one_wake() {
        #[derive(Default)]
        struct Wakes(AtomicUsize);
        impl Wake for Wakes {
            fn wake(self: Arc<Self>) {
                self.0.fetch_add(1, Ordering::Relaxed);
            }
        }
        let changes = Changes::default();
        let wakes = Arc::new(Wakes::default());
        let waker = Waker::from(wakes.clone());
        let mut cx = Context::from_waker(&waker);
        let mut pending = std::pin::pin!(changes.next());
        assert_eq!(pending.as_mut().poll(&mut cx), Poll::Pending);
        changes.mark(JOBS);
        changes.mark(JOBS | GALLERY);
        changes.mark(MODELS);
        assert_eq!(wakes.0.load(Ordering::Relaxed), 1);
        assert_eq!(pending.poll(&mut cx), Poll::Ready(JOBS | GALLERY | MODELS));
        assert_eq!(std::pin::pin!(changes.next()).poll(&mut cx), Poll::Pending);
    }
}
