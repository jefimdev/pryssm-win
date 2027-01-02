//! Os dados que a barra e os widgets mostram, lidos fora da linha do desenho para nada travar.
use crate::{config::{Play, Rgb}, idioma::{tr, with}};
use std::{sync::atomic::{AtomicBool, Ordering::Relaxed}, collections::VecDeque, sync::{mpsc::{channel, RecvTimeoutError, Sender}, Arc, Mutex}, time::{Duration, Instant}};
use windows::{core::{w, Result, HSTRING, PCWSTR}, Media::{Control::*, MediaPlaybackAutoRepeatMode as Again}, Storage::Streams::DataReader,
    Win32::{Foundation::FILETIME, Media::Audio::{eMultimedia, eRender, Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator, MMDeviceEnumerator},
    NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2}, Networking::WinHttp::*, System::{Com::*, Performance::*, Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
    SystemInformation::{GetLocalTime, GlobalMemoryStatusEx, MEMORYSTATUSEX}, Threading::GetSystemTimes}}};

#[derive(Clone, Default, Debug)]
pub struct Music { pub title: String, pub artist: String, pub album: String, pub playing: bool, pub progress: f32, /** segundos: onde estava, na hora `at`, e quanto dura */ pub pos: f32, pub len: f32, pub at: Option<Instant>, pub art: Option<Arc<Vec<u8>>>, /** as cores da capa, e a de destaque */ pub colors: Option<([Rgb; 4], Rgb)>, /** quem toca: o nome que o Windows da ao programa */ pub app: String, /** o volume dele no misturador */ pub voice: Option<crate::som::Voice>, /** vazio: ele nao deixa mudar */ pub shuffle: Option<bool>, /** 0 nao repete, 1 a lista, 2 a musica */ pub repeat: Option<u8>, pub seek: bool, /** em pausa desde */ pub still: Option<Instant> }
impl Music { /** o segundo em que a musica esta agora */ pub fn now(&self) -> f32 { let s = self.pos + if self.playing { self.at.map_or(0.0, |t| t.elapsed().as_secs_f32()) } else { 0.0 }; if self.len > 0.0 { s.min(self.len) } else { s } } }
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Weather { pub place: String, pub temp: f32, pub code: u32, pub humidity: f32, pub wind: f32, /** codigo, maxima, minima; o primeiro e hoje */ pub days: Vec<(u32, f32, f32)> }
/// O som de um app da barra, depois da roda: a conta das vezes, o app e como ficou.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Turned { pub n: u64, pub target: String, pub voice: crate::som::Voice }
#[derive(Clone, Default)]
pub struct Info {
    /// Muda a cada leitura: diz ao desenho que ha algo novo.
    pub ver: u64,
    /** a bandeja: quantos icones, e o tamanho deles */ pub tray: (usize, f32),
    /** o ultimo download que terminou */ pub file: Option<Arc<crate::baixados::File>>,
    /** o brilho de cada monitor, o principal primeiro */ pub lights: Vec<crate::brilho::Light>,
    /** vazio: desligada, ou ainda buscando */ pub lyrics: Option<Arc<crate::letra::Lyrics>>, pub lyrics_note: String, /** vazio: desligadas */ pub notices: Option<Arc<Vec<crate::avisos::Notice>>>, pub notices_note: &'static str,
    pub links: crate::conexoes::Links, /** o que foi copiado; vazio: desligado */ pub clips: Option<Arc<Vec<crate::copias::Clip>>>,
    /** o app em que a roda girou por ultimo */ pub turned: Option<Arc<Turned>>,
    /** so com o cartao de volume aberto */ pub voices: Vec<crate::som::Voice>, pub outs: Vec<crate::som::Out>,
    pub cpu: f32, pub ram: f32, pub ram_gb: (f32, f32), pub gpu: f32, pub down: f64, pub up: f64, pub volume: f32, pub mute: bool, pub battery: Option<(u8, bool)>,
    /// CPU, GPU e memoria nos ultimos 60 s, de 0 a 1.
    pub history: [VecDeque<f32>; 3],
    /** como a pessoa quer ver a musica */ pub play: Play,
    pub music: Option<Music>, pub weather: Option<Weather>, pub weather_note: String,
}
impl Info { /** o brilho do monitor `m`, ou o do principal */ pub fn light(&self, m: isize) -> Option<&crate::brilho::Light> { self.lights.iter().find(|l| l.mon == m).or(self.lights.first()) } }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Order { /** le de novo ja */ Look, /** os apps em `Source::wheel` */ Apps, /** volume de um programa */ Voice(u64, f32), VoiceMute(u64), /** a saida padrao */ Out(u64), Volume(f32), /** direto neste valor, com som */ Level(f32), Mute, Prev, Play, Next, /** o ponto da musica, de 0 a 1 */ Seek(f32), Shuffle, Repeat, /** o volume do tocador: um passo, ou direto */ Player(f32), PlayerLevel(f32), PlayerMute }

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Now { pub year: u32, pub month: u32, pub day: u32, pub week: u32, pub h: u32, pub m: u32, pub s: u32 }
pub fn now() -> Now {
    let t = unsafe { GetLocalTime() };
    Now { year: t.wYear as u32, month: t.wMonth as u32, day: t.wDay as u32, week: t.wDayOfWeek as u32, h: t.wHour as u32, m: t.wMinute as u32, s: t.wSecond as u32 }
}
pub const MONTHS: [&str; 12] = ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"];
pub const WEEK: [&str; 7] = ["domingo", "segunda", "terça", "quarta", "quinta", "sexta", "sábado"];
impl Now {
    pub fn clock(&self, seconds: bool, h12: bool) -> String {
        let h = if h12 { (self.h + 11) % 12 + 1 } else { self.h };
        let s = if seconds { format!(":{:02}", self.s) } else { String::new() };
        if h12 { format!("{h}:{:02}{s} {}", self.m, if self.h < 12 { "AM" } else { "PM" }) } else { format!("{h:02}:{:02}{s}", self.m) }
    }
    /// O calendario de `n` meses depois (ou antes). Em outro mes o dia e 0: nenhum e hoje.
    pub fn ahead(&self, n: i32) -> Now {
        if n == 0 { return *self; }
        let t = (self.year as i32 * 12 + self.month as i32 - 1 + n).max(12 * 1601);
        let (y, m) = (t / 12, t % 12 + 1);
        // Sakamoto: o dia da semana do dia 1.
        let z = if m < 3 { y - 1 } else { y };
        let week = (z + z / 4 - z / 100 + z / 400 + [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4][m as usize - 1] + 1) % 7;
        Now { year: y as u32, month: m as u32, day: 0, week: week as u32, ..*self }
    }
    /// (em que dia da semana o mes comeca, quantos dias tem)
    pub fn grid(&self) -> (u32, u32) {
        let y = self.year;
        let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
        ((self.week + 35 - (self.day.max(1) - 1)) % 7, match self.month { 2 => 28 + leap as u32, 4 | 6 | 9 | 11 => 30, _ => 31 })
    }
}
/// Segundos desde que o programa abriu.
pub fn ticks() -> f32 { static T: std::sync::OnceLock<Instant> = std::sync::OnceLock::new(); T.get_or_init(Instant::now).elapsed().as_secs_f32() }
/// Dias desde um dia fixo, para contar entre datas.
pub fn days(y: u32, m: u32, d: u32) -> i64 {
    let (y, m) = (y as i64 - (m <= 2) as i64, m as i64);
    let (era, doy) = (y.div_euclid(400), (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d as i64 - 1);
    let yoe = y - era * 400;
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy
}
/// Segundos de agora ate a data; negativo: ja passou.
pub fn until(w: [u32; 5], n: Now) -> i64 { (days(w[0], w[1], w[2]) - days(n.year, n.month, n.day)) * 86400 + (w[3] as i64 - n.h as i64) * 3600 + (w[4] as i64 - n.m as i64) * 60 - n.s as i64 }
/// Os dias de um mes.
pub fn month_days(y: u32, m: u32) -> u32 { Now { year: y, month: m, day: 1, week: 0, h: 0, m: 0, s: 0 }.grid().1 }
pub fn speed(b: f64) -> String { if b >= 1e6 { format!("{:.1} MB/s", b / 1e6) } else { format!("{:.0} KB/s", b / 1e3) } }

pub struct Source { pub info: Arc<Mutex<Info>>, city: Arc<Mutex<String>>, orders: Sender<Order>, /** quanto a roda girou em cada app, ainda sem aplicar */ wheel: Arc<Mutex<Vec<(String, f32)>>>, light: Sender<crate::brilho::Ask>, link: Sender<crate::conexoes::Ask>, /** o cartao de volume esta aberto */ deep: Arc<AtomicBool>, lyrics: Arc<AtomicBool>, notices: Arc<AtomicBool>, files: Arc<AtomicBool>, near: Arc<AtomicBool>, notice: Sender<crate::avisos::Do> }
impl Source {
    /// As linhas de execucao terminam sozinhas quando a `Source` some.
    pub fn new() -> Source {
        let (info, city) = (Arc::new(Mutex::new(Info::default())), Arc::new(Mutex::new(String::new())));
        let (orders, inbox) = channel();
        let deep = Arc::new(AtomicBool::new(false));
        let (i, more) = (info.clone(), deep.clone());
        let wheel = Arc::new(Mutex::new(Vec::<(String, f32)>::new()));
        let turns = wheel.clone();
        std::thread::spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            let mut r = Reader::new();
            let mut quick = 0u8;
            let act = |o: Order| {
                if o != Order::Apps { return obey(o); }
                for (target, by) in std::mem::take(&mut *turns.lock().unwrap()) {
                    let Some(voice) = crate::som::turn(&target, by) else { continue };
                    let mut g = i.lock().unwrap();
                    let n = g.turned.as_ref().map_or(0, |t| t.n) + 1;
                    (g.turned, g.ver) = (Some(Arc::new(Turned { n, target, voice })), g.ver + 1);
                }
            };
            loop {
                r.read(&i);
                if more.load(Relaxed) { let (v, o) = (crate::som::voices(), crate::som::outs()); let mut g = i.lock().unwrap(); if (&g.voices, &g.outs) != (&v, &o) { (g.voices, g.outs) = (v, o); g.ver += 1; } }
                match inbox.recv_timeout(Duration::from_millis(if quick > 0 { 250 } else { 1000 })) {
                    // O tocador leva um tempo para contar que trocou de musica: olha mais vezes logo depois.
                    Ok(o) => { quick = if matches!(o, Order::Prev | Order::Next | Order::Play | Order::Seek(_)) { 6 } else { 0 }; act(o); while let Ok(o) = inbox.try_recv() { act(o); } std::thread::sleep(Duration::from_millis(40)); }
                    Err(RecvTimeoutError::Timeout) => quick = quick.saturating_sub(1),
                    Err(_) => return,
                }
            }
        });
        // As teclas de volume mudam o som sem avisar: olha so ele, muitas vezes por segundo.
        let (i, near) = (Arc::downgrade(&info), Arc::new(AtomicBool::new(false)));
        let fast = near.clone();
        std::thread::spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            let (mut e, mut got) = (None, Instant::now());
            loop {
                std::thread::sleep(Duration::from_millis(if fast.load(Relaxed) { 60 } else { 500 }));
                let Some(info) = i.upgrade() else { return };
                if !fast.load(Relaxed) { e = None; continue; }
                // A saida pode ter trocado: pega a de agora de tempos em tempos.
                if e.is_none() || got.elapsed() > Duration::from_secs(2) { e = endpoint().ok(); got = Instant::now(); }
                let Some(v) = e.as_ref().and_then(|e: &IAudioEndpointVolume| unsafe { Some((e.GetMasterVolumeLevelScalar().ok()?, e.GetMute().ok()?.as_bool())) }) else { e = None; continue };
                let mut g = info.lock().unwrap();
                if g.ver > 0 && (g.volume, g.mute) != v { (g.volume, g.mute) = v; g.ver += 1; }
            }
        });
        let (i, c) = (Arc::downgrade(&info), city.clone());
        std::thread::spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            let (mut last, mut next) = (String::new(), Instant::now());
            loop {
                std::thread::sleep(Duration::from_millis(500));
                let Some(info) = i.upgrade() else { return };
                let city = c.lock().unwrap().clone();
                if city == last && Instant::now() < next { continue; }
                last = city.clone();
                let got = if city.is_empty() { None } else { Some(weather(&city)) };
                next = Instant::now() + Duration::from_secs(if matches!(got, Some(Err(_))) { 60 } else { 1200 });
                let mut g = info.lock().unwrap();
                g.ver += 1;
                match got {
                    None => { g.weather = None; g.weather_note = "Escolha a cidade no painel".into(); }
                    Some(Ok(w)) => { g.weather = Some(w); g.weather_note.clear(); }
                    Some(Err(e)) => { if g.weather.as_ref().is_some_and(|w| !w.place.eq_ignore_ascii_case(&city)) { g.weather = None; } g.weather_note = e; }
                }
            }
        });
        let (lyrics, notices) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
        let files = Arc::new(AtomicBool::new(false));
        crate::baixados::start(Arc::downgrade(&info), files.clone());
        crate::letra::start(Arc::downgrade(&info), lyrics.clone());
        Source { notice: crate::avisos::start(Arc::downgrade(&info), notices.clone()), lyrics, notices, files, near, deep, link: crate::conexoes::start(Arc::downgrade(&info)), wheel, light: crate::brilho::start(Arc::downgrade(&info)), info, city, orders }
    }
    pub fn city(&self, c: &str) { let mut g = self.city.lock().unwrap(); if *g != c.trim() { *g = c.trim().into(); } }
    /// Leva uma regua ate `v`.
    pub fn turn(&self, k: crate::desenho::Knob, v: f32) {
        use crate::desenho::Knob;
        match k { Knob::Volume => self.order(Order::Level(v)), Knob::Light(m) => self.light(crate::brilho::Ask::Level(m, v)), Knob::Voice(id) => self.order(Order::Voice(id, v)), Knob::Seek => self.order(Order::Seek(v)), Knob::Player => self.order(Order::PlayerLevel(v)), Knob::Size => {} }
    }
    pub fn deep(&self, on: bool) { if self.deep.swap(on, Relaxed) != on && on { self.order(Order::Look); } }
    /// O volume e olhado de perto, para o aviso na tela.
    pub fn near(&self, on: bool) { self.near.store(on, Relaxed); }
    /// Olha a pasta Downloads, para o aviso na capsula.
    pub fn files(&self, on: bool) { self.files.store(on, Relaxed); }
    pub fn play(&self, p: &Play) {
        let mut g = self.info.lock().unwrap();
        if g.play != *p { *FIRST.lock().unwrap() = p.first.trim().to_lowercase(); g.play = p.clone(); g.ver += 1; }
    }
    /// O que so roda quando a pessoa liga.
    pub fn extras(&self, lyrics: bool, notices: bool) { self.lyrics.store(lyrics, Relaxed); self.notices.store(notices, Relaxed); }
    pub fn notice(&self, a: crate::avisos::Do) { let _ = self.notice.send(a); }
    pub fn link(&self, a: crate::conexoes::Ask) { let _ = self.link.send(a); }
    pub fn light(&self, a: crate::brilho::Ask) { let _ = self.light.send(a); }
    /// A roda do mouse em um app: as voltas que chegam juntas viram uma so.
    pub fn turn_app(&self, target: &str, by: f32) {
        let mut w = self.wheel.lock().unwrap();
        match w.iter_mut().find(|x| x.0 == target) { Some(x) => x.1 += by, None => w.push((target.into(), by)) }
        drop(w);
        self.order(Order::Apps);
    }
    pub fn order(&self, o: Order) { let _ = self.orders.send(o); }
}

