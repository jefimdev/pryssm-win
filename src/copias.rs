//! O historico do que foi copiado: textos e imagens. Vem desligado. O que for fixado vai para o disco, cifrado para este usuario; o resto, so se a pessoa quiser.
use crate::{apply::Paths, campo::Field, config::{Clips, Menu, Skin}, desenho::{self, area, Area, Hit, Hits, Pen, Side, Type, View}, idioma::{tr, with}, menu::plain};
use std::{path::{Path, PathBuf}, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Arc, Mutex}, thread::JoinHandle, time::{Duration, Instant}};
use windows::{core::{w, PCWSTR}, Win32::{Foundation::*, Graphics::Gdi::*, System::{DataExchange::*, LibraryLoader::GetModuleHandleW}, UI::{Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_NOREPEAT, MOD_WIN}, WindowsAndMessaging::*}}};

#[derive(Clone, PartialEq, Debug)]
pub enum What { Text(Arc<str>), /** a imagem como o Windows a entregou, e uma miniatura em BGRA */ Image { w: u32, h: u32, dib: Arc<Vec<u8>>, small: Arc<(u32, u32, Vec<u8>)> } }
impl What { fn bytes(&self) -> usize { match self { What::Text(t) => t.len(), What::Image { dib, small, .. } => dib.len() + small.2.len() } } }
#[derive(Clone, PartialEq, Debug)]
pub struct Clip { pub id: u64, pub pinned: bool, /** quando foi copiado, em segundos */ pub at: u64, pub what: What }
const TEXT_MAX: usize = 400_000;
const IMAGE_MAX: usize = 48 << 20;
const TOTAL_MAX: usize = 128 << 20;

fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
/// O mais novo primeiro.
#[derive(Default)]
struct Store { list: Arc<Vec<Clip>>, next: u64, ver: u64 }
impl Store {
    fn edit(&mut self, f: impl FnOnce(&mut Vec<Clip>)) { f(Arc::make_mut(&mut self.list)); self.ver += 1; }
    fn add(&mut self, what: What, max: usize) {
        self.next += 1;
        let id = self.next;
        self.edit(|v| {
            // Copiado de novo: volta para o alto, com o alfinete que tinha.
            let pinned = v.iter().position(|c| c.what == what).is_some_and(|i| v.remove(i).pinned);
            v.insert(0, Clip { id, pinned, at: now(), what });
        });
        self.trim(max);
    }
    /// Os fixados guardados no disco. Ja entram com o alfinete: sem ele, o limite os tiraria na hora.
    fn pins(&mut self, old: Vec<String>) {
        for t in old.into_iter().rev() { self.next += 1; let c = Clip { id: self.next, pinned: true, at: now(), what: What::Text(t.into()) }; self.edit(|v| v.insert(0, c)); }
    }
    /// Os nao fixados da ultima vez, na ordem em que estavam.
    fn recent(&mut self, old: Vec<(u64, What)>) { for (at, what) in old { self.next += 1; let c = Clip { id: self.next, pinned: false, at, what }; self.edit(|v| v.push(c)); } }
    /// Os nao fixados somem depois de `days` dias.
    fn age(&mut self, days: u32, now: u64) {
        let old = |c: &Clip| !c.pinned && days > 0 && now.saturating_sub(c.at) >= days as u64 * 86400;
        if self.list.iter().any(old) { self.edit(|v| v.retain(|c| !old(c))); }
    }
    /// Traz de volta o que foi apagado de `was`, cada um no seu lugar. O que foi copiado depois fica no alto.
    fn back(&mut self, was: &[Clip]) {
        self.edit(|v| {
            let mut new: Vec<Clip> = v.iter().filter(|c| !was.iter().any(|w| w.id == c.id)).cloned().collect();
            let old: Vec<Clip> = was.iter().filter(|w| !new.iter().any(|c| c.what == w.what)).map(|w| v.iter().find(|c| c.id == w.id).unwrap_or(w).clone()).collect();
            new.extend(old);
            *v = new;
        });
    }
    /// As imagens fixadas, cada uma no lugar que tinha entre os fixados. So logo depois de `pins`.
    fn pictures(&mut self, old: Vec<(usize, What)>) {
        for (at, what) in old { self.next += 1; let c = Clip { id: self.next, pinned: true, at: now(), what }; self.edit(|v| { let at = at.min(v.len()); v.insert(at, c) }); }
    }
    /// Os fixados nao contam no limite, e so saem a pedido.
    fn trim(&mut self, max: usize) {
        self.edit(|v| {
            let (mut n, mut bytes) = (0, 0);
            v.retain(|c| { if c.pinned { return true; } n += 1; bytes += c.what.bytes(); n <= max && (bytes <= TOTAL_MAX || n == 1) });
        });
    }
}
fn blob(data: &[u8], open: bool) -> Option<Vec<u8>> {
    #[repr(C)] struct Blob { n: u32, p: *mut u8 }
    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(i: *const Blob, d: *const u16, e: *const Blob, r: usize, s: usize, f: u32, o: *mut Blob) -> i32;
        fn CryptUnprotectData(i: *const Blob, d: usize, e: *const Blob, r: usize, s: usize, f: u32, o: *mut Blob) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" { fn LocalFree(p: *mut u8) -> usize; }
    let i = Blob { n: data.len() as u32, p: data.as_ptr() as _ };
    let mut o = Blob { n: 0, p: std::ptr::null_mut() };
    unsafe {
        // 1: nunca mostrar uma janela.
        let ok = if open { CryptUnprotectData(&i, 0, std::ptr::null(), 0, 0, 1, &mut o) } else { CryptProtectData(&i, std::ptr::null(), std::ptr::null(), 0, 0, 1, &mut o) };
        if ok == 0 || o.p.is_null() { return None; }
        let v = std::slice::from_raw_parts(o.p, o.n as usize).to_vec();
        LocalFree(o.p);
        Some(v)
    }
}

