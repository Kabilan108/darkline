//! Publish the private identity without ever applying ordinary document permissions.
use reader_ops::pdf::durable;
use std::{
    fs,
    io::{self, Write},
    path::Path,
};

pub(super) fn publish(path: &Path, pem: &[u8]) -> io::Result<()> {
    #[cfg(not(windows))]
    let (tmp, mut file) = durable::create_beside(path, "pem")?;
    #[cfg(windows)]
    let (tmp, mut file) = {
        let tmp = durable::temp_beside(path, "pem");
        let file = private_file(&tmp)?;
        (tmp, file)
    };
    let result = (|| {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if file.metadata()?.permissions().mode() & 0o077 != 0 {
                return Err(io::Error::new(io::ErrorKind::PermissionDenied, "choose a folder that supports private files"));
            }
        }
        file.write_all(pem)?;
        file.sync_all()?;
        drop(file);
        // publish_new resets the mode. A hard link keeps the private inode and
        // fails atomically if the destination already exists, including a symlink.
        fs::hard_link(&tmp, path)
    })();
    let cleanup = fs::remove_file(&tmp);
    result?;
    cleanup?;
    durable::sync_dir(path)
}

// Windows' default ACL can grant other users access in shared folders. Supply
// a protected, owner-only DACL at creation, before writing any private bytes.
#[cfg(windows)]
fn private_file(path: &Path) -> io::Result<fs::File> {
    use std::ffi::c_void;
    use std::os::windows::{ffi::OsStrExt, io::FromRawHandle};
    use std::ptr::null_mut;

    #[repr(C)]
    struct Attributes {
        length: u32,
        descriptor: *mut c_void,
        inherit_handle: i32,
    }

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn ConvertStringSecurityDescriptorToSecurityDescriptorW(s: *const u16, rev: u32, sd: *mut *mut c_void, size: *mut u32) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateFileW(
            path: *const u16,
            access: u32,
            share: u32,
            sa: *const Attributes,
            disposition: u32,
            flags: u32,
            template: *mut c_void,
        ) -> *mut c_void;
        fn LocalFree(ptr: *mut c_void) -> *mut c_void;
    }

    let name: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    let sddl: Vec<_> = "D:P(A;;GA;;;OW)".encode_utf16().chain([0]).collect();
    let mut descriptor = null_mut();
    // SAFETY: both strings are NUL-terminated. The descriptor and attributes
    // outlive CreateFileW; only a successful handle is transferred to File.
    unsafe {
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.as_ptr(), 1, &mut descriptor, null_mut()) == 0 {
            return Err(io::Error::last_os_error());
        }
        let sa = Attributes { length: size_of::<Attributes>() as u32, descriptor, inherit_handle: 0 };
        // GENERIC_WRITE, no sharing, CREATE_NEW.
        let handle = CreateFileW(name.as_ptr(), 0x4000_0000, 0, &sa, 1, 0, null_mut());
        let result = if handle as isize == -1 { Err(io::Error::last_os_error()) } else { Ok(fs::File::from_raw_handle(handle)) };
        LocalFree(descriptor);
        result
    }
}
