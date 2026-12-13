use futures_core::Stream;
use serde::de::DeserializeOwned;
use std::pin::pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};
use std::time::{Duration, Instant};
use wmi::{COMLibrary, WMIConnection};

static PAUSABLE: AtomicBool = AtomicBool::new(false);

pub(crate) fn enable_pause() {
    PAUSABLE.store(true, Ordering::Release);
}

pub(crate) struct WatchControl(Mutex<Control>);

struct Control {
    paused: bool,
    stopped: bool,
    generation: u64,
    thread: Option<Thread>,
}

impl WatchControl {
    pub(crate) const fn new() -> Self {
        Self(Mutex::new(Control {
            paused: false,
            stopped: false,
            generation: 0,
            thread: None,
        }))
    }

    pub(crate) fn pause(&self, paused: bool) {
        let mut control = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if control.paused != paused {
            control.paused = paused;
            control.generation = control.generation.wrapping_add(1);
            if let Some(thread) = &control.thread {
                thread.unpark();
            }
        }
    }

    pub(crate) fn stop(&self) {
        let mut control = self.0.lock().unwrap_or_else(|e| e.into_inner());
        control.stopped = true;
        if let Some(thread) = &control.thread {
            thread.unpark();
        }
    }

    fn snapshot(&self) -> (bool, bool, u64) {
        let control = self.0.lock().unwrap_or_else(|e| e.into_inner());
        (control.stopped, control.paused, control.generation)
    }

    pub(crate) fn run<T: DeserializeOwned>(&self, query: &str, on_event: impl Fn(T)) {
        let current = thread::current();
        {
            let mut control = self.0.lock().unwrap_or_else(|e| e.into_inner());
            if control.stopped || control.thread.is_some() {
                return;
            }
            control.thread = Some(current.clone());
        }
        let _registration = Registration(self);
        let Ok(com) = COMLibrary::new() else { return };

        if !PAUSABLE.load(Ordering::Acquire) {
            self.run_synchronous(query, com, on_event);
            return;
        }

        let waker = Waker::from(Arc::new(ThreadWake(current)));
        let mut context = Context::from_waker(&waker);
        loop {
            let (stopped, paused, generation) = self.snapshot();
            if stopped {
                return;
            }
            if paused {
                thread::park();
                continue;
            }
            if let Ok(connection) = WMIConnection::with_namespace_path("root\\WMI", com) {
                if let Ok(stream) = connection.async_raw_notification::<T>(query) {
                    let mut stream = pin!(stream);
                    while self.snapshot() == (false, false, generation) {
                        match stream.as_mut().poll_next(&mut context) {
                            Poll::Ready(Some(Ok(event))) => {
                                if self.snapshot() == (false, false, generation) {
                                    on_event(event);
                                }
                            }
                            Poll::Pending => thread::park(),
                            Poll::Ready(_) => break,
                        }
                    }
                    // Dropping the stream cancels the subscription on this worker.
                }
            }
            let until = Instant::now() + Duration::from_secs(3);
            while self.snapshot() == (false, false, generation) {
                let remaining = until.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    break;
                }
                thread::park_timeout(remaining);
            }
        }
    }

    fn run_synchronous<T: DeserializeOwned>(
        &self,
        query: &str,
        com: COMLibrary,
        on_event: impl Fn(T),
    ) {
        while !self.snapshot().0 {
            if let Ok(connection) = WMIConnection::with_namespace_path("root\\WMI", com) {
                if let Ok(events) = connection.raw_notification::<T>(query) {
                    for event in events {
                        if self.snapshot().0 {
                            return;
                        }
                        let Ok(event) = event else { break };
                        on_event(event);
                    }
                }
            }
            if !self.snapshot().0 {
                thread::park_timeout(Duration::from_secs(3));
            }
        }
    }
}

struct Registration<'a>(&'a WatchControl);

impl Drop for Registration<'_> {
    fn drop(&mut self) {
        self.0 .0.lock().unwrap_or_else(|e| e.into_inner()).thread = None;
    }
}

struct ThreadWake(Thread);

impl Wake for ThreadWake {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
    fn wake_by_ref(self: &Arc<Self>) {
        self.0.unpark();
    }
}
