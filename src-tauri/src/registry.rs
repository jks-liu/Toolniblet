use std::{io, ptr};
use windows_sys::Win32::{
    Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND},
    System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_SZ,
        RegCloseKey, RegCreateKeyExW, RegGetValueW, RegSetValueExW,
    },
};

pub fn read_string(key: &str, name: &str) -> io::Result<Option<Vec<u16>>> {
    let key = wide(key);
    // Allow values as long as a full Windows command line.
    let mut value = vec![0u16; 32768];
    let mut length = (value.len() * size_of::<u16>()) as u32;
    let code = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            wide(name).as_ptr(),
            RRF_RT_REG_SZ,
            ptr::null_mut(),
            value.as_mut_ptr().cast(),
            &mut length,
        )
    };
    if missing(code) {
        return Ok(None);
    }
    win_result(code)?;
    value.truncate(length as usize / size_of::<u16>());
    Ok(Some(value))
}

pub fn write_values(key: &str, values: &[(&str, &[u16])]) -> io::Result<()> {
    let mut handle: HKEY = ptr::null_mut();
    win_result(unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            wide(key).as_ptr(),
            0,
            ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            ptr::null(),
            &mut handle,
            ptr::null_mut(),
        )
    })?;
    let result = values.iter().try_for_each(|(name, value)| {
        win_result(unsafe {
            RegSetValueExW(
                handle,
                wide(name).as_ptr(),
                0,
                REG_SZ,
                value.as_ptr().cast(),
                std::mem::size_of_val(*value) as u32,
            )
        })
    });
    unsafe { RegCloseKey(handle) };
    result
}

pub fn missing(code: u32) -> bool {
    code == ERROR_FILE_NOT_FOUND || code == ERROR_PATH_NOT_FOUND
}

pub fn win_result(code: u32) -> io::Result<()> {
    if code == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(code as i32))
    }
}

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}
