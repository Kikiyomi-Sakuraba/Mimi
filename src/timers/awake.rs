//! The request belongs to the UI thread and to a single alarm. No display
//! request, wake timer or persistent change to the Windows power plan.
use std::{marker::PhantomData, rc::Rc};
use windows::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED};

pub(super) struct Awake(PhantomData<Rc<()>>);

impl Awake {
    pub(super) fn request() -> Option<Self> {
        // SAFETY: No pointers. The marker keeps release on this same thread.
        let previous = unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED) };
        (previous.0 != 0).then(|| Self(PhantomData))
    }
}
impl Drop for Awake {
    fn drop(&mut self) {
        // SAFETY: Mimi owns the UI thread's only continuous power request.
        unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
    }
}