fn endpoint() -> Result<IAudioEndpointVolume> {
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        all.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None)
    }
}
/// O tocador preferido, em minusculas.
static FIRST: Mutex<String> = Mutex::new(String::new());
type Player = GlobalSystemMediaTransportControlsSession;
fn plays(s: &Player) -> bool { s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|s| s == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing) }
fn app_of(s: &Player) -> String { s.SourceAppUserModelId().map(|s| s.to_string()).unwrap_or_default() }
type Manager = GlobalSystemMediaTransportControlsSessionManager;
thread_local! { static MANAGER: std::cell::RefCell<Option<Manager>> = const { std::cell::RefCell::new(None) }; }
/// Quem manda quando mais de um programa toca. Um tocador some ou para por um instante entre uma musica e outra: sem esta folga, o fundo ficaria
/// trocando de um para o outro.
#[derive(Default)]
struct Chosen { app: String, next: Option<(String, Instant)> }
const STEADY: Duration = Duration::from_millis(1500);
impl Chosen {
    /// `all`: o nome de cada tocador, se e o preferido e se esta tocando; `now_app`: o que o Windows poria na frente. Devolve a posicao; vazio: o de antes sumiu agora, e pode voltar.
    fn pick(&mut self, all: &[(String, bool, bool)], now_app: Option<&str>, now: Instant) -> Option<usize> {
        let mine = all.iter().position(|a| a.0 == self.app);
        // O preferido tocando, depois quem ja estava e segue tocando, depois quem estiver tocando, depois o preferido em pausa.
        let want = all.iter().position(|a| a.1 && a.2).or(mine.filter(|i| all[*i].2))
            .or_else(|| all.iter().position(|a| a.2 && Some(a.0.as_str()) == now_app)).or_else(|| all.iter().position(|a| a.2))
            .or_else(|| all.iter().position(|a| a.1)).or(mine).or_else(|| all.iter().position(|a| Some(a.0.as_str()) == now_app)).or(if all.is_empty() { None } else { Some(0) })?;
        if Some(want) == mine { self.next = None; return mine; }
        let name = &all[want].0;
        if self.next.as_ref().is_none_or(|n| n.0 != *name) { self.next = Some((name.clone(), now)); }
        // Nada na tela ainda: nao ha por que esperar.
        if !self.app.is_empty() && self.next.as_ref().is_some_and(|n| now.saturating_duration_since(n.1) < STEADY) { return mine; }
        (self.app, self.next) = (name.clone(), None);
        Some(want)
    }
}
static CHOSEN: Mutex<Option<Chosen>> = Mutex::new(None);
/// Um gerenciador so por linha: com um novo a cada leitura, o Windows guarda todos como ouvintes e acorda todos a cada mudanca da musica (medido em `vaza`).
fn session() -> Result<Player> {
    MANAGER.with_borrow_mut(|m| {
        if m.is_none() { *m = Some(Manager::RequestAsync()?.get()?); }
        let m_ref = m.as_ref().unwrap();
        let first = FIRST.lock().unwrap().clone();
        if let Ok(v) = m_ref.GetSessions() {
            let all: Vec<Player> = v.into_iter().collect();
            let names: Vec<(String, bool, bool)> = all.iter().map(|s| { let n = app_of(s); let f = !first.is_empty() && n.to_lowercase().contains(&first); (n, f, plays(s)) }).collect();
            let front = m_ref.GetCurrentSession().ok().map(|s| app_of(&s));
            if !all.is_empty() { return CHOSEN.lock().unwrap().get_or_insert_default().pick(&names, front.as_deref(), Instant::now()).map(|n| all[n].clone()).ok_or_else(windows::core::Error::empty); }
        }
        // Sem musica o ponteiro vem vazio (S_OK); outro erro quer dizer que o servico reiniciou.
        m_ref.GetCurrentSession().inspect_err(|e| if e.code().is_err() { *m = None; })
    })
}
fn obey(o: Order) {
    let go = || -> Result<()> {
        unsafe {
            match o {
                Order::Volume(d) => { let e = endpoint()?; e.SetMasterVolumeLevelScalar((e.GetMasterVolumeLevelScalar()? + d).clamp(0.0, 1.0), std::ptr::null())?; }
                Order::Level(v) => { let e = endpoint()?; e.SetMasterVolumeLevelScalar(v.clamp(0.0, 1.0), std::ptr::null())?; e.SetMute(false, std::ptr::null())?; }
                Order::Look | Order::Apps => {}
                Order::Voice(id, v) => crate::som::level(id, v)?,
                Order::VoiceMute(id) => crate::som::mute(id)?,
                Order::Out(id) => crate::som::pick(id)?,
                Order::Mute => { let e = endpoint()?; e.SetMute(!e.GetMute()?.as_bool(), std::ptr::null())?; }
                Order::Prev => { session()?.TrySkipPreviousAsync()?.get()?; }
                Order::Play => { session()?.TryTogglePlayPauseAsync()?.get()?; }
                Order::Next => { session()?.TrySkipNextAsync()?.get()?; }
                Order::Seek(v) => { let s = session()?; let t = s.GetTimelineProperties()?; let (a, b) = (t.StartTime()?.Duration, t.EndTime()?.Duration); s.TryChangePlaybackPositionAsync(a + ((b - a) as f64 * v.clamp(0.0, 1.0) as f64) as i64)?.get()?; }
                Order::Shuffle => { let s = session()?; let on = s.GetPlaybackInfo()?.IsShuffleActive().and_then(|r| r.Value()).unwrap_or(false); s.TryChangeShuffleActiveAsync(!on)?.get()?; }
                Order::Repeat => { let s = session()?; let now = s.GetPlaybackInfo()?.AutoRepeatMode().and_then(|r| r.Value()).unwrap_or(Again::None); s.TryChangeAutoRepeatModeAsync(match now { Again::None => Again::List, Again::List => Again::Track, _ => Again::None })?.get()?; }
                Order::Player(d) => if let Some(v) = crate::som::player(&app_of(&session()?)) { crate::som::level(v.id, v.volume + d)?; }
                Order::PlayerLevel(x) => if let Some(v) = crate::som::player(&app_of(&session()?)) { crate::som::level(v.id, x)?; }
                Order::PlayerMute => if let Some(v) = crate::som::player(&app_of(&session()?)) { crate::som::mute(v.id)?; }
            }
        }
        Ok(())
    };
    let _ = go(); // sem som ou sem musica: nada a fazer
}

