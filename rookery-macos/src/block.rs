use std::ffi::c_void;
use std::ops::{Deref, DerefMut};
use std::ptr::{NonNull, null_mut};
use std::slice;

use rustix::mm::{MapFlags, ProtFlags, mmap_anonymous, munmap};
use rustix::param::page_size;

mod plain {
    pub trait Plain: Copy + Send + Sync + 'static {}
}

pub(crate) use plain::Plain;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct ModelVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub color: [f32; 3],
}

macro_rules! plain {
    ($($kind:ty),*) => {
        $(impl Plain for $kind {})*
    };
}

plain!(u8, f32, [u8; 3], [f32; 3], [u32; 3], ModelVertex);

pub struct Block<T: Plain> {
    start: NonNull<T>,
    length: usize,
}

#[expect(
    unsafe_code,
    reason = "the block is the only owner of its memory, and `T` can change threads"
)]
unsafe impl<T: Plain> Send for Block<T> {}

#[expect(
    unsafe_code,
    reason = "writing needs the block borrowed as mutable, as in a `Vec`"
)]
unsafe impl<T: Plain> Sync for Block<T> {}

impl<T: Plain> Block<T> {
    #[expect(
        unsafe_code,
        reason = "asks macOS for new pages, which come filled with zeros, and only this file says which types are `Plain`: numbers side by side, where zero is a value"
    )]
    pub fn zeroed(length: usize) -> Option<Self> {
        let bytes = length.max(1).checked_mul(size_of::<T>())?;
        isize::try_from(bytes).ok()?;
        let access = ProtFlags::READ | ProtFlags::WRITE;
        let start = unsafe { mmap_anonymous(null_mut(), bytes, access, MapFlags::PRIVATE) }.ok()?;
        Some(Self {
            start: NonNull::new(start.cast())?,
            length,
        })
    }
}

impl<T: Plain> Block<T> {
    pub(crate) fn pages(&self) -> (NonNull<c_void>, usize) {
        let bytes = self.length.max(1) * size_of::<T>();
        (self.start.cast(), bytes.next_multiple_of(page_size()))
    }
}

impl<T: Plain> Deref for Block<T> {
    type Target = [T];

    #[expect(
        unsafe_code,
        reason = "the pages have `length` values, start aligned to a page, and live as long as the block"
    )]
    fn deref(&self) -> &[T] {
        unsafe { slice::from_raw_parts(self.start.as_ptr(), self.length) }
    }
}

impl<T: Plain> DerefMut for Block<T> {
    #[expect(
        unsafe_code,
        reason = "the same as reading, with the block borrowed as mutable"
    )]
    fn deref_mut(&mut self) -> &mut [T] {
        unsafe { slice::from_raw_parts_mut(self.start.as_ptr(), self.length) }
    }
}

impl<T: Plain> Drop for Block<T> {
    #[expect(
        unsafe_code,
        reason = "gives back the same pages that `zeroed` asked for, and nobody else has them"
    )]
    fn drop(&mut self) {
        let bytes = self.length.max(1) * size_of::<T>();
        let _already_gone = unsafe { munmap(self.start.as_ptr().cast(), bytes) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_with_zeros_and_keeps_what_is_written() {
        let mut block = Block::<[u32; 3]>::zeroed(100_000).unwrap();
        assert!(block.iter().all(|corners| *corners == [0; 3]));
        block[99_999] = [1, 2, 3];
        assert_eq!((block.len(), block[99_999]), (100_000, [1, 2, 3]));
    }

    #[test]
    fn an_empty_block_exists_and_an_impossible_one_does_not() {
        assert!(Block::<u8>::zeroed(0).unwrap().is_empty());
        assert!(Block::<[f32; 3]>::zeroed(usize::MAX).is_none());
        assert!(Block::<u8>::zeroed(isize::MAX as usize).is_none());
    }
}
