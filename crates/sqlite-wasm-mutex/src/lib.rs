#![doc = include_str!("../README.md")]
#![no_std]
#![cfg_attr(
    target_feature = "atomics",
    feature(stdarch_wasm_atomic_wait, thread_local)
)]

extern crate alloc;

use alloc::alloc::{alloc, dealloc, Layout};
use core::ffi::c_int;
use core::hint::spin_loop;
use core::sync::atomic::{AtomicI32, AtomicU32, AtomicUsize, Ordering};
use sqlite_wasm_rs::{
    sqlite3_config, sqlite3_initialize, sqlite3_mutex, sqlite3_mutex_methods, SQLITE_BUSY,
    SQLITE_CONFIG_MUTEX, SQLITE_MISUSE, SQLITE_MUTEX_FAST, SQLITE_MUTEX_RECURSIVE,
    SQLITE_MUTEX_STATIC_MAIN, SQLITE_MUTEX_STATIC_VFS3, SQLITE_OK,
};

/// Registers the mutex with `SQLITE_CONFIG_MUTEX` and initializes SQLite.
///
/// # Errors
///
/// The SQLite result code when SQLite is already initialized, or when this build cannot serve a
/// shared memory because `cfg` lacks `atomics`, as on stable rustc.
///
/// # Safety
///
/// No other thread may use SQLite until this returns, since `sqlite3_config` is not thread-safe.
pub unsafe fn install() -> Result<(), c_int> {
    // SAFETY: the caller keeps other threads out of SQLite, and SQLite copies the static table.
    let rc = unsafe { sqlite3_config(SQLITE_CONFIG_MUTEX, core::ptr::from_ref(&METHODS)) };
    if rc != SQLITE_OK {
        return Err(rc);
    }
    // SAFETY: the caller keeps other threads out of SQLite until initialization completes.
    match unsafe { sqlite3_initialize() } {
        SQLITE_OK => Ok(()),
        rc => Err(rc),
    }
}

const SPINS_BEFORE_SLEEP: u32 = 100;

const FREE: i32 = 0;
const LOCKED: i32 = 1;
const CONTENDED: i32 = 2;

struct Mutex {
    /// `FREE`, `LOCKED`, or `CONTENDED` when a thread may be asleep on it.
    state: AtomicI32,
    /// Holder's thread identity, zero when free.
    owner: AtomicUsize,
    /// Recursion depth, read and written only by the holder.
    depth: AtomicU32,
}

impl Mutex {
    const fn new() -> Self {
        Self {
            state: AtomicI32::new(FREE),
            owner: AtomicUsize::new(0),
            depth: AtomicU32::new(0),
        }
    }

    fn enter(&self) {
        if !self.reenter() {
            self.acquire();
            self.claim();
        }
    }

    fn try_enter(&self) -> bool {
        if self.reenter() {
            return true;
        }
        if !self.try_acquire() {
            return false;
        }
        self.claim();
        true
    }

    fn leave(&self) {
        if self.depth.fetch_sub(1, Ordering::Relaxed) > 1 {
            return;
        }
        self.owner.store(0, Ordering::Relaxed);
        if self.state.swap(FREE, Ordering::Release) == CONTENDED {
            thread::wake_one(&self.state);
        }
    }

    fn held(&self) -> bool {
        self.owner.load(Ordering::Relaxed) == thread::id()
    }

    /// Takes one more level when this thread already holds the mutex.
    fn reenter(&self) -> bool {
        let held = self.held();
        if held {
            self.depth.fetch_add(1, Ordering::Relaxed);
        }
        held
    }

    /// Records this thread as the holder of a freshly acquired mutex.
    fn claim(&self) {
        self.owner.store(thread::id(), Ordering::Relaxed);
        self.depth.store(1, Ordering::Relaxed);
    }

    fn try_acquire(&self) -> bool {
        // Reading first keeps a spinning thread from writing to a held mutex.
        self.state.load(Ordering::Relaxed) == FREE
            && self
                .state
                .compare_exchange(FREE, LOCKED, Ordering::Acquire, Ordering::Relaxed)
                .is_ok()
    }

