//! O som de cada programa e as saidas (caixa, fone): ler, mudar e trocar a padrao.
use std::{cell::RefCell, collections::HashMap, hash::{DefaultHasher, Hash, Hasher}};
use windows::{core::{Interface, IUnknown, Result, GUID, HRESULT, HSTRING, PCWSTR, PWSTR}, Win32::{Foundation::S_OK, Media::Audio::*, System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL, STGM_READ}, UI::Shell::PropertiesSystem::PROPERTYKEY}};

/// Um programa com som: todas as sessoes dele andam juntas.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Voice { pub id: u64, pub name: String, pub path: String, pub volume: f32, pub mute: bool, /** tocando agora */ pub live: bool }
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Out { pub id: u64, pub name: String, pub on: bool }

fn hash(s: &str) -> u64 { let mut h = DefaultHasher::new(); s.hash(&mut h); h.finish() }
unsafe fn take(p: PWSTR) -> String { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); s }
fn all() -> Result<IMMDeviceEnumerator> { unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) } }

fn devices() -> Result<Vec<(String, Out)>> {
    unsafe {
        let e = all()?;
        let now = e.GetDefaultAudioEndpoint(eRender, eMultimedia).and_then(|d| Ok(take(d.GetId()?))).unwrap_or_default();
        let list = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        let name = PROPERTYKEY { fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 14 };
        let mut v = Vec::new();
        for i in 0..list.GetCount()? {
            let d = list.Item(i)?;
            let id = take(d.GetId()?);
            let label = d.OpenPropertyStore(STGM_READ)?.GetValue(&name)?.to_string();
            v.push((id.clone(), Out { id: hash(&id), name: label, on: id == now }));
        }
        Ok(v)
    }
}
pub fn outs() -> Vec<Out> { devices().unwrap_or_default().into_iter().map(|d| d.1).collect() }
/// Troca a saida padrao. O Windows nao publica essa chamada; e a que os trocadores de som conhecidos usam.
pub fn pick(id: u64) -> Result<()> {
    let Some((name, _)) = devices()?.into_iter().find(|d| d.1.id == id) else { return Ok(()) };
    let name = HSTRING::from(name);
    let now = |role| unsafe { all().and_then(|e| e.GetDefaultAudioEndpoint(eRender, role)).and_then(|d| Ok(take(d.GetId()?))).unwrap_or_default() };
    let calls = now(eCommunications) == now(eMultimedia);
    unsafe {
        let u: IUnknown = CoCreateInstance(&GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9), None, CLSCTX_ALL)?;
        let mut p = std::ptr::null_mut();
        u.query(&GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8), &mut p).ok()?;
        let table = *(p as *const *const [usize; 14]);
        let set: unsafe extern "system" fn(*mut std::ffi::c_void, PCWSTR, i32) -> HRESULT = std::mem::transmute((*table)[13]);
        // As chamadas so vao junto se ja usavam a mesma saida: quem escolheu outra para elas continua com ela.
        let r = [Some(0), Some(1), calls.then_some(2)].map(|role| role.map_or(S_OK, |n| set(p, PCWSTR(name.as_ptr()), n)));
        drop(IUnknown::from_raw(p));
        for x in r { x.ok()?; }
    }
    Ok(())
}

