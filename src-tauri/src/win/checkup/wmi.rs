//! WMI through COM, as Windows' own tools read it. One connection per namespace, queried
//! in place: no PowerShell is started.

use std::collections::HashMap;
use windows::core::{BSTR, HSTRING, PCWSTR};
use windows::Win32::System::Com::{
    CoCreateInstance, CoSetProxyBlanket, CLSCTX_INPROC_SERVER, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE, SAFEARRAY,
};
use windows::Win32::System::Ole::{SafeArrayGetElement, SafeArrayGetLBound, SafeArrayGetUBound};
use windows::Win32::System::Variant::{
    VariantClear, VARENUM, VARIANT, VT_ARRAY, VT_BOOL, VT_BSTR, VT_I1, VT_I2, VT_I4, VT_I8, VT_R4, VT_R8, VT_UI1, VT_UI2, VT_UI4, VT_UI8,
};
use windows::Win32::System::Wmi::{
    IWbemClassObject, IWbemLocator, IWbemServices, WbemLocator, WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY,
};

const RPC_C_AUTHN_WINNT: u32 = 10;
const RPC_C_AUTHZ_NONE: u32 = 0;

#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Null,
    Str(String),
    Int(i64),
    Bool(bool),
    Float(f64),
    List(Vec<Val>),
}

pub type Row = HashMap<String, Val>;

/// Reading a row without caring how WMI typed each value.
pub trait Get {
    fn val(&self, key: &str) -> &Val;

    fn text(&self, key: &str) -> String {
        match self.val(key) {
            Val::Str(s) => s.trim().to_string(),
            Val::Int(n) => n.to_string(),
            _ => String::new(),
        }
    }

    /// WMI hands 64-bit numbers over as text.
    fn num(&self, key: &str) -> Option<u64> {
        match self.val(key) {
            Val::Int(n) if *n >= 0 => Some(*n as u64),
            Val::Str(s) => s.trim().parse().ok(),
            Val::Float(f) if *f >= 0.0 => Some(*f as u64),
            _ => None,
        }
    }

    fn texts(&self, key: &str) -> Vec<String> {
        match self.val(key) {
            Val::List(l) => l.iter().filter_map(|v| if let Val::Str(s) = v { Some(s.trim().to_string()) } else { None }).collect(),
            Val::Str(s) => vec![s.trim().to_string()],
            _ => Vec::new(),
        }
    }

    fn nums(&self, key: &str) -> Vec<i64> {
        match self.val(key) {
            Val::List(l) => l.iter().filter_map(|v| if let Val::Int(n) = v { Some(*n) } else { None }).collect(),
            _ => Vec::new(),
        }
    }
}

static NULL: Val = Val::Null;

impl Get for Row {
    fn val(&self, key: &str) -> &Val {
        self.get(key).unwrap_or(&NULL)
    }
}

pub struct Wmi {
    svc: IWbemServices,
}

impl Wmi {
    /// Needs COM on this thread.
    pub fn connect(namespace: &str) -> Option<Wmi> {
        unsafe {
            let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER).ok()?;
            let empty = BSTR::new();
            let svc = locator.ConnectServer(&BSTR::from(namespace), &empty, &empty, &empty, 0, &empty, None).ok()?;
            CoSetProxyBlanket(
                &svc,
                RPC_C_AUTHN_WINNT,
                RPC_C_AUTHZ_NONE,
                PCWSTR::null(),
                RPC_C_AUTHN_LEVEL_CALL,
                RPC_C_IMP_LEVEL_IMPERSONATE,
                None,
                EOAC_NONE,
            )
            .ok()?;
            Some(Wmi { svc })
        }
    }

    /// The rows of a query with the listed properties. None when Windows refused the query.
    pub fn query(&self, wql: &str, props: &[&str]) -> Option<Vec<Row>> {
        unsafe {
            let flags = WBEM_FLAG_FORWARD_ONLY.0 | WBEM_FLAG_RETURN_IMMEDIATELY.0;
            let rows = self
                .svc
                .ExecQuery(&BSTR::from("WQL"), &BSTR::from(wql), windows::Win32::System::Wmi::WBEM_GENERIC_FLAG_TYPE(flags), None)
                .ok()?;
            let mut out = Vec::new();
            loop {
                let mut objs = [None];
                let mut got = 0u32;
                // Ten seconds for each row at most: a stuck provider must not stop the checkup.
                let hr = rows.Next(10_000, &mut objs, &mut got);
                if hr.is_err() {
                    if out.is_empty() {
                        return None;
                    }
                    break;
                }
                if got == 0 {
                    break;
                }
                let Some(obj) = objs[0].take() else { break };
                out.push(props.iter().map(|p| (p.to_string(), get(&obj, p))).collect());
            }
            Some(out)
        }
    }
}

