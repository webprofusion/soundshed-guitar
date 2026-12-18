//! The iOS app's global allocator: the system's, behind a cache of small blocks for the main
//! thread. Building and laying out a page allocates and frees thousands of small blocks, and on
//! an A7 the system allocator is a good part of the time a page takes to open.
//!
//! A block of up to `LARGEST` bytes is allocated at its class size, a multiple of 16, whichever
//! thread asks. So a block the main thread frees can serve its next request of that class,
//! wherever it came from. Other threads go straight to the system, and never touch the cache.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::{Cell, UnsafeCell};
use std::ptr::null_mut;

const STEP: usize = 16;
const LARGEST: usize = 1024;
const CLASSES: usize = LARGEST / STEP;
/// Most the cache holds of free blocks; past it they go back to the system.
const MOST_BYTES: usize = 2 << 20;

pub struct SmallAlloc;

/// A free block, its first word pointing to the next free one of its class.
struct Free {
    next: *mut Free,
}

struct Cache {
    on: Cell<bool>,
    bytes: Cell<usize>,
    free: UnsafeCell<[*mut Free; CLASSES]>,
}

thread_local! {
    // Const and without a destructor: reading it allocates nothing and registers nothing.
    static CACHE: Cache = const {
        Cache { on: Cell::new(false), bytes: Cell::new(0), free: UnsafeCell::new([null_mut(); CLASSES]) }
    };
}

impl SmallAlloc {
    /// Turns the cache on for this thread. Call it on the main thread, which never ends: a thread
    /// that did would leak the blocks it holds.
    pub fn cache_this_thread() {
        CACHE.with(|c| c.on.set(true));
    }
}

/// The class of `layout`, if it is small enough to have one.
#[inline]
fn class(layout: &Layout) -> Option<usize> {
    (layout.size().wrapping_sub(1) < LARGEST && layout.align() <= STEP).then(|| (layout.size() - 1) / STEP)
}

#[inline]
fn class_layout(class: usize) -> Layout {
    // SAFETY: the alignment is a power of two, and the size is at most LARGEST.
    unsafe { Layout::from_size_align_unchecked((class + 1) * STEP, STEP) }
}

// SAFETY: every block comes from `System`, at least as large and as aligned as asked for. One with
// a class is always allocated and freed with the class's layout. A cached block is on one list
// only, of one thread, and is taken off it before it is handed out.
unsafe impl GlobalAlloc for SmallAlloc {
    #[inline]
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let Some(class) = class(&layout) else {
            return unsafe { System.alloc(layout) };
        };
        let cached = CACHE.with(|c| {
            if !c.on.get() {
                return null_mut();
            }

            // SAFETY: only this thread reaches its cache, and nothing here allocates.
            let head = unsafe { &mut (&mut *c.free.get())[class] };
            let block = *head;

            if !block.is_null() {
                // SAFETY: a block on the list is free and starts with its link.
                *head = unsafe { (*block).next };
                c.bytes.set(c.bytes.get() - (class + 1) * STEP);
            }

            block
        });