fn each(mut f: impl FnMut(Voice, &ISimpleAudioVolume)) -> Result<()> {
    unsafe {
        let m: IAudioSessionManager2 = all()?.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None)?;
        let list = m.GetSessionEnumerator()?;
        for i in 0..list.GetCount()? {
            let Ok(c) = list.GetSession(i).and_then(|s| s.cast::<IAudioSessionControl2>()) else { continue };
            let state = c.GetState().unwrap_or(AudioSessionStateExpired);
            if state == AudioSessionStateExpired { continue; }
            let system = c.IsSystemSoundsSession() == S_OK;
            let path = if system { String::new() } else { crate::mesa::path_of(c.GetProcessId().unwrap_or(0)) };
            if !system && path.is_empty() { continue; }
            let v: ISimpleAudioVolume = c.cast()?;
            let name = if system { crate::idioma::tr("Sons do sistema").into() } else { name_of(&path) };
            f(Voice { id: hash(&path.to_lowercase()), name, path, volume: v.GetMasterVolume()?, mute: v.GetMute()?.as_bool(), live: state == AudioSessionStateActive }, &v);
        }
    }
    Ok(())
}
pub fn voices() -> Vec<Voice> { let mut v = Vec::new(); let _ = each(|x, _| v.push(x)); tidy(v, 6) }
/// O tocador no misturador: `app` e o nome que o Windows da a ele (Spotify.exe, Chrome, SpotifyAB.SpotifyMusic_x!Spotify).
pub fn player(app: &str) -> Option<Voice> { let mut v = Vec::new(); let _ = each(|x, _| v.push(x)); of_app(&tidy(v, 64), app) }
fn of_app(all: &[Voice], app: &str) -> Option<Voice> {
    let app = app.to_lowercase();
    if app.is_empty() { return None; }
    let stem = |v: &Voice| v.path.rsplit('\\').next().unwrap_or("").to_lowercase().trim_end_matches(".exe").to_string();
    let tail = app.rsplit(['!', '\\']).next().unwrap_or("").trim_end_matches(".exe").to_string();
    // O Firefox se apresenta com um numero, que muda com a pasta em que esta instalado.
    let fox = app.len() == 16 && app.chars().all(|c| c.is_ascii_hexdigit());
    all.iter().find(|v| stem(v) == tail).or_else(|| all.iter().find(|v| { let s = stem(v); s.len() > 2 && (app.contains(&s) || fox && s == "firefox") })).cloned()
}
/// O som de um app da barra: pelo caminho, pelo nome do programa ou, nos da loja, pelo nome que o Windows da.
fn of_target(all: &[Voice], target: &str) -> Option<Voice> {
    let t = target.to_lowercase();
    let file = |s: &str| s.rsplit('\\').next().unwrap_or("").to_string();
    if let Some(v) = all.iter().find(|v| !t.is_empty() && v.path.to_lowercase() == t) { return Some(v.clone()); }
    if let Some(id) = t.strip_prefix("shell:appsfolder\\") { return of_app(all, id); }
    all.iter().find(|v| t.ends_with(".exe") && file(&v.path.to_lowercase()) == file(&t)).cloned()
}
/// O volume depois de girar a roda. Em zero, o app fica mudo; mudo, so o que aumenta traz o som de volta.
fn turned(v: f32, mute: bool, by: f32) -> Option<f32> { if mute && by <= 0.0 { None } else { Some(((if mute { 0.0 } else { v } + by).clamp(0.0, 1.0) * 100.0).round() / 100.0) } }
/// Muda o som de um app da barra. Devolve como ele ficou; nada, se ele nao tem som.
pub fn turn(target: &str, by: f32) -> Option<Voice> {
    let mut all = Vec::new();
    let _ = each(|x, _| all.push(x));
    let mut v = of_target(&tidy(all, 64), target)?;
    if let Some(to) = turned(v.volume, v.mute, by) { level(v.id, to).ok()?; (v.volume, v.mute) = (to, false); }
    Some(v)
}
/// Uma linha por programa, por nome. Se nao couber, saem primeiro os que estao calados.
fn tidy(all: Vec<Voice>, max: usize) -> Vec<Voice> {
    let mut v: Vec<Voice> = Vec::new();
    for x in all { match v.iter_mut().find(|y| y.id == x.id) { Some(y) => { if x.live && !y.live { (y.volume, y.mute) = (x.volume, x.mute); } y.live |= x.live; } None => v.push(x) } }
    v.sort_by_key(|x| (!x.live, x.name.to_lowercase()));
    v.truncate(max);
    v.sort_by_key(|x| x.name.to_lowercase());
    v
}
pub fn level(id: u64, to: f32) -> Result<()> { each(|x, v| if x.id == id { unsafe { let _ = v.SetMasterVolume(to.clamp(0.0, 1.0), std::ptr::null()); let _ = v.SetMute(false, std::ptr::null()); } }) }
pub fn mute(id: u64) -> Result<()> {
    // Todas as sessoes do programa ficam iguais.
    let on = !voices().iter().any(|v| v.id == id && v.mute);
    each(|x, v| if x.id == id { unsafe { let _ = v.SetMute(on, std::ptr::null()); } })
}

