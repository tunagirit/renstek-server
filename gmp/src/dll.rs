//! GMPSmartDLL.dll'i yükler ve işlevlerini çağırır (cdecl). İmzalar Worldline'ın örnek
//! entegrasyon kodundaki tanımlarla aynıdır.
use crate::*;
use std::ffi::c_void;

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryW(name: *const u16) -> *mut c_void;
    fn GetProcAddress(h: *mut c_void, name: *const u8) -> *mut c_void;
    fn GetLastError() -> u32;
}

type FIfList = unsafe extern "C" fn(*mut u32, u32) -> u32;
type FStart = unsafe extern "C" fn(u32, *mut u64, u8, *const u8, i32, *const u8, i32, *const u8, i32, i32) -> u32;
type FHeader = unsafe extern "C" fn(u32, u64, i32, i32) -> u32;
type FFlags = unsafe extern "C" fn(u32, u64, *mut u64, u64, u64, i32) -> u32;
type FJsonInOut2 = unsafe extern "C" fn(u32, u64, *const u8, *mut u8, i32, *mut u8, i32, i32) -> u32;
type FJsonOut = unsafe extern "C" fn(u32, u64, *mut u8, i32, i32) -> u32;
type FTrx = unsafe extern "C" fn(u32, u64, i32) -> u32;
type FEcho = unsafe extern "C" fn(u32, *mut u8, i32, i32) -> u32;
type FPair = unsafe extern "C" fn(u32, *const u8, *mut u8, i32) -> u32;
type FIs = unsafe extern "C" fn(u32) -> u32;
type FList = unsafe extern "C" fn(u32, *mut i32, *mut i32, *const u8, *mut u8, i32, i32) -> u32;

pub struct Dll {
    h_int: u32,
    if_list: FIfList, start: FStart, header: FHeader, flags: FFlags,
    item: FJsonInOut2, payment: FJsonInOut2, ticket: FJsonOut, void_all: FJsonOut,
    totals: FTrx, before_mf: FTrx, mf: FTrx, close: FTrx,
    echo: FEcho, pair: FPair, paired: FIs, depts: FList, taxes: FList,
}

const BIG: usize = 200_000;
const STD: usize = 50_000;

impl Dll {
    pub fn load() -> Result<Dll, String> {
        let name: Vec<u16> = "GMPSmartDLL.dll".encode_utf16().chain(std::iter::once(0)).collect();
        let m = unsafe { LoadLibraryW(name.as_ptr()) };
        if m.is_null() {
            let e = unsafe { GetLastError() };
            return Err(if e == 193 { "GMPSmartDLL.dll bu köprüyle aynı bit türünde değil (32/64 bit)".into() } else { format!("GMPSmartDLL.dll yüklenemedi (hata {e})") });
        }
        macro_rules! f { ($n:literal) => {{
            let p = unsafe { GetProcAddress(m, concat!($n, "\0").as_ptr()) };
            if p.is_null() { return Err(format!("GMPSmartDLL.dll içinde {} bulunamadı (sürüm uyumsuz)", $n)); }
            unsafe { std::mem::transmute(p) }
        }}; }
        Ok(Dll {
            h_int: 0,
            if_list: f!("FP3_GetInterfaceHandleList"), start: f!("FP3_Start"), header: f!("FP3_TicketHeader"), flags: f!("FP3_OptionFlags"),
            item: f!("Json_FP3_ItemSale"), payment: f!("Json_FP3_Payment"), ticket: f!("Json_FP3_GetTicket"), void_all: f!("Json_FP3_VoidAll"),
            totals: f!("FP3_PrintTotalsAndPayments"), before_mf: f!("FP3_PrintBeforeMF"), mf: f!("FP3_PrintMF"), close: f!("FP3_Close"),
            echo: f!("Json_FP3_Echo"), pair: f!("Json_FP3_StartPairingInit"), paired: f!("FP3_IsGmpPairingDone"),
            depts: f!("Json_FP3_GetDepartments"), taxes: f!("Json_FP3_GetTaxRates"),
        })
    }
}

