//! A barra e os widgets na tela: janelas com desfoque de verdade, cliques, arrastar e os apps abertos.
use crate::{grupos, ordem::{self, Act, Aim}};
use crate::{brilho::Ask, busca::{self, Extra}, capsula::{self, Cap, Seen}, cartao, conexoes, copias, foco, apply::Paths, campo::{self, Done}, bandeja::{self, Icon, Press, Tip, Tray}, config::*, dados::{self, Order, Source}, desenho::{self, App, Area, Hit, Hits, Knob, MenuView, Pen, Tab, View}, menu::{self, Cell, Only, Open}, motor, previa::{self, Hover, Spot, Thumbs}, silencio::Hush, sinal::{self, More, Show, Sign}, troca::{self, Trade}};
use std::{cell::RefCell, collections::HashMap, hash::{DefaultHasher, Hash, Hasher}, time::{Duration, Instant}};
use windows::{core::{w, Interface, Result, HSTRING, PWSTR}, Foundation::Numerics::{Vector2, Vector3}, System::DispatcherQueueController, UI::{Color, Composition::{Compositor, CompositionColorBrush, CompositionGeometricClip, CompositionStretch, CompositionRoundedRectangleGeometry,
    ContainerVisual, Desktop::DesktopWindowTarget, SpriteVisual}}, Win32::{Foundation::*, Graphics::{Direct3D11::{ID3D11DeviceContext, ID3D11Texture2D}, Dwm::*, Dxgi::{Common::*, *}, Gdi::*}, Storage::Packaging::Appx::GetApplicationUserModelId,
    System::{Com::{CoInitializeEx, COINIT_APARTMENTTHREADED}, LibraryLoader::GetModuleHandleW, Threading::*, WinRT::{Composition::*, *}},
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::{*, PropertiesSystem::*}, WindowsAndMessaging::*}}};

pub const BAR: &str = "GlassTotalBarra";
pub const PIECE: &str = "GlassTotalPeca";
pub const MENU: &str = "GlassTotalMenu";
pub const PEEK: &str = "GlassTotalPrevia";
pub const FLY: &str = "GlassTotalDetalhe";
pub const SWAP: &str = "GlassTotalTroca";
pub const TOAST: &str = "GlassTotalSinal";
pub const WAVE: &str = "GlassTotalOnda";
pub const SHADE: &str = "GlassTotalSombra";
pub const HAND: &str = "GlassTotalMao";
const APPBAR: u32 = WM_APP + 1;

thread_local! { /** o mouse esta sobre um campo de texto */ static BEAM: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
thread_local! { static EVENTS: RefCell<Vec<(isize, u32, usize, isize)>> = const { RefCell::new(Vec::new()) }; }

/// Junto das teclas de apoio: a tecla ja estava apertada, e o Windows a repete.
const HELD: isize = 0x100;
unsafe extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_MOUSEACTIVATE if GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE.0 != 0 => return LRESULT(MA_NOACTIVATE as isize), // clicar aqui nao tira o foco do app em uso
        WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP | WM_MOUSEWHEEL | WM_CHAR | WM_CLOSE | APPBAR => { EVENTS.with_borrow_mut(|e| e.push((h.0 as isize, m, w.0, l.0))); return LRESULT(0); }
        // As teclas de apoio valem como estavam na hora: a fila so e lida no proximo quadro.
        WM_KEYDOWN => {
            let on = |k: VIRTUAL_KEY, v: u8| if GetKeyState(k.0 as i32) < 0 { v } else { 0 };
            let mods = on(VK_SHIFT, campo::SHIFT) | on(VK_CONTROL, campo::CTRL) | on(VK_MENU, campo::ALT);
            EVENTS.with_borrow_mut(|e| e.push((h.0 as isize, m, w.0, mods as isize | if l.0 & 1 << 30 != 0 { HELD } else { 0 })));
            return LRESULT(0);
        }
        WM_SETCURSOR if BEAM.get() => if let Ok(c) = LoadCursorW(None, IDC_IBEAM) { SetCursor(c); return LRESULT(1); },
        _ => {}
    }
    if m == taskbar_created() { EVENTS.with_borrow_mut(|e| e.push((h.0 as isize, APPBAR, usize::MAX, 0))); }
    DefWindowProcW(h, m, w, l)
}
fn taskbar_created() -> u32 {
    static M: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *M.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
}

#[derive(Clone, PartialEq)]
enum What { Bar(isize), Piece(u32), Menu, Peek, Fly, /** o Alt + Tab */ Swap, /** o aviso de volume, brilho e musica */ Toast, /** o app da barra que esta na mao */ Hand, /** o som na capsula deste monitor */ Wave(isize) }

struct Body { hwnd: HWND, what: What, swap: IDXGISwapChain1, ctx: ID3D11DeviceContext, _target: DesktopWindowTarget, root: ContainerVisual, back: SpriteVisual, face: SpriteVisual, clip: CompositionRoundedRectangleGeometry,
    scale: f32, rect: RECT, size: (i32, i32), hits: Hits, drawn: u64, popped: f32, shown: bool, docked: bool, strip: RECT,
    /** onde a janela esta mesmo: um pouco maior que `rect` quando a barra vira capsula */ seat: RECT, /** o pedaco da janela que existe para o mouse, contado a partir dela; nada = ela toda */ hole: Option<RECT>, /** ate onde a capsula pode ir */ mon: RECT, cap: Cap, /** o clique comecou na capsula: soltar nao aciona o que abriu embaixo do mouse */ early: bool, tint: SpriteVisual, paint: CompositionColorBrush, trim: CompositionGeometricClip, radius: f32, /** quanto o risco da capsula da lugar ao som ou a um aviso */ hush: f32 }
impl Drop for Body {
    fn drop(&mut self) { unsafe { if self.docked { SHAppBarMessage(ABM_REMOVE, &mut appbar(self.hwnd)); } let _ = DestroyWindow(self.hwnd); } }
}
fn appbar(h: HWND) -> APPBARDATA { APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: h, uCallbackMessage: APPBAR, ..Default::default() } }

/// Um programa com janelas na barra de tarefas.
struct Running { key: String, target: String, windows: Vec<HWND> }

/// Um app da barra sob o botao apertado: a barra, onde o botao desceu, se ja saiu do lugar, onde cairia, e onde os outros estao agora.
struct Carry { bar: isize, mon: isize, key: String, from: POINT, on: bool, /** desistiu: espera o botao subir, para isso nao valer como clique */ off: bool, aim: Aim, seats: Vec<(String, f32)>, step: Instant, /** desde quando o botao ja subiu sem aviso */ lost: Option<Instant>, /** o app embaixo do mouse, e desde quando */ into: Option<(String, Instant)>, /** onde cairia se fosse solto agora, sem juntar */ soon: Option<Aim> }
/// O tempo parado em cima de um app ate os dois se juntarem.
const JOIN: Duration = Duration::from_millis(450);
/// Um app puxado para fora da pastinha.
struct Pull { app: App, from: POINT, on: bool, out: bool, lost: Option<Instant> }

/// A previa aberta: as janelas do app, na ordem em que apareceram, e onde cada uma esta.
#[derive(Default)]
struct Peeking { hover: Hover, wins: Vec<previa::Win>, cards: Vec<previa::Card>, thumbs: Thumbs }

/// Escurece um monitor que nao aceita mudar o brilho: uma folha preta por cima, que o mouse atravessa e que nao sai em fotos da tela.
struct Shade { hwnd: HWND, mon: isize, alpha: u8, rect: RECT, raised: Instant }
impl Drop for Shade { fn drop(&mut self) { unsafe { let _ = DestroyWindow(self.hwnd); } } }
impl Shade {
    fn new(mon: isize) -> Result<Shade> {
        unsafe {
            let hwnd = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("GlassTotalSombra"), w!("Brilho Glass Total"), WS_POPUP, 0, 0, 1, 1, None, None, GetModuleHandleW(None)?, None)?;
            let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
            Ok(Shade { hwnd, mon, alpha: 0, rect: RECT::default(), raised: Instant::now() })
        }
    }
    /// Nunca tudo preto: em 0% ainda da para achar a regua.
    fn put(&mut self, r: RECT, value: f32) {
        let a = ((1.0 - value.clamp(0.0, 1.0)) * 0.85 * 255.0).round() as u8;
        if a == self.alpha && r == self.rect && self.raised.elapsed() < Duration::from_secs(1) { return; }
        unsafe {
            if a != self.alpha { let _ = SetLayeredWindowAttributes(self.hwnd, COLORREF(0), a, LWA_ALPHA); }
            let _ = SetWindowPos(self.hwnd, HWND_TOPMOST, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
        (self.alpha, self.rect, self.raised) = (a, r, Instant::now());
    }
}
/// Um bloco da central na mao: onde esta na ordem, onde foi pego (na central e dentro dele), se ja saiu do lugar, a ordem e o lugar de quando foi pego, e onde o mouse estava na ultima conta.
struct Grab { n: usize, from: (f32, f32), off: (f32, f32), on: bool, home: (Vec<Tile>, usize), seen: (i32, i32) }

/// O cartao aberto por um clique em um modulo da barra.
struct Fly { tab: Tab, /** aberto de dentro da central */ back: bool, mon: isize, /** o meio do modulo, na tela */ x: i32, months: i32, /** a regua em que o mouse esta */ held: Option<(Knob, Area, bool)>, /** o volume escolhido, ate a leitura alcancar */ level: Option<(f32, Instant, Knob)>, /** a janela em uso quando abriu */ front: isize, /** quando apareceu, para o movimento de abrir */ born: Instant,
    /** a ordem dos blocos, enquanto a gravada nao alcanca */ tiles: Option<Vec<Tile>>, grab: Option<Grab>, /** onde cada bloco esta agora */ glide: Vec<(Block, Area)>, step: Instant,
    /** a altura da central no ultimo quadro */ tall: Option<f32>, /** o bloco arrastado ja foi solto: o clique que vem depois nao conta */ dropped: bool, /** reorganizando os blocos */ edit: bool, /** o ultimo clique em uma regua ou bloco de dois cliques: quando, onde e o valor de antes */ click: Option<(Instant, (f32, f32), Option<(Knob, f32, bool)>)>, twice: Option<Tab>,
    /** o app do botao direito */ card: Option<cartao::Card>, clips: copias::Look, blink: Instant, /** ja teve o teclado */ focused: bool, /** a pastinha: o grupo e os apps dele, com o nome de cada um */ group: Option<(Group, Vec<(App, String)>)>, quick: crate::rapido::Look }
impl Fly {
    fn hub<'a>(&self, d: &'a Desk) -> std::borrow::Cow<'a, Hub> { match &self.tiles { Some(t) => std::borrow::Cow::Owned(Hub { tiles: t.clone(), ..d.hub.clone() }), None => std::borrow::Cow::Borrowed(&d.hub) } }
    fn size(&self, d: &Desk, i: &dados::Info) -> (f32, f32) { match &self.card { Some(c) => c.size(), None if self.tab == Tab::Group => grupos::size(self.group.as_ref().map_or(0, |g| g.1.len()), self.edit), None if self.tab == Tab::Quick => crate::rapido::size(d), None => desenho::fly_size(self.tab, self.back, &self.hub(d), i) } }
}

/// O que o botao de desfazer traz de volta.
enum Back { /** os fixados e os grupos de antes */ Pins(Vec<String>, Vec<Group>), Clips, /** o tema de antes */ Look }

pub struct Mesa { /** os apps de dentro dos grupos */ inner: Vec<App>, /** o nome de cada um na pastinha */ titles: HashMap<String, String>, pull: Option<Pull>, /** segura os avisos do Windows no foco */ hush: Hush, /** os avisos que ja existiam ou ja foram contados neste foco, e quantos chegaram */ kept: (Option<Vec<u32>>, u32), /** um aviso da propria barra, para o proximo quadro */ post: Option<Show>, say: (String, String), back: Option<Back>, /** o icone em que a roda girou: o monitor e o meio dele */ wheel: (isize, i32), /** quanto o foco na capsula se abriu com o mouse, e quando foi a ultima conta */ perch: (f32, Instant), /** o Windows entregaria preto no lugar do desfoque */ flat: bool, trade: Option<Trade>, /** as janelas por ordem de uso */ recent: Vec<isize>, sign: Option<Sign>, ear: crate::onda::Ear, /** os monitores em que a barra esta escondida por uma tela cheia */ deaf: Vec<isize>, watch: sinal::Watch, copies: Option<copias::Keeper>, /** quem recebe o que foi escolhido, e desde quando */ paste: Option<(isize, Instant)>, /** a janela em uso antes do cartao tomar o teclado */ prev: isize, shades: Vec<Shade>, /** monitores que ja voltaram ao brilho guardado */ lit: Vec<isize>, focus: Option<foco::Clock>, fly: Option<Fly>, comp: Compositor, _queue: DispatcherQueueController, pen: Pen, source: Source, bodies: Vec<Body>, running: Vec<Running>, apps: Vec<App>, names: HashMap<isize, (u32, String)>,
    state: State, state_seen: Option<std::time::SystemTime>, drag: Option<(isize, POINT, POINT, bool)>, title: String, version: u64, hidden: bool, dock: Instant, /** pedidos repetidos da faixa da tela: quantos, e quando foi o ultimo */ retry: (u32, Instant), /** a proxima vez de pedir a faixa a um WinRust que recusou, e a espera depois dela */ again: (Instant, u64), fitted: HashMap<isize, Fitted>, pushed: HashMap<isize, (u8, Instant)>, /** monitores com uma janela maximizada */ maxed: Vec<isize>, folds: Instant, /** a ultima vez que a barra precisou voltar para a frente */ rose: Instant, /** desde quando o mouse esta preso sem nenhum botao apertado */ stuck: Option<Instant>,
    tray: Option<Tray>, tip: Option<Tip>, tray_seen: u64, icons: Vec<Icon>, more: Option<bool>, open: bool, /** os icones soltos na barra, e o tamanho deles */ loose: (bool, f32), menu: Option<Open>, user: String, guard: Option<crate::guarda::Guard>, /** os fixados do Windows, em leitura */ bring: Option<std::sync::mpsc::Receiver<Vec<String>>>, /** a lista de atalhos de um app, em leitura */ asked: Option<(String, std::sync::mpsc::Receiver<Vec<crate::atalhos::Task>>)>, /** as que ja foram lidas */ tasks: HashMap<String, Vec<crate::atalhos::Task>>, /** atalhos fixados que chamam outro programa */ homes: HashMap<String, Option<crate::fixados::Home>>, peek: Peeking, carry: Option<Carry> }

/// Uma janela maximizada que cedeu espaco para a barra: quanto, e quantas vezes foi preciso.
#[derive(Clone, Copy)]
struct Fitted { top: i32, bottom: i32, tries: u8 }

impl Drop for Mesa { fn drop(&mut self) { self.unfit(); self.peek.thumbs.clear(); self.bodies.clear(); } }

/// Pede ao Windows que o desfoque desta janela enxergue o que esta atras dela.
/// O pedido publico so existe no Windows 11. No 10 (1809 em diante), vale o que o proprio Windows usa, que nao e documentado: por isso e procurado na hora.
unsafe fn see_through(h: HWND) -> bool {
    let on = BOOL(1);
    if !crate::casa::ten() { let _ = DwmSetWindowAttribute(h, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const _ as _, 4); return true; }
    #[repr(C)]
    struct Accent { state: u32, flags: u32, color: u32, animation: u32 }
    #[repr(C)]
    struct Data { what: u32, data: *mut Accent, size: usize }
    const ACCENT: u32 = 19;
    const HOST_BACKDROP: u32 = 5;
    let Some(f) = GetModuleHandleW(w!("user32.dll")).ok().and_then(|u| windows::Win32::System::LibraryLoader::GetProcAddress(u, windows::core::s!("SetWindowCompositionAttribute"))) else { return false };
    let f: unsafe extern "system" fn(HWND, *mut Data) -> BOOL = std::mem::transmute(f);
    let mut a = Accent { state: HOST_BACKDROP, flags: 0, color: 0, animation: 0 };
    f(h, &mut Data { what: ACCENT, data: &mut a, size: size_of::<Accent>() }).as_bool()
}

/// Chamado uma vez por processo, antes de criar qualquer `Mesa`.
pub unsafe fn register() -> Result<()> {
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    let i = GetModuleHandleW(None)?.into();
    for c in [w!("GlassTotalBarra"), w!("GlassTotalPeca"), w!("GlassTotalMenu"), w!("GlassTotalPrevia"), w!("GlassTotalDetalhe"), w!("GlassTotalTroca"), w!("GlassTotalSinal"), w!("GlassTotalSombra"), w!("GlassTotalMao"), w!("GlassTotalOnda")] {
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: i, lpszClassName: c, hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() });
    }
    Ok(())
}

