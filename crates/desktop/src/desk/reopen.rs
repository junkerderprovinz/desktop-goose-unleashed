//! A Mac starts no second program when somebody opens the app once more. It tells the one that runs.

use std::mem;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{AnyThread, DefinedClass, class, define_class, msg_send, sel};

define_class!(
    #[unsafe(super(NSObject))]
    #[ivars = Box<dyn Fn()>]
    struct Ear;

    impl Ear {
        #[unsafe(method(reopen:reply:))]
        fn reopen(&self, _event: &AnyObject, _reply: &AnyObject) {
            (self.ivars())();
        }
    }
);

/// Has to be called once the app has started, or the system puts its own answer in place of this one.
pub fn listen(again: impl Fn() + 'static) {
    let again: Box<dyn Fn()> = Box::new(again);
    let ear = Ear::alloc().set_ivars(again);
    let ear: Retained<Ear> = unsafe { msg_send![super(ear), init] };
    let [suite, reopen] = [*b"aevt", *b"rapp"].map(u32::from_be_bytes);
    unsafe {
        let events: Retained<AnyObject> = msg_send![class!(NSAppleEventManager), sharedAppleEventManager];
        let _: () = msg_send![&*events, setEventHandler: &*ear, andSelector: sel!(reopen:reply:), forEventClass: suite, andEventID: reopen];
    }
    // The manager does not keep it alive.
    mem::forget(ear);
}