impl Gmp for Dll {
    fn iface(&mut self) -> u32 {
        if self.h_int == 0 {
            let mut list = [0u32; 20];
            let n = unsafe { (self.if_list)(list.as_mut_ptr(), list.len() as u32) };
            if n > 0 { self.h_int = list[0]; }
        }
        self.h_int
    }
    fn echo(&mut self, h: u32) -> (u32, Value) {
        let mut out = vec![0u8; STD];
        let rc = unsafe { (self.echo)(h, out.as_mut_ptr(), out.len() as i32, T_DEFAULT) };
        (rc, if rc == OK { parse(&out) } else { Value::Null })
    }
    fn paired(&mut self, h: u32) -> bool { unsafe { (self.paired)(h) != 0 } }
    fn pair(&mut self, h: u32, req: &str) -> (u32, Value) {
        let inp = enc(req); let mut out = vec![0u8; STD];
        let rc = unsafe { (self.pair)(h, inp.as_ptr(), out.as_mut_ptr(), out.len() as i32) };
        (rc, parse(&out))
    }
    fn depts(&mut self, h: u32) -> (u32, Value, Value) {
        let (mut tot, mut got) = (0i32, 0i32);
        let inp = enc(&format!("[{}]", vec!["null"; 12].join(",")));
        let mut out = vec![0u8; STD];
        let rc = unsafe { (self.depts)(h, &mut tot, &mut got, inp.as_ptr(), out.as_mut_ptr(), out.len() as i32, 12) };
        if rc != OK { return (rc, Value::Null, Value::Null); }
        let d = parse(&out);
        let (mut tot2, mut got2) = (0i32, 0i32);
        let inp2 = enc(&format!("[{}]", vec![r#"{"taxRate":0}"#; 8].join(",")));
        let mut out2 = vec![0u8; STD];
        let rc2 = unsafe { (self.taxes)(h, &mut tot2, &mut got2, inp2.as_ptr(), out2.as_mut_ptr(), out2.len() as i32, 8) };
        let d = match d { Value::Array(a) => Value::Array(a.into_iter().take(got.max(0) as usize).collect()), x => x };
        let r = if rc2 == OK { match parse(&out2) { Value::Array(a) => Value::Array(a.into_iter().take(got2.max(0) as usize).collect()), x => x } } else { Value::Null };
        (OK, d, r)
    }
    fn start(&mut self, h: u32) -> (u32, u64) {
        let mut t: u64 = 0;
        let uid = [0u8; 24];
        let user = *b"testdata";
        let rc = unsafe { (self.start)(h, &mut t, 0, uid.as_ptr(), uid.len() as i32, std::ptr::null(), 0, user.as_ptr(), user.len() as i32, T_DEFAULT) };
        (rc, t)
    }
    fn header(&mut self, h: u32, t: u64) -> u32 { unsafe { (self.header)(h, t, 1, T_DEFAULT) } }
    fn flags(&mut self, h: u32, t: u64, set: u64) -> u32 { let mut a = 0u64; unsafe { (self.flags)(h, t, &mut a, set, 0, T_DEFAULT) } }
    fn item(&mut self, h: u32, t: u64, item: &str) -> (u32, Value) {
        let inp = enc(item); let mut o1 = vec![0u8; STD]; let mut o2 = vec![0u8; BIG];
        let rc = unsafe { (self.item)(h, t, inp.as_ptr(), o1.as_mut_ptr(), o1.len() as i32, o2.as_mut_ptr(), o2.len() as i32, T_DEFAULT) };
        (rc, if rc == OK { parse(&o2) } else { Value::Null })
    }
    fn payment(&mut self, h: u32, t: u64, req: &str) -> (u32, Value) {
        let inp = enc(req); let mut o1 = vec![0u8; STD]; let mut o2 = vec![0u8; BIG];
        let rc = unsafe { (self.payment)(h, t, inp.as_ptr(), o1.as_mut_ptr(), o1.len() as i32, o2.as_mut_ptr(), o2.len() as i32, T_CARD) };
        (rc, parse(&o2))
    }
    fn ticket(&mut self, h: u32, t: u64) -> (u32, Value) {
        let mut o = vec![0u8; BIG];
        let rc = unsafe { (self.ticket)(h, t, o.as_mut_ptr(), o.len() as i32, T_DEFAULT) };
        (rc, if rc == OK { parse(&o) } else { Value::Null })
    }
    fn void_all(&mut self, h: u32, t: u64) -> u32 { let mut o = vec![0u8; BIG]; unsafe { (self.void_all)(h, t, o.as_mut_ptr(), o.len() as i32, T_CARD) } }
    fn print_totals(&mut self, h: u32, t: u64) -> u32 { unsafe { (self.totals)(h, t, T_PRINT) } }
    fn print_before_mf(&mut self, h: u32, t: u64) -> u32 { unsafe { (self.before_mf)(h, t, T_PRINT) } }
    fn print_mf(&mut self, h: u32, t: u64) -> u32 { unsafe { (self.mf)(h, t, T_PRINT) } }
    fn close(&mut self, h: u32, t: u64) -> u32 { unsafe { (self.close)(h, t, T_DEFAULT) } }
}