impl Mesa {
    pub fn new(gpu: &crate::gpu::Gpu, paths: &Paths) -> Result<Mesa> {
        thread_local! { static QUEUE: RefCell<Option<DispatcherQueueController>> = const { RefCell::new(None) }; }
        let queue = QUEUE.with_borrow_mut(|q| -> Result<_> {
            if q.is_none() {
                *q = Some(unsafe { CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_NONE })? });
            }
            Ok(q.clone().unwrap())
        })?;
        Ok(Mesa { inner: Vec::new(), titles: HashMap::new(), pull: None, hush: Hush::new(&paths.data), kept: (None, 0), post: None, say: Default::default(), back: None, wheel: (0, 0), perch: (0.0, Instant::now()), flat: false, trade: None, recent: Vec::new(), sign: None, ear: Default::default(), deaf: Vec::new(), watch: Default::default(), copies: None, paste: None, prev: 0, shades: Vec::new(), lit: Vec::new(), focus: None, fly: None, comp: Compositor::new()?, _queue: queue, pen: Pen::new(gpu)?, source: Source::new(), bodies: Vec::new(), running: Vec::new(), apps: Vec::new(), names: HashMap::new(),
            state: paths.load_state(), state_seen: None, drag: None, title: String::new(), version: 0, hidden: false, dock: Instant::now(), retry: (0, Instant::now()), again: (Instant::now(), 5), fitted: HashMap::new(),
            tray: None, tip: None, tray_seen: 0, icons: Vec::new(), more: None, open: false, loose: (false, 18.0), menu: None, user: std::env::var("USERNAME").unwrap_or_default(), guard: None, bring: None, asked: None, tasks: HashMap::new(), homes: HashMap::new(), pushed: HashMap::new(), maxed: Vec::new(), folds: Instant::now(), rose: Instant::now(), stuck: None, peek: Peeking::default(), carry: None })
    }
    /// O vidro do cartao: o da central, com o que se abre de dentro dela, ou o da barra.
    fn fly_skin(&self, d: &Desk) -> Skin {
        let hub = self.fly.as_ref().is_some_and(|o| o.back || o.tab == Tab::Hub);
        let own = &d.bar_at(self.fly.as_ref().map_or(0, |o| o.mon)).skin;
        let s = if hub && !d.hub.same { &d.hub.skin } else { own };
        if hub && !d.hub.same { return s.clone(); }
        Skin { radius: if hub { 28.0f32.max(s.radius).min(40.0) } else { s.radius.min(24.0) }, bg_opacity: s.bg_opacity.max(0.6), ..s.clone() }
    }
    fn peek_skin<'a>(&self, d: &'a Desk) -> &'a Skin { if d.peek.same { &d.bar_at(self.peek.hover.open.as_ref().map_or(0, |o| o.mon)).skin } else { d.peek_skin() } }
    fn swap_skin<'a>(&self, d: &'a Desk) -> &'a Skin { if d.swap.same { &d.bar_at(self.trade.as_ref().map_or(0, |o| o.mon)).skin } else { &d.swap.skin } }
    fn toast_skin<'a>(&self, d: &'a Desk) -> &'a Skin { if d.osd.same { &d.bar_at(self.sign.map_or(0, |o| o.mon)).skin } else { &d.osd.skin } }
    /// As cores da capa que esta tocando.
    pub fn cover(&self) -> Option<([Rgb; 4], Rgb)> { self.source.info.lock().unwrap().music.as_ref().filter(|m| m.playing).and_then(|m| m.colors) }
    pub fn order(&self, o: Order) { self.source.order(o); }
    fn info(&self) -> dados::Info {
        let mut i = self.source.info.lock().unwrap().clone();
        if let Some(c) = &self.copies { let (ver, list) = c.list(); (i.clips, i.ver) = (Some(list), i.ver.wrapping_add(ver << 40)); }
        i.tray = (self.icons.len(), self.loose.1);
        i
    }
    /// Com o foco correndo, a barra discreta; senao, a de sempre.
    fn calm(&self, d: &Desk) -> Option<Desk> { (d.focus.quiet && self.working()).then(|| foco::quiet(d)) }
    /// O foco esta correndo, fora das pausas entre um e outro.
    fn working(&self) -> bool { self.focus.as_ref().is_some_and(|f| !f.done && !f.rest) }
    /// Na pausa, o que e do foco muda de cor.
    fn resting(&self) -> bool { self.focus.as_ref().is_some_and(|f| f.rest) && self.sign.is_some_and(|s| matches!(s.what, Show::Focus(_) | Show::Phase)) }
    /// Os efeitos em volta de uma janela do mod.
    pub fn style_of(&self, h: HWND, d: &Desk) -> Option<Style> {
        let calm = self.calm(d);
        let d = calm.as_ref().unwrap_or(d);
        let b = self.bodies.iter().find(|b| b.hwnd == h)?;
        match b.what { What::Bar(m) => Some(d.bar_at(m).skin.overlay()), What::Fly => Some(self.fly_skin(d).overlay()), What::Menu => Some(d.menu.skin.overlay()), What::Peek => Some(self.peek_skin(d).overlay()), What::Swap => Some(self.swap_skin(d).overlay()),
            What::Toast => { let k = self.toast_skin(d).clone(); let k = if self.resting() { foco::calm(&k) } else { k }; let pill = self.sign?.pill; let s = sinal::size(self.sign?.what, d.osd.tall && !pill, pill); Some(Style { radius: if pill || matches!(self.sign?.what, Show::Undo | Show::Phase) { s.1 } else { k.radius }.min(s.0 / 2.0).min(s.1 / 2.0) * d.osd.scale, ..k.overlay() }) } What::Piece(id) => d.pieces.iter().find(|p| p.id == id).map(|p| p.skin.overlay()), What::Hand | What::Wave(_) => None }
    }

    fn body(&self, gpu: &crate::gpu::Gpu, dxgi: &IDXGIFactory2, what: What) -> Result<Body> {
        unsafe {
            // Na previa, o nosso desenho fica embaixo: as miniaturas do Windows vao por cima.
            let bar = !matches!(what, What::Piece(_) | What::Peek | What::Swap);
            let (class, name, top) = match what { What::Bar(_) => (w!("GlassTotalBarra"), w!("Barra Glass Total"), WS_EX_TOPMOST | WS_EX_NOACTIVATE), What::Menu => (w!("GlassTotalMenu"), w!("Menu Glass Total"), WS_EX_TOPMOST),
                What::Fly => (w!("GlassTotalDetalhe"), w!("Detalhes Glass Total"), WS_EX_TOPMOST | WS_EX_NOACTIVATE),
                What::Swap => (w!("GlassTotalTroca"), w!("Troca de janelas Glass Total"), WS_EX_TOPMOST | WS_EX_NOACTIVATE),
                What::Toast => (w!("GlassTotalSinal"), w!("Aviso Glass Total"), WS_EX_TOPMOST | WS_EX_NOACTIVATE),
                What::Hand => (w!("GlassTotalMao"), w!("App na mão Glass Total"), WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT),
                What::Wave(_) => (w!("GlassTotalOnda"), w!("Som Glass Total"), WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED),
                What::Peek => (w!("GlassTotalPrevia"), w!("Prévia Glass Total"), WS_EX_TOPMOST | WS_EX_NOACTIVATE),
                What::Piece(_) => (w!("GlassTotalPeca"), w!("Widget Glass Total"), WS_EX_NOACTIVATE) };
            let hwnd = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | top, class, name, WS_POPUP, 0, 0, 64, 64, None, None, GetModuleHandleW(None)?, None)?;
            let make = || -> Result<Body> {
                let sees = !self.flat && see_through(hwnd);
                let d = DXGI_SWAP_CHAIN_DESC1 { Width: 64, Height: 64, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                    BufferCount: 2, Scaling: DXGI_SCALING_STRETCH, SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED, ..Default::default() };
                let swap = dxgi.CreateSwapChainForComposition(&gpu.device, &d, None)?;
                let target = self.comp.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(hwnd, bar)?;
                let root = self.comp.CreateContainerVisual()?;
                target.SetRoot(&root)?;
                let (back, face, clip) = (self.comp.CreateSpriteVisual()?, self.comp.CreateSpriteVisual()?, self.comp.CreateRoundedRectangleGeometry()?);
                // Sem permissao para ver o que esta atras, o desfoque sairia preto: fica so a cor do vidro.
                if sees { back.SetBrush(&self.comp.CreateHostBackdropBrush()?)?; }
                back.SetClip(&self.comp.CreateGeometricClipWithGeometry(&clip)?)?;
                let brush = self.comp.CreateSurfaceBrushWithSurface(&self.comp.cast::<ICompositorInterop>()?.CreateCompositionSurfaceForSwapChain(&swap)?)?;
                brush.SetStretch(CompositionStretch::None)?;
                face.SetBrush(&brush)?;
                root.Children()?.InsertAtTop(&back)?;
                root.Children()?.InsertAtTop(&face)?;
                // A capsula, por cima de tudo: so aparece com a barra recolhida.
                let (tint, paint, trim) = (self.comp.CreateSpriteVisual()?, self.comp.CreateColorBrush()?, self.comp.CreateGeometricClipWithGeometry(&clip)?);
                tint.SetBrush(&paint)?;
                tint.SetClip(&self.comp.CreateGeometricClipWithGeometry(&clip)?)?;
                tint.SetOpacity(0.0)?;
                root.Children()?.InsertAtTop(&tint)?;
                Ok(Body { seat: RECT::default(), hole: None, mon: RECT::default(), cap: Cap::default(), early: false, tint, paint, trim, radius: 0.0, hush: 0.0, hwnd, what: what.clone(), swap, ctx: gpu.ctx.clone(), _target: target, root, back, face, clip, scale: 1.0, rect: RECT::default(), size: (64, 64), hits: Vec::new(), drawn: 0, popped: 1.0, shown: false, docked: false, strip: RECT::default() })
            };
            if matches!(what, What::Wave(_)) { let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA); }
            make().inspect_err(|_| { let _ = DestroyWindow(hwnd); })
        }
    }

    /// Cinco vezes por segundo: apps abertos, janelas que faltam ou sobram, configuracao nova.
    pub fn sync(&mut self, gpu: &crate::gpu::Gpu, dxgi: &IDXGIFactory2, d: &Desk, paths: &Paths, front: HWND, changed: bool) -> Result<()> {
        let whole = d;
        let calm = self.calm(d);
        let d = calm.as_ref().unwrap_or(d);
        if changed { self.version += 1; self.dock = Instant::now(); }
        self.source.city(&d.city);
        if self.drag.is_none() { self.fresh(paths); }
        let hide = d.bar.on && d.bar.hide_original;
        if hide != self.hidden || changed { let _ = paths.hide_original(hide); self.hidden = hide; }
        if hide && crate::casa::SOLO { crate::casa::keep(paths); }

        if d.bar.on != self.guard.is_some() { self.guard = if d.bar.on { crate::guarda::Guard::new() } else { None }; }
        // Um jogo ou video em tela cheia fica com o mouse como sempre. A tecla tambem, menos no mod com a barra do WinRust recolhida: ela voltaria com o menu dele.
        let game = motor::fullscreen(front);
        let walls = (hide && game.is_none() && !crate::casa::SOLO).then(|| (monitors().iter().map(|m| (m.1.rcMonitor, crate::guarda::strip(dpi(m.0)))).collect(), paths.old_side()));
        crate::guarda::set(crate::guarda::Rules { walls, win: d.bar.on && d.menu.on && d.menu.key && (game.is_none() || hide && !crate::casa::SOLO), swap: d.bar.on && d.swap.on && (d.swap.full || game.is_none()) });
        if !front.is_invalid() { troca::seen(&mut self.recent, front.0 as isize); }
        self.source.play(&d.play);
        self.source.near(d.bar.on && d.osd.on && d.osd.volume);
        self.source.files(d.bar.on && d.osd.on && d.osd.pill && d.osd.files && d.at.iter().filter_map(|a| a.1.as_ref()).any(|b| b.pill));

        if !d.clips.on { if let Some(c) = &self.copies { c.off(); } else if changed { copias::forget(paths); } }
        if (d.bar.on && d.clips.on) != self.copies.is_some() { self.copies = if self.copies.is_none() { copias::Keeper::new(paths, &d.clips) } else { None }; self.version += 1; }
        if let Some(c) = &self.copies { c.set(&d.clips); c.tick(); }
        let on_bar = |m: Module| d.at.iter().filter_map(|a| a.1.as_ref()).any(|b| d.bar.on && [&b.left, &b.center, &b.right].iter().any(|l| l.contains(&m)));
        self.source.extras(d.lyrics && (on_bar(Module::Letra) || d.pieces_on && d.pieces.iter().any(|p| p.on && p.kind == Kind::Letra)), d.bar.on && d.notices.on);
        let mut want: Vec<What> = Vec::new();
        if d.bar.on { want.extend(d.at.iter().filter(|a| a.1.is_some()).map(|a| What::Bar(a.0))); want.extend(d.at.iter().filter(|a| a.1.as_ref().is_some_and(|b| b.pill && b.wave > 0)).map(|a| What::Wave(a.0))); }
        // Ja criada, escondida: abre sem esperar.
        if d.bar.on && d.menu.on { want.push(What::Menu); if menu::apps().is_none() { menu::refresh(); } } else { self.menu = None; }
        if d.bar.on && d.peek.on { want.push(What::Peek); } else { self.peek.hover.shut(); self.peek.thumbs.clear(); }
        if d.bar.on && d.swap.on { want.push(What::Swap); } else { self.trade = None; }
        if d.bar.on && (d.osd.on || d.handy.wheel || d.handy.undo || d.focus.pill) { want.push(What::Toast); } else { self.sign = None; }
        if d.bar.on { want.push(What::Fly); } else { self.fly = None; self.carry = None; }
        if self.carry.as_ref().is_some_and(|g| g.on) || self.pull.as_ref().is_some_and(|g| g.on) { want.push(What::Hand); }
        crate::fotos::want(d.pieces.iter().filter(|p| d.pieces_on && p.on && p.kind == Kind::Fotos && !p.folder.is_empty()).map(|p| crate::fotos::Want { id: p.id, folder: p.folder.clone(), every: p.every }).collect());
        if d.pieces_on { want.extend(d.pieces.iter().filter(|p| p.on).map(|p| What::Piece(p.id))); }
        // O Windows 10 sem placa de video, ou com os efeitos de transparencia desligados, nao desfoca: entrega preto.
        let flat = crate::casa::ten() && (gpu.soft() || !crate::casa::clear());
        if flat != self.flat { self.flat = flat; self.pen.thick = flat; self.bodies.clear(); }
        self.bodies.retain(|b| want.contains(&b.what));
        for w in want { if !self.bodies.iter().any(|b| b.what == w) { let b = self.body(gpu, dxgi, w)?; self.bodies.push(b); } }
        if d.bar.on { self.bring(paths); self.look_apps(front); }
        // So escuta a bandeja enquanto o modulo estiver em uso.
        let tray = d.bar.on && whole.at.iter().filter_map(|a| a.1.as_ref()).any(|b| [&b.left, &b.center, &b.right].iter().any(|l| l.contains(&Module::Bandeja)));
        if tray != self.tray.is_some() { self.tray = if tray { Tray::new() } else { None }; self.tip = if tray { Tip::new() } else { None }; }
        self.look_tray(d);
        self.look_peek();
        self.look_card();
        self.look_group();
        self.arrange(d);
        self.sink();
        self.surface();
        self.maxed = if d.bar.on { task_windows().into_iter().filter(|h| motor::maxed(*h)).map(|h| unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) }.0 as isize).collect() } else { Vec::new() };
        if d.bar.on && d.bar.reserve { self.fit_windows(d); } else { self.unfit(); }
        Ok(())
    }

    /// As vezes o Windows poe janelas "sempre no topo" embaixo das comuns, sem avisar e sem tirar a marca delas: a barra continuaria aberta, mas atras de tudo.
    /// So confere as que estao a mostra; em tela cheia, a barra esta escondida e nao volta para a frente.
    fn surface(&mut self) {
        if self.rose.elapsed() < Duration::from_millis(900) { return; }
        let mut tops: Vec<&Body> = self.bodies.iter().filter(|b| b.shown && !matches!(b.what, What::Piece(_))).collect();
        tops.sort_by_key(|b| !matches!(b.what, What::Bar(_)));
        let tops: Vec<HWND> = tops.into_iter().map(|b| b.hwnd).collect();
        if tops.is_empty() { return; }
        unsafe extern "system" fn add(h: HWND, l: LPARAM) -> BOOL { (*(l.0 as *mut Vec<HWND>)).push(h); true.into() }
        let (mut all, apps): (Vec<HWND>, _) = (Vec::new(), task_windows());
        unsafe { let _ = EnumWindows(Some(add), LPARAM(&mut all as *mut _ as isize)); }
        let order: Vec<(isize, bool)> = all.iter().map(|h| (h.0 as isize, apps.contains(h) && !motor::topmost(*h) && unsafe { !IsIconic(*h).as_bool() })).collect();
        if !tops.iter().any(|h| sunk(&order, h.0 as isize)) { return; }
        self.rose = Instant::now();
        // Todas, as barras primeiro: um menu aberto continua por cima da barra.
        for h in tops { unsafe { let _ = SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } }
    }

    /// Os widgets ficam logo acima da area de trabalho (o WinRust tem uma janela so para os icones) e abaixo de todo o resto.
    fn sink(&self) {
        unsafe extern "system" fn add(h: HWND, l: LPARAM) -> BOOL { if IsWindowVisible(h).as_bool() { (*(l.0 as *mut Vec<(HWND, String)>)).push((h, motor::class_of(h))); } true.into() }
        for b in self.bodies.iter().filter(|b| matches!(b.what, What::Piece(_))) {
            let mut all: Vec<(HWND, String)> = Vec::new();
            unsafe { let _ = EnumWindows(Some(add), LPARAM(&mut all as *mut _ as isize)); }
            let own = |c: &str| c == PIECE || c == "GlassTotalCamada";
            let floor = all.iter().position(|w| w.1 == "Progman" || w.1 == "WorkerW").unwrap_or(all.len());
            if all.iter().position(|w| w.0 == b.hwnd).is_some_and(|p| p < floor && all[p..floor].iter().all(|w| own(&w.1))) { continue; }
            let to = |after| unsafe { SetWindowPos(b.hwnd, after, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE).is_ok() };
            // Uma janela com mais privilegio nao aceita vizinhos: tenta a seguinte, mais acima.
            if !all[..floor].iter().rev().filter(|w| !own(&w.1)).any(|w| to(if motor::topmost(w.0) { HWND_TOP } else { w.0 })) { to(HWND_TOP); }
            // No Windows + D, a area de trabalho sobe, e o Windows 10 aceita o pedido acima sem fazer nada.
            // Passar por "sempre no topo" e voltar poe o widget na frente dela, e o atalho continua desfazendo tudo.
            if all.get(floor).is_some_and(|f| !motor::over_it(f.0, b.hwnd)) { to(HWND_TOPMOST); to(HWND_NOTOPMOST); }
        }
    }

    /// Na entrada do Windows, e quando reinicia, o Explorer recusa a faixa, ou a aceita e depois esquece: pede de novo.
    fn reclaim(&mut self, d: &Desk) {
        if !crate::casa::SOLO || !d.bar.on || !holds(&d.bar) || self.dock.elapsed() < Duration::from_secs(5) { return; }
        let work = rects();
        let lost = |b: &Body| matches!(b.what, What::Bar(m) if work.iter().any(|w| w.0 == m && !crate::casa::outside(&w.2, &b.strip)));
        if !self.bodies.iter().any(lost) { self.retry.0 = 0; return; }
        if self.retry.1.elapsed() < crate::casa::pause(self.retry.0) { return; }
        self.retry = (self.retry.0 + 1, Instant::now());
        for b in &mut self.bodies { if matches!(b.what, What::Bar(_)) { b.docked = false; } }
        self.dock = Instant::now();
    }

    /// O WinRust so aceita reservar a faixa da tela para programas com privilegio de administrador.
    /// Sem isso, as proprias janelas maximizadas sao encurtadas, e voltam quando a barra sai.
    fn fit_windows(&mut self, d: &Desk) {
        let work = rects();
        // Aceitar o pedido nao basta: vale a faixa ter saido mesmo da area das janelas.
        let held = |m: isize, s: &RECT| work.iter().find(|w| w.0 == m).is_some_and(|w| crate::casa::outside(&w.2, s));
        let fresh = self.dock.elapsed() < Duration::from_secs(6);
        let bars: Vec<(isize, RECT, RECT, bool)> = self.bodies.iter().filter_map(|b| match b.what { What::Bar(m) => Some((m, b.strip, b.rect, b.docked && (fresh || held(m, &b.strip)))), _ => None }).collect();
        let all = task_windows();
        self.fitted.retain(|h, _| all.iter().any(|w| w.0 as isize == *h && motor::maxed(*w)));
        self.pushed.retain(|h, _| all.iter().any(|w| w.0 as isize == *h));
        for h in all {
            let max = motor::maxed(h);
            if !max && !loose(h) { continue; }
            let m = unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) };
            let Some((_, strip, bar, held)) = bars.iter().find(|b| b.0 == m.0 as isize) else { continue };
            let side = d.bar_at(m.0 as isize);
            let top = side.top;
            let Some(f) = motor::frame_rect(h) else { continue };
            let cut = if top { strip.bottom - f.top } else { f.bottom - strip.top };
            if !max {
                // Recolhida na capsula, a barra nao cobre ninguem.
                if side.pill && self.maxed.contains(&(m.0 as isize)) { continue; }
                let Some(r) = monitors().into_iter().find(|x| x.0 == m).map(|x| x.1.rcMonitor) else { continue };
                // Encaixada na beirada, ela tambem ficaria por baixo da barra. Uma que cobre o monitor todo e tela cheia.
                let touches = if top { (f.top - r.top).abs() <= 1 } else { (f.bottom - r.bottom).abs() <= 1 };
                let whole = f.left <= r.left && f.right >= r.right && f.top <= r.top && f.bottom >= r.bottom;
                let sizes = unsafe { GetWindowLongW(h, GWL_STYLE) as u32 } & WS_THICKFRAME.0 != 0;
                if whole || f.bottom - f.top < 3 * cut { continue; }
                let (go, less) = if touches && sizes { (if top { cut } else { 0 }, cut) } else { match capsula::lift(f, *bar, *strip, r, top) { Some(x) if sizes || x.1 == 0 => x, _ => continue } };
                let t = self.pushed.entry(h.0 as isize).or_insert((0, Instant::now()));
                if t.1.elapsed() > Duration::from_secs(5) { t.0 = 0; }
                if t.0 < 4 { *t = (t.0 + 1, Instant::now()); shift(h, go, less); }
                continue;
            }
            // Com a capsula, a janela maximizada fica com a tela toda; a que foi encurtada antes volta.
            if side.pill { if let Some(w) = self.fitted.remove(&(h.0 as isize)).filter(|w| w.top + w.bottom > 0) { resize(h, -w.top, -w.bottom); } continue; }
            if *held { continue; }
            let was = self.fitted.get(&(h.0 as isize)).copied().unwrap_or(Fitted { top: 0, bottom: 0, tries: 0 });
            // Alguns pixels de borda sobram para fora; e quem insiste em voltar (ou nao deixa) fica como esta.
            if cut <= 1 || was.tries >= 4 { continue; }
            // Se ela voltou ao tamanho cheio sozinha, o corte de antes ja nao vale.
            let next = if top { Fitted { top: cut, bottom: 0, tries: was.tries + 1 } } else { Fitted { top: 0, bottom: cut, tries: was.tries + 1 } };
            if resize(h, next.top, next.bottom) { self.fitted.insert(h.0 as isize, next); } else { self.fitted.insert(h.0 as isize, Fitted { top: 0, bottom: 0, tries: 9 }); }
        }
    }
    fn unfit(&mut self) { for (h, f) in self.fitted.drain() { let h = HWND(h as _); if motor::maxed(h) && f.top + f.bottom > 0 { resize(h, -f.top, -f.bottom); } } }

    /// Uma vez so: a barra que ainda nao tem apps fixados comeca com os que a pessoa ja tinha no Windows. Quem ja fixou os seus fica como esta.
    fn bring(&mut self, paths: &Paths) {
        if self.state.brought { return; }
        if self.state.pins.is_empty() {
            let rx = self.bring.get_or_insert_with(|| crate::fixados::start(paths));
            // Nada veio: fica sem a marca, e tenta de novo na proxima abertura.
            match rx.try_recv() { Ok(v) if !v.is_empty() => self.state.pins = v, _ => return }
        }
        (self.state.brought, self.bring) = (true, None);
        self.save(paths);
    }
    fn look_apps(&mut self, front: HWND) {
        let mut run: Vec<Running> = Vec::new();
        let pins = grupos::apps(&self.state);
        self.homes.retain(|k, _| pins.contains(k));
        for p in pins.iter().filter(|p| crate::fixados::is_link(p)) { if !self.homes.contains_key(p) { self.homes.insert(p.clone(), crate::fixados::Home::of(p)); } }
        let all = task_windows();
        self.names.retain(|h, _| all.iter().any(|w| w.0 as isize == *h));
        for h in all {
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(h, Some(&mut pid)); }
            let hit = self.names.get(&(h.0 as isize)).filter(|n| n.0 == pid).cloned();
            let (_, target) = hit.unwrap_or_else(|| {
                let n = (pid, target_of(h, pid));
                self.names.insert(h.0 as isize, n.clone());
                n
            });
            if target.is_empty() { continue; }
            // O programa fixado sem opcoes vem antes; entre atalhos do mesmo programa, vale o primeiro da barra.
            let link = || pins.iter().find(|p| self.homes.get(*p).is_some_and(|x| x.as_ref().is_some_and(|x| x.owns(&target))));
            let key = if pins.iter().any(|p| p.eq_ignore_ascii_case(&target)) { None } else { link() }.unwrap_or(&target).to_lowercase();
            match run.iter_mut().find(|r| r.key == key) { Some(r) => r.windows.push(h), None => run.push(Running { key, target, windows: vec![h] }) }
        }
        let name = |t: &str| t.rsplit('\\').next().unwrap_or(t).trim_end_matches(".exe").trim_end_matches(".lnk").to_string();
        // Cada app fica onde estava: a ordem nao muda quando outra janela vem para a frente.
        let mut order: Vec<String> = self.state.pins.iter().map(|p| p.to_lowercase()).collect();
        let inside = |k: &String| grupos::of(&self.state.groups, k).is_some();
        for a in &self.apps { if !order.contains(&a.key) && !inside(&a.key) && run.iter().any(|r| r.key == a.key) { order.push(a.key.clone()); } }
        for r in run.iter().rev() { if !order.contains(&r.key) && !inside(&r.key) { order.push(r.key.clone()); } }
        let app = |k: &String| {
            let r = run.iter().find(|r| r.key == *k);
            let pin = pins.iter().find(|p| p.to_lowercase() == *k);
            // O fixado manda: um atalho com opcoes abre e se desafixa por ele, mesmo com o programa aberto.
            let target = pin.cloned().filter(|p| crate::fixados::is_link(p)).or_else(|| r.map(|r| r.target.clone())).or(pin.cloned()).unwrap_or_default();
            App { key: k.clone(), name: name(&target), target, windows: r.map_or(0, |r| r.windows.len()), front: r.is_some_and(|r| r.windows.contains(&front)), pinned: pin.is_some(), tiles: Vec::new() }
        };
        let inner: Vec<App> = self.state.groups.iter().flat_map(|g| &g.apps).map(|t| app(&t.to_lowercase())).collect();
        self.apps = order.iter().map(|k| {
            let Some(g) = grupos::id_of(k).and_then(|id| self.state.groups.iter().find(|g| g.id == id)) else { return app(k) };
            let mine = || inner.iter().filter(|a| ordem::pinned(&g.apps, &a.key));
            App { key: k.clone(), target: k.clone(), name: grupos::name(g).into(), windows: mine().map(|a| a.windows).sum(), front: mine().any(|a| a.front), pinned: true, tiles: g.apps.iter().take(4).map(|t| inner.iter().find(|a| a.key == t.to_lowercase()).map_or(t, |a| &a.target).clone()).collect() }
        }).collect();
        self.inner = inner;
        self.running = run;
        self.title = if self.apps.iter().any(|a| a.front) { title_of(front) } else { String::new() };
    }

    /// Um app da barra, solto ou de dentro de um grupo.
    fn app(&self, key: &str) -> Option<&App> { self.apps.iter().chain(&self.inner).find(|a| a.key == key) }
    /// A pastinha aberta acompanha o grupo; sem ele, fecha.
    fn look_group(&mut self) {
        let Some(id) = self.fly.as_ref().filter(|f| f.tab == Tab::Group).and_then(|f| f.group.as_ref()).map(|g| g.0.id) else { return };
        let Some(g) = self.state.groups.iter().find(|g| g.id == id).cloned() else { self.fly = None; self.pull = None; return };
        let all = g.apps.iter().filter_map(|t| self.inner.iter().find(|a| a.key == t.to_lowercase())).cloned().collect::<Vec<_>>();
        let all = all.into_iter().map(|a| { let n = self.titles.entry(a.target.clone()).or_insert_with(|| menu::title(&a.target)).clone(); (a, n) }).collect();
        if let Some(f) = &mut self.fly { f.group = Some((g, all)); }
    }
    /// Um clique no grupo abre a pastinha; `edit`: ja mudando o nome.
    fn open_group(&mut self, id: u32, mon: isize, x: i32, edit: bool, d: &Desk) {
        let Some(g) = self.state.groups.iter().find(|g| g.id == id).cloned() else { return };
        let mut f = fly(Tab::Group, mon, x);
        if edit { f.edit = true; f.clips.field.put(&g.name); }
        f.group = Some((g, Vec::new()));
        self.fly = Some(f);
        self.look_group();
        if let Some(f) = self.fly.take() { self.show_fly(f, d); }
    }
    /// Abre os apps do grupo que estao fechados.
    fn open_all(&self, id: u32) { if let Some(g) = self.state.groups.iter().find(|g| g.id == id) { for a in self.inner.iter().filter(|a| a.windows == 0 && ordem::pinned(&g.apps, &a.key)) { open(&a.target); } } }
    fn group_do(&mut self, a: grupos::Do, d: &Desk, paths: &Paths) {
        let Some(o) = &mut self.fly else { return };
        let Some(id) = o.group.as_ref().map(|g| g.0.id) else { return };
        match a {
            grupos::Do::Edit => {
                o.edit = !o.edit;
                if o.edit { o.clips.field = Default::default(); let n = o.group.as_ref().map_or(String::new(), |g| g.0.name.clone()); o.clips.field.put(&n); (o.focused, o.born) = (false, Instant::now()); }
                self.arrange(d);
            }
            grupos::Do::Open => { self.fly = None; self.open_all(id); }
            grupos::Do::Undo => { self.fly = None; self.change_pins("Grupo desfeito", paths, |s| grupos::undo(s, id)); }
        }
    }
    /// Muda os fixados ou os grupos, e oferece a volta se `say` nao for vazio.
    fn change_pins(&mut self, say: &str, paths: &Paths, f: impl FnOnce(&mut State) -> bool) {
        self.fresh(paths);
        let old = (self.state.pins.clone(), self.state.groups.clone());
        if !f(&mut self.state) { return; }
        self.save(paths);
        if !say.is_empty() { self.offer(Back::Pins(old.0, old.1), say); }
        self.look_apps(unsafe { GetForegroundWindow() });
        self.look_group();
    }
    /// O cartao do botao direito de um app.
    fn card_of(app: App, d: &Desk) -> cartao::Card { cartao::Card { name: menu::title(&app.target), kind: crate::atalhos::kind(&app.target), flags: d.cards, tasks: Vec::new(), own: Vec::new(), who: 0, play: None, grouped: false, app, wins: Vec::new(), front: 0, at: None, from: 0 } }
    fn look_tray(&mut self, d: &Desk) {
        let (v, now) = (bandeja::version(), (d.bar.tray_open, d.bar.tray_icon));
        if now != self.loose { (self.loose, self.tray_seen) = (now, 0); }
        if v == self.tray_seen { return; }
        self.tray_seen = v;
        let all = bandeja::icons();
        // Com o cartao, todos ficam nele; sem mais nenhum icone, ele fecha.
        if !now.0 {
            if all.is_empty() && self.fly.as_ref().is_some_and(|f| f.tab == Tab::Tray) { self.fly = None; }
            (self.more, self.icons) = (None, all);
            self.version += 1;
            return;
        }
        let tucked = |i: &Icon| self.state.tucked.contains(&i.key);
        self.more = all.iter().any(tucked).then_some(self.open);
        let (behind, front): (Vec<_>, Vec<_>) = all.into_iter().partition(tucked);
        self.icons = if self.open { behind.into_iter().chain(front).collect() } else { front };
        self.version += 1;
    }

    /// As janelas do app da previa. As que ja estavam ficam no lugar; sem nenhuma, a previa fecha.
    fn look_peek(&mut self) {
        let mut wins = self.peek.hover.open.as_ref().and_then(|o| self.running.iter().find(|r| r.key == o.key)).map(|r| r.windows.clone()).unwrap_or_default();
        // A lista vem na ordem de uso; aqui cada janela fica sempre no mesmo lugar.
        wins.sort_by_key(|h| h.0 as isize);
        let k = &mut self.peek;
        // So fecha a que esta aberta: a espera do mouse por outra continua contando.
        if wins.is_empty() { if k.hover.open.is_some() { k.hover.shut(); } k.wins.clear(); k.thumbs.clear(); return; }
        k.wins.retain(|w| wins.iter().any(|h| h.0 as isize == w.h));
        for h in wins { if !k.wins.iter().any(|w| w.h == h.0 as isize) { k.wins.push(previa::Win { h: h.0 as isize, title: String::new(), min: false }); } }
        for w in &mut k.wins { let h = HWND(w.h as _); (w.title, w.min) = (title_of(h), unsafe { IsIconic(h).as_bool() }); }
    }
    /// O cartao do botao direito acompanha o app. Sem janelas e sem estar fixado, o app saiu da barra: o cartao fecha.
    fn look_card(&mut self) {
        let Some(c) = self.fly.as_mut().and_then(|o| o.card.as_mut()) else { return };
        let Some(a) = self.apps.iter().chain(&self.inner).find(|a| a.key == c.app.key) else { self.fly = None; return };
        c.grouped = grupos::of(&self.state.groups, &a.target).is_some();
        let mut wins = self.running.iter().find(|r| r.key == a.key).map(|r| r.windows.clone()).unwrap_or_default();
        wins.sort_by_key(|h| h.0 as isize);
        c.wins = wins.into_iter().map(|h| previa::Win { h: h.0 as isize, title: title_of(h), min: unsafe { IsIconic(h).as_bool() } }).collect();
        c.at = self.state.pins.iter().position(|p| p.to_lowercase() == a.key).map(|n| (n, self.state.pins.len()));
        c.front = unsafe { GetForegroundWindow() }.0 as isize;
        c.app = a.clone();
        c.own = self.state.links.get(&crate::atalhos::slug(&a.target)).cloned().unwrap_or_default();
        if c.who > c.own.len() { c.who = 0; }
        c.play = self.source.info.lock().unwrap().music.as_ref().filter(|m| c.flags.play && c.kind == crate::atalhos::Kind::Spotify && m.app.to_lowercase().contains("spotify")).map(|m| m.playing);
        c.scroll(0);
    }
    /// Pede a lista de atalhos que o app entrega ao Windows; a da ultima vez aparece enquanto isso.
    fn ask_tasks(&mut self) {
        let Some(c) = self.fly.as_mut().and_then(|o| o.card.as_mut()).filter(|c| c.flags.tasks) else { return };
        c.tasks = self.tasks.get(&c.app.key).cloned().unwrap_or_default();
        let run = self.running.iter().find(|r| r.key == c.app.key);
        let mut ids: Vec<String> = run.and_then(|r| r.windows.first()).and_then(|h| app_id(*h)).into_iter().collect();
        let exe = run.map(|r| r.target.clone()).or_else(|| self.homes.get(&c.app.target).and_then(|h| h.as_ref()).map(|h| h.exe())).unwrap_or_else(|| c.app.target.clone());
        if let Some(i) = exe.strip_prefix("shell:AppsFolder\\") { ids.push(i.into()); }
        self.asked = Some((c.app.key.clone(), crate::atalhos::start(ids, exe)));
    }
    fn take_tasks(&mut self) {
        let Some((key, v)) = self.asked.as_ref().and_then(|(k, rx)| Some((k.clone(), rx.try_recv().ok()?))) else { return };
        self.asked = None;
        if let Some(c) = self.fly.as_mut().and_then(|o| o.card.as_mut()).filter(|c| c.app.key == key) { c.tasks = v.clone(); }
        self.tasks.insert(key, v);
    }
    /// Abre a conversa com o texto. Com o telefone errado, o painel, para corrigir.
    fn send_quick(&mut self) {
        let Some(o) = self.fly.take() else { return };
        let Some(c) = o.card else { return };
        match c.message(&o.clips.field.text) { Some(u) => go(&c, &u), None => open_panel("apps") }
    }
    /// Abre, troca ou fecha a previa conforme o mouse.
    fn watch_peek(&mut self, d: &Desk, c: POINT, full: Option<HMONITOR>) {
        if !d.bar.on || !d.peek.on { return; }
        let mut over = None;
        if self.menu.is_none() && self.fly.is_none() && self.drag.is_none() && !self.carry.as_ref().is_some_and(|g| g.on) {
            for b in &self.bodies {
                let What::Bar(mon) = b.what else { continue };
                if full.is_some_and(|f| f.0 as isize == mon) || !b.shown || !b.cap.whole() || unsafe { !PtInRect(&b.seat, c).as_bool() || WindowFromPoint(c) != b.hwnd } { continue; }
                if let Some((a, Hit::App(k))) = b.hit(b.local(c)) {
                    if self.running.iter().any(|r| r.key == *k) { over = Some(Spot { key: k.clone(), mon, x: b.rect.left + ((a.x + a.w / 2.0) * b.scale) as i32 }); }
                }
            }
        }
        // O vao entre a barra e a previa conta como dentro dela.
        let keep = self.menu.is_none() && self.fly.is_none() && self.bodies.iter().find(|b| b.what == What::Peek && b.shown).is_some_and(|b| {
            let g = (d.bar_at(self.peek.hover.open.as_ref().map_or(0, |o| o.mon)).gap.max(6.0) * b.scale) as i32 + 2;
            unsafe { PtInRect(&RECT { left: b.rect.left, right: b.rect.right, top: b.rect.top - g, bottom: b.rect.bottom + g }, c).as_bool() }
        });
        if self.menu.is_some() || self.fly.is_some() { self.peek.hover.shut(); }
        let was = self.peek.hover.open.clone();
        self.peek.hover.step(over, keep, Instant::now(), Duration::from_millis(d.peek.delay as u64));
        if was != self.peek.hover.open {
            if was.map(|w| w.key) != self.peek.hover.open.as_ref().map(|o| o.key.clone()) { self.peek.wins.clear(); }
            self.look_peek();
            self.arrange(d);
        } else if was.is_none() && !self.peek.wins.is_empty() { self.look_peek(); }
    }
    /// O Alt + Tab: o que foi pedido no teclado, o mouse por cima e a hora de aparecer.
    fn watch_swap(&mut self, d: &Desk, c: POINT) {
        use crate::guarda::Turn;
        for t in crate::guarda::turns() {
            match t {
                Turn::Step(by) => {
                    if self.trade.is_none() { self.open_swap(d, c); }
                    if let Some(t) = &mut self.trade { t.sel = troca::turn(t.sel, by, t.all.len()); }
                }
                Turn::Move(dx, dy) => if let Some(t) = &mut self.trade { t.sel = troca::step(&t.cards, t.sel, dx, dy, t.all.len()); },
                Turn::Shut => if let Some(h) = self.trade.as_ref().and_then(|t| t.all.get(t.sel)).map(|o| o.win.h) { unsafe { let _ = PostMessageW(HWND(h as _), WM_CLOSE, WPARAM(0), LPARAM(0)); } },
                Turn::Cancel => self.end_swap(None),
                Turn::Done => { let h = self.trade.as_ref().and_then(|t| t.all.get(t.sel)).map(|o| o.win.h); self.end_swap(h); }
            }
        }
        let Some(t) = &mut self.trade else { return };
        // O Alt solto sem aviso (uma janela com mais privilegio na frente): fecha sem trocar.
        if unsafe { GetAsyncKeyState(VK_MENU.0 as i32) } >= 0 && t.born.elapsed() > Duration::from_millis(400) { return self.end_swap(None); }
        // As que fecharam saem da lista.
        let gone = |o: &troca::One| unsafe { !IsWindow(HWND(o.win.h as _)).as_bool() || !IsWindowVisible(HWND(o.win.h as _)).as_bool() };
        if t.all.iter().any(gone) {
            let keep = t.all.get(t.sel).map(|o| o.win.h);
            t.all.retain(|o| !gone(o));
            if t.all.is_empty() { return self.end_swap(None); }
            t.sel = t.all.iter().position(|o| Some(o.win.h) == keep).unwrap_or(t.sel.min(t.all.len() - 1));
        }
        if !t.shown && t.born.elapsed() >= Duration::from_millis(d.swap.delay as u64) { t.shown = true; t.mouse = Some(c); }
        if t.shown && t.mouse.is_some_and(|m| m != c) {
            t.mouse = Some(c);
            if let Some(b) = self.bodies.iter().find(|b| b.what == What::Swap && b.shown && unsafe { PtInRect(&b.rect, c).as_bool() }) {
                let at = ((c.x - b.rect.left) as f32 / b.scale, (c.y - b.rect.top) as f32 / b.scale);
                if let Some(i) = t.cards.iter().find(|x| x.1.all.has(at)).map(|x| x.0) { t.sel = i; }
            }
        }
        if t.shown { self.arrange_swap(d); }
    }
    fn open_swap(&mut self, d: &Desk, c: POINT) {
        let front = unsafe { GetForegroundWindow() };
        let mon = unsafe { if d.swap.mouse || front.is_invalid() { MonitorFromPoint(c, MONITOR_DEFAULTTONEAREST) } else { MonitorFromWindow(front, MONITOR_DEFAULTTONEAREST) } };
        troca::seen(&mut self.recent, front.0 as isize);
        let mut all: Vec<isize> = task_windows().into_iter().filter(|h| !d.swap.here || unsafe { MonitorFromWindow(*h, MONITOR_DEFAULTTONEAREST) } == mon).map(|h| h.0 as isize).collect();
        self.recent.retain(|h| all.contains(h) || unsafe { IsWindow(HWND(*h as _)).as_bool() });
        troca::order(&mut all, &self.recent);
        // Uma janela aberta agora ainda pode nao estar na lista dos apps.
        self.look_apps(front);
        let all: Vec<troca::One> = all.into_iter().map(|h| {
            let w = HWND(h as _);
            let app = self.running.iter().find(|r| r.windows.contains(&w)).map(|r| r.target.clone()).unwrap_or_default();
            troca::One { win: previa::Win { h, title: title_of(w), min: unsafe { IsIconic(w).as_bool() } }, name: app.rsplit('\\').next().unwrap_or("").trim_end_matches(".exe").into(), app }
        }).collect();
        if all.is_empty() { return; }
        // Com a area de trabalho na frente, a primeira da lista ja e outra janela: o primeiro passo cai nela.
        let sel = if all[0].win.h == front.0 as isize { 0 } else { all.len() - 1 };
        (self.menu, self.fly) = (None, None);
        self.peek.hover.shut();
        self.hide_peek();
        self.trade = Some(Trade { all, sel, mon: mon.0 as isize, born: Instant::now(), shown: false, cards: Vec::new(), thumbs: Default::default(), mouse: None });
    }
    fn arrange_swap(&mut self, d: &Desk) {
        let skin = self.swap_skin(d).clone();
        let (Some(t), Some(b)) = (&mut self.trade, self.bodies.iter_mut().find(|b| b.what == What::Swap)) else { return };
        let Some(mi) = monitors().into_iter().find(|x| x.0.0 as isize == t.mon) else { return };
        let (k, r) = (dpi(mi.0), mi.1.rcMonitor);
        b.scale = k;
        let room = ((r.right - r.left) as f32 / k * 0.9, (r.bottom - r.top) as f32 / k * 0.86);
        let aspects: Vec<f32> = t.all.iter().map(|o| previa::aspect(HWND(o.win.h as _))).collect();
        let (cards, size) = troca::layout(&d.swap, &aspects, t.sel, room);
        let (w, h) = ((size.0 * k).round() as i32, (size.1 * k).round() as i32);
        let _ = b.fit(((r.left + r.right - w) / 2, (r.top + r.bottom - h) / 2), (w, h), skin.radius.min(28.0), skin.blur);
        t.thumbs.place(b.hwnd, k, &cards.iter().filter(|c| c.1.pic.w > 0.0).map(|c| (t.all[c.0].win.h, c.1.pic)).collect::<Vec<_>>());
        t.cards = cards;
    }
    /// Fecha a troca, e traz a janela escolhida.
    fn end_swap(&mut self, to: Option<isize>) {
        if self.trade.take().is_none() { return; }
        if let Some(b) = self.bodies.iter_mut().find(|b| b.what == What::Swap && b.shown) { unsafe { let _ = ShowWindow(b.hwnd, SW_HIDE); } b.shown = false; }
        let Some(h) = to.map(|h| HWND(h as _)) else { return };
        unsafe { restore(h); to_front(h); }
        troca::seen(&mut self.recent, h.0 as isize);
    }
    fn swap_event(&mut self, m: u32, w: usize, hit: Option<Hit>) {
        match (m, hit) {
            (WM_LBUTTONUP, Some(Hit::Window(h))) => self.end_swap(Some(h)),
            (WM_LBUTTONUP, Some(Hit::Shut(h))) | (WM_MBUTTONUP, Some(Hit::Window(h) | Hit::Shut(h))) => unsafe { let _ = PostMessageW(HWND(h as _), WM_CLOSE, WPARAM(0), LPARAM(0)); },
            (WM_MOUSEWHEEL, _) => if let Some(t) = &mut self.trade { t.sel = troca::turn(t.sel, -((w >> 16) as i16 as i32).signum(), t.all.len()); },
            _ => {}
        }
    }
    /// O aviso do que acabou de mudar, e a hora de ele sair.
    fn watch_sign(&mut self, d: &Desk, i: &dados::Info, c: POINT, full: Option<HMONITOR>) {
        let now = Instant::now();
        let o = if d.osd.on { d.osd.clone() } else { Osd { volume: false, light: false, music: false, files: false, ..d.osd.clone() } };
        let new = self.watch.look(i, &o, now);
        self.count_notices(i);
        let post = self.post.take();
        if !d.bar.on { self.sign = None; return; }
        // Com um cartao aberto que ja mostra isso, o aviso seria repetido.
        let shown = |w: Show| self.fly.as_ref().is_some_and(|f| f.tab == Tab::Hub && !matches!(w, Show::App | Show::Undo | Show::Phase) || matches!((w, f.tab), (Show::Volume | Show::App, Tab::Volume) | (Show::Light(_), Tab::Light) | (Show::Player | Show::Music, Tab::Music) | (Show::Player, Tab::Volume)));
        let hushed = d.focus.mute && self.working();
        let ok = |w: &Show| match w { Show::App => d.handy.wheel, Show::Undo => d.handy.undo, Show::Music | Show::File => !hushed && self.sign.is_none_or(|s| s.what != Show::Undo), _ => true };
        let mut put = false;
        if let Some(w) = post.or(new).filter(|w| !shown(*w) && ok(w)) {
            let bars: Vec<(isize, RECT, bool)> = self.bodies.iter().filter_map(|b| match b.what { What::Bar(m) => Some((m, b.rect, b.shown && b.cap.p < 0.5)), _ => None }).collect();
            let here = unsafe { MonitorFromPoint(c, MONITOR_DEFAULTTONEAREST) }.0 as isize;
            let own = matches!(w, Show::Undo | Show::Phase);
            // Os avisos da propria barra saem dela, mesmo com o mouse em um monitor sem barra.
            let mon = match w { Show::Light(m) => m, Show::App => self.wheel.0, _ if own => self.fly.as_ref().map(|f| f.mon).or(bars.iter().find(|b| b.0 == here).or(bars.first()).map(|b| b.0)).unwrap_or(here), _ => here };
            let pill = (own || d.osd.pill) && w != Show::App && bars.iter().any(|b| b.0 == mon && b.2);
            let x = match w { Show::App => Some(self.wheel.1), _ if own && !pill => bars.iter().find(|b| b.0 == mon).map(|b| (b.1.left + b.1.right) / 2), _ => None };
            let same = self.sign.filter(|s| s.what == w && s.mon == mon && s.pill == pill);
            // A musica nao toma o lugar do volume que esta sendo mexido.
            if (w != Show::File || pill) && (w != Show::Music || self.sign.is_none_or(|s| matches!(s.what, Show::Music | Show::Focus(_))) || full.is_none() && self.sign.is_some_and(|s| s.last.elapsed() > Duration::from_millis(600))) {
                let moved = same.is_some_and(|s| s.x != x);
                self.sign = Some(Sign { what: w, mon, born: self.sign.filter(|s| s.pill && pill && s.mon == mon).map(|s| s.again(s.what.secs(&d.osd), now)).or(same.map(|s| s.born)).unwrap_or(now), last: now, pill, x });
                put = same.is_none() || moved;
            }
        }
        // A barra abriu, e ja mostra isso.
        if let Some(s) = self.sign.filter(|s| s.pill) { if self.bodies.iter().any(|b| b.what == What::Bar(s.mon) && (b.cap.p > 0.95 || !b.shown)) { self.sign = None; } }
        // Com o mouse em cima, o que tem um botao espera pelo clique.
        let over = self.on_sign(c);
        if let Some(s) = self.sign.as_mut().filter(|s| over && matches!(s.what, Show::File | Show::Undo | Show::Phase)) { s.last = now; }
        if let Some(s) = self.sign.filter(|s| s.fade(s.what.secs(&d.osd), now).is_none()) {
            self.sign = None;
            // Visto o aviso de fim, a barra volta ao normal.
            if s.what == Show::Phase && self.fly.is_none() && self.focus.as_ref().is_some_and(|f| f.done) { self.focus = None; self.version += 1; }
        }
        put |= self.perch(d, over, c);
        if put { self.arrange(d); if let Some(b) = self.bodies.iter_mut().find(|b| b.what == What::Toast) { b.drawn = 0; } }
    }
    /// O mouse esta no aviso.
    fn on_sign(&self, c: POINT) -> bool { self.sign.is_some() && self.bodies.iter().any(|b| b.what == What::Toast && b.shown && unsafe { PtInRect(&b.rect, c) }.as_bool()) }
    /// O tempo do foco na capsula: fica enquanto ela estiver recolhida, cede o lugar aos outros avisos e se abre com o mouse. Devolve se mudou de tamanho.
    fn perch(&mut self, d: &Desk, over: bool, c: POINT) -> bool {
        let now = Instant::now();
        let dt = (now - std::mem::replace(&mut self.perch.1, now)).as_secs_f32().min(0.1);
        let mine = self.sign.filter(|s| matches!(s.what, Show::Focus(_)));
        if !d.focus.pill || !self.focus.as_ref().is_some_and(|f| !f.done) {
            // Acabou: volta para a capsula sem esperar.
            if let (Some(s), Some(t)) = (self.sign.as_mut().filter(|_| mine.is_some()), now.checked_sub(Duration::from_secs(1))) { s.last = s.last.min(t); }
            return false;
        }
        if self.sign.is_some() && mine.is_none() { self.perch.0 = 0.0; return false; }
        let here = unsafe { MonitorFromPoint(c, MONITOR_DEFAULTTONEAREST) }.0 as isize;
        let caps: Vec<isize> = self.bodies.iter().filter_map(|b| match b.what { What::Bar(m) if b.shown && b.cap.p < if mine.is_some_and(|s| s.mon == m) { 0.95 } else { 0.05 } => Some(m), _ => None }).collect();
        let Some(mon) = mine.map(|s| s.mon).filter(|m| caps.contains(m)).or(caps.iter().find(|m| **m == here).or(caps.first()).copied()) else { self.perch.0 = 0.0; if mine.is_some() { self.sign = None; } return false };
        let to = if over && mine.is_some() { 1.0 } else { 0.0 };
        let p = &mut self.perch.0;
        *p = if moves() { (*p + (to - *p).clamp(-dt * 6.0, dt * 6.0)).clamp(0.0, 1.0) } else { to };
        let what = Show::Focus((*p * 10.0).round() as u8);
        let born = mine.filter(|s| s.mon == mon).map_or(now, |s| s.born);
        self.sign = Some(Sign { what, mon, born, last: now, pill: true, x: None });
        mine.is_none_or(|s| s.what != what || s.mon != mon)
    }
    /// Os avisos dos programas que chegam durante o foco: no fim, a pessoa sabe quantos a esperam.
    fn count_notices(&mut self, i: &dados::Info) {
        if !self.working() { return; }
        let Some(all) = &i.notices else { return };
        let fresh = self.kept.0.is_some();
        let seen = self.kept.0.get_or_insert_default();
        for n in all.iter() { if !seen.contains(&n.id) { seen.push(n.id); self.kept.1 += fresh as u32; } }
    }
    /// Oferece a volta do que acabou de sair.
    fn offer(&mut self, back: Back, say: &str) { (self.back, self.post, self.say) = (Some(back), Some(Show::Undo), (crate::idioma::tr(say).into(), String::new())); }
    fn undo(&mut self, paths: &Paths) {
        self.sign = None;
        match self.back.take() {
            Some(Back::Pins(pins, groups)) => { self.fresh(paths); (self.state.pins, self.state.groups) = (pins, groups); self.save(paths); self.look_apps(unsafe { GetForegroundWindow() }); }
            Some(Back::Clips) => if let Some(c) = &self.copies { c.undo(); },
            Some(Back::Look) => { let r = paths.edit(|c| crate::tema::undo(paths, c).is_ok()); if let (Ok(c), Some(o)) = (r, &mut self.fly) { let from = o.quick.from; o.quick = crate::rapido::Look { from, ..crate::rapido::Look::new(paths, &c.desk) }; } }
            None => {}
        }
    }
    /// Um botao do foco, no cartao ou na capsula.
    fn focus_do(&mut self, a: foco::Do, d: &Desk, paths: &Paths) {
        use foco::Do;
        let now = Instant::now();
        match (a, &mut self.focus) {
            (Do::Start(n), f) => { let c = foco::Clock::new(n, now); *f = Some(if d.focus.cycle { c.cycle(d.focus.pause, d.focus.rounds) } else { c }); self.kept = (None, 0); }
            (Do::Pause, Some(f)) => f.pause(now),
            (Do::More, Some(f)) => f.more(),
            (Do::Stop, f) => if f.take().is_some_and(|f| f.done) { self.fly = None; },
            (Do::Cycle, _) => { let _ = paths.edit(|c| { c.desk.focus.cycle = !c.desk.focus.cycle; true }); }
            _ => {}
        }
        self.version += 1;
    }
    /// A roda do mouse em um app da barra: so o som dele, com o aviso em cima do icone.
    fn wheel_app(&mut self, key: &str, mon: isize, x: i32, by: f32) {
        let Some(target) = self.running.iter().find(|r| r.key == key).map(|r| r.target.clone()) else { return };
        self.peek.hover.mute(key);
        self.look_peek();
        self.hide_peek();
        self.wheel = (mon, x);
        self.source.turn_app(&target, by * 0.05);
    }
    /// Ja: o menu do botao direito para o desenho ate fechar.
    fn hide_peek(&mut self) { if let Some(b) = self.bodies.iter_mut().find(|b| b.what == What::Peek && b.shown) { unsafe { let _ = ShowWindow(b.hwnd, SW_HIDE); } b.shown = false; } }
    fn peek_event(&mut self, m: u32, hit: Option<Hit>) {
        match (m, hit) {
            (WM_LBUTTONUP, Some(Hit::Window(h))) => { self.peek.hover.shut(); show(HWND(h as _)); }
            (WM_LBUTTONUP, Some(Hit::Shut(h))) | (WM_MBUTTONUP, Some(Hit::Window(h) | Hit::Shut(h))) => unsafe { let _ = PostMessageW(HWND(h as _), WM_CLOSE, WPARAM(0), LPARAM(0)); },
            _ => {}
        }
    }

    /// Tamanho e lugar de cada janela.
    fn arrange(&mut self, d: &Desk) {
        let glass = self.fly_skin(d);
        // Ligar a barra e a hora em que o WinRust esta mais ocupado: se ele nao atendeu nos primeiros segundos, tenta de novo, cada vez mais espacado.
        let late = Instant::now() >= self.again.0;
        if late { self.again = (Instant::now() + Duration::from_secs(self.again.1), (self.again.1 * 2).min(60)); }
        self.reclaim(d);
        let redock = self.dock.elapsed() < Duration::from_secs(4);
        let mut strips: HashMap<isize, RECT> = HashMap::new();
        let info = self.info();
        // Onde cada barra esta, para o que se encosta na capsula.
        let caps: Vec<(isize, RECT, RECT, f32)> = self.bodies.iter().filter_map(|b| match b.what { What::Bar(m) => Some((m, b.rect, b.mon, b.scale)), _ => None }).collect();
        // Um cartao aberto fica entre a barra e o aviso.
        let card = self.fly.as_ref().and_then(|f| self.bodies.iter().find(|b| b.what == What::Fly && b.shown).map(|b| (f.mon, b.rect)));
        for b in &mut self.bodies {
            let (pos, size, radius, blur) = match b.what {
                What::Bar(m) => {
                    let Some(mi) = monitors().into_iter().find(|x| x.0.0 as isize == m) else { continue };
                    b.scale = dpi(mi.0);
                    let (k, bar, r) = (b.scale, d.bar_at(m), mi.1.rcMonitor);
                    let (gap, h) = ((bar.gap * k) as i32, (bar.height * k).round() as i32);
                    // Com outra barra na beirada (a do Windows, se nao foi recolhida), a capsula fica ao lado dela.
                    b.mon = mi.1.rcWork;
                    let mut strip = mi.1.rcWork;
                    if holds(bar) {
                        if redock || late && !b.docked { b.strip = bandeja::aside(|| dock(b, bar.top, r, h + gap)); }
                        if b.docked { strip = b.strip; }
                    }
                    if !b.docked || !holds(bar) {
                        if b.docked { unsafe { SHAppBarMessage(ABM_REMOVE, &mut appbar(b.hwnd)); } b.docked = false; }
                        if bar.top { strip.bottom = strip.top + h + gap } else { strip.top = strip.bottom - h - gap }
                        b.strip = strip;
                    }
                    strips.insert(m, strip);
                    let full = (r.right - r.left - 2 * gap) as f32 / k;
                    // A largura escolhida e a minima: com mais apps, a barra cresce em vez de cortar.
                    let wide = {
                        let v = View { info: &info, now: dados::now(), apps: &self.apps, title: &self.title, cursor: None, tray: &self.icons, more: self.more, mon: m, focus: self.focus.as_ref().map(|f| f.shown(Instant::now())), plan: (false, 5), rise: 1.0, hold: None };
                        desenho::bar_width(&mut self.pen, bar, &v).max(full * bar.width.min(100) as f32 / 100.0).min(full)
                    };
                    let wd = (wide * k).round() as i32;
                    ((r.left + (r.right - r.left - wd) / 2, if bar.top { strip.top + gap } else { strip.bottom - gap - h }), (wd, h), bar.skin.radius, bar.skin.blur)
                }
                What::Menu => {
                    let Some(o) = &self.menu else { continue };
                    let (Some(mi), Some(strip)) = (monitors().into_iter().find(|x| x.0.0 as isize == o.mon), strips.get(&o.mon)) else { continue };
                    let side = d.bar_at(o.mon);
                    let (k, r, m) = (dpi(mi.0), mi.1.rcMonitor, &d.menu);
                    b.scale = k;
                    let gap = (side.gap.max(6.0) * k) as i32;
                    let room = if side.top { r.bottom - strip.bottom } else { strip.top - r.top } - 2 * gap;
                    let (wd, h) = (((m.width * k) as i32).min(r.right - r.left - 2 * gap), ((m.height * k) as i32).min(room));
                    let x = (o.x - (20.0 * k) as i32).min(r.right - gap - wd).max(r.left + gap);
                    ((x, if side.top { strip.bottom + gap } else { strip.top - gap - h }), (wd, h), m.skin.radius, m.skin.blur)
                }
                What::Peek => {
                    let Some(o) = &self.peek.hover.open else { continue };
                    let (Some(mi), Some(strip)) = (monitors().into_iter().find(|x| x.0.0 as isize == o.mon), strips.get(&o.mon)) else { continue };
                    let side = d.bar_at(o.mon);
                    let (k, r, skin) = (dpi(mi.0), mi.1.rcMonitor, if d.peek.same { &side.skin } else { &d.peek.skin });
                    b.scale = k;
                    let gap = (side.gap.max(6.0) * k) as i32;
                    let room = if side.top { r.bottom - strip.bottom } else { strip.top - r.top } - 2 * gap;
                    let aspects: Vec<f32> = self.peek.wins.iter().map(|w| previa::aspect(HWND(w.h as _))).collect();
                    let (cards, size) = previa::cards(&aspects, &d.peek, ((r.right - r.left - 2 * gap) as f32 / k, room as f32 / k));
                    let (wd, h) = ((size.0 * k).round() as i32, (size.1 * k).round() as i32);
                    let x = (o.x - wd / 2).min(r.right - gap - wd).max(r.left + gap);
                    let want: Vec<(isize, desenho::Area)> = self.peek.wins.iter().zip(&cards).map(|(w, c)| (w.h, c.pic)).collect();
                    self.peek.thumbs.place(b.hwnd, k, &want);
                    self.peek.cards = cards;
                    ((x, if side.top { strip.bottom + gap } else { strip.top - gap - h }), (wd, h), skin.radius.min(24.0), skin.blur)
                }
                // A troca se arruma sozinha, a cada passo.
                What::Swap => continue,
                // Segue o mouse, quadro a quadro.
                What::Hand => continue,
                What::Wave(m) => {
                    let Some((_, bar, mon, k)) = caps.iter().find(|x| x.0 == m).copied() else { continue };
                    b.scale = k;
                    let top = d.bar_at(m).top;
                    let far = if top { bar.bottom - mon.top } else { mon.bottom - bar.top };
                    let size = crate::onda::room(birth_scale(d, bar, k), ((bar.right - bar.left) as f32 / k, far as f32 / k));
                    let (w, h) = ((size.0 * k).round() as i32, (size.1 * k).round() as i32);
                    (((bar.left + bar.right - w) / 2, if d.bar_at(m).top { mon.top } else { mon.bottom - h }), (w, h), 0.0, 0.0)
                }
                What::Toast => {
                    let Some(s) = self.sign else { continue };
                    let Some(mi) = monitors().into_iter().find(|x| x.0.0 as isize == s.mon) else { continue };
                    let (k, r, size) = (dpi(mi.0) * d.osd.scale.clamp(0.5, 3.0), mi.1.rcWork, sinal::size(s.what, d.osd.tall && !s.pill, s.pill));
                    b.scale = k;
                    let mut room = r;
                    if let Some(x) = strips.get(&s.mon) { if d.bar_at(s.mon).top { room.top = room.top.max(x.bottom); } else { room.bottom = room.bottom.min(x.top); } }
                    let wh = ((size.0 * k).round() as i32, (size.1 * k).round() as i32);
                    let skin = if d.osd.same { &d.bar_at(s.mon).skin } else { &d.osd.skin };
                    let pill = caps.iter().find(|x| x.0 == s.mon).filter(|_| s.pill);
                    if let Some((_, bar, mon, kb)) = pill {
                        let (gap, top) = ((crate::onda::GAP * kb).round() as i32, d.bar_at(s.mon).top);
                        let x = ((bar.left + bar.right - wh.0) / 2).min(mon.right - wh.0).max(mon.left);
                        ((x, if top { mon.top + gap } else { mon.bottom - gap - wh.1 }), wh, size.1 / 2.0, skin.blur)
                    } else if let Some(x) = s.x {
                        let (side, all) = (d.bar_at(s.mon), mi.1.rcMonitor);
                        let gap = (side.gap.max(6.0) * dpi(mi.0)) as i32;
                        let card = card.filter(|c| c.0 == s.mon).map(|c| c.1);
                        let x = card.map_or(x, |c| (c.left + c.right) / 2);
                        let y = if side.top { card.map_or(room.top, |c| c.bottom) + gap } else { card.map_or(room.bottom, |c| c.top) - gap - wh.1 };
                        let round = if matches!(s.what, Show::App) { skin.radius } else { size.1 };
                        (((x - wh.0 / 2).min(all.right - gap - wh.0).max(all.left + gap), y.min(all.bottom - gap - wh.1).max(all.top + gap)), wh, round.min(size.1 / 2.0), skin.blur)
                    } else { (sinal::spot(d.osd.place, (room.left, room.top, room.right - room.left, room.bottom - room.top), wh, (24.0 * k) as i32), wh, skin.radius.min(size.0 / 2.0).min(size.1 / 2.0), skin.blur) }
                }
                What::Fly => {
                    let Some(o) = &self.fly else { continue };
                    let (Some(mi), Some(strip)) = (monitors().into_iter().find(|x| x.0.0 as isize == o.mon), strips.get(&o.mon)) else { continue };
                    let side = d.bar_at(o.mon);
                    let (k, r, s) = (dpi(mi.0), mi.1.rcMonitor, o.size(d, &info));
                    let gap = (side.gap.max(6.0) * k) as i32;
                    // Blocos demais para o monitor: a central encolhe inteira.
                    let room = (if side.top { r.bottom - strip.bottom } else { strip.top - r.top } - 2 * gap) as f32;
                    let k = k.min(room / s.1).min((r.right - r.left - 2 * gap) as f32 / s.0);
                    b.scale = k;
                    let (wd, h) = ((s.0 * k).round() as i32, (s.1 * k).round() as i32);
                    let x = (o.x - wd / 2).min(r.right - gap - wd).max(r.left + gap);
                    ((x, if side.top { strip.bottom + gap } else { strip.top - gap - h }), (wd, h), glass.radius, glass.blur)
                }
                What::Piece(id) => {
                    let Some((n, p)) = d.pieces.iter().enumerate().find(|p| p.1.id == id) else { continue };
                    if self.drag.as_ref().is_some_and(|g| g.0 == b.hwnd.0 as isize) { continue; }
                    let mons = monitors();
                    let (w, h) = p.size();
                    let ok = |q: &(i32, i32)| mons.iter().any(|m| { let r = m.1.rcMonitor; q.0 + 40 > r.left && q.0 < r.right - 20 && q.1 >= r.top - 20 && q.1 < r.bottom - 20 });
                    let pos = self.state.pos.get(&id).copied().filter(ok).unwrap_or_else(|| {
                        // Sem lugar escolhido (ou em um monitor que saiu): em coluna, no canto direito do monitor principal.
                        let Some(m) = mons.iter().find(|m| m.1.dwFlags & MONITORINFOF_PRIMARY != 0) else { return (40, 40) };
                        let (k, r) = (dpi(m.0), m.1.rcWork);
                        let y: f32 = d.pieces[..n].iter().filter(|p| p.on).map(|p| p.size().1 * p.scale + 24.0).sum();
                        let room = ((r.bottom - r.top) as f32 / k - 80.0).max(200.0);
                        ((r.right as f32 - (w * p.scale + 40.0 + (y / room).floor() * 360.0) * k) as i32, (r.top as f32 + (40.0 + y % room) * k) as i32)
                    });
                    let k = unsafe { dpi(MonitorFromPoint(POINT { x: pos.0 + 40, y: pos.1 + 20 }, MONITOR_DEFAULTTONEAREST)) } * p.scale.clamp(0.3, 4.0);
                    b.scale = k;
                    (pos, ((w * k).round() as i32, (h * k).round() as i32), p.skin.radius, p.skin.blur)
                }
            };
            let _ = if let What::Bar(m) = b.what { b.fit_bar(pos, size, d.bar_at(m)) } else { b.fit(pos, size, radius, blur) };
            // A medida nova desfaz o recorte de quem ainda esta crescendo.
            if let (What::Toast, Some(s)) = (&b.what, self.sign.filter(|s| s.pill)) { let g = birth(&s, d); let _ = b.grow(g.0, g.1, d.bar_at(s.mon).top, (120.0 * b.scale, 5.0 * b.scale)); }
        }
    }

    /// Um cartao, o menu ou um widget segura o mouse enquanto o botao esta apertado. Se ele fecha antes de o botao subir, ninguem o solta,
    /// e todos os cliques na barra iriam para uma janela que nao aparece mais.
    fn loosen(&mut self) {
        let c = unsafe { GetCapture() };
        let Some(b) = self.bodies.iter().find(|b| b.hwnd == c && !c.is_invalid()) else { self.stuck = None; return };
        let gone = !b.shown || match b.what { What::Fly => self.fly.is_none(), What::Menu => self.menu.is_none(), _ => false };
        let down = [VK_LBUTTON, VK_RBUTTON].into_iter().any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0);
        if down && !gone { self.stuck = None; return; }
        // Com a janela a mostra, o aviso de que o botao subiu ainda pode estar a caminho.
        if free(gone, self.stuck.get_or_insert_with(Instant::now).elapsed()) { unsafe { let _ = ReleaseCapture(); } self.stuck = None; }
    }
    /// O lugar em que a barra aparece: a janela dela vai um pouco alem, para pegar os cliques na folga.
    pub fn drawn(&self, h: HWND) -> Option<RECT> { self.bodies.iter().find(|b| b.hwnd == h && matches!(b.what, What::Bar(_))).map(|b| b.rect) }
    /// Quem esta virando capsula fica sem os efeitos em volta ate abrir de novo.
    pub fn folded(&self, h: HWND) -> bool { self.bodies.iter().any(|b| b.hwnd == h && (!b.cap.whole() || b.what == What::Toast && b.popped < 1.0 && self.sign.is_some_and(|s| s.pill))) }
    /// Alguma capsula a vista reage ao som. A barra aberta sobre uma janela maximizada tambem ouve: ao se recolher, a onda ja esta la.
    pub fn listens(&self, d: &Desk) -> bool { self.bodies.iter().any(|b| matches!(b.what, What::Bar(m) if b.shown && (!b.cap.whole() || self.maxed.contains(&m)) && d.bar_at(m).pill && d.bar_at(m).wave > 0 && !self.deaf.contains(&m))) && moves() }
    /// A capsula esta se mexendo com o som.
    pub fn loud(&self) -> bool { self.ear.loud > 0.0 && self.bodies.iter().any(|b| matches!(b.what, What::Bar(_)) && b.shown && !b.cap.whole()) }
    /// A capsula de vidro: decide se cada barra abre ou se recolhe, e desenha o caminho.
    fn fold(&mut self, d: &Desk, c: POINT) {
        let dt = self.folds.elapsed().as_secs_f32();
        self.folds = Instant::now();
        let (typed, press) = (crate::guarda::typed(), held());
        let busy = [self.menu.as_ref().map(|o| o.mon), self.fly.as_ref().map(|o| o.mon), self.peek.hover.open.as_ref().map(|o| o.mon), self.carry.as_ref().filter(|g| g.on).map(|g| g.mon)];
        let mut calm = None;
        // Com o mouse em um aviso que tem botoes, a barra nao se abre por cima dele. Encostar na beirada da tela ainda abre.
        let held_by = self.sign.filter(|s| s.pill && matches!(s.what, Show::Focus(_) | Show::Undo | Show::Phase | Show::File) && self.on_sign(c)).map(|s| s.mon);
        self.ear.step(if self.listens(d) { crate::pulso::bands() } else { [0.0; 8] }, dt);
        for b in &mut self.bodies {
            let What::Bar(m) = b.what else { continue };
            let side = d.bar_at(m);
            let has = |r: RECT| unsafe { PtInRect(&r, c) }.as_bool();
            let near = capsula::zone(b.rect, b.mon, side.top, b.scale);
            // Do lado da beirada, o vao tambem e da barra.
            let room = RECT { top: if side.top { b.mon.top } else { b.rect.top }, bottom: if side.top { b.rect.bottom } else { b.mon.bottom }, ..b.rect };
            let was = (b.cap.p, b.cap.glow, b.hush);
            let s = Seen { on: side.pill && self.maxed.contains(&m), zone: has(near) && held_by != Some(m), over: b.cap.p > 0.5 && has(room), hold: busy.contains(&Some(m)), typed, press };
            b.cap.step(s, dt, *calm.get_or_insert_with(|| !moves()));
            b.hush = if self.sign.is_some_and(|s| s.pill && s.mon == m) { 1.0 } else if side.wave > 0 { self.ear.loud } else { 0.0 };
            if was != (b.cap.p, b.cap.glow, b.hush) { let _ = b.morph(side); }
        }
    }

    /// Um quadro: trata os cliques e redesenha so o que mudou.
    pub fn frame(&mut self, d: &Desk, paths: &Paths, cursor: POINT, full: Option<HMONITOR>, taken: &[isize]) -> Result<()> {
        for (h, m, w, l) in EVENTS.with_borrow_mut(std::mem::take) { self.event(h, m, w, l, d, paths); }
        self.loosen();
        self.watch_focus(d, full);
        self.hush.set(d.focus.mute && self.working());
        self.deaf = taken.to_vec();
        let calm = self.calm(d);
        let d = calm.as_ref().unwrap_or(d);
        self.dragging(d, paths, cursor);
        self.carrying(d, cursor);
        self.pulling(d, cursor);
        self.watch_menu(d);
        if crate::guarda::pressed() { self.key_menu(d); }
        self.watch_fly(d, paths, cursor, full);
        self.watch_paste();
        if self.copies.as_ref().is_some_and(|c| c.asked()) && full.is_none() { if self.fly.take().is_none_or(|f| f.tab != Tab::Clips) { self.call(Tab::Clips, d); } }
        self.source.deep(self.fly.as_ref().is_some_and(|f| f.tab == Tab::Volume));
        self.watch_swap(d, cursor);
        self.watch_peek(d, cursor, full);
        self.fold(d, cursor);
        let glass = self.fly_skin(d);
        let apps = menu::apps();
        if let Some(o) = &mut self.menu {
            if o.field.text.is_empty() { o.only = Only::All; }
            busca::follow(&o.field.text, &d.menu);
            let f = busca::found();
            if f.n != o.found.n { o.take(&d.menu, apps.as_ref().map(|a| a.as_slice()), &self.state, f); }
        }
        self.look_tray(d);
        let (mut spots, mut over) = (Vec::new(), None);
        let info = self.info();
        self.watch_sign(d, &info, cursor, full);
        let now = dados::now();
        let focus = self.focus.as_ref().map(|f| f.shown(Instant::now()));
        self.look_shades(&info, paths);
        // Os blocos deslizam ate o lugar; o que esta na mao segue o mouse.
        let (mut spots_hub, mut lift, mut hub, mut edit) = (Vec::new(), None, None, false);
        if let (Some(o), Some(b)) = (&mut self.fly, self.bodies.iter().find(|b| b.what == What::Fly)) {
            if o.tiles.as_ref().is_some_and(|t| *t == d.hub.tiles) { o.tiles = None; }
            edit = o.edit;
            if o.tab == Tab::Clips { o.clips.keep = d.clips.keep; copias::follow(&self.pen, &glass, &mut o.clips.field); o.clips.caret = o.blink.elapsed().as_millis() / 500 % 2 == 0; }
            if o.card.as_ref().is_some_and(|c| c.quick()) { cartao::follow(&self.pen, &glass, &mut o.clips.field); o.clips.caret = o.focused && o.blink.elapsed().as_millis() / 500 % 2 == 0; }
            if o.tab == Tab::Group && o.edit { let n = o.group.as_ref().map_or(0, |g| g.1.len()); grupos::follow(&self.pen, &glass, &mut o.clips.field, n); o.clips.caret = o.blink.elapsed().as_millis() / 500 % 2 == 0; }
            if o.tab == Tab::Hub {
                let h = o.hub(d).into_owned();
                let (goal, (_, tall)) = crate::central::places(&h, &info);
                // Com a barra embaixo, a central cresce para cima: os blocos partem de onde estavam na tela.
                if let Some(old) = o.tall.replace(tall).filter(|t| *t != tall && !d.bar_at(o.mon).top) { for g in &mut o.glide { g.1.y += tall - old; } }
                let k = if d.hub.motion && moves() { 1.0 - (-o.step.elapsed().as_secs_f32() * 16.0).exp() } else { 1.0 };
                crate::central::glide(&mut o.glide, &h, &goal, k);
                spots_hub = goal.iter().zip(&o.glide).map(|(g, a)| (g.0, a.1)).collect();
                if let Some(g) = o.grab.as_ref().filter(|g| g.on) {
                    lift = Some(g.n);
                    let at = ((cursor.x - b.rect.left) as f32 / b.scale - g.off.0, (cursor.y - b.rect.top) as f32 / b.scale - g.off.1);
                    if let Some(i) = goal.iter().position(|s| s.0 == g.n) { (o.glide[i].1.x, o.glide[i].1.y) = at; (spots_hub[i].1.x, spots_hub[i].1.y) = at; }
                }
                hub = Some(h);
            }
            o.step = Instant::now();
        }
        let (peek_skin, swap_skin, toast_skin) = (self.peek_skin(d).clone(), self.swap_skin(d).clone(), if self.resting() { foco::calm(self.toast_skin(d)) } else { self.toast_skin(d).clone() });
        let rest = self.resting();
        let left = self.sign.filter(|s| s.what == Show::Undo).map_or(0.0, |s| 1.0 - s.last.elapsed().as_secs_f32() / s.what.secs(&d.osd));
        let (photos, verse) = (crate::fotos::version(), crate::letra::index(&info));
        // O app na mao, onde os outros estao e o que se le ao lado dele.
        let held = self.carry.as_ref().filter(|g| g.on).and_then(|g| {
            let n = self.apps.iter().position(|a| a.key == g.key)?;
            let seats: Vec<f32> = self.apps.iter().enumerate().map(|(i, a)| g.seats.iter().find(|s| s.0 == a.key).map_or(i as f32, |s| s.1)).collect();
            let into = g.into.as_ref().filter(|_| g.aim.act == Act::Join).and_then(|i| self.apps.iter().position(|a| a.key == i.0));
            Some((g.bar, n, seats, g.aim, g.mon, into))
        });
        let pulled = self.pull.as_ref().filter(|g| g.on).map(|g| (g.app.clone(), g.out, self.fly.as_ref().map_or(0, |f| f.mon)));
        let caps: Vec<(isize, bool, f32, f32)> = self.bodies.iter().filter_map(|b| match b.what { What::Bar(m) => Some((m, b.shown, b.cap.p, b.cap.glow)), _ => None }).collect();
        // O aviso que nasce do desenho do som, e em que ponto do caminho ele esta.
        let born = self.sign.filter(|s| s.pill).map(|s| (s, birth(&s, d)));
        let sizes: Vec<(isize, RECT, RECT, f32, Cap, f32)> = self.bodies.iter().filter_map(|b| match b.what { What::Bar(m) => Some((m, b.rect, b.mon, b.scale, b.cap, b.radius)), _ => None }).collect();
        let child = |m: isize| {
            let (_, r, mon, k, cap, round) = *sizes.iter().find(|b| b.0 == m)?;
            let sign = born.filter(|b| b.0.mon == m).map(|(s, g)| { let (k, z) = (birth_scale(d, r, k), sinal::size(s.what, false, true)); crate::onda::Birth::sign(g, (z.0 * k, z.1 * k)) });
            let gap = if d.bar_at(m).top { r.top - mon.top } else { mon.bottom - r.bottom };
            crate::onda::Birth::open(sign, cap.p, cap.glow, ((r.right - r.left) as f32 / k, (r.bottom - r.top) as f32 / k), gap as f32 / k, round / k)
        };
        // Quanto do som aparece neste monitor: o desenho se abre com a barra e se apaga sobre a borda dela. Com um aviso, ele e a borda, mesmo em silencio.
        let heard = |m: isize| caps.iter().find(|c| c.0 == m && c.1).map_or(0.0, |c| if born.is_some_and(|b| b.0.mon == m) { 1.0 } else { self.ear.loud } * crate::onda::leave(c.2));
        for b in &mut self.bodies {
            let side = d.bar_at(match b.what { What::Bar(m) | What::Wave(m) => m, What::Hand => held.as_ref().map(|g| g.4).or(pulled.as_ref().map(|g| g.2)).unwrap_or(0), What::Fly => self.fly.as_ref().map_or(0, |o| o.mon), _ => 0 });
            unsafe {
                let covered = match b.what { What::Bar(m) => side.tucked || taken.contains(&m), What::Menu => self.menu.is_none(), What::Peek => self.peek.hover.open.is_none(), What::Fly => self.fly.is_none(), What::Swap => !self.trade.as_ref().is_some_and(|t| t.shown && !t.cards.is_empty()), What::Toast => self.sign.is_none_or(|s| !d.osd.full && taken.contains(&s.mon)), What::Hand => held.is_none() && pulled.is_none(), What::Wave(m) => side.wave == 0 || taken.contains(&m) || heard(m) <= 0.0, What::Piece(_) => false };
                if let (What::Toast, Some(s)) = (&b.what, &self.sign) {
                    if let Some((_, g)) = born {
                        // Sem o desenho do som, quem cresce e o risco, e o vidro aparece desde o comeco.
                        let g = if d.bar_at(s.mon).wave > 0 { g } else { (g.0.min(1.0), (g.0 * 5.0).clamp(0.0, 1.0)) };
                        // A barra que se abre toma o lugar do aviso.
                        let g = (g.0, g.1 * (1.0 - caps.iter().find(|c| c.0 == s.mon).map_or(0.0, |c| c.2) * 3.0).clamp(0.0, 1.0));
                        let t = if g == (1.0, 1.0) { 1.0 } else { g.0.min(0.99) };
                        if t != b.popped || t < 1.0 { let _ = b.grow(g.0, g.1, d.bar_at(s.mon).top, (120.0 * b.scale, 5.0 * b.scale)); b.popped = t; }
                    } else {
                        let t = if moves() { s.fade(s.what.secs(&d.osd), Instant::now()).unwrap_or(0.0) } else { 1.0 };
                        if t != b.popped { let _ = b.pop(1.0 - (1.0 - t).powi(3), if s.x.is_some() { d.bar_at(s.mon).top } else { matches!(d.osd.place, 1..=3) }); b.popped = t; }
                    }
                }
                if let (What::Wave(m), false) = (&b.what, covered) { let _ = b.root.SetOpacity(heard(*m)); }
                // Abrir com movimento: cresce um pouco e aparece.
                if let (What::Fly, Some(o)) = (&b.what, &self.fly) {
                    let t = if d.hub.motion && moves() { (o.born.elapsed().as_secs_f32() / 0.18).min(1.0) } else { 1.0 };
                    if t < 1.0 || b.popped != 1.0 { let _ = b.pop(1.0 - (1.0 - t).powi(3), side.top); b.popped = t; }
                }
                if covered == b.shown { let _ = ShowWindow(b.hwnd, if covered { SW_HIDE } else { SW_SHOWNOACTIVATE }); b.shown = !covered; if b.what == What::Menu && !covered { to_front(b.hwnd); } }
                if covered || matches!(b.what, What::Bar(_)) && b.cap.slim() { continue; }
                let inside = b.cap.whole() && PtInRect(&b.seat, cursor).as_bool() && WindowFromPoint(cursor) == b.hwnd;
                let cur = inside.then(|| b.local(cursor));
                let mut s = DefaultHasher::new();
                (self.version, info.ver, now.s, b.size, inside.then_some((cursor.x, cursor.y)), &self.title, &self.apps, focus.map(|f| (f.left, f.paused, f.done, f.rest)), d.focus.cycle, d.focus.pause).hash(&mut s);
                if let (What::Menu, Some(o)) = (&b.what, &self.menu) { (menu::version(), &o.field.text, o.field.caret, o.field.anchor, o.sel, o.drawn.to_bits(), o.grip.is_some(), o.armed.map(|a| a.0), o.blink.elapsed().as_millis() / 500, o.found.n, o.only, o.sure.as_ref().map(|s| s.1)).hash(&mut s); }
                if let (What::Fly, Some(o)) = (&b.what, &self.fly) { (o.tab, o.back, o.months, o.level.map(|l| (l.2, l.0.to_bits())), lift, edit, &o.card, o.focused, o.quick.from, o.quick.worn).hash(&mut s); if let Some(g) = &o.group { (&g.0.name, &g.1).hash(&mut s); } let c = &o.clips; (&c.field.text, c.field.caret, c.field.anchor, c.sel, c.scroll.to_bits(), c.caret, c.kind, c.keep).hash(&mut s); for a in &spots_hub { [a.1.x, a.1.y, a.1.w, a.1.h].map(f32::to_bits).hash(&mut s); } }
                if matches!(b.what, What::Bar(_)) && [&side.left, &side.center, &side.right].iter().any(|l| l.contains(&Module::Espectro)) { crate::pulso::bands().map(|v| (v * 40.0) as u8).hash(&mut s); }
                if matches!(b.what, What::Piece(_) | What::Bar(_)) { verse.hash(&mut s); }
                if matches!(b.what, What::Piece(_)) { photos.hash(&mut s); }
                if let (What::Swap, Some(t)) = (&b.what, &self.trade) { (&t.all, t.sel, t.cards.len()).hash(&mut s); }
                if let What::Wave(m) = b.what {
                    // Virada em borda, ela fica parada.
                    rest.hash(&mut s);
                    let c = child(m);
                    if c.is_none_or(|c| c.grow < 1.0) { self.ear.time.to_bits().hash(&mut s); }
                    c.map(|c| [c.grow, c.seen, c.size.0, c.size.1, c.gap, c.round].map(f32::to_bits)).hash(&mut s);
                }
                b.cap.p.to_bits().hash(&mut s);
                let mine = held.as_ref().filter(|g| g.0 == b.hwnd.0 as isize);
                if let Some(g) = mine { (g.1, g.3, g.5).hash(&mut s); for x in &g.2 { x.to_bits().hash(&mut s); } }
                if let (What::Hand, Some(g)) = (&b.what, &held) { (g.1, g.3.act).hash(&mut s); }
                if let (What::Hand, Some(g)) = (&b.what, &pulled) { g.hash(&mut s); }
                if b.what == What::Toast { (self.sign.map(|s| (s.what, s.pill)), &self.say, (left * 150.0) as i32, rest).hash(&mut s); if self.sign.is_some_and(|s| s.pill && s.what == Show::Music) { crate::pulso::bands().map(|v| (v * 40.0) as u8).hash(&mut s); } }
                if b.what == What::Peek { (&self.peek.wins, self.peek.hover.open.as_ref().map(|o| &o.key)).hash(&mut s); }
                let key = s.finish().max(1);
                if key == b.drawn { b.tray_spots(&mut spots, &mut over, cursor, inside, side.top); continue; }
                b.drawn = key;
                let tex: ID3D11Texture2D = b.swap.GetBuffer(0)?;
                let v = View { info: &info, now, apps: &self.apps, title: &self.title, cursor: cur.filter(|_| mine.is_none()), tray: &self.icons, more: self.more, focus, plan: (d.focus.cycle, d.focus.pause), mon: match b.what { What::Bar(m) => m, _ => self.fly.as_ref().map_or(0, |o| o.mon) }, rise: b.cap.p, hold: mine.map(|g| (g.1, g.2.as_slice(), matches!(g.3.act, Act::Move | Act::Pin), g.5)) };
                let (what, wide, tall) = (&b.what, b.size.0 as f32 / b.scale, b.size.1 as f32 / b.scale);
                (self.pen.calm, self.pen.late) = (true, false);
                if let (What::Menu, Some(o)) = (what, &mut self.menu) {
                    let reach = |s: &str| desenho::menu_reach(&self.pen, &d.menu, s);
                    let (x, total) = (reach(o.field.part(0..o.field.caret)), reach(&o.field.text));
                    o.field.follow(x, total, desenho::menu_field((wide, tall)).w);
                }
                b.hits = self.pen.on(&tex, b.scale, |p| match what {
                    What::Bar(_) => desenho::bar(p, side, wide, &v),
                    What::Wave(m) => { crate::onda::draw(p, side.wave, side.top, &self.ear, if rest && self.sign.is_some_and(|s| s.mon == *m) { &toast_skin } else if d.osd.same || child(*m).is_none() { &side.skin } else { &d.osd.skin }, (wide, tall), child(*m)); Vec::new() }
                    What::Hand if pulled.is_some() => pulled.as_ref().map(|g| desenho::hand(p, &g.0, side.icon, side.top, if g.1 { crate::idioma::tr("Tirar do grupo") } else { "" }, &side.skin)).unwrap_or_default(),
                    What::Hand => held.as_ref().map(|g| desenho::hand(p, &self.apps[g.1], side.icon, side.top, match g.3.act { Act::Pin => crate::idioma::tr("Fixar aqui"), Act::Unpin => crate::idioma::tr("Desafixar"), Act::Join => crate::idioma::tr("Juntar"), _ => "" }, &side.skin)).unwrap_or_default(),
                    What::Menu => self.menu.as_ref().map(|o| desenho::menu(p, &d.menu, (wide, tall), &MenuView { all: apps.as_ref().map(|a| a.as_slice()), state: &self.state, query: &o.field.text, found: &o.found, only: o.only, sure: o.sure.as_ref().map(|s| &s.0), mark: o.field.anchor..o.field.caret, shift: o.field.shift, sel: o.sel, scroll: o.drawn,
                        armed: o.armed.map(|a| a.0), caret: o.blink.elapsed().as_millis() / 500 % 2 == 0, user: &self.user, cursor: cur.filter(|_| o.grip.is_none()), grip: o.grip.is_some() })).unwrap_or_default(),
                    What::Fly => self.fly.as_ref().map(|o| if let Some(c) = &o.card { cartao::draw(p, c, &glass, &v, &o.clips.field, o.focused.then_some(o.clips.caret)) } else if let Some(h) = &hub { crate::central::draw(p, h, &glass, &v, side.h12, o.level.map(|l| (l.2, l.0)), &spots_hub, lift, edit) } else if let Some((g, all)) = &o.group { grupos::draw(p, &glass, &v, g, all, o.edit.then_some((&o.clips.field, o.focused && o.clips.caret))) } else if o.tab == Tab::Quick { crate::rapido::draw(p, d, &glass, &v, &o.quick, o.level.map(|l| (l.2, l.0))) } else { desenho::detail(p, o.tab, &glass, &v, if o.tab == Tab::Focus { d.focus.minutes as i32 } else { o.months }, o.level.map(|l| (l.2, l.0)), o.back, &o.clips) }).unwrap_or_default(),
                    What::Swap => self.trade.as_ref().map(|t| troca::draw(p, &d.swap, &swap_skin, (wide, tall), t, cur)).unwrap_or_default(),
                    What::Toast => self.sign.map(|s| sinal::draw(p, &Osd { tall: d.osd.tall && !s.pill, ..d.osd.clone() }, &toast_skin, s.what, &info, s.pill, &More { focus, say: (&self.say.0, &self.say.1), left, cursor: cur })).unwrap_or_default(),
                    What::Peek => {
                        let app = self.peek.hover.open.as_ref().and_then(|o| self.apps.iter().find(|a| a.key == o.key)).cloned().unwrap_or_default();
                        let front = GetForegroundWindow().0 as isize;
                        desenho::peek(p, &d.peek, &peek_skin, (wide, tall), &app, &self.peek.wins, &self.peek.cards, front, cur)
                    }
                    What::Piece(id) => d.pieces.iter().find(|p| p.id == *id).map(|x| desenho::piece(p, x, &v)).unwrap_or_default(),
                })?;
                if self.pen.late { b.drawn = 0; }
                b.swap.Present(0, DXGI_PRESENT(0)).ok()?;
                b.tray_spots(&mut spots, &mut over, cursor, inside, side.top);
            }
        }
        if let Some(t) = &mut self.tip {
            let icons = &self.icons;
            t.show(over.and_then(|(id, r, top)| icons.iter().find(|i| i.id == id).map(|i| (id, if i.tip.is_empty() { i.key.as_str() } else { i.tip.as_str() }, r, top))));
            // Com o cartao fechado, o lugar de cada icone e o botao da barra.
            let button = self.bodies.iter().filter(|b| b.shown && matches!(b.what, What::Bar(_))).find_map(|b| b.hits.iter().find(|h| h.1 == Hit::Detail(Tab::Tray)).map(|h| RECT { left: b.rect.left + (h.0.x * b.scale) as i32, top: b.rect.top, right: b.rect.left + ((h.0.x + h.0.w) * b.scale) as i32, bottom: b.rect.bottom }));
            if let Some(r) = button { for i in icons { if !spots.iter().any(|s| s.0 == i.id) { spots.push((i.id, r)); } } }
            bandeja::places(spots);
        }
        Ok(())
    }

    fn event(&mut self, h: isize, m: u32, w: usize, l: isize, d: &Desk, paths: &Paths) {
        let Some(b) = self.bodies.iter_mut().find(|b| b.hwnd.0 as isize == h) else { return };
        if m == APPBAR {
            // O WinRust reiniciou (perdeu o registro) ou outra barra mudou de lugar.
            if w == usize::MAX { b.docked = false; self.dock = Instant::now(); self.retry.0 = 0; } else if w == ABN_POSCHANGED as usize && self.dock.elapsed() > Duration::from_secs(5) { self.dock = Instant::now() - Duration::from_secs(3); }
            return;
        }
        if b.what == What::Menu { return self.menu_event(m, w, l, d, paths); }
        if b.what == What::Fly && matches!(m, WM_CHAR | WM_KEYDOWN) { return self.fly_key(HWND(h as _), m, w, l, d, paths); }
        if matches!(m, WM_CHAR | WM_KEYDOWN | WM_CLOSE) { return; }
        // O app que estava na mao foi solto: nao e um clique. Outro botao desiste.
        if matches!(m, WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP) {
            if let Some(mut g) = self.carry.take() {
                if (g.on || g.off) && m != WM_LBUTTONUP { (g.on, g.off) = (false, true); self.carry = Some(g); self.version += 1; return; }
                unsafe { let _ = ReleaseCapture(); }
                if g.on || g.off { if g.on && g.bar == h { self.drop_app(g, paths); } self.version += 1; return; }
            }
        }
        // Na capsula, qualquer clique so abre a barra. Depois da metade do caminho, os icones ja estao ali: o clique vale.
        if matches!(b.what, What::Bar(_)) {
            let half = b.cap.p < 0.5;
            if m == WM_LBUTTONDOWN { b.early = half; if half { b.cap.poke(); } }
            if half || m == WM_LBUTTONUP && std::mem::take(&mut b.early) { return; }
            if !b.cap.whole() && matches!(m, WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP) { b.cap.poke(); }
        }
        // A roda vem com o lugar na tela; o resto, na janela.
        let (ox, oy) = if m == WM_MOUSEWHEEL { (0, 0) } else { (b.seat.left, b.seat.top) };
        let at = b.local(POINT { x: l as i16 as i32 + ox, y: (l >> 16) as i16 as i32 + oy });
        let hit = b.hit(at).map(|x| x.1.clone());
        let bar = matches!(b.what, What::Bar(_));
        let what = b.what.clone();
        if b.what == What::Peek { return self.peek_event(m, hit); }
        if b.what == What::Swap { return self.swap_event(m, w, hit); }
        if b.what == What::Toast {
            let what = self.sign.map(|s| s.what);
            match m {
                WM_MOUSEWHEEL => { let n = (w >> 16) as i16 as f32 / 120.0; match what { Some(Show::Light(m)) => self.source.light(Ask::Step(m, n * 0.05)), Some(Show::Player) => self.source.order(Order::Player(n * 0.04)), Some(Show::Volume) => self.source.order(Order::Volume(n * 0.02)), Some(Show::App) => if let Some(t) = self.info().turned { self.source.turn_app(&t.target, n * 0.05); }, _ => {} } }
                WM_LBUTTONUP if matches!(hit, Some(Hit::Focus(_))) => if let Some(Hit::Focus(a)) = hit { self.focus_do(a, d, paths); },
                // Fora dos botoes, o tempo do foco se comporta como a capsula: abre a barra.
                WM_LBUTTONUP | WM_RBUTTONUP if matches!(what, Some(Show::Focus(_))) => { let mon = self.sign.map(|s| s.mon); if let Some(b) = self.bodies.iter_mut().find(|b| matches!(b.what, What::Bar(m) if Some(m) == mon)) { b.cap.poke(); } }
                WM_MBUTTONUP if matches!(what, Some(Show::Focus(_))) => {}
                WM_LBUTTONUP if hit == Some(Hit::Undo) => self.undo(paths),
                WM_LBUTTONUP if what == Some(Show::Undo) => {}
                WM_LBUTTONUP => { self.sign = None; match hit { Some(Hit::Detail(t)) => self.call(t, d), Some(Hit::File(go)) => if let Some(f) = self.info().file { if go { open(&f.path); } else { busca::show(std::path::Path::new(&f.path)); } }, _ => {} } }
                WM_RBUTTONUP | WM_MBUTTONUP => self.sign = None,
                _ => {}
            }
            return;
        }
        if b.what == What::Fly { return self.fly_event(HWND(h as _), m, w, hit, at, d, paths); }
        // Um clique na barra fecha o cartao aberto; no mesmo modulo, e so isso.
        if let (What::Bar(mon), WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP) = (&b.what, m) {
            let (mon, scale, left) = (*mon, b.scale, b.rect.left);
            let spot = b.hit(at).map(|x| x.0);
            let old = self.fly.take();
            let was = old.as_ref().map(|f| (f.tab, f.mon));
            match (m, &hit, spot) {
                (WM_LBUTTONUP, Some(Hit::Detail(t)), Some(a)) => {
                    if was != Some((*t, mon)) {
                        let f = fly(*t, mon, left + ((a.x + a.w / 2.0) * scale) as i32);
                        self.show_fly(f, d);
                    }
                    return;
                }
                (WM_LBUTTONUP | WM_RBUTTONUP, Some(Hit::App(k)), Some(a)) if grupos::id_of(k).is_some() => {
                    // O direito muda o nome ou desfaz. De novo no mesmo grupo: so fecha.
                    let (id, edit) = (grupos::id_of(k).unwrap(), m == WM_RBUTTONUP);
                    if old.is_some_and(|f| f.mon == mon && f.edit == edit && f.group.is_some_and(|g| g.0.id == id)) { return; }
                    return self.open_group(id, mon, left + ((a.x + a.w / 2.0) * scale) as i32, edit, d);
                }
                (WM_RBUTTONUP, Some(Hit::App(k)), Some(a)) if d.bar.card => {
                    self.peek.hover.mute(k);
                    self.look_peek();
                    self.hide_peek();
                    // De novo no mesmo app: so fecha.
                    if old.is_some_and(|f| f.mon == mon && f.card.is_some_and(|c| c.app.key == *k)) { return; }
                    let Some(app) = self.app(k).cloned() else { return };
                    let mut f = fly(Tab::App, mon, left + ((a.x + a.w / 2.0) * scale) as i32);
                    f.card = Some(Self::card_of(app, d));
                    self.fly = Some(f);
                    self.look_card();
                    self.ask_tasks();
                    if let Some(f) = self.fly.take() { self.show_fly(f, d); }
                    return;
                }
                // No vazio da barra, ou em um modulo sem menu proprio. De novo, so fecha.
                (WM_RBUTTONUP, h, _) if d.handy.quick && !matches!(h, Some(Hit::App(_) | Hit::Tray(_) | Hit::Detail(Tab::Hub))) => {
                    if was == Some((Tab::Quick, mon)) { return; }
                    let mut c = POINT::default();
                    unsafe { let _ = GetCursorPos(&mut c); }
                    let mut f = fly(Tab::Quick, mon, c.x);
                    f.quick = crate::rapido::Look::new(paths, d);
                    self.show_fly(f, d);
                    return;
                }
                (WM_RBUTTONUP, Some(Hit::Detail(Tab::Hub)), _) => return open_panel("central"),
                (WM_MBUTTONUP, Some(Hit::Detail(Tab::Volume)), _) => return self.source.order(Order::Mute),
                (WM_MBUTTONUP, Some(Hit::Detail(Tab::Music)), _) => return self.source.order(Order::Play),
                _ => {}
            }
        }
        if let (WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP, Some(Hit::App(k))) = (m, &hit) { self.peek.hover.mute(k); self.look_peek(); self.hide_peek(); }
        let Some(b) = self.bodies.iter_mut().find(|b| b.hwnd.0 as isize == h) else { return };
        match m {
            WM_LBUTTONDOWN if bar => if let (What::Bar(mon), Some(Hit::App(k))) = (&b.what, &hit) {
                if !d.bar_at(*mon).drag { return; }
                let mut c = POINT::default();
                unsafe { let _ = GetCursorPos(&mut c); SetCapture(b.hwnd); }
                self.carry = Some(Carry { bar: h, mon: *mon, key: k.clone(), from: c, on: false, off: false, aim: Aim { slot: 0, act: Act::Back }, seats: Vec::new(), step: Instant::now(), lost: None, into: None, soon: None });
            },
            WM_LBUTTONDOWN if !bar && !d.locked => {
                let mut c = POINT::default();
                unsafe { let _ = GetCursorPos(&mut c); SetCapture(b.hwnd); }
                self.drag = Some((h, c, POINT { x: b.rect.left, y: b.rect.top }, false));
            }
            WM_LBUTTONUP => {
                let moved = self.drag.take().is_some_and(|g| g.3);
                unsafe { let _ = ReleaseCapture(); }
                if moved {
                    if let What::Piece(id) = b.what { self.state.pos.insert(id, (b.rect.left, b.rect.top)); }
                    self.save(paths);
                } else if let (Some(Hit::Task(n)), What::Piece(id)) = (&hit, &b.what) {
                    // O painel aberto percebe e acompanha.
                    let _ = paths.edit(|c| c.desk.pieces.iter_mut().find(|p| p.id == *id).map(|p| p.text = desenho::flip_task(&p.text, *n)).is_some());
                } else if let (Some(Hit::Photo), What::Piece(id)) = (&hit, &b.what) { crate::fotos::next(*id); } else if let Some(Hit::Slide(Knob::Seek, r, _)) = hit { self.source.turn(Knob::Seek, desenho::slide_value(r, false, at)); } else if let Some(x) = hit { self.click(x, h, d); }
            }
            WM_MBUTTONUP => if let Some(Hit::Tray(id)) = hit { bandeja::press(id, Press::Middle); } else if let Some(Hit::App(k)) = hit { if let Some(id) = grupos::id_of(&k) { self.open_all(id); } else if let Some(a) = self.app(&k) { open(&a.target); } },
            // O menu do botao direito e do programa; com Shift, e o da bandeja.
            WM_RBUTTONUP if matches!(hit, Some(Hit::Tray(_))) => if let Some(Hit::Tray(id)) = hit { if w & 4 != 0 { self.tray_menu(HWND(h as _), id, paths); } else { bandeja::press(id, Press::Right); } },
            WM_RBUTTONUP => if let Some(Hit::App(k)) = hit { self.menu(HWND(h as _), &k, paths); } else { open_panel(if bar { "barra" } else { "widgets" }); },
            WM_MOUSEWHEEL if bar && hit == Some(Hit::Detail(Tab::Light)) => { let m = self.light_of(match what { What::Bar(m) => m, _ => 0 }); self.source.light(Ask::Step(m, (w >> 16) as i16 as f32 / 120.0 * 0.05)); }
            WM_MOUSEWHEEL if bar && d.play.wheel && matches!(hit, Some(Hit::Detail(Tab::Music) | Hit::Order(_))) => self.source.order(Order::Player((w >> 16) as i16 as f32 / 120.0 * 0.04)),
            WM_MOUSEWHEEL if bar && d.handy.wheel && matches!(&hit, Some(Hit::App(k)) if grupos::id_of(k).is_none()) => if let (Some(Hit::App(k)), What::Bar(m)) = (hit, what) {
                // O aviso fica junto do icone: um cartao aberto ali sai da frente.
                self.fly = None;
                let x = b.hit(at).map_or(0, |x| b.rect.left + ((x.0.x + x.0.w / 2.0) * b.scale) as i32);
                self.wheel_app(&k, m, x, (w >> 16) as i16 as f32 / 120.0);
            },
            // No resto da barra, muda o volume.
            WM_MOUSEWHEEL if bar => self.source.order(Order::Volume((w >> 16) as i16 as f32 / 120.0 * 0.02)),
            _ => {}
        }
    }
    /// O monitor cuja regua responde por `m`: ele mesmo ou o principal.
    fn light_of(&self, m: isize) -> isize { self.source.info.lock().unwrap().light(m).map_or(0, |l| l.mon) }
    /// Um periodo acabou: avisa, sem interromper quem esta em tela cheia.
    fn watch_focus(&mut self, d: &Desk, full: Option<HMONITOR>) {
        use crate::idioma::{tr, with};
        let Some((turn, f)) = self.focus.as_mut().and_then(|f| Some((f.tick(Instant::now())?, &*f))) else { return };
        let many = |n: u32, one: &str, all: &str| if n == 1 { tr(one).to_string() } else { with(all, &n.to_string()) };
        self.say = match turn {
            foco::Turn::Rest => (tr("Hora da pausa").into(), many(d.focus.pause, "1 minuto", "{} minutos")),
            foco::Turn::Work => (tr("De volta ao foco").into(), format!("{} / {}", f.round, f.rounds())),
            foco::Turn::End => (tr("Foco concluído").into(), many(f.minutes(), "1 minuto", "{} minutos") + &if self.kept.1 > 0 { format!(" · {}", many(self.kept.1, "1 aviso guardado", "{} avisos guardados")) } else { String::new() }),
        };
        self.version += 1;
        if d.focus.sound { unsafe { MessageBeep(MB_ICONASTERISK.0); } }
        if full.is_some() || self.menu.is_some() { return; }
        // Com a barra recolhida, o aviso sai da capsula; aberta, o cartao mostra o fim.
        if turn != foco::Turn::End || d.focus.pill && self.bodies.iter().any(|b| matches!(b.what, What::Bar(_)) && b.shown && b.cap.p < 0.5) { self.post = Some(Show::Phase); } else { self.call(Tab::Focus, d); }
    }
    /// Abre um cartao sem clique, no monitor em uso, perto do modulo dele.
    /// O atalho das notificacoes: abre, ou fecha se ja estiver aberto.
    pub fn call_notices(&mut self, d: &Desk) { if self.fly.take().is_none_or(|f| f.tab != Tab::Notices) { self.call(Tab::Notices, d); } }
    fn call(&mut self, tab: Tab, d: &Desk) {
        let front = unsafe { MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY) }.0 as isize;
        let bars: Vec<_> = self.bodies.iter().filter_map(|b| match b.what { What::Bar(m) => Some((m, b)), _ => None }).collect();
        let Some((m, b)) = bars.iter().find(|b| b.0 == front).or(bars.first()) else { return };
        let hit = |t: Tab| b.hits.iter().find(|h| h.1 == Hit::Detail(t));
        let x = hit(tab).or_else(|| hit(Tab::Hub)).map_or((b.rect.left + b.rect.right) / 2, |h| b.rect.left + ((h.0.x + h.0.w / 2.0) * b.scale) as i32);
        self.show_fly(fly(tab, *m, x), d);
    }
    fn show_fly(&mut self, f: Fly, d: &Desk) {
        self.prev = f.front;
        self.fly = Some(f);
        self.arrange(d);
        self.source.light(Ask::Look);
        self.source.link(conexoes::Ask::Look);
        if let Some(b) = self.bodies.iter_mut().find(|b| b.what == What::Fly) { b.drawn = 0; }
    }
    /// Cola o que foi escolhido, quando a janela de antes ja voltou para a frente e nenhuma tecla de apoio atrapalha.
    fn watch_paste(&mut self) {
        let Some((h, t)) = self.paste else { return };
        let down = |k: VIRTUAL_KEY| unsafe { GetAsyncKeyState(k.0 as i32) < 0 };
        if t.elapsed() > Duration::from_millis(1500) { self.paste = None; return; }
        if t.elapsed() < Duration::from_millis(80) || unsafe { GetForegroundWindow() }.0 as isize != h || [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN, VK_RETURN, VK_LBUTTON].into_iter().any(down) { return; }
        self.paste = None;
        keys(&[VK_CONTROL, VK_V]);
    }
    /// Escolheu um item do que foi copiado.
    fn pick_clip(&mut self, id: u64, h: HWND, d: &Desk) {
        let Some(c) = self.copies.as_ref().and_then(|c| c.list().1.iter().find(|c| c.id == id).cloned()) else { return };
        self.fly = None;
        if !copias::copy(h, &c.what) { return; }
        let to = HWND(self.prev as _);
        let class = motor::class_of(to);
        unsafe { if to.is_invalid() || !IsWindow(to).as_bool() { return; } to_front(to); }
        // Na area de trabalho, colar criaria um arquivo.
        if d.clips.paste && !class.is_empty() && !["Progman", "WorkerW", "Shell_TrayWnd"].contains(&class.as_str()) { self.paste = Some((self.prev, Instant::now())); }
    }
    /// As folhas que escurecem os monitores sem controle de brilho; o nivel de cada um fica guardado.
    fn look_shades(&mut self, info: &dados::Info, paths: &Paths) {
        let mons = if info.lights.iter().any(|l| l.soft) || !self.shades.is_empty() { monitors() } else { return };
        let mut save = false;
        for l in info.lights.iter().filter(|l| l.soft) {
            let Some(name) = device(HMONITOR(l.mon as _)) else { continue };
            let kept = self.state.dim.get(&name).copied().unwrap_or(1.0);
            if !self.lit.contains(&l.mon) { self.lit.push(l.mon); if kept != l.value { self.source.light(Ask::Level(l.mon, kept)); } continue; }
            if kept == l.value { continue; }
            // So depois de soltar a regua, e com o nivel de volta ja aplicado.
            if self.fly.as_ref().is_some_and(|f| f.held.is_none() && f.level.is_none()) { self.state.dim.insert(name, l.value); save = true; }
        }
        if save { self.save(paths); }
        let rect = |m: isize| mons.iter().find(|x| x.0.0 as isize == m).map(|x| x.1.rcMonitor);
        let want = |m: isize| info.lights.iter().find(|l| l.mon == m && l.soft && l.value < 0.995).map(|l| l.value);
        self.shades.retain(|s| want(s.mon).is_some() && rect(s.mon).is_some());
        for l in &info.lights { if want(l.mon).is_some() && !self.shades.iter().any(|s| s.mon == l.mon) { if let Ok(s) = Shade::new(l.mon) { self.shades.push(s); } } }
        for s in &mut self.shades { if let (Some(v), Some(r)) = (want(s.mon), rect(s.mon)) { s.put(r, v); } }
    }
    /// Grava a nova ordem dos blocos. O painel aberto percebe e acompanha.
    fn save_tiles(&mut self, paths: &Paths) {
        let Some(t) = self.fly.as_ref().and_then(|f| f.tiles.clone()) else { return };
        let _ = paths.edit(|c| { c.desk.hub.tiles = t; true });
    }
    /// Fecha o cartao com um clique fora, ou quando outra janela vem para a frente; segue o mouse na regua e no bloco arrastado.
    fn watch_fly(&mut self, d: &Desk, paths: &Paths, c: POINT, full: Option<HMONITOR>) {
        self.take_tasks();
        let Some(o) = &mut self.fly else { return };
        let Some(b) = self.bodies.iter().find(|b| b.what == What::Fly && b.shown) else { return };
        let at = ((c.x - b.rect.left) as f32 / b.scale, (c.y - b.rect.top) as f32 / b.scale);
        if let Some((k, r, up)) = o.held {
            if held() {
                let v = (desenho::slide_value(r, up, at) * 100.0).round() / 100.0;
                let new = o.level.is_none_or(|l| l.0 != v);
                o.level = Some((v, Instant::now(), k));
                if new && k != Knob::Seek { self.source.turn(k, v); }
                return;
            }
            if let (Knob::Seek, Some(l)) = (k, o.level) { self.source.turn(k, l.0); }
            o.held = None;
            if let (Knob::Size, Some(l)) = (k, o.level) { let m = o.mon; return bar_to(paths, m, crate::rapido::height(l.0)); }
        }
        // Com um app da pastinha na mao, ela espera.
        if self.pull.as_ref().is_some_and(|g| g.on) { return; }
        if o.grab.is_some() {
            if !held() { o.dropped = o.grab.take().is_some_and(|g| g.on); if o.dropped { self.save_tiles(paths); } return; }
            let g = o.grab.as_mut().unwrap();
            g.on |= (at.0 - g.from.0).hypot(at.1 - g.from.1) > 8.0;
            if !g.on { return; }
            // Vai para o lugar mais perto dele. Com o mouse parado, nada muda.
            if std::mem::replace(&mut g.seen, (c.x, c.y)) == (c.x, c.y) { return; }
            let mut hub = Hub { tiles: g.home.0.clone(), ..d.hub.clone() };
            let info = self.source.info.lock().unwrap().clone();
            let Some(r) = crate::central::places(&hub, &info).0.into_iter().find(|s| s.0 == g.home.1).map(|s| s.1) else { return };
            let (x, y, low) = (at.0 - g.off.0 + r.w / 2.0, r.h / 2.0 - g.off.1, (b.rect.bottom - c.y) as f32 / b.scale);
            let top = d.bar_at(o.mon).top;
            let to = crate::central::aim(&hub, g.home.1, g.n, &info, |tall| (x, y + if top { at.1 } else { tall - low }));
            if to != g.n {
                crate::central::shift(&mut hub.tiles, g.home.1, to);
                g.n = to;
                o.tiles = Some(hub.tiles);
                self.arrange(d);
            }
            return;
        }
        if o.level.is_some_and(|l| l.1.elapsed() > Duration::from_millis(1200)) { o.level = None; }
        let has = |r: &RECT| unsafe { PtInRect(r, c).as_bool() };
        let away = unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0 || GetAsyncKeyState(VK_RBUTTON.0 as i32) < 0 } && !has(&b.rect) && !self.bodies.iter().any(|x| x.shown && matches!(x.what, What::Bar(_) | What::Toast) && has(&x.seat));
        let mut front = unsafe { GetForegroundWindow() }.0 as isize;
        // A busca precisa do teclado: o cartao toma a vez, e devolve ao fechar.
        if o.tab == Tab::Clips && self.copies.is_some() || o.tab == Tab::Group && o.edit {
            let me = b.hwnd.0 as isize;
            if front != me && !o.focused && !away && o.born.elapsed() < Duration::from_millis(900) { unsafe { to_front(b.hwnd); front = GetForegroundWindow().0 as isize; } if front != me { return; } }
            if front == me { (o.focused, o.front) = (true, me); }
        }
        // Escrever no cartao traz o teclado para ele: nao e outra janela.
        if (o.card.is_some() || o.tab == Tab::Group) && front == b.hwnd.0 as isize { (o.focused, o.front) = (true, front); }
        // Entre uma janela e outra, o Windows fica um instante sem nenhuma em uso.
        if o.front == 0 { o.front = front; }
        // Fechada pelo cartao, a janela da vez deu lugar a outra: ele continua, para fechar mais.
        if o.card.is_some() && front != o.front && unsafe { !IsWindowVisible(HWND(o.front as _)).as_bool() } { o.front = front; }
        let moved = front != 0 && front != o.front;
        // Com o teclado no cartao, o Esc chega como tecla.
        let away = away || (o.card.is_some() || matches!(o.tab, Tab::Quick | Tab::Group | Tab::Volume)) && (!o.focused && unsafe { GetAsyncKeyState(VK_ESCAPE.0 as i32) } < 0 || self.carry.as_ref().is_some_and(|g| g.on));
        if away || moved || self.menu.is_some() || full.is_some_and(|f| f.0 as isize == o.mon) {
            // Com o mouse parado no app, a previa nao toma o lugar do cartao que acabou de fechar.
            if let Some(c) = self.fly.take().and_then(|f| f.card) { self.peek.hover.mute(&c.app.key); }
            // Visto o aviso de fim, a barra volta ao normal.
            if self.focus.as_ref().is_some_and(|f| f.done) { self.focus = None; self.version += 1; }
        } else if matches!(o.tab, Tab::Quick | Tab::Group | Tab::Volume | Tab::Light | Tab::Links | Tab::Clips | Tab::Notices | Tab::Music | Tab::Tray | Tab::App) {
            // Um programa que comecou ou parou de tocar muda a altura do cartao.
            let mut i = self.source.info.lock().unwrap().clone();
            i.clips = self.copies.as_ref().map(|c| c.list().1);
            i.tray = (self.icons.len(), self.loose.1);
            let s = o.size(d, &i);
            if (s.1 * b.scale - b.size.1 as f32).abs() > 1.5 { self.arrange(d); }
        }
    }
    /// O teclado no cartao do que foi copiado: busca, setas, Enter e Esc.
    fn fly_key(&mut self, h: HWND, m: u32, w: usize, l: isize, d: &Desk, paths: &Paths) {
        let all = self.copies.as_ref().map(|c| c.list().1).unwrap_or_default();
        let Some(o) = &mut self.fly else { return };
        if m == WM_KEYDOWN && w == VK_ESCAPE.0 as usize && (o.tab != Tab::Clips || o.clips.field.text.is_empty()) {
            // O teclado volta para quem o tinha.
            let to = HWND(if o.focused { self.prev } else { 0 } as _);
            self.fly = None;
            unsafe { if !to.is_invalid() && IsWindow(to).as_bool() { to_front(to); } }
            return;
        }
        let quick = o.card.as_ref().is_some_and(|c| c.quick());
        let naming = o.tab == Tab::Group && o.edit;
        if o.tab != Tab::Clips && !quick && !naming { return; }
        if naming && m == WM_KEYDOWN && [VK_RETURN.0, VK_UP.0, VK_DOWN.0, VK_TAB.0].contains(&(w as u16)) { if w == VK_RETURN.0 as usize { self.group_do(grupos::Do::Edit, d, paths); } return; }
        if quick && m == WM_KEYDOWN && [VK_RETURN.0, VK_UP.0, VK_DOWN.0].contains(&(w as u16)) { if w == VK_RETURN.0 as usize { self.send_quick(); } return; }
        o.blink = Instant::now();
        let c = &mut o.clips;
        let mut done = Done::No;
        if m == WM_CHAR {
            if match w as u32 { 8 => c.field.erase(false, false), 127 => c.field.erase(false, true), x if x >= 32 => char::from_u32(x).is_some_and(|x| c.field.put(x.encode_utf8(&mut [0; 4]))), _ => false } { done = Done::Changed; }
        } else {
            let k = VIRTUAL_KEY(w as u16);
            let rows = copias::rows(&all, &c.field.text, c.kind).0;
            match k {
                VK_TAB => { c.kind = c.kind.next(if l as u8 & campo::SHIFT != 0 { -1 } else { 1 }); done = Done::Changed; }
                VK_ESCAPE => { c.field = Default::default(); done = Done::Changed; }
                VK_UP | VK_DOWN => { c.sel = if k == VK_UP { c.sel.saturating_sub(1) } else { (c.sel + 1).min(rows.len().saturating_sub(1)) }; copias::reveal(c, &all); return; }
                VK_RETURN => { if let Some(id) = rows.get(c.sel).map(|r| all[r.0].id) { self.pick_clip(id, h, d); } return; }
                _ => done = c.field.key(k, l as u8),
            }
            if matches!(done, Done::Copy | Done::Cut) {
                let r = c.field.marked();
                let copied = !r.is_empty() && campo::copy(h, c.field.part(r));
                done = if copied && done == Done::Cut && c.field.erase(false, false) { Done::Changed } else { Done::Moved };
            }
            if done == Done::Paste { done = if campo::paste(h).is_some_and(|s| c.field.put(&s)) { Done::Changed } else { Done::Moved }; }
        }
        if done != Done::Changed { return; }
        (c.sel, c.scroll) = (0, 0.0);
        if !naming { return; }
        // O nome vale a cada letra.
        let name: String = c.field.text.chars().take(40).collect();
        let Some(id) = o.group.as_ref().map(|g| g.0.id) else { return };
        self.change_pins("", paths, |s| s.groups.iter_mut().find(|g| g.id == id).map(|g| g.name = name).is_some());
    }
    #[allow(clippy::too_many_arguments)]
    fn fly_event(&mut self, h: HWND, m: u32, w: usize, hit: Option<Hit>, at: (f32, f32), d: &Desk, paths: &Paths) {
        let Some(o) = &mut self.fly else { return };
        let mon = o.mon;
        match m {
            WM_LBUTTONDOWN => {
                unsafe { SetCapture(h); }
                o.dropped = false;
                // O segundo clique no mesmo lugar abre o cartao, e desfaz o que o primeiro mudou na regua.
                let tab = match hit { Some(Hit::Slide(Knob::Volume, ..)) => Some(Tab::Volume), Some(Hit::Slide(Knob::Light(_), ..)) => Some(Tab::Light), Some(Hit::Twice(t)) => Some(t), _ => None }.filter(|_| o.tab == Tab::Hub);
                let last = o.click.take();
                if let Some(t) = tab {
                    if let Some((when, p, before)) = last.filter(|c| c.0.elapsed() <= Duration::from_millis(unsafe { GetDoubleClickTime() } as u64) && (c.1 .0 - at.0).hypot(c.1 .1 - at.1) < 10.0) {
                        let _ = (when, p);
                        (o.twice, o.level) = (Some(t), None);
                        if let Some((k, v, mute)) = before { self.source.turn(k, v); if mute { self.source.order(Order::Mute); } }
                        return;
                    }
                    let i = self.source.info.lock().unwrap();
                    let before = match hit { Some(Hit::Slide(Knob::Volume, ..)) => Some((Knob::Volume, i.volume, i.mute)), Some(Hit::Slide(k @ Knob::Light(m), ..)) => i.light(m).map(|l| (k, l.value, false)), _ => None };
                    o.click = Some((Instant::now(), at, before));
                }
                if let Some(Hit::Slide(k, r, up)) = hit {
                    let v = (desenho::slide_value(r, up, at) * 100.0).round() / 100.0;
                    (o.held, o.level) = (Some((k, r, up)), Some((v, Instant::now(), k)));
                    // A musica so pula ao soltar.
                    if k != Knob::Seek { self.source.turn(k, v); }
                } else if o.card.is_some() && hit == Some(Hit::Search) {
                    unsafe { to_front(h); }
                    let i = cartao::letter(&self.pen, &d.bar_at(mon).skin, &o.clips.field, at.0);
                    o.clips.field.press(i, w & 4 != 0, Instant::now(), Duration::from_millis(unsafe { GetDoubleClickTime() } as u64));
                    (o.clips.field.marking, o.blink) = (false, Instant::now());
                } else if let (Tab::Group, Some(Hit::App(k))) = (o.tab, &hit) {
                    let mut c = POINT::default();
                    unsafe { let _ = GetCursorPos(&mut c); }
                    self.pull = self.inner.iter().find(|a| a.key == *k).map(|a| Pull { app: a.clone(), from: c, on: false, out: false, lost: None });
                } else if matches!(o.tab, Tab::Clips | Tab::Group) && hit == Some(Hit::Search) {
                    if o.tab == Tab::Group { unsafe { to_front(h); } }
                    let skin = &d.bar_at(mon).skin;
                    let i = copias::letter(&self.pen, skin, &o.clips.field.text, at.0 - desenho::menu_field((0.0, 0.0)).x + o.clips.field.shift);
                    o.clips.field.press(i, w & 4 != 0, Instant::now(), Duration::from_millis(unsafe { GetDoubleClickTime() } as u64));
                    (o.clips.field.marking, o.blink) = (false, Instant::now());
                } else if o.tab == Tab::Hub && (o.edit || d.hub.free) && hit != Some(Hit::Arrange) {
                    let hub = o.hub(d);
                    let spots = crate::central::places(&hub, &self.source.info.lock().unwrap()).0;
                    if let Some((n, r)) = spots.into_iter().find(|s| s.1.has(at)) { o.grab = Some(Grab { n, from: at, off: (at.0 - r.x, at.1 - r.y), on: false, home: (hub.tiles.clone(), n), seen: (i32::MIN, 0) }); }
                }
            }
            WM_LBUTTONUP => {
                unsafe { let _ = ReleaseCapture(); }
                // Soltar um bloco arrastado, ou a regua, nao e um clique.
                if o.grab.take().is_some_and(|g| g.on) { return self.save_tiles(paths); }
                if std::mem::take(&mut o.dropped) { return; }
                if let Some(g) = self.pull.take().filter(|g| g.on) {
                    self.version += 1;
                    if let (true, Some(id)) = (g.out, grupos::of(&self.state.groups, &g.app.key)) { self.change_pins("App fora do grupo", paths, |s| grupos::leave(s, id, &g.app.key)); }
                    return;
                }
                let twice = o.twice.take().map(Hit::Detail);
                let held = o.held.take();
                if let (Some((Knob::Seek, ..)), Some(l)) = (&held, o.level) { self.source.turn(Knob::Seek, l.0); }
                if let (Some((Knob::Size, ..)), Some(l)) = (&held, o.level) { return bar_to(paths, mon, crate::rapido::height(l.0)); }
                if held.is_some() && twice.is_none() { return; }
                match twice.or(hit) {
                    // O cartao fica: alguns programas pedem dois cliques. A janela que se abrir fecha ele.
                    Some(Hit::Tray(id)) => bandeja::press(id, Press::Left),
                    Some(Hit::Arrange) => (o.edit, o.click) = (!o.edit, None),
                    Some(Hit::Link(a)) => self.source.link(a),
                    Some(Hit::Clip(id)) => self.pick_clip(id, h, d),
                    Some(Hit::ClipPin(id)) => if let Some(c) = &self.copies { c.pin(id); },
                    Some(Hit::ClipDrop(id)) => if let Some(c) = &self.copies { c.drop(id); self.offer(Back::Clips, "Cópia apagada"); },
                    Some(Hit::ClipKind(k)) => (o.clips.kind, o.clips.sel, o.clips.scroll) = (k, 0, 0.0),
                    Some(Hit::ClipKeep) => { let _ = paths.edit(|c| { c.desk.clips.keep = !c.desk.clips.keep; true }); }
                    Some(Hit::ClipsClear) => if let Some(c) = &self.copies { c.clear(); (o.clips.sel, o.clips.scroll) = (0, 0.0); self.offer(Back::Clips, "Cópias apagadas"); },
                    Some(Hit::Group(a)) => self.group_do(a, d, paths),
                    Some(x @ Hit::App(_)) => { self.fly = None; self.click(x, h.0 as isize, d); }
                    Some(Hit::Quick(q)) => self.quick_do(q, mon, d, paths),
                    Some(Hit::Shot) => { self.fly = None; shoot(); }
                    Some(Hit::Window(h)) => { self.fly = None; show(HWND(h as _)); }
                    Some(Hit::Shut(h)) => unsafe { let _ = PostMessageW(HWND(h as _), WM_CLOSE, WPARAM(0), LPARAM(0)); },
                    Some(Hit::Card(x)) => {
                        use cartao::{Do, Go};
                        let Some(c) = &mut o.card else { return };
                        match x {
                            Do::Link(n) => { let (to, c) = (c.links().into_iter().nth(n), c.clone()); self.fly = None; return match to { Some((_, Go::Task(t))) => crate::atalhos::run(&t), Some((_, Go::Url(u))) => go(&c, &u), None => {} }; }
                            Do::Who(n) => { c.who = n; return; }
                            Do::Send => return self.send_quick(),
                            Do::Add => { self.fly = None; return open_panel("apps"); }
                            Do::Prev | Do::Play | Do::Next => { if x == Do::Play { c.play = c.play.map(|p| !p); } return self.source.order(match x { Do::Prev => Order::Prev, Do::Play => Order::Play, _ => Order::Next }); }
                            _ => {}
                        }
                        let key = c.app.key.clone();
                        // Mover pode levar mais de um clique: o cartao fica.
                        if !matches!(x, cartao::Do::Left | cartao::Do::Right) { self.fly = None; }
                        self.app_do(&key, x, paths);
                        self.look_card();
                    }
                    Some(Hit::Notice(a)) => self.source.notice(a),
                    Some(Hit::NoticesOn) => { let _ = paths.edit(|c| { c.desk.notices.on = true; true }); }
                    Some(Hit::ClipsOn) => { let _ = paths.edit(|c| { c.desk.clips.on = true; true }); }
                    Some(Hit::Month(0)) => o.months = 0,
                    Some(Hit::Month(n)) => o.months += n,
                    Some(Hit::Run(t)) => { self.fly = None; open(&t); }
                    Some(Hit::Volume) => { o.level = None; self.source.order(Order::Mute); }
                    Some(Hit::Raise) => { self.fly = None; self.raise(); }
                    Some(x @ Hit::Order(_)) => { o.level = None; self.click(x, h.0 as isize, d) }
                    Some(Hit::Focus(a)) => self.focus_do(a, d, paths),
                    Some(Hit::Detail(t)) => {
                        (o.tab, o.back, o.months, o.level, o.born, o.glide, o.edit) = (t, t != Tab::Hub, 0, None, Instant::now(), Vec::new(), false);
                        self.source.link(conexoes::Ask::Look);
                        self.arrange(d);
                        self.source.light(Ask::Look);
                        if let Some(b) = self.bodies.iter_mut().find(|b| b.what == What::Fly) { b.drawn = 0; }
                    }
                    Some(Hit::Panel) => { self.fly = None; open_panel("central"); }
                    Some(x @ Hit::Desktop) => { self.fly = None; self.click(x, h.0 as isize, d); }
                    _ => {}
                }
            }
            WM_MBUTTONUP if matches!(hit, Some(Hit::Slide(Knob::Volume, ..) | Hit::Twice(Tab::Volume))) => { o.level = None; self.source.order(Order::Mute); }
            WM_MBUTTONUP if o.card.is_some() => if let Some(Hit::Window(h) | Hit::Shut(h)) = hit { unsafe { let _ = PostMessageW(HWND(h as _), WM_CLOSE, WPARAM(0), LPARAM(0)); } },
            WM_MOUSEWHEEL if o.card.is_some() => if let Some(c) = &mut o.card { c.scroll(-((w >> 16) as i16 as i32).signum()); },
            WM_MBUTTONUP | WM_RBUTTONUP if o.tab == Tab::Tray => if let Some(Hit::Tray(id)) = hit { bandeja::press(id, if m == WM_MBUTTONUP { Press::Middle } else { Press::Right }); },
            WM_RBUTTONUP if o.tab == Tab::Group => match hit {
                Some(Hit::App(k)) => {
                    let (x, Some(app)) = (o.x, self.inner.iter().find(|a| a.key == k).cloned()) else { return };
                    if !d.bar.card { self.fly = None; return self.menu(h, &k, paths); }
                    let mut f = fly(Tab::App, mon, x);
                    f.card = Some(Self::card_of(app, d));
                    self.fly = Some(f);
                    self.look_card();
                    self.ask_tasks();
                    if let Some(f) = self.fly.take() { self.show_fly(f, d); }
                }
                _ => self.group_do(grupos::Do::Edit, d, paths),
            },
            WM_MBUTTONUP if o.tab == Tab::Group => if let Some(Hit::App(k)) = hit { self.fly = None; if let Some(a) = self.app(&k) { open(&a.target); } },
            WM_MOUSEWHEEL if o.tab == Tab::Group => if let (true, Some(Hit::App(k))) = (d.handy.wheel, hit) { let x = o.x; self.wheel_app(&k, mon, x, (w >> 16) as i16 as f32 / 120.0); },
            // O botao direito em um bloco muda o tamanho dele, ou tira.
            WM_RBUTTONUP if o.tab == Tab::Hub && o.grab.is_none() => {
                let mut tiles = o.hub(d).tiles.clone();
                let spots = crate::central::places(&o.hub(d), &self.source.info.lock().unwrap()).0;
                let Some((n, _)) = spots.into_iter().find(|s| s.1.has(at)) else { return };
                let front = o.front;
                let rows: Vec<(usize, &str)> = SIZES.iter().enumerate().map(|(i, s)| (i + 1, *s)).chain([(9, "Tirar da central")]).collect();
                let r = popup(h, &rows);
                // Devolve o foco a quem estava em uso: a central continua aberta.
                unsafe { let _ = SetForegroundWindow(HWND(front as _)); }
                match r { 1..=4 => tiles[n].size = r as u8 - 1, 9 => { tiles.remove(n); } _ => return }
                o.tiles = Some(tiles);
                self.save_tiles(paths);
                self.arrange(d);
            }
            WM_MOUSEWHEEL => {
                let n = (w >> 16) as i16 as f32 / 120.0;
                let knob = match (hit, o.tab) { (Some(Hit::Slide(Knob::Seek, ..)), _) | (_, Tab::Music) | (Some(Hit::Detail(Tab::Music)), Tab::Hub) => Some(Knob::Player), (Some(Hit::Slide(k, ..)), _) => Some(k), (Some(Hit::Twice(Tab::Light)), Tab::Hub) => Some(Knob::Light(mon)), (_, Tab::Volume | Tab::Hub) => Some(Knob::Volume), (_, Tab::Light) => Some(Knob::Light(mon)), _ => None };
                if o.tab == Tab::Calendar { o.months -= n.signum() as i32; }
                if o.tab == Tab::Notices { let n2 = self.source.info.lock().unwrap().notices.as_ref().map_or(0, |v| v.len()); o.clips.scroll = (o.clips.scroll - n * 70.0).clamp(0.0, crate::avisos::most(n2)); }
                if o.tab == Tab::Clips { let all = self.copies.as_ref().map(|c| c.list().1).unwrap_or_default(); let total = copias::rows(&all, &o.clips.field.text, o.clips.kind).1; o.clips.scroll = (o.clips.scroll - n * 70.0).clamp(0.0, copias::most(total)); }
                if o.tab == Tab::Quick && knob.is_none() { o.quick.scroll(-n.signum() as i32); }
                if knob.is_some() { o.level = None; }
                match knob {
                    Some(Knob::Volume) => self.source.order(Order::Volume(n * 0.02)),
                    Some(Knob::Player | Knob::Seek) => self.source.order(Order::Player(n * 0.04)),
                    Some(Knob::Light(m)) => { let m = self.light_of(m); self.source.light(Ask::Step(m, n * 0.05)); }
                    Some(Knob::Voice(id)) => { let v = self.source.info.lock().unwrap().voices.iter().find(|v| v.id == id).map(|v| v.volume); if let Some(v) = v { self.source.order(Order::Voice(id, v + n * 0.05)); } }
                    Some(Knob::Size) => bar_to(paths, mon, crate::rapido::height(crate::rapido::at(d.bar_at(mon).height) + n.signum() * 0.05 / 1.35)),
                    None => {}
                }
            }
            _ => {}
        }
    }
    /// Um botao dos ajustes rapidos. O painel aberto percebe e acompanha.
    fn quick_do(&mut self, q: crate::rapido::Do, mon: isize, d: &Desk, paths: &Paths) {
        use crate::rapido::{self, Do};
        match q {
            Do::Themes => { self.fly = None; open_panel("temas"); }
            Do::Panel => { self.fly = None; open_panel("barra"); }
            Do::Theme(n) => {
                let r = paths.edit(|c| {
                    let (old, term) = (c.clone(), c.terminal.clone());
                    if crate::tema::wear(paths, &n, c).is_err() || *c == old { return false; }
                    c.terminal = term;
                    crate::tema::keep(paths, &old).is_ok()
                });
                let Ok(c) = r else { return };
                if let Some(o) = &mut self.fly { let from = o.quick.from; o.quick = rapido::Look { from, ..rapido::Look::new(paths, &c.desk) }; }
                self.offer(Back::Look, "Tema trocado");
            }
            Do::Top(top) => { let name = device(HMONITOR(mon as _)).unwrap_or_default(); let _ = paths.edit(|c| { rapido::bar_of(&mut c.desk, &name).top = top; true }); }
            Do::Toggle(Quick::Foco) => { let on = self.focus.as_ref().is_some_and(|f| !f.done); self.focus_do(if on { foco::Do::Stop } else { foco::Do::Start(d.focus.minutes) }, d, paths); }
            Do::Toggle(Quick::Captura) => { self.fly = None; shoot(); }
            Do::Toggle(Quick::Copias) => { self.fly = None; self.call(Tab::Clips, d); }
            Do::Toggle(q) => { let _ = paths.edit(|c| rapido::toggle(&mut c.desk, q)); }
        }
    }
    fn dragging(&mut self, d: &Desk, paths: &Paths, c: POINT) {
        let Some(g) = &mut self.drag else { return };
        let Some(b) = self.bodies.iter_mut().find(|b| b.hwnd.0 as isize == g.0) else { self.drag = None; return };
        // O botao foi solto sem aviso (outra janela tomou o mouse): fica onde estava, sem pular.
        if !held() {
            let moved = g.3;
            if let (true, What::Piece(id)) = (moved, &b.what) { self.state.pos.insert(*id, (b.rect.left, b.rect.top)); }
            self.drag = None;
            if moved { self.save(paths); }
            return;
        }
        let (dx, dy) = (c.x - g.1.x, c.y - g.1.y);
        if !g.3 && dx.abs().max(dy.abs()) < 5 { return; }
        g.3 = true;
        let s = d.snap.clamp(1, 200) as i32;
        let snap = |v: i32| (v as f32 / s as f32).round() as i32 * s;
        let _ = b.place((snap(g.2.x + dx), snap(g.2.y + dy)), b.size);
    }
    /// O motor precisa criar logo a janela do app na mao, sem esperar a proxima volta.
    pub fn hurry(&self) -> bool { (self.carry.as_ref().is_some_and(|g| g.on) || self.pull.as_ref().is_some_and(|g| g.on)) && !self.bodies.iter().any(|b| b.what == What::Hand) }
    /// O app da barra que o mouse segura: quando sai do lugar, onde cairia, e os outros abrindo espaco.
    fn carrying(&mut self, d: &Desk, c: POINT) {
        let Some(mut g) = self.carry.take() else { return };
        let (held_key, n) = (self.apps.iter().position(|a| a.key == g.key), self.apps.len());
        let bar = self.bodies.iter().find(|b| b.hwnd.0 as isize == g.bar && b.shown);
        let esc = g.on && unsafe { GetAsyncKeyState(VK_ESCAPE.0 as i32) } < 0;
        // O botao subiu sem aviso (outra janela tomou o mouse): desiste, sem mudar nada.
        if held() { g.lost = None; } else { g.lost.get_or_insert_with(Instant::now); }
        let (Some(held_key), Some(b), false, false) = (held_key, bar, esc, g.lost.is_some_and(|t| t.elapsed() > Duration::from_millis(300))) else {
            self.version += 1;
            // Com o botao ainda apertado, continua dono do mouse ate ele subir.
            if g.on || g.off && g.lost.is_none_or(|t| t.elapsed() <= Duration::from_millis(300)) { (g.on, g.off) = (false, true); self.carry = Some(g); return; }
            unsafe { if GetCapture().0 as isize == g.bar { let _ = ReleaseCapture(); } }
            return;
        };
        if g.off { self.carry = Some(g); return; }
        let (k, r, first) = (b.scale, b.rect, b.hits.iter().find(|x| matches!(x.1, Hit::App(_))).map(|x| x.0));
        if !g.on {
            if ((c.x - g.from.x).abs().max((c.y - g.from.y).abs()) as f32) < 6.0 * k { self.carry = Some(g); return; }
            g.on = true;
            g.step = Instant::now();
            g.aim = ordem::aim(&self.apps, held_key, held_key, false);
            g.seats = self.apps.iter().enumerate().map(|(i, a)| (a.key.clone(), i as f32)).collect();
            self.fly = None;
            self.peek.hover.mute(&g.key); self.look_peek(); self.hide_peek();
        }
        if let Some(a) = first {
            let over = (r.bottom - r.top) / 2;
            let out = c.y < r.top - over || c.y >= r.bottom + over;
            let x = (c.x - r.left) as f32 / k;
            let plain = ordem::aim(&self.apps, held_key, ordem::slot(x, a.x, a.w, n), out);
            // Em cima de outro app, os icones esperam: pode ser para juntar.
            let still = if d.handy.groups && !out && grupos::id_of(&g.key).is_none() { ordem::over(n, held_key, g.aim, (x - a.x) / a.w.max(1.0)) } else { None };
            (g.aim, g.soon) = (still.map_or(plain, |_| ordem::aim(&self.apps, held_key, g.aim.slot, false)), still.map(|_| plain));
            match still {
                Some((i, true)) => {
                    let key = &self.apps[i].key;
                    if g.into.as_ref().is_none_or(|x| x.0 != *key) { g.into = Some((key.clone(), Instant::now())); }
                    if g.into.as_ref().is_some_and(|x| x.1.elapsed() >= JOIN) { g.aim.act = Act::Join; }
                }
                _ => g.into = None,
            }
        }
        let goal = ordem::seats(n, held_key, g.aim);
        let f = if moves() { 1.0 - (-g.step.elapsed().as_secs_f32() * 18.0).exp() } else { 1.0 };
        g.step = Instant::now();
        g.seats = self.apps.iter().zip(goal).enumerate().map(|(i, (a, to))| {
            let at = g.seats.iter().find(|s| s.0 == a.key).map_or(to, |s| s.1);
            (a.key.clone(), if i == held_key || (to - at).abs() < 0.01 { to } else { at + (to - at) * f })
        }).collect();
        self.hold_hand(d, g.mon, k, c);
        self.carry = Some(g);
    }
    fn drop_app(&mut self, g: Carry, paths: &Paths) {
        self.fresh(paths);
        let Some(n) = self.apps.iter().position(|a| a.key == g.key) else { return };
        if g.aim.act == Act::Join {
            let Some(to) = g.into.and_then(|i| self.app(&i.0)).map(|a| a.target.clone()) else { return };
            let held = self.apps[n].target.clone();
            return self.change_pins("", paths, |s| grupos::join(s, &held, &to));
        }
        let (old, group) = ((self.state.pins.clone(), self.state.groups.clone()), grupos::id_of(&g.key).is_some());
        let aim = g.soon.unwrap_or(g.aim);
        if !ordem::settle(&mut self.apps, &mut self.state.pins, n, aim) { return; }
        self.save(paths);
        if aim.act == Act::Unpin { self.offer(Back::Pins(old.0, old.1), if group { "Grupo desafixado" } else { "App desafixado" }); }
    }
    /// O app puxado da pastinha: segue o mouse e, solto fora dela, volta para a barra.
    fn pulling(&mut self, d: &Desk, c: POINT) {
        let Some(mut g) = self.pull.take() else { return };
        let Some((mon, card)) = self.fly.as_ref().filter(|f| f.tab == Tab::Group).zip(self.bodies.iter().find(|b| b.what == What::Fly && b.shown)).map(|(f, b)| (f.mon, b.rect)) else { self.version += 1; return };
        // O botao subiu sem aviso: desiste.
        if held() { g.lost = None; } else if g.lost.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(300) { self.version += 1; return; }
        let k = dpi(HMONITOR(mon as _));
        g.on |= ((c.x - g.from.x).abs().max((c.y - g.from.y).abs()) as f32) >= 6.0 * k;
        g.out = unsafe { !PtInRect(&card, c).as_bool() };
        if g.on { self.hold_hand(d, mon, k, c); }
        self.pull = Some(g);
    }
    /// A janela do app na mao, com o meio do icone no mouse.
    fn hold_hand(&mut self, d: &Desk, mon: isize, k: f32, c: POINT) {
        let side = d.bar_at(mon);
        let Some(b) = self.bodies.iter_mut().find(|b| b.what == What::Hand) else { return };
        b.scale = k;
        let (w, h) = desenho::hand_size(side.icon);
        let mid = side.icon * 1.25 / 2.0 + 2.0;
        let y = if side.top { mid } else { h - mid };
        let _ = b.fit((c.x - (w / 2.0 * k) as i32, c.y - (y * k) as i32), ((w * k).round() as i32, (h * k).round() as i32), 0.0, 0.0);
    }
    /// O painel tambem muda o estado (os fixados): le de novo se o arquivo mudou.
    fn fresh(&mut self, paths: &Paths) {
        let seen = std::fs::metadata(paths.state_file()).ok().and_then(|m| m.modified().ok());
        if seen != self.state_seen { self.state = paths.load_state(); grupos::tidy(&mut self.state); self.state_seen = seen; self.version += 1; self.tray_seen = 0; }
    }
    fn save(&mut self, paths: &Paths) {
        grupos::tidy(&mut self.state);
        let _ = paths.save_state(&self.state);
        self.state_seen = std::fs::metadata(paths.state_file()).ok().and_then(|m| m.modified().ok());
        self.version += 1;
    }
    /// Fecha o menu quando outra janela toma o lugar dele, ou com um clique fora.
    fn watch_menu(&mut self, d: &Desk) {
        let Some(o) = &mut self.menu else { BEAM.set(false); return };
        o.glide(Instant::now());
        if o.armed.is_some_and(|a| a.1.elapsed() >= menu::ARMED) { o.armed = None; }
        if o.sure.as_ref().is_some_and(|a| a.1.elapsed() >= menu::ARMED) { o.sure = None; }
        let Some(b) = self.bodies.iter().find(|b| b.what == What::Menu && b.shown) else { return };
        let mut front = unsafe { GetForegroundWindow() } == b.hwnd;
        if front { o.focused = true; }
        let mut c = POINT::default();
        unsafe { let _ = GetCursorPos(&mut c); }
        let at = ((c.x - b.rect.left) as f32 / b.scale, (c.y - b.rect.top) as f32 / b.scale);
        let inside = unsafe { PtInRect(&b.rect, c).as_bool() };
        let beam = inside && o.grip.is_none() && b.hits.iter().find(|x| x.0.has(at)).is_some_and(|x| x.1 == Hit::Search);
        // O Windows so pergunta pelo cursor quando o mouse anda: troca ja.
        if BEAM.replace(beam) != beam && inside { unsafe { if let Ok(c) = LoadCursorW(None, if beam { IDC_IBEAM } else { IDC_ARROW }) { SetCursor(c); } } }
        if o.grip.is_some() {
            if held() {
                let l = desenho::menu_list(&d.menu, (b.size.0 as f32 / b.scale, b.size.1 as f32 / b.scale));
                let total = menu::layout(&d.menu, menu::apps().as_ref().map(|a| a.as_slice()), &self.state, &o.field.text, &o.found, o.only, l.w).1;
                o.pull(l, total, at.1);
                return;
            }
            o.grip = None;
        }
        if o.field.marking {
            if held() {
                let was = o.field.caret;
                o.field.drag(desenho::menu_letter(&self.pen, &d.menu, &o.field.text, at.0 - desenho::menu_field((0.0, 0.0)).x + o.field.shift));
                if o.field.caret != was { o.blink = Instant::now(); }
                return;
            }
            o.field.marking = false;
        }
        let away = unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0 && !PtInRect(&b.rect, c).as_bool() && !self.bodies.iter().any(|x| matches!(x.what, What::Bar(_)) && PtInRect(&x.seat, c).as_bool()) };
        // Logo que abre, outra janela ainda pode ficar com o teclado: insiste, para dar para digitar direto.
        if !front && !away && o.born.elapsed() < Duration::from_millis(700) { unsafe { to_front(b.hwnd); front = true; } }
        if (o.focused && !front) || away { self.menu = None; BEAM.set(false); }
    }
    /// A tecla Windows: o menu abre no monitor do mouse, ou no da barra que houver.
    fn key_menu(&mut self, d: &Desk) {
        let mut c = POINT::default();
        let m = unsafe { let _ = GetCursorPos(&mut c); MonitorFromPoint(c, MONITOR_DEFAULTTONEAREST).0 as isize };
        let bars = || self.bodies.iter().filter(|b| matches!(b.what, What::Bar(_)));
        if let Some(h) = bars().find(|b| b.what == What::Bar(m)).or_else(|| bars().next()).map(|b| b.hwnd.0 as isize) { self.toggle_menu(h, d); }
    }
    fn toggle_menu(&mut self, h: isize, d: &Desk) {
        if self.menu.take().is_some() { return; }
        let Some(b) = self.bodies.iter().find(|b| b.hwnd.0 as isize == h) else { return };
        let What::Bar(mon) = b.what else { return };
        let x = b.hits.iter().find(|x| x.1 == Hit::Start).map_or(0.0, |x| x.0.x);
        self.menu = Some(Open::new(mon, b.rect.left + (x * b.scale) as i32));
        menu::refresh();
        self.arrange(d);
        if let Some(b) = self.bodies.iter_mut().find(|b| b.what == What::Menu) { b.drawn = 0; }
    }
    fn launch(&mut self, target: &str, paths: &Paths) {
        self.menu = None;
        open(target);
        *self.state.used.entry(target.into()).or_default() += 1;
        self.save(paths);
    }
    /// Um arquivo, conta ou comando da busca. O que desliga ou apaga so age na segunda vez.
    fn extra(&mut self, x: &Extra, h: HWND, paths: &Paths) {
        if !self.menu.as_mut().is_some_and(|o| o.confirm(x, Instant::now())) { return; }
        self.menu = None;
        busca::act(x, h, paths);
    }
    fn menu_event(&mut self, m: u32, w: usize, l: isize, d: &Desk, paths: &Paths) {
        let Some(b) = self.bodies.iter().find(|b| b.what == What::Menu) else { return };
        let (h, size) = (b.hwnd, (b.size.0 as f32 / b.scale, b.size.1 as f32 / b.scale));
        let at = (l as i16 as f32 / b.scale, (l >> 16) as i16 as f32 / b.scale);
        let hit = b.hits.iter().find(|x| x.0.has(at)).map(|x| x.1.clone());
        let all = menu::apps();
        let list = desenho::menu_list(&d.menu, size);
        let Some(o) = &mut self.menu else { return };
        let (found, only) = (o.found.clone(), o.only);
        let cells = |s: &State, q: &str| menu::layout(&d.menu, all.as_ref().map(|a| a.as_slice()), s, q, &found, only, list.w);
        match m {
            WM_CHAR => {
                o.blink = Instant::now();
                // 127: Ctrl + apagar.
                if !match w as u32 { 8 => o.field.erase(false, false), 127 => o.field.erase(false, true), c if c >= 32 => char::from_u32(c).is_some_and(|c| o.field.put(c.encode_utf8(&mut [0; 4]))), _ => false } { return; }
                (o.sel, o.scroll, o.drawn, o.armed, o.sure) = (0, 0.0, 0.0, None, None);
            }
            WM_KEYDOWN => {
                let k = VIRTUAL_KEY(w as u16);
                let (dx, dy) = match k { VK_LEFT => (-1, 0), VK_RIGHT | VK_TAB => (1, 0), VK_UP => (0, -1), VK_DOWN => (0, 1), _ => (0, 0) };
                if k == VK_ESCAPE { if o.field.text.is_empty() { self.menu = None; } else { (o.field, o.sel, o.scroll, o.drawn, o.sure) = (Default::default(), 0, 0.0, 0.0, None); } return; }
                let mut done = o.field.key(k, l as u8);
                if done != Done::No { o.blink = Instant::now(); }
                if matches!(done, Done::Copy | Done::Cut) {
                    let r = o.field.marked();
                    // So tira do campo o que foi mesmo copiado.
                    let copied = !r.is_empty() && campo::copy(h, o.field.part(r));
                    done = if copied && done == Done::Cut && o.field.erase(false, false) { Done::Changed } else { Done::Moved };
                }
                if done == Done::Paste { done = if campo::paste(h).is_some_and(|s| o.field.put(&s)) { Done::Changed } else { Done::Moved }; }
                if done == Done::Changed { (o.sel, o.scroll, o.drawn, o.armed, o.sure) = (0, 0.0, 0.0, None, None); }
                if done != Done::No { return; }
                if k == VK_RETURN {
                    // Segurar o Enter nao vale como confirmar.
                    if l & HELD != 0 { return; }
                    match cells(&self.state, &o.field.text).0.into_iter().filter(|c| c.1.opens()).map(|c| c.1.item().clone()).nth(o.sel) {
                        Some(Cell::Extra(x)) => self.extra(&x, h, paths),
                        Some(c) => if let Some(t) = c.app().and_then(|i| all.as_ref()?.get(i).map(|e| e.target.clone())) { self.launch(&t, paths); },
                        None => {}
                    }
                    return;
                }
                if (dx, dy) != (0, 0) { let (c, total) = cells(&self.state, &o.field.text); o.sel = menu::step(&c, o.sel, dx, dy); o.reveal(&c, list.h, total); }
            }
            WM_MOUSEWHEEL => { let total = cells(&self.state, &o.field.text).1; o.scroll = (o.scroll - (w >> 16) as i16 as f32 / 120.0 * 90.0).clamp(0.0, (total - list.h).max(0.0)); }
            WM_CLOSE => self.menu = None,
            WM_LBUTTONDOWN => {
                unsafe { if GetForegroundWindow() != h { to_front(h); } }
                o.held = matches!(hit, Some(Hit::Scroll | Hit::Search));
                match hit {
                    Some(Hit::Scroll) => { unsafe { SetCapture(h); } let total = cells(&self.state, &o.field.text).1; o.grab(list, total, at.1); }
                    Some(Hit::Search) => {
                        unsafe { SetCapture(h); }
                        let i = desenho::menu_letter(&self.pen, &d.menu, &o.field.text, at.0 - desenho::menu_field(size).x + o.field.shift);
                        o.field.press(i, w & 4 != 0, Instant::now(), Duration::from_millis(unsafe { GetDoubleClickTime() } as u64));
                        o.blink = Instant::now();
                    }
                    _ => {}
                }
            }
            // Soltar a barra de rolagem, ou o texto marcado, em cima de um app nao abre o app.
            WM_LBUTTONUP if o.grip.take().is_some() | std::mem::take(&mut o.held) => unsafe { let _ = ReleaseCapture(); },
            WM_LBUTTONUP => match hit {
                Some(Hit::Open(t)) => self.launch(&t, paths),
                Some(Hit::Extra(x)) => self.extra(&x, h, paths),
                Some(Hit::Only(x)) => (o.only, o.sel, o.scroll, o.drawn, o.sure) = (x, 0, 0.0, 0.0, None),
                Some(Hit::Reveal(f)) => { self.menu = None; busca::reveal(&f); }
                Some(Hit::Pin(t)) => { let s = &mut self.state.start; if let Some(i) = s.iter().position(|x| *x == t) { s.remove(i); } else { s.push(t); } self.save(paths); }
                Some(Hit::Settings) => { self.menu = None; open(&menu::settings()); }
                Some(Hit::Power(p)) => if o.press(p, Instant::now()) { self.menu = None; menu::power(p, paths); },
                _ => {}
            },
            WM_RBUTTONUP if hit == Some(Hit::Settings) => { self.menu = None; open_panel("menu"); }
            WM_RBUTTONUP if matches!(hit, Some(Hit::Extra(_))) => if let Some(Hit::Extra(Extra::File(f))) = hit {
                match popup(h, &[(1, "Mostrar na pasta"), (2, "Copiar o caminho")]) { 1 => { self.menu = None; busca::reveal(&f); } 2 => { campo::copy(h, &f.path()); } _ => {} }
            },
            WM_RBUTTONUP => if let Some(Hit::Open(t)) = hit {
                let at = self.state.start.iter().position(|x| *x == t);
                let mut rows = vec![(1, if at.is_some() { "Desafixar do menu" } else { "Fixar no menu" })];
                if at.is_some() { rows.extend([(2, "Mover para antes"), (3, "Mover para depois")]); }
                if self.state.used.contains_key(&t) { rows.push((4, "Tirar dos mais usados")); }
                let s = &mut self.state;
                match (popup(h, &rows), at) {
                    (1, Some(i)) => { s.start.remove(i); }
                    (1, None) => s.start.push(t),
                    (2, Some(i)) if i > 0 => s.start.swap(i, i - 1),
                    (3, Some(i)) if i + 1 < s.start.len() => s.start.swap(i, i + 1),
                    (4, _) => { s.used.remove(&t); }
                    _ => return,
                }
                self.save(paths);
            },
            _ => {}
        }
    }
    fn click(&mut self, x: Hit, h: isize, d: &Desk) {
        let bar = self.bodies.iter().any(|b| b.hwnd.0 as isize == h && matches!(b.what, What::Bar(_)));
        match x {
            Hit::Start if d.menu.on => self.toggle_menu(h, d),
            Hit::Search | Hit::Scroll | Hit::Settings | Hit::Detail(_) | Hit::Slide(..) | Hit::Focus(_) | Hit::Twice(_) | Hit::Arrange | Hit::Link(_) | Hit::Clip(_) | Hit::ClipPin(_) | Hit::ClipDrop(_) | Hit::ClipsClear | Hit::ClipKind(_) | Hit::ClipKeep | Hit::ClipsOn | Hit::Task(_) | Hit::Photo | Hit::NoticesOn | Hit::Notice(_) | Hit::Month(_) | Hit::Run(_) | Hit::Undo => {}
            Hit::Raise => self.raise(),
            Hit::File(_) | Hit::Extra(_) | Hit::Only(_) | Hit::Pin(_) | Hit::Reveal(_) | Hit::Open(_) | Hit::Power(_) | Hit::Window(_) | Hit::Shut(_) | Hit::Card(_) | Hit::Quick(_) | Hit::Group(_) => {}
            Hit::Shot => shoot(),
            Hit::Sets => {
                let z = &d.zones;
                let rows: Vec<(usize, &str)> = z.sets.iter().enumerate().map(|(n, s)| (n + 1, s.name.as_str())).chain([(999, "Organizar janelas…")]).collect();
                match popup(HWND(h as _), &rows) as usize { 0 => {} 999 => open_panel("janelas"), n => if let Some(s) = z.sets.get(n - 1) { crate::areas::restore(s, z.open); } }
            }
            Hit::Start => keys(&[VK_LWIN]),
            Hit::Desktop => keys(&[VK_LWIN, VK_D]),
            Hit::Panel => open_panel(if bar { "barra" } else { "widgets" }),
            Hit::Tray(id) => bandeja::press(id, Press::Left),
            Hit::More => { self.open = !self.open; self.tray_seen = 0; }
            Hit::Volume => self.source.order(Order::Mute),
            Hit::Order(o) => self.source.order(o),
            Hit::App(k) => {
                let wins = self.running.iter().find(|r| r.key == k).map(|r| r.windows.clone()).unwrap_or_default();
                let front = unsafe { GetForegroundWindow() };
                // Com varias, uma caixa de dialogo na frente conta como a janela dona dela: senao o clique nunca passaria para a proxima.
                let front = if wins.len() > 1 { unsafe { GetAncestor(front, GA_ROOTOWNER) } } else { front };
                match (wins.len(), wins.iter().position(|w| *w == front)) {
                    (0, _) => if let Some(a) = self.app(&k) { open(&a.target); },
                    (1, Some(_)) => unsafe { let _ = PostMessageW(front, WM_SYSCOMMAND, WPARAM(SC_MINIMIZE as usize), LPARAM(0)); },
                    // `wins` vem da frente para o fundo: a do fundo e a que faz mais tempo.
                    (_, Some(_)) => show(*wins.last().unwrap()),
                    _ => show(wins[0]),
                }
            }
        }
    }
    /// Traz o tocador para a frente, ou o abre.
    fn raise(&mut self) {
        let Some((app, path)) = self.source.info.lock().unwrap().music.as_ref().map(|m| (m.app.to_lowercase(), m.voice.as_ref().map(|v| v.path.clone()).unwrap_or_default())) else { return };
        let mine = |k: &str| k == path.to_lowercase() || !app.is_empty() && (k.ends_with(&app) || k.rsplit('\\').next().is_some_and(|n| n.trim_end_matches(".exe") == app));
        match self.running.iter().find(|r| mine(&r.key)).and_then(|r| r.windows.first().copied()) { Some(w) => show(w), None => open(&path) }
    }
    fn tray_menu(&mut self, h: HWND, id: u64, paths: &Paths) {
        let Some(key) = self.icons.iter().find(|i| i.id == id).map(|i| i.key.clone()) else { return };
        let at = self.state.tucked.iter().position(|k| *k == key);
        if popup(h, &[(1, if at.is_some() { "Mostrar sempre" } else { "Guardar atrás da seta" })]) != 1 { return; }
        match at { Some(i) => { self.state.tucked.remove(i); } None => self.state.tucked.push(key) }
        self.tray_seen = 0;
        self.save(paths);
    }
    fn menu(&mut self, h: HWND, key: &str, paths: &Paths) {
        let Some(a) = self.app(key).cloned() else { return };
        let inside = grupos::of(&self.state.groups, &a.target).is_some();
        let wins = self.running.iter().find(|r| r.key == key).map(|r| r.windows.clone()).unwrap_or_default();
        let mut rows = vec![(1, "Abrir nova janela"), (2, if inside { "Tirar do grupo" } else if a.pinned { "Desafixar" } else { "Fixar na barra" })];
        if a.pinned && !inside { rows.extend([(4, "Mover para a esquerda"), (5, "Mover para a direita")]); }
        if !wins.is_empty() { rows.push((3, if wins.len() > 1 { "Fechar todas" } else { "Fechar" })); }
        use cartao::Do;
        let what = match popup(h, &rows) { 1 => Do::Open, 2 => Do::Pin, 3 => Do::Close, 4 => Do::Left, 5 => Do::Right, _ => return };
        self.app_do(key, what, paths);
    }
    /// O que o menu ou o cartao de um app manda fazer.
    fn app_do(&mut self, key: &str, what: cartao::Do, paths: &Paths) {
        use cartao::Do;
        // O menu pode ter ficado aberto por um bom tempo.
        self.fresh(paths);
        let Some(target) = self.app(key).map(|a| a.target.clone()) else { return };
        if let (Do::Pin, Some(id)) = (what, grupos::of(&self.state.groups, &target)) { return self.change_pins("App fora do grupo", paths, |s| grupos::leave(s, id, &target)); }
        let old = (self.state.pins.clone(), self.state.groups.clone());
        let pins = &mut self.state.pins;
        let at = pins.iter().position(|p| p.eq_ignore_ascii_case(&target));
        match (what, at) {
            (Do::Open, _) => return open(&target),
            (Do::Close, _) => { for w in self.running.iter().filter(|r| r.key == key).flat_map(|r| &r.windows) { unsafe { let _ = PostMessageW(*w, WM_CLOSE, WPARAM(0), LPARAM(0)); } } return; }
            (Do::Pin, Some(i)) => { pins.remove(i); self.offer(Back::Pins(old.0, old.1), "App desafixado"); }
            (Do::Pin, None) => pins.push(target),
            (Do::Left, Some(i)) if i > 0 => pins.swap(i, i - 1),
            (Do::Right, Some(i)) if i + 1 < pins.len() => pins.swap(i, i + 1),
            _ => return,
        }
        self.save(paths);
        self.look_apps(unsafe { GetForegroundWindow() });
    }
}

