use std::ffi::{CStr, CString};

/// Format the current local time with a strftime pattern.
pub fn now(fmt: &str) -> String {
    let cfmt = CString::new(fmt).expect("format has no NUL");
    // SAFETY: time/localtime_r/strftime are given valid pointers and a buffer
    // whose length is passed to strftime; tm is fully initialised by localtime_r.
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        let mut buf = [0u8; 128];
        let n = libc::strftime(buf.as_mut_ptr().cast(), buf.len(), cfmt.as_ptr(), &tm);
        CStr::from_bytes_with_nul(&buf[..=n])
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn formats_digits() {
        let s = super::now("%Y%m%d%H%M%S");
        assert_eq!(s.len(), 14);
        assert!(s.bytes().all(|b| b.is_ascii_digit()));
    }
}
