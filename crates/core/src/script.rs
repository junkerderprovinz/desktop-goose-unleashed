use std::future::{Future, poll_fn};
use std::pin::Pin;
use std::task::{Context, Poll, Waker};

/// A prank or anything else that takes its time. It is polled once per frame, and dropping it ends it where it stands.
pub(crate) type Script = Pin<Box<dyn Future<Output = ()>>>;

/// Runs the script up to its next wait and says whether it has come to its end.
pub(crate) fn go_on(script: &mut Script) -> bool {
    script.as_mut().poll(&mut Context::from_waker(Waker::noop())).is_ready()
}

pub(crate) fn next_frame() -> impl Future<Output = ()> {
    let mut waited = false;
    poll_fn(move |_| {
        if waited {
            return Poll::Ready(());
        }
        waited = true;
        Poll::Pending
    })
}
