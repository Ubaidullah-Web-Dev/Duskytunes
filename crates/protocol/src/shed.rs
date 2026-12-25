//! Gives memory back to the system once the program is done with it. Used by the daemon and the
//! window. Starting up runs a lot of code only once, and all of it would stay in memory. libmpv
//! alone loads two hundred libraries, and music needs only a few of them.

/// Releases program code and constants. They are unchanged copies of files, so the system reads
/// them again when needed.
pub fn code() {
    each(|segment, start, len| {
        if segment.p_flags & libc::PF_W == 0 {
            // SAFETY: a mapping of a file that nothing may write to; its pages can be read again.
            unsafe { libc::madvise(start, len, libc::MADV_DONTNEED) };
        }
    });
}

/// Moves the libraries' data to swap, which is compressed memory on most desktops. Nothing is lost,
/// and without swap nothing happens.
pub fn libraries() {
    each(|segment, start, len| {
        if segment.p_flags & libc::PF_W != 0 {
            // SAFETY: only where the pages are kept changes, not what is in them.
            unsafe { libc::madvise(start, len, libc::MADV_PAGEOUT) };
        }
    });
}

/// Goes through every loaded part of this program and its libraries. None can come or go meanwhile,
/// because the loader is locked.
fn each(mut f: impl FnMut(&libc::Elf64_Phdr, *mut libc::c_void, usize)) {
    type Each<'a> = &'a mut dyn FnMut(&libc::Elf64_Phdr, *mut libc::c_void, usize);
    unsafe extern "C" fn one(
        info: *mut libc::dl_phdr_info,
        _size: usize,
        data: *mut libc::c_void,
    ) -> libc::c_int {
        // SAFETY: the loader hands out a valid description, and `data` is the closure below.
        let (info, f) = unsafe { (&*info, &mut *data.cast::<Each>()) };
        if info.dlpi_phdr.is_null() {
            return 0;
        }
        // SAFETY: as many headers as the loader says there are.
        let segments =
            unsafe { std::slice::from_raw_parts(info.dlpi_phdr, info.dlpi_phnum as usize) };
        // SAFETY: always there.
        let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) } as usize;
        for s in segments.iter().filter(|s| s.p_type == libc::PT_LOAD) {
            let start = info.dlpi_addr as usize + s.p_vaddr as usize;
            let (from, to) = (start & !(page - 1), (start + s.p_memsz as usize) & !(page - 1));
            if to > from {
                f(s, from as *mut libc::c_void, to - from);
            }
        }
        0
    }
    let mut f: Each = &mut f;
    // SAFETY: `f` outlives the call, which returns only when every object was visited.
    unsafe { libc::dl_iterate_phdr(Some(one), (&raw mut f).cast()) };
}

/// Hands freed memory back to the system instead of keeping it for later.
pub fn heap() {
    #[cfg(target_env = "gnu")]
    // SAFETY: only releases memory that is free; it has no preconditions.
    unsafe {
        libc::malloc_trim(0);
    }
}

#[cfg(test)]
mod tests {
    static TABLE: [u64; 4096] = {
        let mut t = [0; 4096];
        let mut i = 0;
        while i < 4096 {
            t[i] = i as u64 * 7;
            i += 1;
        }
        t
    };
    static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(41);

    #[test]
    fn everything_is_still_there_afterwards() {
        use std::sync::atomic::Ordering::SeqCst;
        COUNT.fetch_add(1, SeqCst);
        let text = String::from("kept");
        let mut seen = 0;
        super::each(|_, _, len| seen += len);
        assert!(seen > 1024 * 1024, "at least this test itself: {seen}");
        for _ in 0..3 {
            super::code();
            super::libraries();
            super::heap();
        }
        assert_eq!(COUNT.load(SeqCst), 42);
        assert!(TABLE.iter().enumerate().all(|(i, v)| *v == i as u64 * 7));
        assert_eq!(text, "kept");
        assert!("12.5".parse::<f64>().unwrap() > std::thread::spawn(|| 12.0).join().unwrap());
    }
}