#[link(name = "version")]
extern "system" {
    fn GetFileVersionInfoSizeW(f: *const u16, h: *mut u32) -> u32;
    fn GetFileVersionInfoW(f: *const u16, h: u32, n: u32, d: *mut u8) -> i32;
    fn VerQueryValueW(d: *const u8, s: *const u16, out: *mut *const u16, n: *mut u32) -> i32;
}
/// O nome que o programa da a si mesmo; sem ele, o do arquivo.
fn name_of(path: &str) -> String {
    thread_local! { static SEEN: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new()); }
    SEEN.with_borrow_mut(|m| m.entry(path.into()).or_insert_with(|| described(path).unwrap_or_else(|| { let s = path.rsplit('\\').next().unwrap_or(path); s.strip_suffix(".exe").unwrap_or(s).into() })).clone())
}
fn described(path: &str) -> Option<String> {
    let f = HSTRING::from(path);
    unsafe {
        let n = GetFileVersionInfoSizeW(f.as_ptr(), std::ptr::null_mut());
        if n == 0 { return None; }
        let mut d = vec![0u8; n as usize];
        if GetFileVersionInfoW(f.as_ptr(), 0, n, d.as_mut_ptr()) == 0 { return None; }
        let ask = |s: &str| { let (mut p, mut n) = (std::ptr::null(), 0u32); (VerQueryValueW(d.as_ptr(), HSTRING::from(s).as_ptr(), &mut p, &mut n) != 0 && n > 0).then_some((p, n)) };
        let (t, _) = ask("\\VarFileInfo\\Translation")?;
        let (p, n) = ask(&format!("\\StringFileInfo\\{:04x}{:04x}\\FileDescription", *t, *t.add(1)))?;
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n as usize)).trim_end_matches('\0').trim().to_string();
        (!s.is_empty() && s.len() < 60).then_some(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_roda_acha_o_app_e_muda_so_ele() {
        let v = |path: &str| Voice { path: path.into(), ..Default::default() };
        let all = [v(r"C:\A\musica.exe"), v(r"C:\Loja\Spotify.exe"), v(r"C:\B\jogo.exe"), v("")];
        let of = |t: &str| of_target(&all, t).map(|v| v.path);
        assert_eq!(of(r"c:\a\MUSICA.exe").as_deref(), Some(r"C:\A\musica.exe"));
        assert_eq!(of(r"D:\Outra\jogo.exe").as_deref(), Some(r"C:\B\jogo.exe"), "o que foi movido de pasta");
        assert_eq!(of(r"shell:AppsFolder\SpotifyAB.SpotifyMusic_x!Spotify").as_deref(), Some(r"C:\Loja\Spotify.exe"));
        assert_eq!((of(r"C:\A\notas.exe"), of("")), (None, None), "sem som, nada muda");
        assert_eq!((turned(0.04, false, -0.05), turned(0.98, false, 0.05), turned(0.6, false, 0.05)), (Some(0.0), Some(1.0), Some(0.65)));
        assert_eq!((turned(0.6, true, -0.05), turned(0.6, true, 0.05)), (None, Some(0.05)), "o mudo volta baixo");
    }
    #[test]
    fn uma_linha_por_programa() {
        let v = |id, name: &str, volume, live| Voice { id, name: name.into(), volume, live, ..Default::default() };
        let t = tidy(vec![v(1, "zebra", 0.2, false), v(2, "Bola", 0.5, true), v(1, "zebra", 0.9, true), v(3, "Aba", 1.0, false)], 2);
        assert_eq!(t, vec![v(2, "Bola", 0.5, true), v(1, "zebra", 0.9, true)], "o calado sai, e vale o volume de quem toca");
    }
}