#[link(name = "user32")]
extern "system" { fn MessageBeep(kind: u32) -> i32; }
/// Muda o tamanho da barra que aparece neste monitor.
fn bar_to(paths: &Paths, mon: isize, to: f32) {
    let name = device(HMONITOR(mon as _)).unwrap_or_default();
    let _ = paths.edit(|c| { let b = crate::rapido::bar_of(&mut c.desk, &name); if b.height == to { return false; } crate::rapido::resize(b, to); true });
}
fn fly(tab: Tab, mon: isize, x: i32) -> Fly {
    let now = Instant::now();
    Fly { back: false, tab, mon, x, months: 0, held: None, level: None, front: unsafe { GetForegroundWindow() }.0 as isize, born: now, tiles: None, grab: None, glide: Vec::new(), tall: None, dropped: false, step: now, edit: false, click: None, twice: None, card: None, clips: Default::default(), blink: now, focused: false, group: None, quick: Default::default() }
}
/// O Windows esta com as animacoes ligadas (Acessibilidade > Efeitos visuais).
/// Em que ponto do caminho esta o aviso que sai da capsula.
fn birth(s: &Sign, d: &Desk) -> (f32, f32) { if moves() { s.birth(s.what.secs(&d.osd), Instant::now()).unwrap_or((0.0, 0.0)) } else { (1.0, 1.0) } }
/// A escala do aviso em relacao a da barra.
fn birth_scale(d: &Desk, bar: RECT, k: f32) -> f32 { dpi(unsafe { MonitorFromRect(&bar, MONITOR_DEFAULTTONEAREST) }) * d.osd.scale.clamp(0.5, 3.0) / k.max(0.1) }
fn moves() -> bool { let mut on = BOOL(1); unsafe { let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); } on.as_bool() }
/// O nome do monitor, que continua o mesmo depois de reiniciar.
fn device(m: HMONITOR) -> Option<String> {
    let mut i = MONITORINFOEXW::default();
    i.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    unsafe { GetMonitorInfoW(m, &mut i as *mut _ as _).as_bool().then(|| String::from_utf16_lossy(&i.szDevice).trim_end_matches('\0').into()) }
}
impl Body {
    /// O tamanho e a transparencia no caminho de abrir: `t` de 0 a 1, a partir do lado da barra.
    fn pop(&self, t: f32, top: bool) -> Result<()> {
        if self.what == What::Toast { self.clip.SetOffset(Vector2::default())?; self.face.SetClip(None)?; }
        let k = 0.9 + 0.1 * t;
        self.root.SetCenterPoint(Vector3 { X: self.size.0 as f32 / 2.0, Y: if top { 0.0 } else { self.size.1 as f32 }, Z: 0.0 })?;
        self.root.SetScale(Vector3 { X: k, Y: k, Z: 1.0 })?;
        self.root.SetOpacity(t)
    }
    /// O aviso sai da capsula e depois volta a ela, `grow` e `seen` como em `onda::Birth`. `from`: o tamanho do desenho de onde ele sai.
    fn grow(&self, grow: f32, seen: f32, top: bool, from: (f32, f32)) -> Result<()> {
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        let (cw, ch) = (capsula::mix(from.0.min(w), w, grow).min(w), capsula::mix(from.1.min(h), h, grow).min(h));
        // No impulso, o aviso inteiro passa do ponto com a borda.
        let big = grow.max(1.0);
        self.root.SetCenterPoint(Vector3 { X: w / 2.0, Y: h / 2.0, Z: 0.0 })?;
        self.root.SetScale(Vector3 { X: big, Y: big, Z: 1.0 })?;
        self.root.SetOpacity(seen)?;
        self.clip.SetOffset(Vector2 { X: (w - cw) / 2.0, Y: if top { 0.0 } else { h - ch } })?;
        self.clip.SetSize(Vector2 { X: cw, Y: ch })?;
        self.clip.SetCornerRadius(Vector2 { X: ch / 2.0, Y: ch / 2.0 })?;
        if grow >= 1.0 { self.face.SetClip(None) } else { self.face.SetClip(&self.trim) }
    }
    /// Um ponto da tela no desenho. Na barra, a folga em volta conta como a parte dela mais proxima.
    fn local(&self, c: POINT) -> (f32, f32) {
        let at = ((c.x - self.rect.left) as f32 / self.scale, (c.y - self.rect.top) as f32 / self.scale);
        if !matches!(self.what, What::Bar(_)) { return at; }
        let end = |v: i32| (v as f32 / self.scale - 0.5).max(0.5);
        (at.0.clamp(0.5, end(self.size.0)), at.1.clamp(0.5, end(self.size.1)))
    }
    fn hit(&self, at: (f32, f32)) -> Option<&(Area, Hit)> { if matches!(self.what, What::Bar(_)) { reached(&self.hits, at) } else { self.hits.iter().find(|x| x.0.has(at)) } }
    /// Os icones da bandeja na tela, e o que esta sob o mouse.
    fn tray_spots(&self, all: &mut Vec<(u64, RECT)>, over: &mut Option<(u64, RECT, bool)>, c: POINT, inside: bool, top: bool) {
        for (a, h) in &self.hits {
            let Hit::Tray(id) = h else { continue };
            let x = |v: f32| self.rect.left + (v * self.scale) as i32;
            // Na barra vale a altura toda dela; no cartao, a casa do icone.
            let (up, down) = if matches!(self.what, What::Bar(_)) { (self.rect.top, self.rect.bottom) } else { (self.rect.top + (a.y * self.scale) as i32, self.rect.top + ((a.y + a.h) * self.scale) as i32) };
            let r = RECT { left: x(a.x), top: up, right: x(a.x + a.w), bottom: down };
            all.push((*id, r));
            if inside && matches!(self.hit(self.local(c)), Some((_, Hit::Tray(n))) if n == id) { *over = Some((*id, r, top)); }
        }
    }
    fn place(&mut self, pos: (i32, i32), size: (i32, i32)) -> Result<()> {
        let r = RECT { left: pos.0, top: pos.1, right: pos.0 + size.0, bottom: pos.1 + size.1 };
        self.rect = r;
        self.sit(r)
    }
    fn sit(&mut self, r: RECT) -> Result<()> {
        if r != self.seat { unsafe { SetWindowPos(self.hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE | SWP_NOZORDER)?; } self.seat = r; }
        Ok(())
    }
    /// Recorta a janela: fora do pedaco, o mouse (e o que a pessoa ve) e do app que esta embaixo.
    fn cut(&mut self, r: Option<RECT>) {
        if r == self.hole { return; }
        unsafe {
            let g = r.map_or(HRGN::default(), |r| CreateRectRgn(r.left, r.top, r.right, r.bottom));
            // Aceito, o recorte passa a ser do Windows.
            if SetWindowRgn(self.hwnd, g, false) != 0 { self.hole = r; } else if r.is_some() { let _ = DeleteObject(g); }
        }
    }
    /// A barra entre a capsula e o tamanho inteiro. A janela fica parada o tempo todo: se ela andasse, o desenho so a alcancaria no quadro seguinte, e a capsula saltaria. Recolhida, um recorte deixa o resto da beirada para o app que esta embaixo.
    fn morph(&mut self, side: &Bar) -> Result<()> {
        let (p, full, k) = (self.cap.p, self.rect, self.scale);
        let small = capsula::seat(full, self.mon, side.top, self.cap.glow, k);
        let now = capsula::between(small, full, p);
        let (seat, hole) = capsula::frame(full, self.strip, self.mon, side.top, k, p);
        // O desenho acompanha a beirada; o recorte e que cresce.
        let drop = if side.top { now.top - full.top } else { now.bottom - full.bottom };
        let (w, h) = ((now.right - now.left) as f32, (now.bottom - now.top) as f32);
        self.root.SetOffset(Vector3 { X: (full.left - seat.left) as f32, Y: (full.top + drop - seat.top) as f32, Z: 0.0 })?;
        self.clip.SetOffset(Vector2 { X: (now.left - full.left) as f32, Y: (now.top - full.top - drop) as f32 })?;
        self.clip.SetSize(Vector2 { X: w, Y: h })?;
        let r = capsula::mix(h / 2.0, self.radius, p).min(h / 2.0).min(w / 2.0);
        self.clip.SetCornerRadius(Vector2 { X: r, Y: r })?;
        if p >= 1.0 { self.face.SetClip(None)?; } else { self.face.SetClip(&self.trim)?; }
        self.face.SetOpacity(((p - 0.15) / 0.6).clamp(0.0, 1.0))?;
        let c = side.skin.accent;
        // Misturada com branco, a cor do tema continua visivel sobre um app escuro ou claro.
        let light = |v: u8| ((v as u32 * 3 + 255 * 2) / 5) as u8;
        self.paint.SetColor(Color { A: 255, R: light(c[0]), G: light(c[1]), B: light(c[2]) })?;
        self.tint.SetOpacity(capsula::mix(0.5, 0.95, self.cap.glow) * (1.0 - p * 2.5).max(0.0) * (1.0 - self.hush))?;
        self.sit(seat)?;
        self.cut(hole);
        Ok(())
    }
    fn fit(&mut self, pos: (i32, i32), size: (i32, i32), radius: f32, blur: f32) -> Result<()> {
        let size = (size.0.max(8), size.1.max(8));
        if size != self.size {
            unsafe {
                self.ctx.OMSetRenderTargets(None, None);
                self.ctx.ClearState();
                self.ctx.Flush();
                self.swap.ResizeBuffers(0, size.0 as u32, size.1 as u32, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))?;
            }
            self.size = size;
            self.drawn = 0;
        }
        let v = Vector2 { X: size.0 as f32, Y: size.1 as f32 };
        let k = (radius * self.scale).min(v.X / 2.0).min(v.Y / 2.0);
        self.root.SetSize(v)?;
        self.back.SetSize(v)?;
        self.face.SetSize(v)?;
        self.tint.SetSize(v)?;
        self.radius = k;
        self.back.SetOpacity(blur.clamp(0.0, 1.0))?;
        self.clip.SetSize(v)?;
        self.clip.SetCornerRadius(Vector2 { X: k, Y: k })?;
        self.place(pos, size)
    }
    fn fit_bar(&mut self, pos: (i32, i32), size: (i32, i32), side: &Bar) -> Result<()> {
        // A janela da barra vai alem do desenho dela, e recolhida nao pode crescer nem por um instante: aqui so muda o que ela guarda, e o `morph` a poe no lugar.
        let now = RECT { left: pos.0, top: pos.1, right: pos.0 + size.0, bottom: pos.1 + size.1 };
        let seat = std::mem::replace(&mut self.seat, now);
        let r = self.fit(pos, size, side.skin.radius, side.skin.blur);
        self.seat = seat;
        r?;
        self.morph(side)
    }
}
/// Reserva a faixa da tela para as janelas maximizadas nao passarem por baixo.
fn dock(b: &mut Body, top: bool, mon: RECT, h: i32) -> RECT {
    unsafe {
        let mut a = appbar(b.hwnd);
        if !b.docked {
            // Um registro esquecido (o WinRust reiniciou, ou respondeu tarde) faz o novo ser recusado, e a barra iria para cima da propria faixa.
            SHAppBarMessage(ABM_REMOVE, &mut a);
            b.docked = SHAppBarMessage(ABM_NEW, &mut a) != 0;
            if !b.docked { return mon; }
        }
        a.uEdge = if top { ABE_TOP } else { ABE_BOTTOM };
        let strip = |r: RECT| if top { RECT { bottom: r.top + h, ..r } } else { RECT { top: r.bottom - h, ..r } };
        a.rc = strip(mon);
        SHAppBarMessage(ABM_QUERYPOS, &mut a);
        a.rc = strip(a.rc);
        let want = a.rc;
        if SHAppBarMessage(ABM_SETPOS, &mut a) == 0 { return want; }
        strip(a.rc)
    }
}

