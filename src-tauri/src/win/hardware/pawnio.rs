//! A small client for the PawnIO driver (https://pawnio.eu), the signed replacement for
//! WinRing0 that LibreHardwareMonitor uses. Akmē ships its official installer and runs it when
//! the driver is missing (see `install_pawnio`). Akmē loads one of its signed modules (they only allow reading sensor registers) and
//! calls it. Opening the driver needs administrator.

use windows::core::w;
use windows::Win32::Foundation::{CloseHandle, ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject};
use windows::Win32::System::IO::DeviceIoControl;

const DEVICE_TYPE: u32 = 41394;
const METHOD_BUFFERED: u32 = 0;
const FILE_ANY_ACCESS: u32 = 0;
const GENERIC_READ: u32 = 0x8000_0000;
const GENERIC_WRITE: u32 = 0x4000_0000;
/// Function names are passed as 32 bytes of ASCII.
const NAME_LEN: usize = 32;

pub const fn ctl_code(device: u32, function: u32, method: u32, access: u32) -> u32 {
    (device << 16) | (access << 14) | (function << 2) | method
}

pub const IOCTL_LOAD_BINARY: u32 = ctl_code(DEVICE_TYPE, 0x821, METHOD_BUFFERED, FILE_ANY_ACCESS);
pub const IOCTL_EXECUTE: u32 = ctl_code(DEVICE_TYPE, 0x841, METHOD_BUFFERED, FILE_ANY_ACCESS);

/// Why the driver could not be opened.
#[derive(Debug, PartialEq)]
pub enum OpenError {
    /// PawnIO is not installed (or not started).
    Missing,
    /// Akmē does not run as administrator.
    Denied,
    Other(String),
}

/// The input of an execute call: the function name, then each argument as 8 bytes.
pub fn pack_call(name: &str, args: &[u64]) -> Vec<u8> {
    let mut buf = vec![0u8; NAME_LEN];
    let n = name.len().min(NAME_LEN - 1);
    buf[..n].copy_from_slice(&name.as_bytes()[..n]);
    for a in args {
        buf.extend_from_slice(&a.to_le_bytes());
    }
    buf
}

/// One open handle to the driver, with one module loaded in it.
pub struct PawnIo {
    handle: HANDLE,
}

// The handle is a plain kernel handle, used behind the page's mutex.
unsafe impl Send for PawnIo {}

impl PawnIo {
    /// Whether the driver's service is registered (readable without administrator).
    pub fn installed() -> bool {
        use winreg::enums::HKEY_LOCAL_MACHINE;
        winreg::RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(r"SYSTEM\CurrentControlSet\Services\PawnIO").is_ok()
    }

    pub fn open() -> Result<PawnIo, OpenError> {
        let opened = unsafe {
            CreateFileW(
                w!(r"\\?\GLOBALROOT\Device\PawnIO"),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            )
        };
        match opened {
            Ok(handle) => Ok(PawnIo { handle }),
            Err(e) if e.code() == ERROR_ACCESS_DENIED.to_hresult() => Err(OpenError::Denied),
            Err(e) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() || e.code() == ERROR_PATH_NOT_FOUND.to_hresult() => {
                Err(OpenError::Missing)
            }
            Err(e) => Err(OpenError::Other(e.message())),
        }
    }

    /// Loads a signed module. The driver checks its signature and refuses anything else.
    pub fn load(&self, module: &[u8]) -> Result<(), String> {
        unsafe {
            DeviceIoControl(self.handle, IOCTL_LOAD_BINARY, Some(module.as_ptr().cast()), module.len() as u32, None, 0, None, None)
                .map_err(|e| e.message())
        }
    }

    /// Calls a function of the loaded module and returns up to `outputs` values.
    pub fn execute(&self, name: &str, args: &[u64], outputs: usize) -> Result<Vec<u64>, String> {
        let input = pack_call(name, args);
        let mut out = vec![0u64; outputs];
        let mut got = 0u32;
        unsafe {
            DeviceIoControl(
                self.handle,
                IOCTL_EXECUTE,
                Some(input.as_ptr().cast()),
                input.len() as u32,
                Some(out.as_mut_ptr().cast()),
                (outputs * 8) as u32,
                Some(&mut got),
                None,
            )
            .map_err(|e| e.message())?;
        }
        out.truncate(got as usize / 8);
        Ok(out)
    }

    /// Reads a model specific register through `ioctl_read_msr`, on the processor the thread runs on.
    pub fn read_msr(&self, msr: u32) -> Option<u64> {
        self.execute("ioctl_read_msr", &[u64::from(msr)], 1).ok()?.first().copied()
    }

    /// Reads an AMD system management network register through `ioctl_read_smn`.
    pub fn read_smn(&self, offset: u32) -> Option<u32> {
        let _lock = PciLock::take();
        self.execute("ioctl_read_smn", &[u64::from(offset)], 1).ok()?.first().map(|&v| v as u32)
    }
}

impl Drop for PawnIo {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.handle);
        }
    }
}

/// The mutex other monitoring tools take around PCI and SMN access, so reads do not interleave.
struct PciLock(Option<HANDLE>);

impl PciLock {
    fn take() -> PciLock {
        unsafe {
            let Ok(m) = CreateMutexW(None, false, w!(r"Global\Access_PCI")) else { return PciLock(None) };
            // WAIT_OBJECT_0 (0) or WAIT_ABANDONED (0x80): ours. A timeout reads anyway, like LHM.
            let r = WaitForSingleObject(m, 50).0;
            if r == 0 || r == 0x80 {
                PciLock(Some(m))
            } else {
                let _ = CloseHandle(m);
                PciLock(None)
            }
        }
    }
}

impl Drop for PciLock {
    fn drop(&mut self) {
        if let Some(m) = self.0 {
            unsafe {
                let _ = ReleaseMutex(m);
                let _ = CloseHandle(m);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_codes_match_pawnio() {
        assert_eq!(IOCTL_LOAD_BINARY, 0xA1B2_2084);
        assert_eq!(IOCTL_EXECUTE, 0xA1B2_2104);
    }

    #[test]
    fn calls_are_a_padded_name_then_the_arguments() {
        let buf = pack_call("ioctl_read_msr", &[0xC001_0299]);
        assert_eq!(buf.len(), 40);
        assert_eq!(&buf[..14], b"ioctl_read_msr");
        assert!(buf[14..32].iter().all(|&b| b == 0));
        assert_eq!(u64::from_le_bytes(buf[32..40].try_into().unwrap()), 0xC001_0299);
        // A name that is too long keeps its last byte zero.
        assert_eq!(pack_call(&"x".repeat(40), &[])[31], 0);
    }
}
