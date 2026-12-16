use std::{env, ffi::OsStr, io, os::windows::ffi::OsStrExt, ptr};
use windows_sys::{Win32::{Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS}, System::Registry::*}, w};

const RUN: *const u16 = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const VALUE: *const u16 = w!("WinPlay");

fn command(path: &OsStr) -> Vec<u16> {
    "\"".encode_utf16().chain(path.encode_wide()).chain("\" --startup\0".encode_utf16()).collect()
}

fn read(key: *const u16) -> io::Result<Option<Vec<u16>>> {
    let mut buffer = vec![0u16; 1024];
    let mut bytes = (buffer.len() * 2) as u32;
    let status = unsafe { RegGetValueW(HKEY_CURRENT_USER, key, VALUE, RRF_RT_REG_SZ, ptr::null_mut(), buffer.as_mut_ptr().cast(), &mut bytes) };
    match status {
        ERROR_FILE_NOT_FOUND => Ok(None),
        ERROR_SUCCESS => {
            buffer.truncate(bytes as usize / 2);
            Ok(Some(buffer))
        }
        error => Err(io::Error::from_raw_os_error(error as i32)),
    }
}

fn write(key: *const u16, value: Option<&[u16]>) -> io::Result<()> {
    let status = unsafe {
        match value {
            Some(data) => RegSetKeyValueW(HKEY_CURRENT_USER, key, VALUE, REG_SZ, data.as_ptr().cast(), std::mem::size_of_val(data) as u32),
            None => RegDeleteKeyValueW(HKEY_CURRENT_USER, key, VALUE),
        }
    };
    if status == ERROR_SUCCESS || (value.is_none() && status == ERROR_FILE_NOT_FOUND) {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(status as i32))
    }
}

pub fn enabled() -> io::Result<bool> {
    let path = command(env::current_exe()?.as_os_str());
    Ok(read(RUN)?.is_some_and(|value| value == path))
}

pub fn set(enable: bool) -> io::Result<()> {
    let path = command(env::current_exe()?.as_os_str());
    if enable {
        if path.len() > 260 {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "Startup command is too long"));
        }
        write(RUN, Some(&path))
    } else if read(RUN)?.as_deref() == Some(path.as_slice()) {
        write(RUN, None)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoted_startup_command_round_trips_in_a_separate_key() {
        let key: Vec<u16> = format!("Software\\WinPlayStartupTest-{}\0", std::process::id()).encode_utf16().collect();
        let value = command(OsStr::new(r"C:\테스트 앱\WinPlay.exe"));
        assert_eq!(String::from_utf16(&value).unwrap(), "\"C:\\테스트 앱\\WinPlay.exe\" --startup\0");
        write(key.as_ptr(), Some(&value)).unwrap();
        let saved = read(key.as_ptr());
        write(key.as_ptr(), None).unwrap();
        assert!(read(key.as_ptr()).unwrap().is_none());
        unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, key.as_ptr()); }
        assert_eq!(saved.unwrap(), Some(value));
    }
}