/// As imagens fixadas: um arquivo cifrado para cada uma, e a lista com o lugar delas entre os fixados.
type Shots = Vec<(usize, Arc<Vec<u8>>)>;
fn shots(list: &[Clip]) -> Shots { list.iter().filter(|c| c.pinned).enumerate().filter_map(|(i, c)| match &c.what { What::Image { dib, .. } => Some((i, dib.clone())), _ => None }).collect() }
fn put_shots(dir: &Path, list: &Shots) {
    use std::hash::{Hash, Hasher};
    if list.is_empty() { let _ = std::fs::remove_dir_all(dir); return; }
    let mut keep: Vec<(usize, String)> = Vec::new();
    for (i, d) in list {
        let mut h = std::hash::DefaultHasher::new();
        d.hash(&mut h);
        let name = format!("{:016x}.bin", h.finish());
        // Ja gravada: so o lugar dela pode ter mudado.
        if dir.join(&name).is_file() || blob(d, false).is_some_and(|b| crate::apply::atomic_bytes(&dir.join(&name), &b).is_ok()) { keep.push((*i, name)); }
    }
    let Ok(text) = serde_json::to_vec(&keep) else { return };
    if crate::apply::atomic_bytes(&dir.join("lista.json"), &text).is_err() { return; }
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let n = f.file_name().to_string_lossy().into_owned();
        if n != "lista.json" && !keep.iter().any(|k| k.1 == n) { let _ = std::fs::remove_file(f.path()); }
    }
}
fn get_shots(dir: &Path) -> Vec<(usize, What)> {
    let list: Vec<(usize, String)> = std::fs::read(dir.join("lista.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    list.into_iter().filter(|x| !x.1.contains(['/', '\\', ':'])).filter_map(|(i, n)| Some((i, image(blob(&std::fs::read(dir.join(n)).ok()?, true)?)?))).collect()
}

/// Os nao fixados no disco: as horas de todos e os textos em um arquivo, cada imagem no dela.
#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Recent { at: Vec<u64>, texts: Vec<(usize, String)> }
fn recent_at(data: &Path) -> (PathBuf, PathBuf) { (data.join("copias-recentes.bin"), data.join("copias-recentes")) }
fn put_recent(data: &Path, list: Option<&[Clip]>) {
    let (file, dir) = recent_at(data);
    let Some(list) = list else { let _ = std::fs::remove_file(file); let _ = std::fs::remove_dir_all(dir); return };
    let (mut r, mut pics) = (Recent::default(), Shots::new());
    for (i, c) in list.iter().filter(|c| !c.pinned).enumerate() {
        r.at.push(c.at);
        match &c.what { What::Text(t) => r.texts.push((i, t.to_string())), What::Image { dib, .. } => pics.push((i, dib.clone())) }
    }
    if let Some(b) = serde_json::to_vec(&r).ok().and_then(|v| blob(&v, false)) { let _ = crate::apply::atomic_bytes(&file, &b); }
    put_shots(&dir, &pics);
}
fn get_recent(data: &Path) -> Vec<(u64, What)> {
    let (file, dir) = recent_at(data);
    let r: Recent = std::fs::read(file).ok().and_then(|b| blob(&b, true)).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let mut all: Vec<(usize, What)> = r.texts.into_iter().map(|(i, t)| (i, What::Text(t.into()))).chain(get_shots(&dir)).collect();
    all.sort_by_key(|x| x.0);
    all.into_iter().filter_map(|(i, w)| Some((*r.at.get(i)?, w))).collect()
}
/// Com o historico desligado, nada dos nao fixados fica no disco.
pub fn forget(p: &Paths) { put_recent(&p.data, None); }
/// O que a linha do disco grava: as imagens fixadas, ou os nao fixados (nada: apaga).
enum Job { Pins(Shots), Recent(Option<Arc<Vec<Clip>>>) }
/// A gravacao dos nao fixados: a versao gravada, a ultima vista e desde quando, e a ultima conta dos dias.
struct Later { saved: u64, seen: u64, since: Instant, aged: Option<Instant> }

/// Enquanto existir, o historico esta ligado. Ao sair, o que nao foi fixado so fica se a pessoa quis guardar.
pub struct Keeper { later: Mutex<Later>, /** a lista de antes de apagar, para desfazer */ gone: Mutex<Option<Arc<Vec<Clip>>>>, store: Arc<Mutex<Store>>, file: PathBuf, asked: Arc<AtomicBool>, thread: u32, join: Option<JoinHandle<()>>, max: Arc<Mutex<Clips>>, /** as imagens fixadas, como estao no disco */ saved: Mutex<Shots>, /** cifrar uma imagem grande demora: outra linha grava, na ordem dos pedidos */ disk: Option<(std::sync::mpsc::Sender<Job>, JoinHandle<()>)> }
impl Keeper {
    pub fn new(p: &Paths, c: &Clips) -> Option<Keeper> {
        let file = p.data.join("copias.bin");
        let mut s = Store::default();
        let old: Vec<String> = std::fs::read(&file).ok().and_then(|b| blob(&b, true)).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        s.pins(old);
        let dir = p.data.join("copias-imagens");
        s.pictures(get_shots(&dir));
        let saved = Mutex::new(shots(&s.list));
        if c.keep { s.recent(get_recent(&p.data)); s.age(c.days, now()); s.trim(c.max as usize); } else { forget(p); }
        let later = Mutex::new(Later { saved: if c.keep { s.ver } else { 0 }, seen: s.ver, since: Instant::now(), aged: None });
        let data = p.data.clone();
        let (to, from) = std::sync::mpsc::channel::<Job>();
        let disk = std::thread::Builder::new().name("copias-disco".into()).spawn(move || while let Ok(first) = from.recv() {
            // So o ultimo pedido de cada tipo vale a gravacao.
            let (mut pins, mut recent) = (None, None);
            for j in std::iter::once(first).chain(from.try_iter()) { match j { Job::Pins(l) => pins = Some(l), Job::Recent(l) => recent = Some(l) } }
            if let Some(l) = pins { put_shots(&dir, &l); }
            if let Some(l) = recent { put_recent(&data, l.as_ref().map(|l| l.as_slice())); }
        }).ok().map(|j| (to, j));
        let (store, asked, max) = (Arc::new(Mutex::new(s)), Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(c.clone())));
        let (st, ask, cfg) = (store.clone(), asked.clone(), max.clone());
        let (tx, rx) = std::sync::mpsc::channel();
        let join = std::thread::Builder::new().name("copias".into()).spawn(move || unsafe { listen(tx, st, ask, cfg) }).ok()?;
        Some(Keeper { later, gone: Mutex::new(None), store, file, asked, thread: rx.recv().ok()?, join: Some(join), max, saved, disk })
    }
    pub fn set(&self, c: &Clips) {
        let mut m = self.max.lock().unwrap();
        if *m == *c { return; }
        let kept = std::mem::replace(&mut *m, c.clone()).keep;
        drop(m);
        if kept && !c.keep { self.send(Job::Recent(None)); }
        let mut l = self.later.lock().unwrap();
        l.aged = None;
        if !kept { l.saved = 0; }
        drop(l);
        self.store.lock().unwrap().trim(c.max as usize);
    }
    fn send(&self, j: Job) { if let Some(d) = &self.disk { let _ = d.0.send(j); } }
    /// De tempos em tempos: tira os vencidos e, quando a lista sossega, grava os nao fixados.
    pub fn tick(&self) {
        let c = self.max.lock().unwrap().clone();
        let mut l = self.later.lock().unwrap();
        if l.aged.is_none_or(|t| t.elapsed() > Duration::from_secs(60)) { l.aged = Some(Instant::now()); self.store.lock().unwrap().age(c.days, now()); }
        let (ver, list) = self.list();
        if l.seen != ver { (l.seen, l.since) = (ver, Instant::now()); return; }
        if c.keep && l.saved != ver && l.since.elapsed() > Duration::from_secs(2) { l.saved = ver; self.send(Job::Recent(Some(list))); }
    }
    /// Desligaram o historico: nada a gravar ao sair.
    pub fn off(&self) { self.max.lock().unwrap().keep = false; self.send(Job::Recent(None)); }
    /// Traz de volta o ultimo que foi apagado.
    pub fn undo(&self) {
        let Some(was) = self.gone.lock().unwrap().take() else { return };
        self.store.lock().unwrap().back(&was);
        self.change(|_| {});
    }
    /// Pediram para abrir pelo atalho.
    pub fn asked(&self) -> bool { self.asked.swap(false, Relaxed) }
    pub fn list(&self) -> (u64, Arc<Vec<Clip>>) { let s = self.store.lock().unwrap(); (s.ver, s.list.clone()) }
    pub fn pin(&self, id: u64) { self.change(|v| if let Some(c) = v.iter_mut().find(|c| c.id == id) { c.pinned = !c.pinned; }) }
    pub fn drop(&self, id: u64) { self.mark(); self.change(|v| v.retain(|c| c.id != id)) }
    pub fn clear(&self) { self.mark(); self.change(|v| v.retain(|c| c.pinned)) }
    fn mark(&self) { *self.gone.lock().unwrap() = Some(self.list().1); }
    fn change(&self, f: impl FnOnce(&mut Vec<Clip>)) {
        let mut s = self.store.lock().unwrap();
        s.edit(f);
        let max = self.max.lock().unwrap().max as usize;
        s.trim(max);
        let now = shots(&s.list);
        let mut was = self.saved.lock().unwrap();
        if now.len() != was.len() || now.iter().zip(&*was).any(|(a, b)| a.0 != b.0 || !Arc::ptr_eq(&a.1, &b.1)) {
            self.send(Job::Pins(now.clone()));
            *was = now;
        }
        drop(was);
        let pins: Vec<String> = s.list.iter().filter(|c| c.pinned).filter_map(|c| match &c.what { What::Text(t) => Some(t.to_string()), _ => None }).collect();
        if pins.is_empty() { let _ = std::fs::remove_file(&self.file); } else if let Some(b) = serde_json::to_vec(&pins).ok().and_then(|v| blob(&v, false)) { let _ = crate::apply::atomic_bytes(&self.file, &b); }
    }
}
impl Drop for Keeper {
    fn drop(&mut self) {
        unsafe { let _ = PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0)); }
        if let Some(j) = self.join.take() { let _ = j.join(); }
        let (ver, list) = self.list();
        if self.max.lock().unwrap().keep && self.later.lock().unwrap().saved != ver { self.send(Job::Recent(Some(list))); }
        // Espera a ultima gravacao chegar ao disco.
        if let Some((to, j)) = self.disk.take() { drop(to); let _ = j.join(); }
    }
}

