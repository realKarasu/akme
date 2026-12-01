//! Which running processes are Windows services, read from the service manager.

use std::collections::HashMap;
use windows::Win32::System::Services::{
    CloseServiceHandle, EnumServicesStatusExW, OpenSCManagerW, ENUM_SERVICE_STATUS_PROCESSW, SC_ENUM_PROCESS_INFO,
    SC_MANAGER_ENUMERATE_SERVICE, SERVICE_ACTIVE, SERVICE_WIN32,
};

/// Process id to the display names of the services it runs.
pub fn by_pid() -> HashMap<u32, Vec<String>> {
    let mut out: HashMap<u32, Vec<String>> = HashMap::new();
    unsafe {
        let Ok(scm) = OpenSCManagerW(None, None, SC_MANAGER_ENUMERATE_SERVICE) else { return out };
        let (mut needed, mut count, mut resume) = (0u32, 0u32, 0u32);
        let _ = EnumServicesStatusExW(
            scm,
            SC_ENUM_PROCESS_INFO,
            SERVICE_WIN32,
            SERVICE_ACTIVE,
            None,
            &mut needed,
            &mut count,
            Some(&mut resume),
            None,
        );
        if needed > 0 {
            // Room for services that start between the two calls.
            let mut buf = vec![0u64; (needed as usize + 4096).div_ceil(8)];
            let bytes = std::slice::from_raw_parts_mut(buf.as_mut_ptr() as *mut u8, buf.len() * 8);
            resume = 0;
            if EnumServicesStatusExW(
                scm,
                SC_ENUM_PROCESS_INFO,
                SERVICE_WIN32,
                SERVICE_ACTIVE,
                Some(bytes),
                &mut needed,
                &mut count,
                Some(&mut resume),
                None,
            )
            .is_ok()
            {
                let items = std::slice::from_raw_parts(buf.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW, count as usize);
                for s in items {
                    let pid = s.ServiceStatusProcess.dwProcessId;
                    if pid == 0 {
                        continue;
                    }
                    let name = s.lpDisplayName.to_string().or_else(|_| s.lpServiceName.to_string()).unwrap_or_default();
                    out.entry(pid).or_default().push(name);
                }
            }
        }
        let _ = CloseServiceHandle(scm);
    }
    out
}