    fn acquire(&self) {
        for _ in 0..SPINS_BEFORE_SLEEP {
            if self.try_acquire() {
                return;
            }
            spin_loop();
        }
        if thread::can_block() {
            // Taking the lock as `CONTENDED` makes `leave` wake the next sleeper.
            while self.state.swap(CONTENDED, Ordering::Acquire) != FREE {
                thread::wait(&self.state, CONTENDED);
            }
        } else {
            while !self.try_acquire() {
                spin_loop();
            }
        }
    }
}

/// The module's memory, viewed from JavaScript.
fn memory() -> js_sys::WebAssembly::Memory {
    use wasm_bindgen::JsCast;
    wasm_bindgen::memory().unchecked_into()
}

#[cfg(target_feature = "atomics")]
mod thread {
    use core::arch::wasm32::{memory_atomic_notify, memory_atomic_wait32};
    use core::cell::Cell;
    use core::sync::atomic::AtomicI32;
    use js_sys::{Atomics, Int32Array};

    #[thread_local]
    static MARKER: u8 = 0;
    #[thread_local]
    static CAN_BLOCK: Cell<Option<bool>> = Cell::new(None);

    /// Unique among live threads, since every worker owns a separate TLS block.
    pub(super) fn id() -> usize {
        // Only the address is compared, so dropping the provenance loses nothing.
        core::ptr::addr_of!(MARKER) as usize
    }

    pub(super) fn supported() -> bool {
        true
    }

    /// Asks the host once per thread.
    pub(super) fn can_block() -> bool {
        let answer = CAN_BLOCK.get().unwrap_or_else(|| {
            // `Atomics.wait` throws on unshared memory and where the thread may not block, and a
            // zero timeout returns at once.
            let words = Int32Array::new(&super::memory().buffer());
            Atomics::wait_with_timeout(&words, 0, 0, 0.0).is_ok()
        });
        CAN_BLOCK.set(Some(answer));
        answer
    }

    pub(super) fn wait(state: &AtomicI32, expected: i32) {
        // SAFETY: `state` is a live, aligned atomic in the module's memory, and `can_block` confirmed
        // that memory is shared and this thread may wait. A negative timeout waits until notified.
        unsafe { memory_atomic_wait32(state.as_ptr(), expected, -1) };
    }

    pub(super) fn wake_one(state: &AtomicI32) {
        // SAFETY: `state` is a live, aligned atomic in the module's memory.
        unsafe { memory_atomic_notify(state.as_ptr(), 1) };
    }
}

#[cfg(not(target_feature = "atomics"))]
mod thread {
    use core::sync::atomic::AtomicI32;
    use wasm_bindgen::JsCast;

    // `id`, `wait` and `wake_one` assume one thread, which `supported` checks.
    pub(super) fn id() -> usize {
        1
    }

    /// Refuses shared memory, which `cfg` lacking `atomics` cannot serve, as on stable rustc
    /// even with `+atomics`.
    pub(super) fn supported() -> bool {
        // A `SharedArrayBuffer` is no `ArrayBuffer` instance. Testing for `ArrayBuffer` needs no
        // `SharedArrayBuffer` global, which browsers omit without cross-origin isolation.
        super::memory()
            .buffer()
            .is_instance_of::<js_sys::ArrayBuffer>()
    }

    pub(super) fn can_block() -> bool {
        false
    }

    pub(super) fn wait(_state: &AtomicI32, _expected: i32) {}

    pub(super) fn wake_one(_state: &AtomicI32) {}
}

// SQLite numbers its static mutexes consecutively from `SQLITE_MUTEX_STATIC_MAIN`.
const _: () = assert!(SQLITE_MUTEX_STATIC_VFS3 > SQLITE_MUTEX_STATIC_MAIN);
// The assertion above makes the difference positive, so the cast is lossless.
const STATIC_COUNT: usize = (SQLITE_MUTEX_STATIC_VFS3 - SQLITE_MUTEX_STATIC_MAIN + 1) as usize;
static STATICS: [Mutex; STATIC_COUNT] = [const { Mutex::new() }; STATIC_COUNT];