/// Um menu do Windows no mouse; devolve o numero escolhido.
fn popup(h: HWND, rows: &[(usize, &str)]) -> i32 {
    unsafe {
        let Ok(m) = CreatePopupMenu() else { return 0 };
        for (id, t) in rows { let _ = AppendMenuW(m, MF_STRING, *id, &HSTRING::from(crate::idioma::tr(t))); }
        let mut c = POINT::default();
        let _ = GetCursorPos(&mut c);
        let _ = SetForegroundWindow(h);
        let r = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, c.x, c.y, 0, h, None);
        let _ = DestroyMenu(m);
        r.0
    }
}
fn monitors() -> Vec<(HMONITOR, MONITORINFO)> {
    unsafe extern "system" fn add(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(m, &mut i).as_bool() { (*(l.0 as *mut Vec<(HMONITOR, MONITORINFO)>)).push((m, i)); }
        true.into()
    }
    let mut v = Vec::new();
    unsafe { let _ = EnumDisplayMonitors(None, None, Some(add), LPARAM(&mut v as *mut _ as isize)); }
    v
}
pub fn handles() -> Vec<HMONITOR> { let mut v = monitors(); v.sort_by_key(|m| m.1.dwFlags & MONITORINFOF_PRIMARY == 0); v.into_iter().map(|m| m.0).collect() }
/// Cada monitor: a alca, a tela toda e a area livre.
pub fn rects() -> Vec<(isize, RECT, RECT)> { monitors().into_iter().map(|m| (m.0.0 as isize, m.1.rcMonitor, m.1.rcWork)).collect() }
/// Uma janela comum, com moldura, que da para mudar de tamanho.
pub fn framed(h: HWND) -> bool { unsafe { let s = GetWindowLongW(h, GWL_STYLE) as u32; s & WS_CAPTION.0 == WS_CAPTION.0 && s & WS_THICKFRAME.0 != 0 } }
/// Largura sobre altura da area livre de um monitor.
pub fn shape(m: isize) -> f32 { monitors().into_iter().find(|x| x.0.0 as isize == m).map_or(16.0 / 9.0, |x| { let r = x.1.rcWork; (r.right - r.left) as f32 / (r.bottom - r.top).max(1) as f32 }) }
pub fn spawn(args: &[&str]) { if let Ok(e) = std::env::current_exe() { let _ = std::process::Command::new(e).args(args).spawn(); } }
pub fn shoot() { spawn(&["--recortar"]) }
/// Os monitores ligados: a alca, o nome e se e o principal.
pub fn screens() -> Vec<(isize, String, bool)> { monitors().into_iter().map(|m| (m.0.0 as isize, device(m.0).unwrap_or_default(), m.1.dwFlags & MONITORINFOF_PRIMARY != 0)).collect() }
pub fn dpi(m: HMONITOR) -> f32 { let (mut x, mut y) = (96, 96); unsafe { let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y); } x.max(96) as f32 / 96.0 }