unsafe fn get(obj: &IWbemClassObject, name: &str) -> Val {
    let mut v = VARIANT::default();
    if obj.Get(&HSTRING::from(name), 0, &mut v, None, None).is_err() {
        return Val::Null;
    }
    let out = read(&v);
    let _ = VariantClear(&mut v);
    out
}

unsafe fn read(v: &VARIANT) -> Val {
    let inner = &v.Anonymous.Anonymous;
    let vt = inner.vt;
    let a = &inner.Anonymous;
    if vt.0 & VT_ARRAY.0 != 0 {
        return list(a.parray, VARENUM(vt.0 & !VT_ARRAY.0));
    }
    match vt {
        VT_BSTR => Val::Str(a.bstrVal.to_string()),
        VT_BOOL => Val::Bool(a.boolVal.as_bool()),
        VT_I1 | VT_UI1 => Val::Int(a.bVal as i64),
        VT_I2 => Val::Int(a.iVal as i64),
        VT_UI2 => Val::Int(a.uiVal as i64),
        VT_I4 => Val::Int(a.lVal as i64),
        VT_UI4 => Val::Int(a.ulVal as i64),
        VT_I8 => Val::Int(a.llVal),
        VT_UI8 => Val::Int(a.ullVal as i64),
        VT_R4 => Val::Float(a.fltVal as f64),
        VT_R8 => Val::Float(a.dblVal),
        _ => Val::Null,
    }
}

unsafe fn list(arr: *mut SAFEARRAY, kind: VARENUM) -> Val {
    if arr.is_null() {
        return Val::Null;
    }
    let (Ok(lo), Ok(hi)) = (SafeArrayGetLBound(arr, 1), SafeArrayGetUBound(arr, 1)) else { return Val::Null };
    let mut out = Vec::new();
    for i in lo..=hi.min(lo + 4096) {
        let item = match kind {
            VT_BSTR => {
                let mut b = BSTR::new();
                if SafeArrayGetElement(arr, &i, &mut b as *mut BSTR as *mut _).is_err() {
                    continue;
                }
                Val::Str(b.to_string())
            }
            VT_I4 | VT_UI4 => {
                let mut n = 0i32;
                if SafeArrayGetElement(arr, &i, &mut n as *mut i32 as *mut _).is_err() {
                    continue;
                }
                Val::Int(n as i64)
            }
            VT_I2 | VT_UI2 => {
                let mut n = 0u16;
                if SafeArrayGetElement(arr, &i, &mut n as *mut u16 as *mut _).is_err() {
                    continue;
                }
                Val::Int(n as i64)
            }
            VT_I1 | VT_UI1 => {
                let mut n = 0u8;
                if SafeArrayGetElement(arr, &i, &mut n as *mut u8 as *mut _).is_err() {
                    continue;
                }
                Val::Int(n as i64)
            }
            _ => continue,
        };
        out.push(item);
    }
    Val::List(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_reading() {
        let mut r = Row::new();
        r.insert("Size".into(), Val::Str("512110190592".into()));
        r.insert("Speed".into(), Val::Int(6000));
        r.insert("Ips".into(), Val::List(vec![Val::Str("10.0.0.2".into()), Val::Str("fe80::1".into())]));
        assert_eq!(r.num("Size"), Some(512_110_190_592));
        assert_eq!(r.num("Speed"), Some(6000));
        assert_eq!(r.num("Missing"), None);
        assert_eq!(r.texts("Ips").len(), 2);
        assert_eq!(r.text("Speed"), "6000");
        assert_eq!(r.text("Missing"), "");
    }
}