/// So a musica, para quem nao precisa do resto. A linha termina quando ninguem mais segura `out`.
pub fn song(out: &Arc<Mutex<Option<Music>>>) {
    let out = Arc::downgrade(out);
    std::thread::spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let mut r = Reader { cpu: (0, 0), net: None, gpu: None, art: Default::default(), colors: None, still: None, ticked: Instant::now() };
        loop {
            let m = r.music().ok().filter(|m| !m.title.is_empty());
            let Some(o) = out.upgrade() else { return };
            *o.lock().unwrap() = m;
            drop(o);
            for _ in 0..10 { if AGAIN.swap(false, Relaxed) { break; } std::thread::sleep(Duration::from_millis(100)); }
        }
    });
}
static AGAIN: AtomicBool = AtomicBool::new(false);
/// Um pedido de quem so usa `song`: ela le de novo logo depois.
pub fn send(o: Order) {
    std::thread::spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        obey(o);
        for ms in [150, 450, 700] { std::thread::sleep(Duration::from_millis(ms)); AGAIN.store(true, Relaxed); }
    });
}
/// O tocador preferido, para quem nao usa a `Source`.
pub fn first(s: &str) { *FIRST.lock().unwrap() = s.trim().to_lowercase(); }
struct Reader { cpu: (u64, u64), net: Option<(Instant, u64, u64)>, gpu: Option<(isize, isize)>, art: (String, Option<Arc<Vec<u8>>>), colors: Option<([Rgb; 4], Rgb)>, still: Option<Instant>, ticked: Instant }
impl Drop for Reader { fn drop(&mut self) { if let Some(g) = self.gpu { unsafe { PdhCloseQuery(g.0); } } } }
impl Reader {
    fn new() -> Reader {
        let gpu = unsafe {
            let (mut q, mut c) = (0isize, 0isize);
            (PdhOpenQueryW(PCWSTR::null(), 0, &mut q) == 0 && PdhAddEnglishCounterW(q, w!("\\GPU Engine(*engtype_3D)\\Utilization Percentage"), 0, &mut c) == 0).then_some((q, c))
        };
        Reader { cpu: (0, 0), net: None, gpu, art: Default::default(), colors: None, still: None, ticked: Instant::now() - Duration::from_secs(5) }
    }
    fn cpu(&mut self) -> f32 {
        let (mut i, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
        if unsafe { GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u)) }.is_err() { return 0.0; }
        let n = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
        let (idle, all) = (n(i), n(k) + n(u)); // o tempo ocioso ja esta em "kernel"
        let (di, da) = (idle.saturating_sub(self.cpu.0), all.saturating_sub(self.cpu.1));
        let first = self.cpu.1 == 0;
        self.cpu = (idle, all);
        if first || da == 0 { 0.0 } else { (1.0 - di as f32 / da as f32).clamp(0.0, 1.0) }
    }
    fn gpu(&self) -> f32 {
        let Some((q, c)) = self.gpu else { return 0.0 };
        unsafe {
            if PdhCollectQueryData(q) != 0 { return 0.0; }
            let (mut size, mut n) = (0u32, 0u32);
            PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut size, &mut n, None);
            if size == 0 { return 0.0; }
            let mut buf = vec![0u64; size as usize / 8 + 1];
            let p = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
            if PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut size, &mut n, Some(p)) != 0 { return 0.0; }
            let sum: f64 = std::slice::from_raw_parts(p, n as usize).iter().filter(|v| v.FmtValue.CStatus == 0).map(|v| v.FmtValue.Anonymous.doubleValue).sum();
            (sum as f32 / 100.0).clamp(0.0, 1.0)
        }
    }
    fn net(&mut self) -> Option<(f64, f64)> {
        let (mut down, mut up) = (0u64, 0u64);
        unsafe {
            let mut t: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
            if GetIfTable2(&mut t).0 != 0 { return None; }
            // So as placas de verdade: as virtuais contariam o mesmo trafego duas vezes.
            for r in std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize) {
                if r.InterfaceAndOperStatusFlags._bitfield & 1 != 0 { down += r.InOctets; up += r.OutOctets; }
            }
            FreeMibTable(t as _);
        }
        let old = self.net.replace((Instant::now(), down, up))?;
        let dt = old.0.elapsed().as_secs_f64().max(0.05);
        Some((down.saturating_sub(old.1) as f64 / dt, up.saturating_sub(old.2) as f64 / dt))
    }
    fn music(&mut self) -> Result<Music> {
        let s = session()?;
        let p = s.TryGetMediaPropertiesAsync()?.get()?;
        let playing = plays(&s);
        self.still = if playing { None } else { self.still.or(Some(Instant::now())) };
        let mut m = Music { title: p.Title()?.to_string(), artist: p.Artist()?.to_string(), album: p.AlbumTitle().map(|s| s.to_string()).unwrap_or_default(), playing, app: app_of(&s), still: self.still, ..Default::default() };
        m.voice = crate::som::player(&m.app);
        if let Ok(i) = s.GetPlaybackInfo() {
            let c = i.Controls();
            let can = |f: &dyn Fn(&GlobalSystemMediaTransportControlsSessionPlaybackControls) -> Result<bool>| c.as_ref().is_ok_and(|c| f(c).unwrap_or(false));
            if can(&|c| c.IsShuffleEnabled()) { m.shuffle = Some(i.IsShuffleActive().and_then(|r| r.Value()).unwrap_or(false)); }
            if can(&|c| c.IsRepeatEnabled()) { m.repeat = Some(match i.AutoRepeatMode().and_then(|r| r.Value()) { Ok(Again::List) => 1, Ok(Again::Track) => 2, _ => 0 }); }
            m.seek = can(&|c| c.IsPlaybackPositionEnabled());
        }
        if let Ok(t) = s.GetTimelineProperties() {
            let (a, b) = (t.Position()?.Duration as f32, t.EndTime()?.Duration as f32);
            // O tocador so conta de vez em quando onde esta: soma o que passou desde entao.
            let utc = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64()) + 11_644_473_600.0;
            let late = t.LastUpdatedTime().map_or(0.0, |x| utc - x.UniversalTime as f64 / 1e7);
            (m.pos, m.len, m.at) = (a / 1e7 + if playing && (0.0..36000.0).contains(&late) { late as f32 } else { 0.0 }, b / 1e7, Some(Instant::now()));
            if m.len > 0.0 { m.progress = (m.now() / m.len).clamp(0.0, 1.0); }
        }
        let key = format!("{}\n{}", m.title, m.artist);
        if self.art.0 != key || self.art.1.is_none() {
            let read = || -> Result<Vec<u8>> {
                let st = p.Thumbnail()?.OpenReadAsync()?.get()?;
                let n = st.Size()?.min(4 << 20) as u32;
                let r = DataReader::CreateDataReader(&st)?;
                r.LoadAsync(n)?.get()?;
                let mut v = vec![0; n as usize];
                r.ReadBytes(&mut v)?;
                Ok(v)
            };
            self.art = (key, read().ok().filter(|v| !v.is_empty()).map(Arc::new));
            self.colors = self.art.1.as_ref().and_then(|v| crate::tema::of_bytes(v)).map(|p| (p.style.colors, p.accent));
        }
        (m.art, m.colors) = (self.art.1.clone(), self.colors);
        Ok(m)
    }
    fn read(&mut self, out: &Mutex<Info>) {
        let tick = self.ticked.elapsed() > Duration::from_millis(900);
        let music = self.music().ok().filter(|m| !m.title.is_empty());
        // Por ultimo: a leitura da musica demora, e o volume pode mudar no meio.
        let vol = endpoint().and_then(|e| unsafe { Ok((e.GetMasterVolumeLevelScalar()?, e.GetMute()?.as_bool())) }).unwrap_or((0.0, true));
        let mut mem = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        let mut pw = SYSTEM_POWER_STATUS::default();
        unsafe { let _ = GlobalMemoryStatusEx(&mut mem); let _ = GetSystemPowerStatus(&mut pw); }
        let load = tick.then(|| { self.ticked = Instant::now(); (self.cpu(), self.gpu(), self.net()) });
        let mut g = out.lock().unwrap();
        g.ver += 1;
        (g.volume, g.mute, g.music) = (vol.0, vol.1, music);
        g.battery = (pw.BatteryFlag & 128 == 0 && pw.BatteryLifePercent <= 100).then_some((pw.BatteryLifePercent, pw.ACLineStatus == 1));
        let gb = |b: u64| b as f32 / (1u64 << 30) as f32;
        g.ram = mem.dwMemoryLoad as f32 / 100.0;
        g.ram_gb = (gb(mem.ullTotalPhys - mem.ullAvailPhys), gb(mem.ullTotalPhys));
        if let Some((cpu, gpu, net)) = load {
            (g.cpu, g.gpu) = (cpu, gpu);
            if let Some(n) = net { (g.down, g.up) = n; }
            let ram = g.ram;
            for (h, v) in g.history.iter_mut().zip([cpu, gpu, ram]) { h.push_back(v); if h.len() > 60 { h.pop_front(); } }
        }
    }
}