/// A area livre do monitor principal, a 100%, sem a faixa em que a barra nova esta: recolhivel, ela nao reserva lugar.
pub fn room() -> Area {
    let Some((m, i)) = monitors().into_iter().find(|m| m.1.dwFlags & MONITORINFOF_PRIMARY != 0) else { return crate::desenho::area(0.0, 0.0, 1920.0, 1040.0) };
    let mut r = i.rcWork;
    let mut h = HWND::default();
    for _ in 0..16 {
        h = match unsafe { FindWindowExW(None, h, w!("GlassTotalBarra"), None) } { Ok(n) if !n.is_invalid() => n, _ => break };
        let mut b = RECT::default();
        if unsafe { IsWindowVisible(h).as_bool() && GetWindowRect(h, &mut b).is_ok() } { r = beside(r, b); }
    }
    let k = dpi(m);
    crate::desenho::area(r.left as f32 / k, r.top as f32 / k, (r.right - r.left) as f32 / k, (r.bottom - r.top) as f32 / k)
}
/// O que sobra de `r` sem a barra `b`, que fica no alto ou embaixo.
fn beside(r: RECT, b: RECT) -> RECT {
    if b.left >= r.right || b.right <= r.left || b.top >= r.bottom || b.bottom <= r.top || b.bottom - b.top > (r.bottom - r.top) / 3 { return r; }
    if b.top - r.top < r.bottom - b.bottom { RECT { top: b.bottom, ..r } } else { RECT { bottom: b.top, ..r } }
}