unsafe fn listen(tx: std::sync::mpsc::Sender<u32>, store: Arc<Mutex<Store>>, asked: Arc<AtomicBool>, cfg: Arc<Mutex<Clips>>) {
    let h = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("Copias Glass Total"), WINDOW_STYLE(0), 0, 0, 0, 0, HWND_MESSAGE, None, GetModuleHandleW(None).unwrap_or_default(), None).unwrap_or_default();
    let mut key = false;
    // STATIC nao repassa WM_CLIPBOARDUPDATE para a fila: o numero da area de transferencia diz quando mudou.
    let mut seen = GetClipboardSequenceNumber();
    let timer = SetTimer(None, 0, 150, None);
    let _ = tx.send(windows::Win32::System::Threading::GetCurrentThreadId());
    let mut m = MSG::default();
    while GetMessageW(&mut m, None, 0, 0).0 > 0 {
        let c = cfg.lock().unwrap().clone();
        if key != c.key { key = c.key; if key { let _ = RegisterHotKey(None, 1, MOD_WIN | MOD_ALT | MOD_NOREPEAT, b'V' as u32); } else { let _ = UnregisterHotKey(None, 1); } }
        if m.message == WM_HOTKEY { asked.store(true, Relaxed); }
        let now = GetClipboardSequenceNumber();
        if now != seen {
            // Outro programa pode estar com ela aberta: fica para a proxima volta.
            if let Some(got) = read(h, c.images) { seen = now; if let Some(w) = got { store.lock().unwrap().add(w, c.max as usize); } }
        }
        DispatchMessageW(&m);
    }
    let _ = KillTimer(None, timer);
    if key { let _ = UnregisterHotKey(None, 1); }
    let _ = DestroyWindow(h);
}
#[link(name = "kernel32")]
extern "system" { fn GlobalAlloc(f: u32, n: usize) -> isize; fn GlobalLock(h: isize) -> *mut u16; fn GlobalUnlock(h: isize) -> i32; fn GlobalFree(h: isize) -> isize; fn GlobalSize(h: isize) -> usize; }
unsafe fn bytes(format: u32, max: usize) -> Option<Vec<u8>> {
    let m = GetClipboardData(format).ok()?.0 as isize;
    let n = GlobalSize(m);
    if n == 0 || n > max { return None; }
    let p = GlobalLock(m);
    if p.is_null() { return None; }
    let v = std::slice::from_raw_parts(p as *const u8, n).to_vec();
    GlobalUnlock(m);
    Some(v)
}
/// `None`: nao deu para abrir agora. `Some(None)`: nada que se guarde.
unsafe fn read(h: HWND, images: bool) -> Option<Option<What>> {
    OpenClipboard(h).ok()?;
    let go = || -> Option<What> {
        // Os gerenciadores de senha marcam o que nao deve ser guardado.
        let id = |n: PCWSTR| RegisterClipboardFormatW(n);
        for n in [w!("ExcludeClipboardContentFromMonitorProcessing"), w!("Clipboard Viewer Ignore")] { if IsClipboardFormatAvailable(id(n)).is_ok() { return None; } }
        let may = id(w!("CanIncludeInClipboardHistory"));
        if IsClipboardFormatAvailable(may).is_ok() && bytes(may, 64).is_none_or(|v| v.iter().take(4).all(|b| *b == 0)) { return None; }
        if IsClipboardFormatAvailable(13).is_ok() {
            let v = bytes(13, TEXT_MAX * 2 + 2)?;
            let v: Vec<u16> = v.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).take_while(|c| *c != 0).collect();
            let s = String::from_utf16_lossy(&v);
            return (!s.trim().is_empty()).then(|| What::Text(s.into()));
        }
        if !images || IsClipboardFormatAvailable(8).is_err() { return None; }
        image(bytes(8, IMAGE_MAX)?)
    };
    let r = go();
    let _ = CloseClipboard();
    Some(r)
}
/// Uma imagem no formato CF_DIB. O proprio Windows converte e encolhe.
pub fn image(dib: Vec<u8>) -> Option<What> {
    let at = |i: usize| Some(i32::from_le_bytes(dib.get(i..i + 4)?.try_into().ok()?));
    let (head, w, h) = (at(0)? as usize, at(4)?, at(8)?);
    let (bits, kind) = (u16::from_le_bytes(dib.get(14..16)?.try_into().ok()?) as usize, at(16)?);
    let used = at(32)?.max(0) as usize;
    if !(40..=124).contains(&head) || !(1..=20000).contains(&w) || !(1..=20000).contains(&h.abs()) || !matches!(bits, 1 | 4 | 8 | 16 | 24 | 32) || !matches!(kind, 0 | 3) { return None; }
    let table = if bits <= 8 { if used == 0 { 1 << bits } else { used.min(256) } } else { used.min(256) };
    let from = head + if kind == 3 && head == 40 { 12 } else { 0 } + table * 4;
    let need = (w as usize * bits).div_ceil(32) * 4 * h.unsigned_abs() as usize;
    if dib.len() < from + need { return None; }
    let k = (440.0 / w as f32).min(160.0 / h.abs() as f32).min(1.0);
    let (sw, sh) = (((w as f32 * k).round() as i32).max(1), ((h.abs() as f32 * k).round() as i32).max(1));
    unsafe {
        let dc = CreateCompatibleDC(None);
        let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: sw, biHeight: -sh, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut out = std::ptr::null_mut();
        let small = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut out, None, 0).ok().map(|b| {
            let old = SelectObject(dc, b);
            SetStretchBltMode(dc, HALFTONE);
            StretchDIBits(dc, 0, 0, sw, sh, 0, 0, w, h.abs(), Some(dib.as_ptr().add(from) as _), dib.as_ptr() as _, DIB_RGB_COLORS, SRCCOPY);
            let _ = GdiFlush();
            let mut v = std::slice::from_raw_parts(out as *const u8, (sw * sh * 4) as usize).to_vec();
            for q in v.chunks_exact_mut(4) { q[3] = 255; }
            SelectObject(dc, old);
            let _ = DeleteObject(b);
            v
        });
        let _ = DeleteDC(dc);
        Some(What::Image { w: w as u32, h: h.unsigned_abs(), small: Arc::new((sw as u32, sh as u32, small?)), dib: Arc::new(dib) })
    }
}
/// Poe de volta na area de transferencia.
pub fn copy(h: HWND, x: &What) -> bool {
    let dib = match x { What::Text(t) => return crate::campo::copy(h, t), What::Image { dib, .. } => dib };
    unsafe {
        for _ in 0..5 {
            if OpenClipboard(h).is_err() { std::thread::sleep(std::time::Duration::from_millis(4)); continue; }
            let m = GlobalAlloc(2, dib.len());
            let p = if m == 0 { std::ptr::null_mut() } else { GlobalLock(m) };
            let ok = !p.is_null() && {
                std::ptr::copy_nonoverlapping(dib.as_ptr(), p as *mut u8, dib.len());
                GlobalUnlock(m);
                EmptyClipboard().is_ok() && SetClipboardData(8, HANDLE(m as _)).is_ok()
            };
            if !ok && m != 0 { GlobalFree(m); }
            let _ = CloseClipboard();
            return ok;
        }
    }
    false
}