/// # Safety
///
/// `mutex` came from [`mutex_alloc`] and, if dynamic, has not been freed.
unsafe fn from_raw<'a>(mutex: *mut sqlite3_mutex) -> &'a Mutex {
    // SAFETY: the caller passes a live `Mutex` allocation or static, which is never mutated through `&`.
    unsafe { &*mutex.cast::<Mutex>() }
}

/// Fails on a shared memory these mutexes cannot serve. Static mutexes need no other setup.
unsafe extern "C" fn mutex_init() -> c_int {
    if thread::supported() {
        SQLITE_OK
    } else {
        SQLITE_MISUSE
    }
}

/// Static mutexes need no teardown.
unsafe extern "C" fn mutex_end() -> c_int {
    SQLITE_OK
}

/// Returns a heap `Mutex` that SQLite releases through [`mutex_free`] for the dynamic kinds, and
/// one of the [`STATICS`], never freed, for the static kinds.
unsafe extern "C" fn mutex_alloc(kind: c_int) -> *mut sqlite3_mutex {
    match kind {
        SQLITE_MUTEX_FAST | SQLITE_MUTEX_RECURSIVE => {
            // SAFETY: `Mutex` has a nonzero size.
            let mutex = unsafe { alloc(Layout::new::<Mutex>()) }.cast::<Mutex>();
            // SQLite reports a null mutex as SQLITE_NOMEM, where `Box::new` would abort.
            if !mutex.is_null() {
                // SAFETY: `mutex` is a fresh allocation with the layout of `Mutex`.
                unsafe { mutex.write(Mutex::new()) };
            }
            mutex.cast()
        }
        _ => usize::try_from(kind - SQLITE_MUTEX_STATIC_MAIN)
            .ok()
            .and_then(|index| STATICS.get(index))
            .map_or(core::ptr::null_mut(), |mutex| {
                core::ptr::from_ref(mutex).cast_mut().cast()
            }),
    }
}

unsafe extern "C" fn mutex_free(mutex: *mut sqlite3_mutex) {
    // SAFETY: SQLite frees only the dynamic mutexes `mutex_alloc` allocated with this layout, each once.
    unsafe { dealloc(mutex.cast(), Layout::new::<Mutex>()) };
}

unsafe extern "C" fn mutex_enter(mutex: *mut sqlite3_mutex) {
    // SAFETY: SQLite passes a live mutex from `mutex_alloc`.
    unsafe { from_raw(mutex) }.enter();
}

unsafe extern "C" fn mutex_try(mutex: *mut sqlite3_mutex) -> c_int {
    // SAFETY: SQLite passes a live mutex from `mutex_alloc`.
    if unsafe { from_raw(mutex) }.try_enter() {
        SQLITE_OK
    } else {
        SQLITE_BUSY
    }
}

unsafe extern "C" fn mutex_leave(mutex: *mut sqlite3_mutex) {
    // SAFETY: SQLite passes a live mutex from `mutex_alloc` that this thread entered.
    unsafe { from_raw(mutex) }.leave();
}

unsafe extern "C" fn mutex_held(mutex: *mut sqlite3_mutex) -> c_int {
    // SAFETY: SQLite passes a live, non-null mutex from `mutex_alloc`.
    c_int::from(unsafe { from_raw(mutex) }.held())
}

unsafe extern "C" fn mutex_notheld(mutex: *mut sqlite3_mutex) -> c_int {
    // SAFETY: SQLite passes a live, non-null mutex from `mutex_alloc`.
    c_int::from(!unsafe { from_raw(mutex) }.held())
}

static METHODS: sqlite3_mutex_methods = sqlite3_mutex_methods {
    xMutexInit: Some(mutex_init),
    xMutexEnd: Some(mutex_end),
    xMutexAlloc: Some(mutex_alloc),
    xMutexFree: Some(mutex_free),
    xMutexEnter: Some(mutex_enter),
    xMutexTry: Some(mutex_try),
    xMutexLeave: Some(mutex_leave),
    xMutexHeld: Some(mutex_held),
    xMutexNotheld: Some(mutex_notheld),
};
