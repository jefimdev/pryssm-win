//! O "Nao incomodar" do Windows durante o foco: liga e, no fim, volta ao que era.
//! O Windows nao publica essa chamada; e a que os trocadores conhecidos usam, no 10 e no 11. Se ela faltar, nada acontece.
use std::{path::{Path, PathBuf}, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Mutex}, thread::JoinHandle, time::{Duration, Instant}};
use windows::{core::{IUnknown, Interface, Result, GUID, HRESULT, HSTRING, PCWSTR, PWSTR}, Win32::{Foundation::E_FAIL, System::Com::*}};

const OFF: &str = "Microsoft.QuietHoursProfile.Unrestricted";
const ON: &str = "Microsoft.QuietHoursProfile.PriorityOnly";
static WANT: AtomicBool = AtomicBool::new(false);
static TURN: Mutex<()> = Mutex::new(());

/// Le o perfil em uso ou, com `to`, troca por ele.
fn profile(to: Option<&str>) -> Result<String> {
    unsafe {
        let u: IUnknown = CoCreateInstance(&GUID::from_u128(0xf53321fa_34f8_4b7f_b9a3_361877cb94cf), None, CLSCTX_LOCAL_SERVER)?;
        let mut p = std::ptr::null_mut();
        u.query(&GUID::from_u128(0x6bff4732_81ec_4ffb_ae67_b6c1bc29631f), &mut p).ok()?;
        if p.is_null() { return Err(E_FAIL.into()); }
        // Solta a interface ao sair.
        let _own = IUnknown::from_raw(p);
        let table = *(p as *const *const [usize; 5]);
        if let Some(to) = to {
            let set: unsafe extern "system" fn(*mut std::ffi::c_void, PCWSTR) -> HRESULT = std::mem::transmute((*table)[4]);
            let to = HSTRING::from(to);
            set(p, PCWSTR(to.as_ptr())).ok()?;
            return Ok(String::new());
        }
        let get: unsafe extern "system" fn(*mut std::ffi::c_void, *mut PWSTR) -> HRESULT = std::mem::transmute((*table)[3]);
        let mut s = PWSTR::null();
        get(p, &mut s).ok()?;
        if s.is_null() { return Err(E_FAIL.into()); }
        let v = s.to_string().unwrap_or_default();
        CoTaskMemFree(Some(s.0 as _));
        Ok(v)
    }
}
/// O que fazer com o perfil `now`: a troca, e se o arquivo com o de antes deve existir depois.
fn plan(want: bool, now: &str, kept: Option<&str>) -> (Option<String>, bool) {
    match (want, kept) {
        // Quem ja estava sem avisos continua como estava.
        (true, None) if now == OFF => (Some(ON.into()), true),
        (true, k) => (None, k.is_some()),
        // A pessoa mexeu nele durante o foco: vale o que ela escolheu.
        (false, Some(k)) => ((now == ON).then(|| k.into()), false),
        (false, None) => (None, false),
    }
}
fn apply(file: &Path) {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let (want, kept) = (WANT.load(Relaxed), std::fs::read_to_string(file).ok());
    if !want && kept.is_none() { return; }
    let Ok(now) = profile(None) else { return };
    let (to, keep) = plan(want, &now, kept.as_deref());
    // O arquivo vem antes: se o programa cair no meio, a proxima abertura desfaz.
    if keep && kept.is_none() && crate::apply::atomic_bytes(file, now.as_bytes()).is_err() { return; }
    let done = to.is_none_or(|t| profile(Some(&t)).is_ok());
    if !keep && done || keep && kept.is_none() && !done { let _ = std::fs::remove_file(file); }
}
/// Enquanto existir, pode segurar os avisos do Windows. Ao sumir, eles voltam.
pub struct Hush { file: PathBuf, on: bool, last: Option<JoinHandle<()>> }
impl Hush {
    /// Uma queda no meio do foco deixaria o Windows calado: a proxima abertura desfaz.
    pub fn new(data: &Path) -> Hush { let mut h = Hush { file: data.join("avisos-antes-do-foco.txt"), on: false, last: None }; if h.file.is_file() { h.go(); } h }
    pub fn set(&mut self, on: bool) { if on != self.on { self.on = on; self.go(); } }
    fn go(&mut self) {
        // Os testes nao mexem no Windows de quem os roda.
        if cfg!(test) { return; }
        WANT.store(self.on, Relaxed);
        let file = self.file.clone();
        self.last = std::thread::Builder::new().name("avisos".into()).spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } apply(&file); }).ok();
    }
}
impl Drop for Hush {
    fn drop(&mut self) {
        self.set(false);
        // Espera um pouco, sem segurar quem esta fechando se o Windows nao responder.
        let t = Instant::now();
        while self.last.as_ref().is_some_and(|j| !j.is_finished()) && t.elapsed() < Duration::from_secs(1) { std::thread::sleep(Duration::from_millis(10)); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn volta_ao_que_era() {
        let alarms = "Microsoft.QuietHoursProfile.AlarmsOnly";
        assert_eq!(plan(true, OFF, None), (Some(ON.into()), true));
        assert_eq!(plan(false, ON, Some(OFF)), (Some(OFF.into()), false));
        assert_eq!((plan(true, ON, None), plan(true, alarms, None), plan(false, alarms, None)), ((None, false), (None, false), (None, false)), "quem ja estava sem avisos continua");
        assert_eq!(plan(false, alarms, Some(OFF)), (None, false), "a pessoa mexeu no meio");
    }
}