pub fn count(n: usize) -> String { if n == 1 { tr("1 item").into() } else { with("{} itens", &n.to_string()) } }
/// Os filtros do cartao.
#[derive(Clone, Copy, PartialEq, Debug, Default, Hash)]
pub enum Kind { #[default] All, Text, Link, Image }
pub const KINDS: [(Kind, &str); 4] = [(Kind::All, "Tudo"), (Kind::Text, "Textos"), (Kind::Link, "Links"), (Kind::Image, "Imagens")];
impl Kind {
    pub fn next(self, by: isize) -> Kind { KINDS[(KINDS.iter().position(|k| k.0 == self).unwrap_or(0) as isize + by).rem_euclid(KINDS.len() as isize) as usize].0 }
    fn holds(self, w: &What) -> bool { match (self, w) { (Kind::All, _) | (Kind::Image, What::Image { .. }) => true, (Kind::Link, What::Text(t)) => link(t), (Kind::Text, What::Text(t)) => !link(t), _ => false } }
}
/// O texto e so um endereco.
fn link(t: &str) -> bool {
    let t = t.trim();
    let low = t.get(..8).unwrap_or(t).to_ascii_lowercase();
    ["http://", "https://", "www."].iter().any(|s| low.starts_with(s) && t.len() > s.len()) && !t.contains(char::is_whitespace)
}
/// O que o cartao aberto guarda: a busca, a escolhida e a rolagem.
#[derive(Default)]
pub struct Look { /** o que aparece */ pub kind: Kind, /** os nao fixados ficam depois de reiniciar */ pub keep: bool, pub field: Field, pub sel: usize, pub scroll: f32, pub caret: bool }
pub const SIZE: (f32, f32) = (400.0, 560.0);
pub fn size(on: bool) -> (f32, f32) { if on { SIZE } else { (SIZE.0, 214.0) } }
fn list_area() -> Area { area(12.0, 114.0, SIZE.0 - 24.0, SIZE.1 - 114.0 - 94.0) }
/// Os fixados vem antes; a busca olha os textos, sem ligar para acentos.
pub fn rows(all: &[Clip], query: &str, kind: Kind) -> (Vec<(usize, Area)>, f32) {
    let q = plain(query.trim());
    let show = |c: &Clip| q.is_empty() || matches!(&c.what, What::Text(t) if plain(t.get(..20_000).unwrap_or(t)).contains(&q));
    let mut y = 0.0;
    let mut v = Vec::new();
    for pinned in [true, false] { for (i, c) in all.iter().enumerate().filter(|x| x.1.pinned == pinned && kind.holds(&x.1.what) && show(x.1)) {
        let h = match &c.what { What::Text(t) if t.trim().contains('\n') || t.chars().take(60).count() > 48 => 58.0, What::Text(_) => 40.0, What::Image { .. } => 96.0 };
        v.push((i, area(0.0, y, list_area().w, h)));
        y += h + 6.0;
    } }
    (v, (y - 6.0).max(0.0))
}
pub fn most(total: f32) -> f32 { (total - list_area().h).max(0.0) }
/// Rola o bastante para a escolhida aparecer.
pub fn reveal(l: &mut Look, all: &[Clip]) {
    let (v, total) = rows(all, &l.field.text, l.kind);
    if let Some((_, r)) = v.get(l.sel) { l.scroll = l.scroll.min(r.y).max(r.y + r.h - list_area().h).clamp(0.0, most(total)); }
}
/// O texto da busca usa as medidas da busca do menu.
fn as_menu(k: &Skin) -> Menu { Menu { skin: k.clone(), font_size: 12.0, ..Default::default() } }
pub fn letter(p: &Pen, k: &Skin, q: &str, x: f32) -> usize { desenho::menu_letter(p, &as_menu(k), q, x) }
pub fn follow(p: &Pen, k: &Skin, f: &mut Field) { follow_in(p, k, f, SIZE.0); }
/// O mesmo campo, em um cartao de outra largura.
pub fn follow_in(p: &Pen, k: &Skin, f: &mut Field, wide: f32) {
    let m = as_menu(k);
    let (x, total) = (desenho::menu_reach(p, &m, f.part(0..f.caret)), desenho::menu_reach(p, &m, &f.text));
    f.follow(x, total, desenho::menu_field((wide, 0.0)).w);
}
pub fn draw(p: &mut Pen, k: &Skin, v: &View, l: &Look) -> Hits {
    let ty = |size: f32, bold: bool, alpha: f32| Type { font: &k.font, size, bold, color: k.fg, alpha };
    let over = |r: Area| v.cursor.is_some_and(|c| r.has(c));
    let mut hits = Hits::new();
    let w = SIZE.0;
    let Some(all) = &v.info.clips else {
        p.text(tr("Área de transferência"), area(22.0, 16.0, w - 44.0, 28.0), &ty(16.0, true, 1.0), Side::Left);
        p.write(tr("Guarda os últimos textos e imagens que você copiar, só neste PC, até reiniciar. O que os gerenciadores de senha marcam como privado fica de fora."), area(22.0, 48.0, w - 44.0, 92.0), &ty(13.0, false, 0.8), Side::Left, true);
        let r = area(18.0, 154.0, w - 36.0, 42.0);
        p.fill(r, 12.0, k.accent, if over(r) { 1.0 } else { 0.85 });
        p.text(tr("Ligar o histórico"), r, &ty(14.0, true, 1.0), Side::Center);
        return vec![(r, Hit::ClipsOn)];
    };
    let hint = tr("Buscar no que copiei");
    hits.extend(desenho::search_box(p, k, w, 14.0, &l.field, l.caret, hint, v.cursor));
    let bar = area(12.0, 72.0, w - 24.0, 34.0);
    p.fill(bar, 11.0, k.fg, 0.08);
    for (n, (kind, name)) in KINDS.into_iter().enumerate() {
        let r = area(bar.x + 3.0 + n as f32 * (bar.w - 6.0) / 4.0, bar.y + 3.0, (bar.w - 6.0) / 4.0, bar.h - 6.0);
        let on = l.kind == kind;
        if on { p.fill(r, 9.0, k.accent, 0.85); } else if over(r) { p.fill(r, 9.0, k.fg, 0.12); }
        p.text(tr(name), r, &ty(13.0, on, if on { 1.0 } else { 0.8 }), Side::Center);
        hits.push((r, Hit::ClipKind(kind)));
    }
    let a = list_area();
    let (rows, total) = rows(all, &l.field.text, l.kind);
    if rows.is_empty() { p.write(if all.is_empty() { tr("Nada copiado ainda. Copie algo e volte aqui.") } else { tr("Nada encontrado") }, area(a.x + 20.0, a.y + 30.0, a.w - 40.0, 60.0), &ty(13.0, false, 0.7), Side::Center, true); }
    let scroll = l.scroll.clamp(0.0, most(total));
    p.clip(a, true);
    for (n, (i, r)) in rows.iter().enumerate() {
        let (c, r) = (&all[*i], area(a.x, a.y + r.y - scroll, r.w, r.h));
        if r.y + r.h <= a.y || r.y >= a.y + a.h { continue; }
        // So a parte que aparece recebe o mouse.
        let seen = |r: Area| { let y = r.y.max(a.y); area(r.x, y, r.w, ((r.y + r.h).min(a.y + a.h) - y).max(0.0)) };
        let here = over(seen(r));
        p.fill(r, 11.0, if n == l.sel { k.accent } else { k.fg }, if n == l.sel { 0.32 } else if here { 0.16 } else { 0.08 });
        let inner = area(r.x + 12.0, r.y + 6.0, r.w - 24.0 - 58.0, r.h - 12.0);
        match &c.what {
            What::Text(t) => {
                // Uma amostra curta: um texto enorme nao pode pesar no desenho.
                let s = t.trim().chars().take(260).map(|c| if c == '\t' { ' ' } else { c }).collect::<String>();
                let two: Vec<&str> = s.lines().map(str::trim).filter(|l| !l.is_empty()).take(2).collect();
                p.clip(area(inner.x, r.y + 4.0, inner.w, r.h - 8.0), true);
                if two.len() > 1 { for (n, line) in two.iter().enumerate() { p.text(line, area(inner.x, inner.y + n as f32 * 22.0, inner.w, 22.0), &ty(13.0, false, if n == 0 { 1.0 } else { 0.7 }), Side::Left); } }
                else { p.write(two.first().unwrap_or(&""), inner, &ty(13.0, false, 1.0), Side::Left, r.h > 50.0); }
                p.clip(a, false);
            }
            What::Image { w, h, small, .. } => {
                let k2 = (inner.h / small.1 as f32).min((inner.w - 90.0) / small.0 as f32);
                let pic = area(inner.x, inner.y, small.0 as f32 * k2, small.1 as f32 * k2);
                if let Some(b) = p.image(&format!("copia:{}", c.id), |p| p.bitmap(small.0, small.1, &small.2)) { p.picture(&b, pic, 6.0, 1.0); }
                p.text(&format!("{w} × {h}"), area(pic.x + pic.w + 12.0, r.y, 100.0, r.h), &ty(12.0, false, 0.7), Side::Left);
            }
        }
        let b = |n: f32| area(r.x + r.w - 8.0 - n * 28.0, r.y + r.h / 2.0 - 14.0, 28.0, 28.0);
        let (pin, gone) = (b(2.0), b(1.0));
        let near = here || n == l.sel;
        if over(seen(pin)) { p.fill(pin, 8.0, k.fg, 0.18); }
        if near || c.pinned { p.symbol(if c.pinned { "\u{E841}" } else { "\u{E718}" }, pin, 13.0, k.fg, if c.pinned { 1.0 } else { 0.6 }); }
        if !near && !c.pinned && matches!(&c.what, What::Text(t) if link(t)) { p.text("Link", area(r.x + r.w - 58.0, r.y, 46.0, r.h), &ty(11.5, false, 0.55), Side::Right); }
        if over(seen(gone)) { p.fill(gone, 8.0, k.fg, 0.18); }
        if near { p.symbol("\u{E8BB}", gone, 10.0, k.fg, 0.7); }
        for (r, h) in [(pin, Hit::ClipPin(c.id)), (gone, Hit::ClipDrop(c.id)), (r, Hit::Clip(c.id))] { let s = seen(r); if s.h > 0.0 { hits.push((s, h)); } }
    }
    p.clip(a, false);
    if total > a.h { let bar = (a.h * a.h / total).max(28.0); p.fill(area(w - 9.0, a.y + (a.h - bar) * scroll / most(total), 4.0, bar), 2.0, k.fg, 0.35); }
    let r = area(12.0, SIZE.1 - 86.0, w - 24.0, 34.0);
    if over(r) { p.fill(r, 10.0, k.fg, 0.08); }
    p.text(tr("Guardar ao reiniciar"), area(r.x + 10.0, r.y, r.w - 70.0, r.h), &ty(13.0, false, 0.95), Side::Left);
    desenho::switch(p, area(r.x + r.w - 48.0, r.y + 6.0, 40.0, 22.0), l.keep, k);
    hits.push((r, Hit::ClipKeep));
    let y = SIZE.1 - 44.0;
    p.text(&count(all.len()), area(22.0, y, 160.0, 32.0), &ty(12.0, false, 0.6), Side::Left);
    let r = area(w - 160.0, y, 146.0, 32.0);
    p.fill(r, 10.0, k.fg, if over(r) { 0.2 } else { 0.1 });
    p.text(tr("Limpar"), r, &ty(13.0, true, 0.95), Side::Center);
    hits.push((r, Hit::ClipsClear));
    hits
}
/// Exemplos, para a previa e os testes.
#[cfg(test)]
pub fn sample() -> Vec<Clip> {
    let px: Vec<u8> = (0..64 * 40).flat_map(|i| [200u8, (i % 64 * 4) as u8, (i / 64 * 6) as u8, 255]).collect();
    let mut dib = vec![0u8; 40];
    for (at, v) in [(0, 40u32), (4, 64), (8, 40), (12, 1 | 32 << 16)] { dib[at..at + 4].copy_from_slice(&v.to_le_bytes()); }
    dib.extend(&px);
    vec![Clip { id: 1, pinned: false, at: 0, what: What::Text("Reunião às 15h na sala 2".into()) }, Clip { id: 2, pinned: false, at: 0, what: What::Text("fn main() {\n    println!(\"oi\");\n}".into()) }, Clip { id: 3, pinned: false, at: 0, what: image(dib).unwrap() },
        Clip { id: 4, pinned: true, at: 0, what: What::Text("Rua das Flores, 100 - um endereço comprido o bastante para ocupar duas linhas do cartão".into()) }, Clip { id: 5, pinned: false, at: 0, what: What::Text("https://exemplo.com".into()) }]
}

#[cfg(test)]
mod tests {
    use super::*;
    fn t(s: &str) -> What { What::Text(s.into()) }
    #[test]
    fn repetidos_fixados_e_limite() {
        let mut s = Store::default();
        for x in ["a", "b", "c"] { s.add(t(x), 3); }
        s.edit(|v| v.iter_mut().find(|c| c.what == t("a")).unwrap().pinned = true);
        s.add(t("a"), 3);
        assert!(s.list[0].what == t("a") && s.list[0].pinned && s.list.len() == 3, "copiar de novo sobe, sem repetir");
        for x in ["d", "e", "f"] { s.add(t(x), 3); }
        assert_eq!(s.list.iter().map(|c| c.what.clone()).collect::<Vec<_>>(), [t("f"), t("e"), t("d"), t("a")], "o fixado nao conta");
    }
    /// Quem fixava um texto ficava sem barra ao abrir de novo.
    #[test]
    fn os_fixados_voltam_do_disco() {
        let mut s = Store::default();
        s.pins(vec!["um".into(), "dois".into()]);
        s.trim(0);
        assert_eq!(s.list.iter().map(|c| (c.what.clone(), c.pinned)).collect::<Vec<_>>(), [(t("um"), true), (t("dois"), true)]);
        s.add(t("novo"), 5);
        assert_eq!(s.list.len(), 3);
    }
    #[test]
    fn as_imagens_fixadas_voltam_do_disco() {
        let dir = std::env::temp_dir().join(format!("glass-total-imagens-{}", std::process::id()));
        let pic = sample()[2].what.clone();
        let clip = |id, pinned, what: &What| Clip { id, pinned, at: 0, what: what.clone() };
        let v = [clip(1, true, &t("um")), clip(2, false, &t("solto")), clip(3, true, &pic), clip(4, true, &t("dois"))];
        put_shots(&dir, &shots(&v));
        let mut s = Store::default();
        s.pins(vec!["um".into(), "dois".into()]);
        s.pictures(get_shots(&dir));
        assert_eq!(s.list.iter().map(|c| (c.what.clone(), c.pinned)).collect::<Vec<_>>(), [(t("um"), true), (pic, true), (t("dois"), true)]);
        // Nada legivel no disco, e nada sobra ao tirar o alfinete.
        let What::Image { dib, .. } = &v[2].what else { panic!() };
        for f in std::fs::read_dir(&dir).unwrap().flatten() { assert!(!std::fs::read(f.path()).unwrap().windows(40).any(|w| w == &dib[..40])); }
        put_shots(&dir, &shots(&v[..2]));
        assert!(!dir.exists() && get_shots(&dir).is_empty());
    }
    #[test]
    fn os_nao_fixados_ficam_so_se_a_pessoa_quiser() {
        let dir = std::env::temp_dir().join(format!("glass-total-recentes-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut v = sample();
        for (i, c) in v.iter_mut().enumerate() { c.at = 100 + i as u64; }
        put_recent(&dir, Some(&v));
        let was: Vec<(u64, What)> = v.iter().filter(|c| !c.pinned).map(|c| (c.at, c.what.clone())).collect();
        assert_eq!(get_recent(&dir), was);
        let raw = std::fs::read(recent_at(&dir).0).unwrap();
        assert!(!raw.windows(11).any(|w| w == b"exemplo.com"), "nada legivel no disco");
        put_recent(&dir, None);
        assert!(get_recent(&dir).is_empty() && std::fs::read_dir(&dir).unwrap().next().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn os_vencidos_somem_e_o_apagado_volta() {
        let mut s = Store::default();
        s.recent(vec![(1000, t("novo")), (10, t("velho"))]);
        s.pins(vec!["fixo".into()]);
        let list = |s: &Store| s.list.iter().filter_map(|c| match &c.what { What::Text(t) => Some(t.to_string()), _ => None }).collect::<Vec<_>>();
        s.age(0, 9_000_000);
        assert_eq!(list(&s).len(), 3, "zero: nunca");
        s.age(1, 86_500);
        assert_eq!(list(&s), ["fixo", "novo"]);
        for x in ["b", "a"] { s.add(t(x), 9); }
        let was = s.list.clone();
        s.edit(|v| v.retain(|c| c.pinned));
        s.add(t("depois"), 9);
        s.add(t("a"), 9);
        s.back(&was);
        assert_eq!(list(&s), ["a", "depois", "b", "fixo", "novo"], "sem repetir o que foi copiado de novo");
    }
    #[test]
    fn busca_e_ordem() {
        let v = sample();
        let only = |k| rows(&v, "", k).0.iter().map(|r| v[r.0].id).collect::<Vec<_>>();
        assert_eq!((only(Kind::Text), only(Kind::Link), only(Kind::Image)), (vec![4, 1, 2], vec![5], vec![3]));
        assert!(Kind::Image.next(1) == Kind::All && Kind::All.next(-1) == Kind::Image && !link("http://") && !link("veja https://a.com") && link(" www.a.com "));
        let ids = |q: &str| rows(&v, q, Kind::All).0.iter().map(|r| v[r.0].id).collect::<Vec<_>>();
        assert_eq!(ids(""), [4, 1, 2, 3, 5], "fixados antes");
        assert_eq!((ids("reuniao"), ids("ENDERECO"), ids("zzz")), (vec![1], vec![4], vec![]));
        let mut l = Look { sel: 4, ..Default::default() };
        let many: Vec<Clip> = (0..30).map(|i| Clip { id: i, pinned: false, at: 0, what: t(&format!("x{i}")) }).collect();
        l.sel = 29;
        reveal(&mut l, &many);
        assert_eq!(l.scroll, most(rows(&many, "", Kind::All).1));
        l.sel = 0;
        reveal(&mut l, &many);
        assert_eq!(l.scroll, 0.0);
    }
    #[test]
    fn imagens_estranhas_nao_entram() {
        assert!(image(vec![]).is_none() && image(vec![0; 40]).is_none() && image(vec![255; 200]).is_none());
        let What::Image { dib, w, h, small } = sample()[2].what.clone() else { panic!() };
        assert_eq!((w, h, small.0, small.1), (64, 40, 64, 40));
        assert!(image(dib[..dib.len() - 1].to_vec()).is_none(), "cortada");
    }
    #[test]
    fn guardado_so_se_le_com_a_chave() {
        let b = blob(b"segredo", false).unwrap();
        assert!(!b.windows(7).any(|w| w == b"segredo"));
        assert_eq!(blob(&b, true).unwrap(), b"segredo");
        assert!(blob(b"qualquer coisa", true).is_none());
    }
}