pub fn title_of(h: HWND) -> String { let mut b = [0u16; 256]; let n = unsafe { GetWindowTextW(h, &mut b) }; String::from_utf16_lossy(&b[..n.max(0) as usize]) }
pub fn path_of(pid: u32) -> String {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let (mut b, mut n) = ([0u16; 1024], 1024u32);
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(p);
        if ok { String::from_utf16_lossy(&b[..n as usize]) } else { String::new() }
    }
}
/// O que abre o programa desta janela: o caminho dele, ou a identidade de um app da loja.
pub fn target_of(h: HWND, pid: u32) -> String {
    let exe = path_of(pid);
    // Apps da loja moram todos no mesmo programa: quem os separa e a identidade.
    let store = exe.to_lowercase().ends_with("applicationframehost.exe");
    let id = if store { app_id(h).or_else(|| core_window(h).and_then(package_id)) } else { package_id(pid) };
    id.map_or(exe, |i| format!("shell:AppsFolder\\{i}"))
}
/// Os programas abertos, como a barra os conhece, sem repetir. Para o painel, que roda em outro processo.
pub fn open_targets() -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for h in task_windows() {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(h, Some(&mut pid)); }
        let t = target_of(h, pid);
        if !t.is_empty() && !crate::ordem::pinned(&v, &t) { v.push(t); }
    }
    v
}
/// A identidade de um programa instalado pela loja.
fn package_id(pid: u32) -> Option<String> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut b, mut n) = ([0u16; 512], 512u32);
        let r = GetApplicationUserModelId(p, &mut n, PWSTR(b.as_mut_ptr()));
        let _ = CloseHandle(p);
        (r == ERROR_SUCCESS && n > 1).then(|| String::from_utf16_lossy(&b[..n as usize - 1]))
    }
}
/// O processo do app dentro da moldura que o Windows desenha para ele.
fn core_window(h: HWND) -> Option<u32> {
    let mut pid = 0;
    unsafe { let c = FindWindowExW(h, None, w!("Windows.UI.Core.CoreWindow"), None).ok()?; GetWindowThreadProcessId(c, Some(&mut pid)); }
    (pid != 0).then_some(pid)
}
fn app_id(h: HWND) -> Option<String> {
    const ID: PROPERTYKEY = PROPERTYKEY { fmtid: windows::core::GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3), pid: 5 };
    unsafe {
        let s: IPropertyStore = SHGetPropertyStoreForWindow(h).ok()?;
        let v = s.GetValue(&ID).ok()?.to_string();
        (!v.is_empty()).then_some(v)
    }
}
/// As janelas que uma barra de tarefas mostra, inclusive minimizadas, da frente para o fundo.
pub fn task_windows() -> Vec<HWND> {
    unsafe extern "system" fn add(h: HWND, l: LPARAM) -> BOOL {
        let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
        let owned = GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid());
        let task = IsWindowVisible(h).as_bool() && (ex & WS_EX_APPWINDOW.0 != 0 || (!owned && ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) == 0));
        if task && GetWindowTextLengthW(h) > 0 && !crate::ui::novidades::is_notice(h) && !motor::cloaked(h) && !["Progman", "WorkerW", "Shell_TrayWnd"].contains(&motor::class_of(h).as_str()) { (*(l.0 as *mut Vec<HWND>)).push(h); }
        true.into()
    }
    let mut v = Vec::new();
    unsafe { let _ = EnumWindows(Some(add), LPARAM(&mut v as *mut _ as isize)); }
    v
}
/// O botao principal do mouse esta apertado.
pub fn held() -> bool { unsafe { GetAsyncKeyState(if GetSystemMetrics(SM_SWAPBUTTON) != 0 { VK_RBUTTON } else { VK_LBUTTON }.0 as i32) < 0 } }
/// Ha uma janela comum na frente de `me`? A lista vai da frente para o fundo e diz quais sao comuns.
fn sunk(order: &[(isize, bool)], me: isize) -> bool { order.iter().position(|w| w.0 == me).is_some_and(|n| order[..n].iter().any(|w| w.1)) }
/// Uma janela comum, com moldura, que ninguem esta arrastando.
fn loose(h: HWND) -> bool { unsafe { !IsIconic(h).as_bool() && !IsZoomed(h).as_bool() && motor::has_frame(GetWindowLongW(h, GWL_STYLE) as u32) && !held() } }
/// A barra reserva a faixa dela na tela. Com a capsula, a tela toda e das janelas maximizadas.
fn holds(b: &Bar) -> bool { b.reserve && !b.pill }
/// Desce (ou sobe) a janela e tira `less` da altura dela.
fn shift(h: HWND, go: i32, less: i32) {
    let mut r = RECT::default();
    unsafe { if GetWindowRect(h, &mut r).is_ok() { let _ = SetWindowPos(h, None, r.left, r.top + go, r.right - r.left, r.bottom - r.top - less, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOSENDCHANGING | SWP_ASYNCWINDOWPOS | if less == 0 { SWP_NOSIZE } else { SET_WINDOW_POS_FLAGS(0) }); } }
}
/// Tira `top` e `bottom` pixels da janela (ou devolve, se negativos). Sem perguntar antes: navegadores recusariam.
fn resize(h: HWND, top: i32, bottom: i32) -> bool {
    let mut r = RECT::default();
    unsafe { GetWindowRect(h, &mut r).is_ok() && SetWindowPos(h, None, r.left, r.top + top, r.right - r.left, r.bottom - r.top - top - bottom, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOSENDCHANGING | SWP_ASYNCWINDOWPOS).is_ok() }
}
/// Aberto pela tecla, o clique que daria o foco a este processo nao existiu: pega emprestada a vez da janela da frente.
pub unsafe fn to_front(h: HWND) {
    let _ = SetForegroundWindow(h);
    if GetForegroundWindow() == h { return; }
    let (me, other) = (GetCurrentThreadId(), GetWindowThreadProcessId(GetForegroundWindow(), None));
    crate::guarda::tap(0xE8);
    let tied = other != 0 && other != me && AttachThreadInput(me, other, true).as_bool();
    let _ = SetForegroundWindow(h);
    if tied { let _ = AttachThreadInput(me, other, false); }
}
/// Traz de volta uma janela minimizada. O Windows recusa o pedido comum se ela for de um programa aberto como administrador;
/// para essas vale a troca de janelas dele, a mesma do Alt + Tab.
unsafe fn restore(h: HWND) {
    if IsIconic(h).as_bool() && !ShowWindowAsync(h, SW_RESTORE).as_bool() { SwitchToThisWindow(h, true); }
}
fn show(h: HWND) {
    unsafe {
        restore(h);
        // Com uma caixa de dialogo aberta, quem recebe a vez e ela: o programa esta parado, esperando a resposta.
        let to = Some(GetLastActivePopup(h)).filter(|p| !p.is_invalid() && IsWindowVisible(*p).as_bool()).unwrap_or(h);
        // As vezes o Windows recusa e so faz o app piscar: de novo, como quem acabou de usar o teclado.
        if !SetForegroundWindow(to).as_bool() || GetForegroundWindow() != to { crate::guarda::tap(0xE8); let _ = SetForegroundWindow(to); }
    }
}
/// O que esta sob o mouse em uma barra. As pontas dela sao do primeiro e do ultimo modulo: o canto da tela e onde a mao para.
fn reached(hits: &Hits, at: (f32, f32)) -> Option<&(Area, Hit)> {
    if let Some(h) = hits.iter().find(|x| x.0.has(at)) { return Some(h); }
    let first = hits.iter().min_by(|a, b| a.0.x.total_cmp(&b.0.x))?;
    let last = hits.iter().max_by(|a, b| (a.0.x + a.0.w).total_cmp(&(b.0.x + b.0.w)))?;
    if at.0 < first.0.x && first.0.x <= 32.0 { return Some(first); }
    // Um titulo comprido na ponta nao e clicavel: so vale o que esta mesmo perto dela.
    (at.0 >= last.0.x + last.0.w && at.0 - last.0.x - last.0.w <= 32.0).then_some(last)
}
/// Ja da para soltar o mouse que uma janela do mod prendeu?
fn free(gone: bool, since: Duration) -> bool { gone || since > Duration::from_millis(150) }
/// Abre uma pasta no gerenciador de arquivos que a pessoa escolheu: sem dizer a acao, o Windows usa a padrao dela.
pub fn open_folder(path: &str) { unsafe { ShellExecuteW(None, windows::core::PCWSTR::null(), &HSTRING::from(path), None, None, SW_SHOWNORMAL); } }
pub fn open(target: &str) { if !target.is_empty() { unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(target), None, None, SW_SHOWNORMAL); } } }
/// Abre um link no app do cartao. Alguns trocam de tela sem sair de minimizados: a janela vem para a frente.
fn go(c: &cartao::Card, url: &str) {
    open(url);
    if let Some(w) = c.wins.first().filter(|_| c.kind != crate::atalhos::Kind::Other) { show(HWND(w.h as _)); }
}
fn open_panel(page: &str) { if let Ok(e) = std::env::current_exe() { let _ = std::process::Command::new(e).args(["--painel", page]).spawn(); } }
fn keys(v: &[VIRTUAL_KEY]) {
    let k = |k: VIRTUAL_KEY, up| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: k, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, ..Default::default() } } };
    let all: Vec<INPUT> = v.iter().map(|x| k(*x, false)).chain(v.iter().rev().map(|x| k(*x, true))).collect();
    unsafe { SendInput(&all, size_of::<INPUT>() as i32); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_area_livre_desconta_a_barra() {
        let r = |left, top, right, bottom| RECT { left, top, right, bottom };
        let all = r(0, 0, 1024, 768);
        assert_eq!(beside(all, r(0, 714, 1024, 768)), r(0, 0, 1024, 714));
        assert_eq!(beside(all, r(0, 0, 1024, 54)), r(0, 54, 1024, 768));
        assert_eq!((beside(all, r(1024, 0, 2048, 54)), beside(all, r(0, 0, 1024, 700))), (all, all), "de outro monitor, ou grande demais para ser a barra");
    }
    /// Aconteceu de verdade: a barra marcada como "sempre no topo" estava atras do navegador.
    #[test]
    fn a_barra_atras_de_uma_janela_comum_volta() {
        let (bar, app, top) = ((1, false), (2, true), (3, false));
        assert!(sunk(&[top, app, bar], 1));
        assert!(!sunk(&[top, bar, app], 1), "atras so de outra sempre no topo, fica");
        assert!(!sunk(&[top, app], 1), "a barra nem esta na lista");
    }
    /// A barra parava de responder: o cartao fechou com o botao apertado e ficou com o mouse.
    #[test]
    fn o_mouse_nao_fica_preso_em_um_cartao_fechado() {
        assert!(free(true, Duration::ZERO), "fechou: solta na hora");
        assert!(!free(false, Duration::from_millis(16)), "aberto: espera o aviso do botao");
        assert!(free(false, Duration::from_millis(200)));
    }
    #[test]
    fn as_pontas_da_barra_respondem() {
        let a = |x, w| Area { x, y: 0.0, w, h: 40.0 };
        let hits: Hits = vec![(a(14.0, 30.0), Hit::Start), (a(200.0, 40.0), Hit::Desktop), (a(300.0, 30.0), Hit::Panel)];
        let at = |x| reached(&hits, (x, 20.0)).map(|h| h.1.clone());
        assert!(at(0.5) == Some(Hit::Start) && at(20.0) == Some(Hit::Start) && at(340.0) == Some(Hit::Panel));
        assert!(at(100.0).is_none() && at(400.0).is_none(), "o meio vazio continua vazio");
        assert!(reached(&Vec::new(), (1.0, 1.0)).is_none());
    }
}
