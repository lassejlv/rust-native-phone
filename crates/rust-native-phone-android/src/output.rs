use std::{
    ffi::{CString, c_char, c_int},
    fs::File,
    io::{BufRead, BufReader},
    os::fd::FromRawFd,
    sync::Once,
    thread,
};

const INFO: c_int = 4;

#[link(name = "log")]
unsafe extern "C" {
    fn __android_log_write(priority: c_int, tag: *const c_char, text: *const c_char) -> c_int;
}

/// Send everything the app prints to logcat, where Android otherwise drops it.
pub(crate) fn redirect() {
    static REDIRECT: Once = Once::new();
    REDIRECT.call_once(|| {
        let mut ends = [0; 2];
        // SAFETY: `ends` has room for the two descriptors, and standard output and error are
        // open in every Android process.
        let opened = unsafe {
            libc::pipe(ends.as_mut_ptr()) == 0
                && libc::dup2(ends[1], libc::STDOUT_FILENO) >= 0
                && libc::dup2(ends[1], libc::STDERR_FILENO) >= 0
        };
        if !opened {
            return;
        }
        // SAFETY: The pipe's reading end is open and nothing else owns it.
        let reader = BufReader::new(unsafe { File::from_raw_fd(ends[0]) });
        thread::spawn(move || {
            for line in reader.split(b'\n').map_while(Result::ok) {
                let Ok(text) = CString::new(line) else {
                    continue;
                };
                // SAFETY: Both strings end with a null byte and outlive the call.
                unsafe { __android_log_write(INFO, c"rust".as_ptr(), text.as_ptr()) };
            }
        });
    });
}