        if cached.is_null() {
            unsafe { System.alloc(class_layout(class)) }
        } else {
            cached.cast()
        }
    }

    #[inline]
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        let Some(class) = class(&layout) else {
            return unsafe { System.dealloc(ptr, layout) };
        };
        let size = (class + 1) * STEP;
        let kept = CACHE.with(|c| {
            if !c.on.get() || c.bytes.get() + size > MOST_BYTES {
                return false;
            }

            let block = ptr.cast::<Free>();
            // SAFETY: as in `alloc`; the caller gave the block up, and it holds at least 16 bytes.
            unsafe {
                let head = &mut (&mut *c.free.get())[class];
                block.write(Free { next: *head });
                *head = block;
            }
            c.bytes.set(c.bytes.get() + size);
            true
        });

        if !kept {
            unsafe { System.dealloc(ptr, class_layout(class)) }
        }
    }

    #[inline]
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if class(&layout).is_none() {
            return unsafe { System.alloc_zeroed(layout) };
        }

        let ptr = unsafe { self.alloc(layout) };

        if !ptr.is_null() {
            unsafe { ptr.write_bytes(0, layout.size()) };
        }

        ptr
    }

    #[inline]
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: the caller keeps `new_size` valid for this alignment.
        let new = unsafe { Layout::from_size_align_unchecked(new_size, layout.align()) };

        match (class(&layout), class(&new)) {
            (None, None) => unsafe { System.realloc(ptr, layout, new_size) },
            (Some(a), Some(b)) if a == b => ptr,
            _ => unsafe {
                let to = self.alloc(new);

                if !to.is_null() {
                    to.copy_from_nonoverlapping(ptr, layout.size().min(new_size));
                    self.dealloc(ptr, layout);
                }

                to
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(size: usize, align: usize) -> Layout {
        Layout::from_size_align(size, align).unwrap()
    }

    /// Runs `f` on a thread of its own, with the cache on.
    fn cached(f: impl FnOnce() + Send + 'static) {
        std::thread::spawn(|| {
            SmallAlloc::cache_this_thread();
            f();
        })
        .join()
        .unwrap();
    }

    fn held() -> usize {
        CACHE.with(|c| c.bytes.get())
    }

    #[test]
    fn classes_cover_small_sizes_only() {
        assert_eq!(class(&layout(1, 1)), Some(0));
        assert_eq!(class(&layout(16, 16)), Some(0));
        assert_eq!(class(&layout(17, 8)), Some(1));
        assert_eq!(class(&layout(LARGEST, 8)), Some(CLASSES - 1));
        assert_eq!(class(&layout(LARGEST + 1, 8)), None);
        assert_eq!(class(&layout(0, 1)), None);
        assert_eq!(class(&layout(64, 64)), None);
    }

    #[test]
    fn reuses_a_freed_block_of_the_same_class() {
        cached(|| unsafe {
            let a = SmallAlloc.alloc(layout(40, 8));
            SmallAlloc.dealloc(a, layout(40, 8));
            assert_eq!(held(), 48);
            let other = SmallAlloc.alloc(layout(64, 8));
            assert_ne!(a, other);
            let b = SmallAlloc.alloc(layout(33, 1));
            assert_eq!(a, b);
            assert_eq!(held(), 0);
            SmallAlloc.dealloc(b, layout(33, 1));
            SmallAlloc.dealloc(other, layout(64, 8));
        });
    }

    #[test]
    fn holds_nothing_where_it_is_off() {
        std::thread::spawn(|| unsafe {
            let a = SmallAlloc.alloc(layout(40, 8));
            SmallAlloc.dealloc(a, layout(40, 8));
            assert_eq!(held(), 0);
        })
        .join()
        .unwrap();
    }

    #[test]
    fn stops_at_the_most_it_may_hold() {
        cached(|| unsafe {
            let l = layout(LARGEST, 16);
            let blocks: Vec<_> = (0..MOST_BYTES / LARGEST + 50).map(|_| SmallAlloc.alloc(l)).collect();

            for b in blocks {
                SmallAlloc.dealloc(b, l);
            }

            assert_eq!(held(), MOST_BYTES);
        });
    }

    #[test]
    fn zeroes_a_reused_block() {
        cached(|| unsafe {
            let l = layout(100, 8);
            let a = SmallAlloc.alloc(l);
            a.write_bytes(0xff, 100);
            SmallAlloc.dealloc(a, l);
            let b = SmallAlloc.alloc_zeroed(l);
            assert!((0..100).all(|i| *b.add(i) == 0));
            SmallAlloc.dealloc(b, l);
        });
    }

    #[test]
    fn resizing_keeps_the_contents() {
        cached(|| unsafe {
            let mut size = 10;
            let mut p = SmallAlloc.alloc(layout(size, 1));

            for i in 0..size {
                p.add(i).write(i as u8);
            }

            for next in [16, 17, 900, 5000, 9000, 300, 10] {
                p = SmallAlloc.realloc(p, layout(size, 1), next);
                size = next;
                assert!((0..10).all(|i| *p.add(i) == i as u8));
            }

            SmallAlloc.dealloc(p, layout(size, 1));
        });
    }

    /// Blocks made on one thread and freed on another, with every live block filled and checked.
    #[test]
    fn random_use_across_threads_never_shares_a_block() {
        let (tx, rx) = std::sync::mpsc::sync_channel::<(usize, usize, u8)>(64);
        let maker = std::thread::spawn(move || unsafe {
            for i in 0..20_000usize {
                let size = 1 + (i * 7919) % 1500;
                let p = SmallAlloc.alloc(layout(size, 8));
                p.write_bytes(i as u8, size);
                tx.send((p as usize, size, i as u8)).unwrap();
            }
        });
        cached(move || unsafe {
            let mut live: Vec<(*mut u8, usize, u8)> = Vec::new();
            let check = |(p, size, v): (*mut u8, usize, u8)| {
                assert!((0..size).all(|i| *p.add(i) == v));
                SmallAlloc.dealloc(p, layout(size, 8));
            };

            for (n, (p, size, v)) in rx.into_iter().enumerate() {
                live.push((p as *mut u8, size, v));
                let own = 1 + (n * 104_729) % 1500;
                let q = SmallAlloc.alloc(layout(own, 8));
                q.write_bytes(!v, own);
                live.push((q, own, !v));

                while live.len() > 200 {
                    let at = (n * 31) % live.len();
                    check(live.swap_remove(at));
                }
            }

            live.into_iter().for_each(check);
        });
        maker.join().unwrap();
    }
}