/// Um pedido por HTTPS: o codigo da resposta e o corpo. Com `send`, um POST com esse JSON. Mais que `max` bytes e recusado.
pub fn http(host: &str, path: &str, send: Option<&[u8]>, max: usize) -> std::result::Result<(u32, Vec<u8>), String> {
    struct H(*mut std::ffi::c_void);
    impl Drop for H { fn drop(&mut self) { unsafe { let _ = WinHttpCloseHandle(self.0); } } }
    let ok = |h: *mut std::ffi::c_void| if h.is_null() { Err(windows::core::Error::from_win32()) } else { Ok(H(h)) };
    let go = || -> Result<Option<(u32, Vec<u8>)>> {
        unsafe {
            let s = ok(WinHttpOpen(w!("glass-total"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?;
            WinHttpSetTimeouts(s.0, 15000, 15000, 15000, 15000)?;
            let c = ok(WinHttpConnect(s.0, &HSTRING::from(host), INTERNET_DEFAULT_HTTPS_PORT as u16, 0))?;
            let r = ok(WinHttpOpenRequest(c.0, if send.is_some() { w!("POST") } else { w!("GET") }, &HSTRING::from(path), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_FLAG_SECURE))?;
            let kind: Vec<u16> = "Content-Type: application/json; charset=utf-8".encode_utf16().collect();
            match send {
                Some(b) => WinHttpSendRequest(r.0, Some(&kind), Some(b.as_ptr() as _), b.len() as u32, b.len() as u32, 0)?,
                None => WinHttpSendRequest(r.0, None, None, 0, 0, 0)?,
            }
            WinHttpReceiveResponse(r.0, std::ptr::null_mut())?;
            let (mut code, mut n) = (0u32, 4u32);
            WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut code as *mut _ as _), &mut n, std::ptr::null_mut())?;
            let (mut out, mut b) = (Vec::new(), vec![0u8; 64 << 10]);
            loop {
                let mut n = 0;
                WinHttpReadData(r.0, b.as_mut_ptr() as _, b.len() as u32, &mut n)?;
                if n == 0 { return Ok(Some((code, out))); }
                if out.len() + n as usize > max { return Ok(None); }
                out.extend(&b[..n as usize]);
            }
        }
    };
    match go() {
        Ok(Some(v)) => Ok(v),
        Ok(None) => Err(tr("A resposta do serviço é grande demais").into()),
        Err(e) => Err(with("Sem resposta do serviço ({})", &format!("{:08X}", e.code().0))),
    }
}
pub fn get(host: &str, path: &str) -> std::result::Result<serde_json::Value, String> {
    match http(host, path, None, 1 << 20)? {
        (200, v) => serde_json::from_slice(&v).map_err(|e| e.to_string()),
        (code, _) => Err(with("O serviço respondeu {}", &code.to_string())),
    }
}
/// Open-Meteo, sem conta nem chave. So o nome da cidade escolhida sai do PC.
fn weather(city: &str) -> std::result::Result<Weather, String> {
    let q: String = city.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    let v = get("geocoding-api.open-meteo.com", &format!("/v1/search?name={q}&count=1&language={}", if crate::idioma::en() { "en" } else { "pt" }))?;
    let r = &v["results"][0];
    let (Some(lat), Some(lon)) = (r["latitude"].as_f64(), r["longitude"].as_f64()) else { return Err(with("Não encontrei \"{}\"", city)) };
    let v = get("api.open-meteo.com", &format!("/v1/forecast?latitude={lat}&longitude={lon}&current=temperature_2m,weather_code,relative_humidity_2m,wind_speed_10m&daily=weather_code,temperature_2m_max,temperature_2m_min&forecast_days=4&timezone=auto"))?;
    forecast(r["name"].as_str().unwrap_or(city), &v).ok_or(tr("Resposta de clima inesperada").into())
}
fn forecast(place: &str, v: &serde_json::Value) -> Option<Weather> {
    let (c, d) = (&v["current"], &v["daily"]);
    let f = |x: &serde_json::Value| x.as_f64().map(|v| v as f32);
    Some(Weather { place: place.into(), temp: f(&c["temperature_2m"])?, code: c["weather_code"].as_u64()? as u32, humidity: f(&c["relative_humidity_2m"])?, wind: f(&c["wind_speed_10m"])?,
        days: (0..4).filter_map(|i| Some((d["weather_code"][i].as_u64()? as u32, f(&d["temperature_2m_max"][i])?, f(&d["temperature_2m_min"][i])?))).collect() })
}
pub fn sky(code: u32) -> (&'static str, &'static str) {
    match code { 0 => ("☀️", "Céu limpo"), 1 => ("🌤️", "Quase limpo"), 2 => ("⛅", "Parcialmente nublado"), 3 => ("☁️", "Nublado"), 45 | 48 => ("🌫️", "Neblina"),
        51..=57 => ("🌦️", "Garoa"), 61..=67 => ("🌧️", "Chuva"), 71..=77 | 85 | 86 => ("❄️", "Neve"), 80..=82 => ("🌧️", "Pancadas de chuva"), 95..=99 => ("⛈️", "Tempestade"), _ => ("☁️", "") }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dois_tocando_nao_ficam_trocando() {
        let (t, mut c) = (Instant::now(), Chosen::default());
        let at = |ms| t + Duration::from_millis(ms);
        let of = |spotify: bool, web: bool| [("Chrome".to_string(), false, web), ("Spotify.exe".to_string(), true, spotify)];
        assert_eq!(c.pick(&of(false, true), Some("Chrome"), at(0)), Some(0), "o primeiro entra na hora");
        assert_eq!(c.pick(&of(true, true), Some("Chrome"), at(1000)), Some(0));
        assert_eq!(c.pick(&of(true, true), Some("Spotify.exe"), at(2600)), Some(1), "o preferido, depois de firmar");
        // Entre uma musica e outra ele para, ou some: o video do navegador nao toma o lugar.
        for n in 0..40u64 { assert_eq!(c.pick(&of(n % 4 != 0, true), Some(if n % 2 == 0 { "Chrome" } else { "Spotify.exe" }), at(3000 + n * 300)), Some(1)); }
        assert_eq!(c.pick(&of(true, true)[..1], Some("Chrome"), at(16_000)), None);
        assert_eq!(c.pick(&of(true, true), Some("Chrome"), at(16_500)), Some(1));
        assert_eq!(c.pick(&of(false, true), None, at(17_000)), Some(1));
        assert_eq!(c.pick(&of(false, true), None, at(18_600)), Some(0), "parou de verdade");
        // Sem preferido, fica quem ja estava, diga o Windows o que disser.
        let none = [("a".to_string(), false, true), ("b".to_string(), false, true)];
        let mut c = Chosen::default();
        for n in 0..20u64 { assert_eq!(c.pick(&none, Some(if n % 2 == 0 { "b" } else { "a" }), at(n * 1000)), Some(1)); }
    }
    #[test]
    fn calendario_e_clima() {
        let d = Now { year: 2026, month: 12, day: 28, week: 1, h: 0, m: 5, s: 9 };
        assert_eq!(d.grid(), (2, 31), "1/12/2026 foi terca");
        let g = |n| { let a = d.ahead(n); (a.year, a.month, a.day, a.grid()) };
        assert_eq!((g(1), g(2), g(-1)), ((2027, 1, 0, (5, 31)), (2027, 2, 0, (1, 28)), (2026, 11, 0, (0, 30))));
        assert_eq!((g(-12).3, g(14), d.ahead(0)), ((1, 31), (2028, 2, 0, (2, 29)), d));
        assert_eq!(Now { year: 2028, month: 2, day: 29, week: 2, ..d }.grid(), (2, 29));
        assert_eq!((d.clock(true, false), d.clock(false, true)), ("00:05:09".into(), "12:05 AM".into()));
        let v = serde_json::json!({"current":{"temperature_2m":21.4,"weather_code":61,"relative_humidity_2m":80,"wind_speed_10m":9.0},"daily":{"weather_code":[61,0],"temperature_2m_max":[25.0,27.0],"temperature_2m_min":[18.0,17.0]}});
        let w = forecast("X", &v).unwrap();
        assert_eq!((w.temp, w.days.len(), sky(w.code).1), (21.4, 2, "Chuva"));
        assert!(forecast("X", &serde_json::json!({})).is_none());
    }
    /// Usa a internet: GLASS_TOTAL_REDE=1 cargo test clima_de_verdade
    #[test]
    fn clima_de_verdade() {
        if std::env::var_os("GLASS_TOTAL_REDE").is_none() { return; }
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let w = weather("São Tomé").unwrap();
        println!("{w:?}");
        assert!(w.days.len() == 4 && w.temp > -60.0 && w.temp < 60.0);
        assert!(weather("zzqxxqzz").unwrap_err().contains("Não encontrei"));
    }
    #[test]
    fn le_o_pc() {
        let s = Source::new();
        std::thread::sleep(Duration::from_millis(2600));
        let i = s.info.lock().unwrap();
        assert!(i.ver >= 2 && i.ram > 0.0 && i.ram_gb.1 > 1.0 && i.history[0].len() >= 2 && i.cpu <= 1.0);
        println!("cpu {:.0}% gpu {:.0}% ram {:.0}% rede {} / {} volume {:.0}% musica {} capa {}", i.cpu * 100.0, i.gpu * 100.0, i.ram * 100.0, speed(i.down), speed(i.up), i.volume * 100.0, i.music.is_some(), i.music.as_ref().is_some_and(|m| m.art.is_some()));
    }
    /// Medicao: GLASS_TOTAL_VAZA=velha|nova|uma cargo test vaza -- --nocapture (cria uma sessao de midia muda por um minuto)
    #[test]
    fn vaza() {
        let Ok(what) = std::env::var("GLASS_TOTAL_VAZA") else { return };
        use std::sync::atomic::{AtomicU32, Ordering::*};
        use windows::{Media::*, Win32::{System::{Threading::*, WinRT::ISystemMediaTransportControlsInterop}, UI::WindowsAndMessaging::*}};
        #[link(name = "kernel32")]
        extern "system" { fn QueryProcessCycleTime(p: isize, c: *mut u64) -> i32; fn K32GetProcessMemoryInfo(p: isize, m: *mut [usize; 9], n: u32) -> i32; }
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        static MODE: AtomicU32 = AtomicU32::new(0); // 0 parada, 1 mudando, 2 fim
        let noise = std::thread::spawn(|| unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let h = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("glass-total teste"), WS_POPUP, 0, 0, 1, 1, None, None, None, None).unwrap();
            let c: SystemMediaTransportControls = windows::core::factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>().unwrap().GetForWindow(h).unwrap();
            c.SetIsEnabled(true).unwrap(); c.SetIsPlayEnabled(true).unwrap(); c.SetIsPauseEnabled(true).unwrap();
            c.SetPlaybackStatus(MediaPlaybackStatus::Playing).unwrap();
            let u = c.DisplayUpdater().unwrap(); u.SetType(MediaPlaybackType::Music).unwrap();
            let mut i = 0;
            while MODE.load(Relaxed) < 2 {
                if i == 0 || MODE.load(Relaxed) == 1 { u.MusicProperties().unwrap().SetTitle(&HSTRING::from(format!("teste {i}"))).unwrap(); u.Update().unwrap(); i += 1; }
                let mut m = MSG::default(); while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); }
                std::thread::sleep(Duration::from_millis(100));
            }
            let _ = c.SetIsEnabled(false); let _ = DestroyWindow(h);
        });
        std::thread::sleep(Duration::from_secs(1));
        let (mut n, mut one) = (0, Reader::new());
        for round in 0..5 {
            let (t, mut seen) = (Instant::now(), String::new());
            if round > 0 && what == "uma" {
                for _ in 0..8000 { if t.elapsed().as_secs() > 9 { break; } if let Ok(m) = one.music() { seen = m.title; n += 1; } }
            } else if round > 0 {
                let all: Vec<_> = (0..16).map(|_| { let old = what == "velha"; std::thread::spawn(move || {
                    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
                    let (mut r, mut title, mut k) = (Reader::new(), String::new(), 0);
                    while k < 15 && t.elapsed().as_secs() < 9 { if old { MANAGER.set(None); } if let Ok(m) = r.music() { title = m.title; k += 1; } }
                    (title, k)
                }) }).collect();
                for a in all { let (s, k) = a.join().unwrap(); seen = s; n += k; }
            }
            let spent = t.elapsed();
            let (mut a, mut b, mut h, mut m) = (0u64, 0u64, 0u32, [0usize; 9]);
            MODE.store(1, Relaxed);
            unsafe {
                QueryProcessCycleTime(-1, &mut a); std::thread::sleep(Duration::from_secs(4)); QueryProcessCycleTime(-1, &mut b);
                GetProcessHandleCount(GetCurrentProcess(), &mut h).unwrap(); K32GetProcessMemoryInfo(-1, &mut m, 72);
            }
            MODE.store(0, Relaxed);
            println!("{what} {n} leituras de [{seen}] (+{spent:.1?}); com avisos: {:.1} Mciclos/s, {h} alcas, {:.1} MB", (b - a) as f64 / 4e6, m[7] as f64 / 1e6);
        }
        MODE.store(2, Relaxed); noise.join().unwrap();
    }
}
