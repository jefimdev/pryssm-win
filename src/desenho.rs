//! O conteudo da barra e dos widgets: texto, icones, graficos. O painel usa o mesmo desenho na previa.
use crate::{bandeja::Icon, config::*, dados::{self, Info, Now, Order}, busca::{self, Extra}, gpu::Gpu, idioma::{en, tr, with}, menu::{self, Cell, Entry, Power}, previa::{Card, Win}};
use std::collections::HashMap;
use windows::{core::{w, Interface, Result, HSTRING}, Foundation::Numerics::Matrix3x2, Win32::{Foundation::SIZE, Graphics::{Direct2D::{Common::*, *}, Direct3D11::ID3D11Texture2D,
    DirectWrite::*, Dxgi::{Common::*, IDXGIDevice, IDXGISurface}, Gdi::*, Imaging::*}, System::Com::{CoCreateInstance, CLSCTX_ALL}, UI::Shell::*}};

/// Uma area em pixels a 100%: x, y, largura, altura.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Area { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
pub const fn area(x: f32, y: f32, w: f32, h: f32) -> Area { Area { x, y, w, h } }
impl Area {
    pub fn has(&self, p: (f32, f32)) -> bool { p.0 >= self.x && p.0 < self.x + self.w && p.1 >= self.y && p.1 < self.y + self.h }
    pub fn cut(self, m: f32) -> Area { area(self.x + m, self.y + m, self.w - 2.0 * m, self.h - 2.0 * m) }
    fn d2(self) -> D2D_RECT_F { D2D_RECT_F { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + self.h } }
}
#[derive(Clone, PartialEq, Debug)]
pub enum Hit { Start, App(String), Volume, Order(Order), Desktop, Panel, /** abre o cartao de detalhes de um modulo */ Detail(Tab), /** uma regua: o que muda, onde fica, e se e em pe */ Slide(Knob, Area, bool), Focus(crate::foco::Do), /** marca ou desmarca a tarefa desta linha */ Task(usize), /** a foto seguinte */ Photo, /** captura a tela */ Shot, /** escolhe um arranjo de janelas */ Sets, /** abre o download que terminou; senao, mostra na pasta */ File(bool), NoticesOn, Notice(crate::avisos::Do), /** abre o cartao com dois cliques */ Twice(Tab), /** liga e desliga o modo de reorganizar a central */ Arrange, Link(crate::conexoes::Ask), Clip(u64), ClipPin(u64), ClipDrop(u64), /** um filtro */ ClipKind(crate::copias::Kind), /** guardar os nao fixados */ ClipKeep, ClipsClear, ClipsOn, /** o calendario anda, ou volta ao mes de hoje com 0 */ Month(i32), /** abre um programa */ Run(String), /** traz o tocador para a frente */ Raise, Tray(u64), More, Open(String), /** um arquivo, conta ou comando da busca */ Extra(Extra), /** mostra um tipo de resultado */ Only(menu::Only), /** fixa ou tira do menu */ Pin(String), /** mostra o arquivo na pasta */ Reveal(busca::File), Power(Power), /** o campo de busca do menu */ Search, /** a engrenagem do menu */ Settings, /** a barra de rolagem do menu */ Scroll, /** trazer a janela */ Window(isize), /** fechar a janela */ Shut(isize), /** uma acao do cartao de um app */ Card(crate::cartao::Do), /** traz de volta o que acabou de sair */ Undo, /** um botao da pastinha de um grupo */ Group(crate::grupos::Do), /** um botao dos ajustes rapidos */ Quick(crate::rapido::Do) }
/// Os cartoes que os modulos da barra abrem.
#[derive(Clone, Copy, PartialEq, Debug, Hash)]
pub enum Tab { System, Calendar, Volume, Weather, Music, /** o brilho */ Light, /** o modo foco */ Focus, /** rede, Wi-Fi e Bluetooth */ Links, /** o que foi copiado */ Clips, /** as notificacoes */ Notices, /** os icones da bandeja */ Tray, /** um app da barra, com o botao direito */ App, /** os ajustes rapidos, do botao direito */ Quick, /** a pastinha de um grupo de apps */ Group, /** a central, com todos */ Hub }
/// O que uma regua controla.
#[derive(Clone, Copy, PartialEq, Debug, Hash)]
pub enum Knob { Volume, /** o monitor */ Light(isize), /** o programa */ Voice(u64), /** o ponto da musica */ Seek, /** o volume do tocador */ Player, /** o tamanho da barra */ Size }
pub type Hits = Vec<(Area, Hit)>;

/// Um botao da barra: um app aberto, fixado, ou os dois.
#[derive(Clone, PartialEq, Debug, Default, Hash)]
pub struct App { pub key: String, /** o que o Windows usa para achar o icone e abrir */ pub target: String, pub name: String, pub windows: usize, pub front: bool, pub pinned: bool, /** um grupo: os apps que aparecem no icone */ pub tiles: Vec<String> }
/// O lugar de cada miniatura do grupo, em casas: com dois ou tres apps, a sobra fica no meio.
fn tile(n: usize, i: usize) -> (f32, f32) { (if n == 3 && i == 2 { 0.5 } else { (i % 2) as f32 }, if n <= 2 { 0.5 } else { (i / 2) as f32 }) }
#[derive(Clone, Copy)]
pub struct View<'a> { pub info: &'a Info, pub now: Now, pub apps: &'a [App], pub title: &'a str, pub cursor: Option<(f32, f32)>, pub tray: &'a [Icon], /** a seta da bandeja: ha icones guardados, e estao abertos */ pub more: Option<bool>, /** o monitor em que isto aparece */ pub mon: isize, pub focus: Option<crate::foco::Shown>, /** as pausas do foco: se vem ligadas, e quantos minutos */ pub plan: (bool, u32), /** a barra abrindo, de 0 a 1: os icones sobem um por um */ pub rise: f32, /** um app na mao: qual, onde os outros estao (em casas) se o lugar dele aparece e o app que vai receber ele em um grupo */ pub hold: Option<(usize, &'a [f32], bool, Option<usize>)> }

#[derive(Clone, Copy, PartialEq)]
pub enum Side { Left, Center, Right }

/// As fontes de icones: a do Windows 11 e a do 10. Os codigos sao os mesmos, mas cada versao tem os seus desenhos.
const ICONS: [&str; 2] = ["Segoe Fluent Icons", "Segoe MDL2 Assets"];
/// Os desenhos mais novos, que um Windows 10 antigo pode nao ter, e um parecido que existe desde o comeco.
const LIKE: [(char, char); 5] = [('\u{ECA5}', '\u{E8A9}'), ('\u{F384}', '\u{E711}'), ('\u{F3B1}', '\u{E72B}'), ('\u{EA90}', '\u{E8A5}'), ('\u{E7C2}', '\u{E76F}')];
/// A fonte e o desenho para um simbolo; None: nenhuma fonte serve.
fn glyph(g: char, holds: impl Fn(&str, char) -> bool) -> Option<(&'static str, char)> {
    let like = LIKE.iter().find(|l| l.0 == g).map(|l| l.1);
    std::iter::once(g).chain(like).find_map(|g| ICONS.into_iter().find(|f| holds(f, g)).map(|f| (f, g)))
}
/// A letra do Windows 11 (e a de quem nunca escolheu outra) nao existe no 10: la, vale a que ela substituiu.
fn letter(font: &str, old: bool) -> &str { if old && font.starts_with("Segoe UI Variable") { "Segoe UI" } else { font } }
/// A fonte existe neste Windows e tem este desenho.
fn holds(dw: &IDWriteFactory, font: &str, g: char) -> bool {
    if crate::casa::as_ten() && (font == ICONS[0] || font.starts_with("Segoe UI Variable")) { return false; }
    let go = || unsafe {
        let (mut all, mut n, mut yes) = (None, 0, windows::Win32::Foundation::BOOL(0));
        dw.GetSystemFontCollection(&mut all, false)?;
        let Some(all) = all else { return Ok(false) };
        all.FindFamilyName(&HSTRING::from(font), &mut n, &mut yes)?;
        if !yes.as_bool() { return Ok(false); }
        let f = all.GetFontFamily(n)?.GetFirstMatchingFont(DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL)?;
        Result::Ok(f.HasCharacter(g as u32)?.as_bool())
    };
    go().unwrap_or(false)
}

pub struct Pen { d: ID2D1DeviceContext, /** sem a letra do Windows 11 */ old: bool, /** sem desfoque neste Windows */ pub thick: bool, /** onde achar cada simbolo, ja conferido */ glyphs: std::cell::RefCell<HashMap<char, Option<(&'static str, char)>>>, dw: IDWriteFactory, wic: Option<IWICImagingFactory>, brush: ID2D1SolidColorBrush, round: ID2D1StrokeStyle, images: HashMap<String, Option<ID2D1Bitmap>>, dry: bool,
    /** os icones chegam de outra linha; `late`: falta algum */ pub calm: bool, pub late: bool }

impl Pen {
    pub fn new(gpu: &Gpu) -> Result<Pen> {
        unsafe {
            let f: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let d = f.CreateDevice(&gpu.device.cast::<IDXGIDevice>()?)?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            d.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let round = f.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES1 { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 1.0, ..Default::default() }, None)?.cast()?;
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            Ok(Pen { thick: false, old: !holds(&dw, "Segoe UI Variable Display", 'a'), dw, glyphs: Default::default(), brush: d.CreateSolidColorBrush(&D2D1_COLOR_F::default(), None)?, wic: CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_ALL).ok(), d, round, images: HashMap::new(), dry: false, calm: false, late: false })
        }
    }
    /// Desenha em `tex`; `scale` leva as medidas a 100% para a tela.
    pub fn on<T>(&mut self, tex: &ID3D11Texture2D, scale: f32, f: impl FnOnce(&mut Pen) -> T) -> Result<T> { self.put(tex, scale, true, f) }
    /// Como `on`, por cima do que ja esta la quando `clear` e falso.
    pub fn put<T>(&mut self, tex: &ID3D11Texture2D, scale: f32, clear: bool, f: impl FnOnce(&mut Pen) -> T) -> Result<T> {
        unsafe {
            let s: IDXGISurface = tex.cast()?;
            let p = D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: s.GetDesc()?.Format, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, ..Default::default() };
            let b = self.d.CreateBitmapFromDxgiSurface(&s, Some(&p))?;
            self.d.SetTarget(&b);
            self.d.BeginDraw();
            if clear { self.d.Clear(Some(&D2D1_COLOR_F::default())); }
            self.d.SetTransform(&Matrix3x2 { M11: scale, M12: 0.0, M21: 0.0, M22: scale, M31: 0.0, M32: 0.0 });
            let out = f(self);
            let r = self.d.EndDraw(None, None);
            self.d.SetTarget(None);
            r.map(|_| out)
        }
    }
    fn ink(&self, c: Rgb, a: f32) -> &ID2D1SolidColorBrush {
        unsafe { self.brush.SetColor(&D2D1_COLOR_F { r: c[0] as f32 / 255.0, g: c[1] as f32 / 255.0, b: c[2] as f32 / 255.0, a: a.clamp(0.0, 1.0) }); }
        &self.brush
    }
    pub fn fill(&self, r: Area, radius: f32, c: Rgb, a: f32) {
        if self.dry || r.w <= 0.0 || r.h <= 0.0 { return; }
        let k = radius.min(r.w / 2.0).min(r.h / 2.0);
        unsafe { self.d.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2(), radiusX: k, radiusY: k }, self.ink(c, a)); }
    }
    /// De uma cor a outra, na diagonal.
    pub fn blend(&self, r: Area, radius: f32, (a, b): (Rgb, Rgb), (from, to): (f32, f32)) {
        if self.dry || r.w <= 0.0 || r.h <= 0.0 { return; }
        let stop = |p: f32, c: Rgb, a: f32| D2D1_GRADIENT_STOP { position: p, color: D2D1_COLOR_F { r: c[0] as f32 / 255.0, g: c[1] as f32 / 255.0, b: c[2] as f32 / 255.0, a } };
        let k = radius.min(r.w / 2.0).min(r.h / 2.0);
        let go = || unsafe {
            let t: ID2D1RenderTarget = self.d.cast()?;
            let s = t.CreateGradientStopCollection(&[stop(0.0, a, from), stop(1.0, b, to)], D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
            let g = t.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: D2D_POINT_2F { x: r.x, y: r.y }, endPoint: D2D_POINT_2F { x: r.x + r.w, y: r.y + r.h } }, None, &s)?;
            self.d.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2(), radiusX: k, radiusY: k }, &g);
            Result::Ok(())
        };
        if go().is_err() { self.fill(r, radius, a, from); }
    }
    pub fn line(&self, a: (f32, f32), b: (f32, f32), wide: f32, c: Rgb, alpha: f32) {
        if self.dry { return; }
        let p = |p: (f32, f32)| D2D_POINT_2F { x: p.0, y: p.1 };
        unsafe { self.d.DrawLine(p(a), p(b), self.ink(c, alpha), wide, &self.round); }
    }
    /// Um caminho por varios pontos, com as cores ao longo da largura. `wide`: a grossura do traco; None: cheio por dentro.
    pub fn path(&self, pts: &[(f32, f32)], wide: Option<f32>, tone: [Rgb; 4], alpha: f32) {
        if self.dry || pts.len() < 2 || alpha <= 0.0 { return; }
        let all: Vec<D2D_POINT_2F> = pts.iter().map(|p| D2D_POINT_2F { x: p.0, y: p.1 }).collect();
        let (a, b) = pts.iter().fold((f32::MAX, f32::MIN), |s, p| (s.0.min(p.0), s.1.max(p.0)));
        let go = || unsafe {
            let t: ID2D1RenderTarget = self.d.cast()?;
            let g = self.d.GetFactory()?.CreatePathGeometry()?;
            let s = g.Open()?;
            s.BeginFigure(all[0], if wide.is_some() { D2D1_FIGURE_BEGIN_HOLLOW } else { D2D1_FIGURE_BEGIN_FILLED });
            s.AddLines(&all[1..]);
            s.EndFigure(if wide.is_some() { D2D1_FIGURE_END_OPEN } else { D2D1_FIGURE_END_CLOSED });
            s.Close()?;
            let stops: [D2D1_GRADIENT_STOP; 4] = std::array::from_fn(|i| { let c = tone[i].map(|v| v as f32 / 255.0); D2D1_GRADIENT_STOP { position: i as f32 / 3.0, color: D2D1_COLOR_F { r: c[0], g: c[1], b: c[2], a: alpha.min(1.0) } } });
            let c = t.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
            let ink = t.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: D2D_POINT_2F { x: a, y: 0.0 }, endPoint: D2D_POINT_2F { x: b, y: 0.0 } }, None, &c)?;
            match wide { Some(w) => self.d.DrawGeometry(&g, &ink, w, &self.round), None => self.d.FillGeometry(&g, &ink, None) }
            Result::Ok(())
        };
        let _ = go();
    }
    /// `font` pode trazer o peso e o espaco entre as letras: "Segoe UI|900|0.03".
    fn layout(&self, s: &str, font: &str, size: f32, bold: bool, max: (f32, f32)) -> Result<IDWriteTextLayout> {
        unsafe {
            let mut parts = font.split('|');
            let font = letter(parts.next().unwrap_or_default(), self.old);
            let weight = parts.next().and_then(|v| v.parse().ok()).map(DWRITE_FONT_WEIGHT).unwrap_or(if bold { DWRITE_FONT_WEIGHT_SEMI_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL });
            let air = parts.next().and_then(|v| v.parse::<f32>().ok());
            let f = self.dw.CreateTextFormat(&HSTRING::from(font), None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size.max(4.0), w!("pt-BR"))?;
            let text: Vec<u16> = s.encode_utf16().collect();
            let l = self.dw.CreateTextLayout(&text, &f, max.0.max(1.0), max.1.max(1.0))?;
            if let Some(a) = air { l.cast::<IDWriteTextLayout1>()?.SetCharacterSpacing(0.0, a * size, 0.0, DWRITE_TEXT_RANGE { startPosition: 0, length: text.len() as u32 })?; }
            Ok(l)
        }
    }
    /// Esta fonte existe neste Windows.
    pub fn has(&self, font: &str) -> bool {
        let go = || unsafe { let mut all = None; self.dw.GetSystemFontCollection(&mut all, false)?; let (mut n, mut yes) = (0, windows::Win32::Foundation::BOOL(0)); if let Some(a) = all { a.FindFamilyName(&HSTRING::from(font), &mut n, &mut yes)?; } Result::Ok(yes.as_bool()) };
        go().unwrap_or(false)
    }
    pub fn width(&self, s: &str, font: &str, size: f32, bold: bool) -> f32 {
        let m = || unsafe { let l = self.layout(s, font, size, bold, (4000.0, 200.0))?; let mut m = DWRITE_TEXT_METRICS::default(); l.GetMetrics(&mut m)?; Result::Ok(m.widthIncludingTrailingWhitespace) };
        m().unwrap_or(0.0).ceil()
    }
    pub fn text(&self, s: &str, r: Area, t: &Type, side: Side) { self.write(s, r, t, side, false) }
    pub fn write(&self, s: &str, r: Area, t: &Type, side: Side, wrap: bool) {
        if self.dry || r.w <= 0.0 { return; }
        let go = || unsafe {
            let l = self.layout(s, t.font, t.size, t.bold, (r.w, r.h))?;
            l.SetTextAlignment(match side { Side::Left => DWRITE_TEXT_ALIGNMENT_LEADING, Side::Center => DWRITE_TEXT_ALIGNMENT_CENTER, Side::Right => DWRITE_TEXT_ALIGNMENT_TRAILING })?;
            l.SetParagraphAlignment(if wrap { DWRITE_PARAGRAPH_ALIGNMENT_NEAR } else { DWRITE_PARAGRAPH_ALIGNMENT_CENTER })?;
            if !wrap {
                l.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                l.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &self.dw.CreateEllipsisTrimmingSign(&l)?)?;
            }
            self.d.DrawTextLayout(D2D_POINT_2F { x: r.x, y: r.y }, &l, self.ink(t.color, t.alpha), D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT | D2D1_DRAW_TEXT_OPTIONS_CLIP);
            Result::Ok(())
        };
        let _ = go();
    }
    /// Um simbolo da fonte de icones do Windows: a do 11 ou, sem ela, a do 10. Sem nenhuma, um ponto no lugar do retangulo vazio.
    pub fn symbol(&self, s: &str, r: Area, size: f32, c: Rgb, a: f32) {
        let Some(g) = s.chars().next() else { return };
        let known = self.glyphs.borrow().get(&g).copied();
        let found = known.unwrap_or_else(|| { let f = glyph(g, |font, g| holds(&self.dw, font, g)); self.glyphs.borrow_mut().insert(g, f); f });
        match found {
            Some((font, g)) => self.text(g.encode_utf8(&mut [0; 4]), r, &Type { font, size, bold: false, color: c, alpha: a }, Side::Center),
            None => { let d = size * 0.3; self.fill(area(r.x + (r.w - d) / 2.0, r.y + (r.h - d) / 2.0, d, d), d / 2.0, c, a); }
        }
    }

    /// Como `image`, para o que troca sempre: a anterior de mesmo comeco sai da memoria.
    pub fn only(&mut self, prefix: &str, n: u64, load: impl FnOnce(&Pen) -> Result<ID2D1Bitmap>) -> Option<ID2D1Bitmap> {
        let key = format!("{prefix}{n}");
        self.images.retain(|k, _| !k.starts_with(prefix) || *k == key);
        self.image(&key, load)
    }
    pub fn image(&mut self, key: &str, load: impl FnOnce(&Pen) -> Result<ID2D1Bitmap>) -> Option<ID2D1Bitmap> {
        if !self.images.contains_key(key) {
            if self.images.len() > 600 { self.images.clear(); }
            let b = load(self).ok();
            self.images.insert(key.into(), b);
        }
        self.images[key].clone()
    }
    pub fn picture(&self, b: &ID2D1Bitmap, r: Area, radius: f32, a: f32) {
        if self.dry { return; }
        unsafe {
            let s = b.GetSize();
            let k = (r.w / s.width).max(r.h / s.height); // preenche, cortando o que sobra
            let go = || -> Result<()> {
                let br = self.d.CreateBitmapBrush(b, Some(&D2D1_BITMAP_BRUSH_PROPERTIES1 { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC }), None)?;
                br.SetOpacity(a);
                br.SetTransform(&Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: r.x + (r.w - s.width * k) / 2.0, M32: r.y + (r.h - s.height * k) / 2.0 });
                self.d.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2(), radiusX: radius, radiusY: radius }, &br);
                Ok(())
            };
            let _ = go();
        }
    }
    pub fn bitmap(&self, w: u32, h: u32, bgra: &[u8]) -> Result<ID2D1Bitmap> {
        let p = D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0, ..Default::default() };
        unsafe { self.d.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(bgra.as_ptr() as _), w * 4, &p).and_then(|b| b.cast()) }
    }
    pub fn app_icon(&mut self, a: &App, r: Area, c: Rgb) {
        if a.tiles.is_empty() { return self.icon(&a.target, &a.name, r, c); }
        // Um grupo: ate quatro apps, em miniatura, em um quadrado de vidro.
        self.fill(r, r.w * 0.27, [255; 3], 0.2);
        let (gap, one) = (r.w * 0.08, r.w * 0.38);
        for (i, t) in a.tiles.iter().take(4).enumerate() {
            let name = t.rsplit('\\').next().unwrap_or(t);
            let (x, y) = tile(a.tiles.len().min(4), i);
            self.icon(t, name, area(r.x + gap + x * (one + gap), r.y + gap + y * (one + gap), one, one), c);
        }
    }
    /// Corta o desenho nesta area ate a chamada com `false`.
    pub fn clip(&self, r: Area, on: bool) { if !self.dry { unsafe { if on { self.d.PushAxisAlignedClip(&r.d2(), D2D1_ANTIALIAS_MODE_ALIASED); } else { self.d.PopAxisAlignedClip(); } } } }
    pub fn icon(&mut self, target: &str, name: &str, r: Area, c: Rgb) {
        if self.dry { return; }
        let key = format!("app:{target}");
        let figure = if self.images.contains_key(&key) { Some(None) } else if self.calm { crate::figuras::get(target) } else { Some(shell_icon(target).ok()) };
        if figure.is_none() { self.late = true; }
        let got = figure.and_then(|f| self.image(&key, |p| { let (w, h, v) = f.ok_or(windows::core::Error::empty())?; p.bitmap(w, h, &v) }));
        match got {
            Some(b) => self.picture(&b, r, 0.0, 1.0),
            None => {
                // A letra escura ou clara, para ler em qualquer vidro.
                let light = c[0] as f32 * 0.3 + c[1] as f32 * 0.59 + c[2] as f32 * 0.11 > 150.0;
                self.fill(r, r.w * 0.28, c, 0.85);
                let l = name.chars().next().unwrap_or('?').to_uppercase().to_string();
                self.text(&l, r, &Type { font: "Segoe UI", size: r.h * 0.55, bold: true, color: if light { [20; 3] } else { [255; 3] }, alpha: 1.0 }, Side::Center);
            }
        }
    }
    pub fn art(&mut self, m: &dados::Music, r: Area, radius: f32, k: &Skin) {
        let Some(v) = &m.art else {
            self.fill(r, radius, k.accent, 0.35);
            return self.symbol("\u{E8D6}", r, r.h * 0.45, k.fg, 0.9);
        };
        if self.dry { return; }
        let b = self.image(&format!("capa:{}\n{}\n{}", m.title, m.artist, v.len()), |p| unsafe {
            let wic = p.wic.as_ref().ok_or(windows::core::Error::empty())?;
            let s = wic.CreateStream()?;
            s.InitializeFromMemory(v)?;
            let f = wic.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
            let c = wic.CreateFormatConverter()?;
            c.Initialize(&f, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
            p.d.CreateBitmapFromWicBitmap(&c, None)?.cast()
        });
        match b { Some(b) => self.picture(&b, r, radius, 1.0), None => self.fill(r, radius, k.accent, 0.35) }
    }
    fn graph(&self, v: &std::collections::VecDeque<f32>, r: Area, c: Rgb) {
        let step = r.w / 59.0;
        let at = |i: usize, v: f32| (r.x + r.w - (i as f32) * step, r.y + r.h - v.clamp(0.0, 1.0) * (r.h - 2.0) - 1.0);
        let pts: Vec<_> = v.iter().rev().enumerate().map(|(i, v)| at(i, *v)).collect();
        for p in pts.windows(2) { self.line(p[0], p[1], 1.6, c, 0.95); }
    }
    /// Um anel que enche em volta de `c`.
    pub fn ring(&self, c: (f32, f32), r: f32, wide: f32, now: f32, k: &Skin) {
        if self.dry { return; }
        unsafe { self.d.DrawEllipse(&D2D1_ELLIPSE { point: D2D_POINT_2F { x: c.0, y: c.1 }, radiusX: r, radiusY: r }, self.ink(k.fg, 0.16), wide, None); }
        let n = (now.clamp(0.0, 1.0) * 60.0).ceil() as usize;
        let at = |i: usize| { let a = (i as f32 / 60.0).min(now) * std::f32::consts::TAU; (c.0 + a.sin() * r, c.1 - a.cos() * r) };
        for i in 0..n { self.line(at(i), at(i + 1), wide, k.accent, 1.0); }
    }
    /// O grafico pequeno da barra: a escala acompanha o maior valor recente, para um uso baixo nao virar um risco no fundo.
    fn trace(&self, v: &std::collections::VecDeque<f32>, r: Area, c: Rgb) {
        let top = trace_top(v);
        self.fill(area(r.x, r.y + r.h - 1.0, r.w, 1.0), 0.0, c, 0.3);
        let step = r.w / 59.0;
        let pts: Vec<_> = v.iter().rev().enumerate().map(|(i, v)| (r.x + r.w - i as f32 * step, r.y + r.h - 1.5 - (v / top).clamp(0.0, 1.0) * (r.h - 3.0))).collect();
        for p in pts.windows(2) { self.line(p[0], p[1], 1.3, c, 0.95); }
    }
    pub fn glass(&self, r: Area, k: &Skin) { self.fill(r, k.radius, k.bg, k.bg_opacity); }
    /// O vidro do que abre por cima das janelas. Sem o desfoque que a pessoa pediu, o texto de tras se misturaria com o da frente.
    pub fn glass_over(&self, r: Area, k: &Skin) { self.fill(r, k.radius, k.bg, if self.thick && k.blur > 0.0 { k.bg_opacity.max(0.88) } else { k.bg_opacity }); }
}

pub struct Type<'a> { pub font: &'a str, pub size: f32, pub bold: bool, pub color: Rgb, pub alpha: f32 }

pub fn shell_icon(target: &str) -> Result<(u32, u32, Vec<u8>)> {
    unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(target), None)?;
        let b = f.GetImage(SIZE { cx: 96, cy: 96 }, SIIGBF_ICONONLY)?;
        let mut i = BITMAP::default();
        GetObjectW(b, size_of::<BITMAP>() as i32, Some(&mut i as *mut _ as _));
        let (w, h) = (i.bmWidth.max(1), i.bmHeight.abs().max(1));
        let mut v = vec![0u8; (w * h * 4) as usize];
        let mut bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let dc = GetDC(None);
        let n = GetDIBits(dc, b, 0, h as u32, Some(v.as_mut_ptr() as _), &mut bi, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        let _ = DeleteObject(b);
        if n == 0 { return Err(windows::core::Error::from_win32()); }
        if v.chunks(4).all(|p| p[3] == 0) { for p in v.chunks_mut(4) { p[3] = 255; } }
        Ok((w as u32, h as u32, v))
    }
}

/// Desenha um modulo em `x` e devolve a largura dele.
fn module(p: &mut Pen, m: Module, x: f32, b: &Bar, v: &View, hits: &mut Hits) -> f32 {
    let (k, h, i) = (&b.skin, b.height, v.info);
    let ty = Type { font: &k.font, size: b.font_size, bold: b.bold, color: k.fg, alpha: 0.95 };
    let button = |p: &mut Pen, hits: &mut Hits, s: &str, c: Rgb, hit: Hit| {
        let w = b.font_size * 1.3 + 14.0;
        let r = area(x, 0.0, w, h);
        if v.cursor.is_some_and(|c| r.has(c)) { p.fill(area(x, h / 2.0 - w / 2.0, w, w), 8.0, k.fg, 0.14); }
        p.symbol(s, r, b.font_size * 1.3, c, 0.95);
        hits.push((r, hit));
        w
    };
    let label = |p: &mut Pen, s: &str| { let w = p.width(s, &k.font, b.font_size, b.bold) + 1.0; p.text(s, area(x, 0.0, w, h), &ty, Side::Left); w };
    // A largura segue o maior valor possivel, para a barra nao tremer a cada leitura.
    let meter = |p: &mut Pen, name: &str, now: f32, hist: usize| {
        let (nw, vw) = (p.width(name, &k.font, b.font_size * 0.85, b.bold) + 6.0, p.width("100%", &k.font, b.font_size, b.bold) + 1.0);
        let g = if b.graphs { 40.0 } else { 0.0 };
        p.text(name, area(x, 0.0, nw, h), &Type { size: b.font_size * 0.85, alpha: 0.6, ..ty }, Side::Left);
        if b.graphs { p.trace(&i.history[hist], area(x + nw, h * 0.27, 34.0, h * 0.46), k.accent); }
        p.text(&format!("{:.0}%", now * 100.0), area(x + nw + g, 0.0, vw, h), &ty, Side::Left);
        nw + g + vw
    };
    match m {
        Module::Inicio => button(p, hits, "\u{ECA5}", k.accent, Hit::Start),
        Module::Central => {
            // Tres blocos, como os de dentro dela.
            let (w, s) = (b.font_size * 1.3 + 14.0, b.font_size * 1.3);
            let (l, t, e) = (x + (w - s) / 2.0, (h - s) / 2.0, s * 0.45);
            p.fill(area(l, t, e, e), e * 0.32, k.fg, 0.95);
            p.fill(area(l + s - e, t, e, e), e * 0.32, k.accent, 1.0);
            p.fill(area(l, t + s - e, s, e), e * 0.32, k.fg, 0.95);
            w
        }
        Module::Desktop => button(p, hits, "\u{E7F4}", k.fg, Hit::Desktop),
        Module::Painel => button(p, hits, "\u{E790}", k.fg, Hit::Panel),
        Module::Separador => { p.fill(area(x, h * 0.3, 1.0, h * 0.4), 0.0, k.fg, 0.25); 1.0 }
        Module::Relogio => label(p, &v.now.clock(b.seconds, b.h12)),
        Module::Data => {
            let (w, m) = (cut(tr(dados::WEEK[v.now.week as usize % 7])), cut(tr(dados::MONTHS[(v.now.month as usize + 11) % 12])));
            label(p, &if en() { format!("{w}, {m} {}", v.now.day) } else { format!("{w}, {} {m}", v.now.day) })
        },
        Module::Cpu => meter(p, "CPU", i.cpu, 0),
        Module::Gpu => meter(p, "GPU", i.gpu, 1),
        Module::Ram => meter(p, "RAM", i.ram, 2),
        Module::Rede => {
            let w = p.width("↓ 999 KB/s", &k.font, b.font_size * 0.8, b.bold) + 2.0;
            let t = Type { size: b.font_size * 0.8, ..ty };
            p.text(&format!("↑ {}", dados::speed(i.up)), area(x, h * 0.12, w, h * 0.38), &t, Side::Left);
            p.text(&format!("↓ {}", dados::speed(i.down)), area(x, h * 0.5, w, h * 0.38), &t, Side::Left);
            w
        }
        Module::Volume => {
            let (s, vw) = (b.font_size * 1.25, p.width("100%", &k.font, b.font_size, b.bold) + 1.0);
            p.symbol(if i.mute || i.volume <= 0.0 { "\u{E74F}" } else { "\u{E767}" }, area(x, 0.0, s, h), s, k.fg, 0.95);
            p.text(&format!("{:.0}%", i.volume * 100.0), area(x + s + 5.0, 0.0, vw, h), &ty, Side::Left);
            s + 5.0 + vw
        }
        Module::Brilho => {
            let Some(l) = i.light(v.mon).map(|l| l.value) else { return 0.0 };
            let (s, vw) = (b.font_size * 1.25, p.width("100%", &k.font, b.font_size, b.bold) + 1.0);
            p.symbol("\u{E706}", area(x, 0.0, s, h), s, k.fg, 0.95);
            p.text(&format!("{:.0}%", l * 100.0), area(x + s + 5.0, 0.0, vw, h), &ty, Side::Left);
            s + 5.0 + vw
        }
        Module::Conexoes => {
            let s = b.font_size * 1.25;
            p.symbol(crate::conexoes::icon(&i.links), area(x, 0.0, s, h), s, k.fg, 0.95);
            let blue = i.links.blue == Some(true);
            if blue { p.symbol("\u{E702}", area(x + s + 4.0, 0.0, s, h), s, k.fg, 0.95); }
            s + if blue { s + 4.0 } else { 0.0 }
        }
        Module::Espectro => {
            let (bw, gap, tall) = ((b.font_size * 0.28).max(2.0), 2.0, h * 0.5);
            for (n, a) in crate::pulso::bands().into_iter().enumerate() { let t = (tall * a).max(bw); p.fill(area(x + n as f32 * (bw + gap), (h - t) / 2.0, bw, t), bw / 2.0, k.accent, 0.55 + 0.45 * a); }
            8.0 * (bw + gap) - gap
        }
        Module::Captura => button(p, hits, "\u{E7A8}", k.fg, Hit::Shot),
        Module::Janelas => button(p, hits, "\u{E737}", k.fg, Hit::Sets),
        Module::Letra => {
            let Some(t) = crate::letra::line(i) else { return 0.0 };
            // Largura fixa: a barra nao pula a cada verso.
            let w = b.font_size * 22.0;
            p.text(t, area(x, 0.0, w, h), &ty, Side::Center);
            w
        }
        Module::Avisos => {
            let (s, n) = (b.font_size * 1.25, i.notices.as_ref().map_or(0, |n| n.len()));
            p.symbol("\u{E7E7}", area(x, 0.0, s, h), s, k.fg, if i.notices.is_some() { 0.95 } else { 0.55 });
            if n == 0 { return s; }
            let t = if n > 99 { "99+".into() } else { n.to_string() };
            let w = p.width(&t, &k.font, b.font_size, b.bold) + 1.0;
            p.text(&t, area(x + s + 4.0, 0.0, w, h), &Type { color: k.accent_ink(), ..ty }, Side::Left);
            s + 4.0 + w
        }
        Module::Copias => { let s = b.font_size * 1.25; p.symbol("\u{E77F}", area(x, 0.0, s, h), s, k.fg, 0.95); s }
        Module::Foco => {
            let s = b.font_size * 1.25;
            p.symbol("\u{E916}", area(x, 0.0, s, h), s, match v.focus { Some(f) if f.rest => crate::foco::CALM, Some(_) => k.accent, None => k.fg }, 0.95);
            let Some(f) = v.focus else { return s };
            let vw = p.width("00:00", &k.font, b.font_size, b.bold).max(p.width(&f.clock(), &k.font, b.font_size, b.bold)) + 1.0;
            p.text(&f.clock(), area(x + s + 5.0, 0.0, vw, h), &Type { alpha: if f.paused { 0.55 } else { 1.0 }, ..ty }, Side::Left);
            s + 5.0 + vw
        }
        Module::Bateria => { let Some((n, ac)) = i.battery else { return 0.0 }; label(p, &format!("{}{n}%", if ac { "⚡" } else { "🔋" })) }
        Module::Clima => { let Some(t) = &i.weather else { return 0.0 }; label(p, &format!("{} {:.0}°", dados::sky(t.code).0, t.temp)) }
        Module::Titulo => {
            if v.title.is_empty() { return 0.0; }
            let w = p.width(v.title, &k.font, b.font_size, b.bold).min(260.0) + 1.0;
            p.text(v.title, area(x, 0.0, w, h), &Type { alpha: 0.8, ..ty }, Side::Left);
            w
        }
        Module::Musica => crate::musica::module(p, x, b, v, hits),
        Module::Bandeja => {
            let (s, cell) = (b.tray_icon.min(h - 6.0), b.tray_icon + 9.0);
            if !b.tray_open {
                // So o botao: os icones ficam no cartao que ele abre.
                if v.tray.is_empty() { return 0.0; }
                let r = area(x, 0.0, cell, h);
                p.symbol(if b.top { "\u{E70D}" } else { "\u{E70E}" }, r, b.font_size, k.fg, if v.cursor.is_some_and(|c| r.has(c)) { 1.0 } else { 0.75 });
                hits.push((r, Hit::Detail(Tab::Tray)));
                return cell;
            }
            let mut at = x;
            if let Some(open) = v.more {
                let r = area(at, 0.0, cell * 0.8, h);
                p.symbol(if open { "\u{E76C}" } else { "\u{E76B}" }, r, b.font_size * 0.85, k.fg, if v.cursor.is_some_and(|c| r.has(c)) { 1.0 } else { 0.65 });
                hits.push((r, Hit::More));
                at += r.w;
            }
            for i in v.tray {
                let r = area(at, 0.0, cell, h);
                if v.cursor.is_some_and(|c| r.has(c)) { p.fill(area(at, (h - cell) / 2.0, cell, cell), 7.0, k.fg, 0.14); }
                tray_icon(p, i, area(at + (cell - s) / 2.0, (h - s) / 2.0, s, s));
                hits.push((r, Hit::Tray(i.id)));
                at += cell;
            }
            at - x
        }
        Module::Apps => {
            let cell = b.icon + b.spacing.max(4.0) * 0.8;
            for (n, a) in v.apps.iter().enumerate() {
                // O clique vale pela casa; com um app na mao, o desenho desliza entre elas.
                let spot = area(x + n as f32 * cell, 0.0, cell, h);
                let r = area(x + v.hold.and_then(|o| o.1.get(n).copied()).unwrap_or(n as f32) * cell, 0.0, cell, h);
                let mid = r.x + cell / 2.0;
                if let Some((_, _, gap, _)) = v.hold.filter(|o| o.0 == n) {
                    let s = (b.icon + 6.0).min(h - 4.0);
                    if gap { p.fill(area(mid - s / 2.0, (h - s) / 2.0, s, s), s * 0.27, k.accent, 0.32); }
                    hits.push((spot, Hit::App(a.key.clone())));
                    continue;
                }
                // Os icones crescem conforme o mouse chega perto, sem passar da barra.
                let near = v.cursor.map_or(0.0, |c| (1.0 - (c.0 - mid).abs() / (cell * 2.2)).max(0.0));
                let s = (b.icon * (1.0 + (b.zoom - 1.0).max(0.0) * near * near * (3.0 - 2.0 * near))).min(h - 6.0);
                if b.marker == 3 && a.windows > 0 { p.fill(area(r.x + 1.0, 4.0, cell - 2.0, h - 8.0), 9.0, if a.front { k.accent } else { k.fg }, if a.front { 0.4 } else { 0.1 }); }
                // Vai receber o que esta na mao: cresce em cima de um quadro claro.
                let into = v.hold.is_some_and(|o| o.3 == Some(n));
                if into { let s = (b.icon * 1.36).min(h - 2.0); p.fill(area(mid - s / 2.0, (h - s) / 2.0, s, s), s * 0.27, k.accent, 0.55); }
                let late = 0.35 * n as f32 / v.apps.len().max(2) as f32;
                let low = (1.0 - ((v.rise - 0.3 - late) / 0.35).clamp(0.0, 1.0)).powi(2) * h;
                p.app_icon(a, area(mid - s / 2.0, (h - s) / 2.0 + low, s, s), k.accent);
                if a.windows > 0 && low < 1.0 {
                    let c = if a.front { k.accent } else { k.fg };
                    match b.marker { 1 => p.fill(area(mid - 2.0, h - 7.0, 4.0, 4.0), 2.0, c, 0.95), 2 => { let w = if a.front { b.icon * 0.6 } else { 6.0 }; p.fill(area(mid - w / 2.0, h - 6.0, w, 3.0), 1.5, c, if a.front { 1.0 } else { 0.6 }) } _ => {} }
                }
                hits.push((spot, Hit::App(a.key.clone())));
            }
            v.apps.len() as f32 * cell
        }
    }
}
fn tray_icon(p: &mut Pen, i: &Icon, r: Area) {
    let Some(m) = i.img.as_ref().filter(|_| !p.dry) else { return };
    if let Some(b) = p.image(&format!("bandeja:{}:{}", i.id, i.ver), |p| p.bitmap(m.0, m.1, &m.2)) { p.picture(&b, r, 0.0, 1.0); }
}
/// O cartao da bandeja: colunas, linhas, o lado de cada casa e o do icone.
fn tray_grid(i: &Info) -> (usize, usize, f32, f32) {
    let (n, s) = (i.tray.0.max(1), i.tray.1.clamp(12.0, 40.0) * 1.2);
    let wide = if n <= 4 { n } else { ((n as f32 * 1.4).sqrt().ceil() as usize).clamp(4, 8) };
    (wide, n.div_ceil(wide), s + 20.0, s)
}
/// O valor que encosta no alto do grafico pequeno.
fn trace_top(v: &std::collections::VecDeque<f32>) -> f32 { (v.iter().fold(0.0f32, |a, b| a.max(*b)) * 1.15).clamp(0.2, 1.0) }
fn cut(s: &str) -> String { s.chars().take(3).collect() }

/// O cartao que o clique em um modulo abre. A musica marca so a capa e o nome: os botoes dela sao outros.
fn tab_of(m: Module) -> Option<Tab> {
    match m { Module::Cpu | Module::Gpu | Module::Ram | Module::Rede => Some(Tab::System), Module::Data | Module::Relogio => Some(Tab::Calendar), Module::Volume => Some(Tab::Volume), Module::Clima => Some(Tab::Weather), Module::Brilho => Some(Tab::Light), Module::Foco => Some(Tab::Focus), Module::Conexoes => Some(Tab::Links), Module::Copias => Some(Tab::Clips), Module::Avisos => Some(Tab::Notices),  Module::Central => Some(Tab::Hub), _ => None }
}
/// O espaco entre dois modulos: o escolhido, mas textos vizinhos nunca se juntam em um so.
fn between(a: Module, b: Module, bar: &Bar) -> f32 {
    let words = |m| !matches!(m, Module::Inicio | Module::Desktop | Module::Painel | Module::Apps | Module::Bandeja | Module::Separador | Module::Central);
    let least = if bar.snug { 0.0 } else { match (words(a), words(b)) { (true, true) => bar.font_size, (false, false) => 0.0, _ => bar.font_size * 0.5 } };
    bar.spacing.max(least)
}
/// O espaco entre os lados e o centro.
fn apart(b: &Bar) -> f32 { b.spacing.max(if b.snug { 0.0 } else { b.font_size }) }
fn group(p: &mut Pen, list: &[Module], start: f32, b: &Bar, v: &View, hits: &mut Hits) -> f32 {
    let (mut x, mut last) = (start, None);
    for m in list {
        let gap = last.map_or(0.0, |l| between(l, *m, b));
        let w = module(p, *m, x + gap, b, v, hits);
        if w <= 0.0 { continue; }
        if let Some(t) = tab_of(*m) {
            let r = area(x + gap, 0.0, w, b.height);
            if v.cursor.is_some_and(|c| r.has(c)) { p.fill(area(r.x - 4.0, 4.0, r.w + 8.0, r.h - 8.0), 8.0, b.skin.fg, 0.1); }
            hits.push((r, Hit::Detail(t)));
        }
        x += gap + w;
        last = Some(*m);
    }
    x - start
}
/// A largura que o conteudo pede.
pub fn bar_width(p: &mut Pen, b: &Bar, v: &View) -> f32 {
    p.dry = true;
    let w: Vec<f32> = [&b.left, &b.center, &b.right].iter().map(|l| group(p, l, 0.0, b, v, &mut Vec::new())).filter(|w| *w > 0.0).collect();
    p.dry = false;
    (w.iter().sum::<f32>() + apart(b) * 2.0 * w.len().saturating_sub(1) as f32 + b.padding * 2.0).max(b.height)
}
/// A barra em um monitor estreito: aperta os espacos, e depois os icones, ate caber.
fn squeeze(pen: &mut Pen, bar: &Bar, v: &View, full: f32) -> Bar {
    let mut b = bar.clone();
    for f in [0.8f32, 0.6, 0.45, 0.3, 0.2, 0.1] {
        if bar_width(pen, &b, v) <= full { break; }
        (b.spacing, b.snug) = ((bar.spacing * f).max(2.0), true);
        let i = (f + 0.4).clamp(0.6, 1.0);
        (b.icon, b.tray_icon) = (bar.icon * i, bar.tray_icon * i);
    }
    b
}
pub fn bar(p: &mut Pen, b: &Bar, width: f32, v: &View) -> Hits {
    // Sem espaco para tudo (monitor em pe, muitos apps): sai primeiro o que faz menos falta.
    let mut fit = b.clone();
    for m in [None, Some(Module::Titulo), Some(Module::Letra), Some(Module::Espectro), Some(Module::Rede), Some(Module::Musica), Some(Module::Gpu), Some(Module::Ram), Some(Module::Cpu), Some(Module::Clima), Some(Module::Data), Some(Module::Bandeja)] {
        for l in [&mut fit.left, &mut fit.center, &mut fit.right] { l.retain(|x| Some(*x) != m); }
        if m == Some(Module::Titulo) { fit = squeeze(p, &fit, v, width); }
        if bar_width(p, &fit, v) <= width + 1.0 { break; }
    }
    let b = &fit;
    let mut none = Vec::new();
    p.dry = true;
    let (l, c, r) = (group(p, &b.left, 0.0, b, v, &mut none), group(p, &b.center, 0.0, b, v, &mut none), group(p, &b.right, 0.0, b, v, &mut none));
    p.dry = false;
    p.glass(area(0.0, 0.0, width, b.height), &b.skin);
    let mut hits = Vec::new();
    // O centro cede quando um dos lados precisa do espaco.
    let (from, to) = (b.padding + l + if l > 0.0 { apart(b) } else { 0.0 }, width - b.padding - r - if r > 0.0 { apart(b) } else { 0.0 } - c);
    group(p, &b.left, b.padding, b, v, &mut hits);
    group(p, &b.center, ((width - c) / 2.0).min(to).max(from), b, v, &mut hits);
    group(p, &b.right, width - b.padding - r, b, v, &mut hits);
    hits
}

/// O app na mao: o icone no mouse e, do lado de dentro da tela, o que acontece ao soltar.
pub fn hand_size(icon: f32) -> (f32, f32) { (220.0, icon * 1.25 + 42.0) }
pub fn hand(p: &mut Pen, app: &App, icon: f32, top: bool, say: &str, k: &Skin) -> Hits {
    let ((w, h), s) = (hand_size(icon), icon * 1.25);
    p.app_icon(app, area((w - s) / 2.0, if top { 2.0 } else { h - s - 2.0 }, s, s), k.accent);
    if !say.is_empty() {
        let size = 13.0;
        let wide = (p.width(say, &k.font, size, true) + 22.0).min(w);
        let r = area((w - wide) / 2.0, if top { h - 28.0 } else { 2.0 }, wide, 26.0);
        p.fill(r, 8.0, [242, 240, 250], 1.0);
        p.text(say, r, &Type { font: &k.font, size, bold: true, color: [23, 20, 40], alpha: 1.0 }, Side::Center);
    }
    Vec::new()
}

/// As previas das janelas de um app, com o vidro da barra um pouco mais fechado para o titulo se ler sobre qualquer fundo; as miniaturas em si quem desenha e o Windows, por cima.
pub fn peek(p: &mut Pen, d: &Peek, k: &Skin, size: (f32, f32), app: &App, wins: &[Win], cards: &[Card], front: isize, cursor: Option<(f32, f32)>) -> Hits {
    let mut hits = Vec::new();
    p.glass(area(0.0, 0.0, size.0, size.1), &Skin { bg_opacity: if d.same { k.bg_opacity.max(0.78) } else { k.bg_opacity }, ..k.clone() });
    for (w, c) in wins.iter().zip(cards) {
        let (a, over) = (c.all, cursor.is_some_and(|q| c.all.has(q)));
        p.fill(a, 10.0, k.fg, if over { 0.18 } else { 0.07 });
        if w.h == front { p.fill(area(a.x + a.w / 2.0 - 16.0, a.y + a.h - 4.0, 32.0, 3.0), 1.5, k.accent, 1.0); }
        // Fica atras da miniatura, e aparece quando a janela minimizada nao tem imagem.
        p.fill(c.pic, 4.0, k.bg, 0.35);
        let s = (c.pic.h * 0.4).min(64.0);
        p.app_icon(app, area(c.pic.x + (c.pic.w - s) / 2.0, c.pic.y + (c.pic.h - s) / 2.0, s, s), k.accent);
        let head = c.pic.y - a.y;
        let mut right = a.x + a.w - 8.0;
        if d.close && head > 0.0 {
            let x = area(a.x + a.w - 30.0, a.y + (head - 22.0) / 2.0, 24.0, 22.0);
            let on = cursor.is_some_and(|q| x.has(q));
            if on { p.fill(x, 6.0, [196, 43, 28], 1.0); }
            p.symbol("\u{E8BB}", x, 9.0, if on { [255; 3] } else { k.fg }, if over { 1.0 } else { 0.55 });
            hits.push((x, Hit::Shut(w.h)));
            right = x.x - 4.0;
        }
        if d.title && head > 0.0 {
            p.app_icon(app, area(a.x + 10.0, a.y + (head - 16.0) / 2.0, 16.0, 16.0), k.accent);
            p.text(&w.title, area(a.x + 32.0, a.y, right - a.x - 32.0, head), &Type { font: &k.font, size: d.font_size, bold: false, color: k.fg, alpha: if w.min { 0.65 } else { 1.0 } }, Side::Left);
        }
        hits.push((a, Hit::Window(w.h)));
    }
    hits
}

/// A altura da faixa que volta para a central.
const BACK: f32 = 44.0;
/// O tamanho do cartao: a central, ou um detalhe; `back`: aberto de dentro dela.
pub fn fly_size(t: Tab, back: bool, h: &Hub, i: &Info) -> (f32, f32) {
    if t == Tab::Hub { return crate::central::places(h, i).1; }
    let (w, tall) = detail_size(t, i);
    (w, tall + if back { BACK } else { 0.0 })
}
/// As partes do cartao de volume abaixo da regua: onde comecam as saidas, os programas e o botao.
fn sound_rows(i: &Info) -> (f32, f32, f32) {
    let outs = if i.outs.len() > 1 { 26.0 + 32.0 * i.outs.len().min(8) as f32 } else { 0.0 };
    let apps = if i.voices.is_empty() { 0.0 } else { 26.0 + 36.0 * i.voices.len() as f32 };
    (98.0, 98.0 + outs, 98.0 + outs + apps)
}
pub fn detail_size(t: Tab, i: &Info) -> (f32, f32) {
    match t { Tab::Tray => { let (w, h, c, _) = tray_grid(i); (w as f32 * c + 20.0, h as f32 * c + 20.0) } Tab::Links => crate::conexoes::size(&i.links), Tab::Clips => crate::copias::size(i.clips.is_some()), Tab::Notices => crate::avisos::size(i), Tab::Volume => (320.0, sound_rows(i).2 + 60.0), Tab::Light => (320.0, 158.0 + 62.0 * i.lights.len().saturating_sub(1) as f32), Tab::Focus => (300.0, 330.0), Tab::Hub | Tab::App | Tab::Quick | Tab::Group => (0.0, 0.0), Tab::System => (340.0, 262.0), Tab::Calendar => (300.0, 280.0), Tab::Weather => Kind::Clima.size(), Tab::Music => crate::musica::size(i) }
}
/// Uma chave de ligar e desligar; quem chama poe a area de clique.
pub fn switch(p: &Pen, r: Area, on: bool, k: &Skin) {
    p.fill(r, r.h / 2.0, if on { k.accent } else { k.fg }, if on { 1.0 } else { 0.25 });
    let s = r.h - 5.0;
    p.fill(area(if on { r.x + r.w - s - 2.5 } else { r.x + 2.5 }, r.y + 2.5, s, s), s / 2.0, [255; 3], 1.0);
}
/// O valor do ponto `p` em uma regua.
pub fn slide_value(r: Area, up: bool, p: (f32, f32)) -> f32 { if up { 1.0 - (p.1 - r.y) / r.h } else { (p.0 - r.x) / r.w }.clamp(0.0, 1.0) }
/// Uma regua deitada, com a area de clique dela.
#[allow(clippy::too_many_arguments)]
pub fn rail(p: &Pen, s: Area, what: Knob, now: f32, mute: bool, held: bool, k: &Skin, v: &View) -> (Area, Hit) {
    let y = s.y + s.h / 2.0;
    p.fill(area(s.x, y - 3.0, s.w, 6.0), 3.0, k.fg, 0.2);
    p.fill(area(s.x, y - 3.0, s.w * now, 6.0), 3.0, k.accent, if mute { 0.35 } else { 1.0 });
    let b = if held || v.cursor.is_some_and(|c| s.has(c)) { 9.0 } else { 7.0 };
    p.fill(area(s.x + s.w * now - b, y - b, b * 2.0, b * 2.0), b, k.fg, 1.0);
    (area(s.x - 8.0, s.y, s.w + 16.0, s.h), Hit::Slide(what, s, false))
}
/// O cartao de detalhes: um widget com o vidro da barra, e o que da para fazer dali. `level`: o volume que o mouse esta escolhendo.
pub fn detail(p: &mut Pen, t: Tab, k: &Skin, v: &View, months: i32, level: Option<(Knob, f32)>, back: bool, clips: &crate::copias::Look) -> Hits {
    let (w, h) = detail_size(t, v.info);
    let kind = match t { Tab::System => Kind::Sistema, Tab::Calendar => Kind::Calendario, Tab::Weather => Kind::Clima, _ => Kind::Musica };
    let ty = |size: f32, bold: bool, alpha: f32| Type { font: &k.font, size, bold, color: k.fg, alpha };
    let over = |r: Area| v.cursor.is_some_and(|c| r.has(c));
    p.glass_over(area(0.0, 0.0, w, h + if back { BACK } else { 0.0 }), k);
    let mut hits = Vec::new();
    if !matches!(t, Tab::Volume | Tab::Light | Tab::Focus | Tab::Links | Tab::Clips | Tab::Notices | Tab::Music | Tab::Tray) {
        // O vidro ja esta la: o widget entra sem o dele.
        let tall = if t == Tab::System { 170.0 } else { h };
        let d = Piece { kind, wide: w / kind.size().0, tall: tall / kind.size().1, skin: Skin { bg_opacity: 0.0, ..k.clone() }, ..Default::default() };
        hits = piece(p, &d, &View { now: v.now.ahead(months), ..*v });
    }
    let button = |p: &Pen, y: f32, s: &str| { let r = area(18.0, y, w - 36.0, 36.0); p.fill(r, 10.0, k.fg, if over(r) { 0.2 } else { 0.1 }); p.text(s, r, &ty(13.0, true, 0.95), Side::Center); r };
    match t {
        Tab::System => {
            p.text(tr("Rede"), area(18.0, 172.0, 60.0, 24.0), &ty(13.0, true, 0.8), Side::Left);
            p.text(&format!("↓ {}   ↑ {}", dados::speed(v.info.down), dados::speed(v.info.up)), area(80.0, 172.0, w - 98.0, 24.0), &ty(13.0, false, 0.95), Side::Right);
            hits.push((button(p, 208.0, tr("Gerenciador de Tarefas")), Hit::Run("taskmgr.exe".into())));
        }
        Tab::Calendar => {
            for (n, (g, to)) in [("\u{E76B}", -1), ("\u{E76C}", 1)].into_iter().enumerate() {
                let r = area(w - 82.0 + n as f32 * 34.0, 13.0, 30.0, 30.0);
                if over(r) { p.fill(r, 8.0, k.fg, 0.15); }
                p.symbol(g, r, 12.0, k.fg, 0.9);
                hits.push((r, Hit::Month(to)));
            }
            hits.push((area(18.0, 13.0, w - 104.0, 30.0), Hit::Month(0)));
        }
        Tab::Volume => {
            let mine = level.filter(|l| l.0 == Knob::Volume);
            let mute = v.info.mute && mine.is_none();
            let now = mine.map_or(v.info.volume, |l| l.1);
            p.text("Volume", area(22.0, 18.0, 160.0, 28.0), &ty(16.0, true, 1.0), Side::Left);
            p.text(&if mute { tr("Sem som").into() } else { format!("{:.0}%", now * 100.0) }, area(w - 142.0, 18.0, 120.0, 28.0), &ty(16.0, true, 1.0), Side::Right);
            let m = area(16.0, 56.0, 36.0, 36.0);
            if over(m) { p.fill(m, 10.0, k.fg, 0.15); }
            p.symbol(if mute || now <= 0.0 { "\u{E74F}" } else { "\u{E767}" }, m, 18.0, k.fg, 0.95);
            hits.push((m, Hit::Volume));
            hits.push(rail(p, area(62.0, 62.0, 236.0, 24.0), Knob::Volume, now, mute, mine.is_some(), k, v));
            let (outs, apps, end) = sound_rows(v.info);
            let head = |p: &Pen, y: f32, s: &str| p.text(s, area(22.0, y, w - 44.0, 22.0), &ty(12.0, true, 0.6), Side::Left);
            if apps > outs {
                head(p, outs, tr("Saída de som"));
                for (n, o) in v.info.outs.iter().take(8).enumerate() {
                    let r = area(14.0, outs + 24.0 + n as f32 * 32.0, w - 28.0, 30.0);
                    if o.on { p.fill(r, 9.0, k.accent, 0.35); } else if over(r) { p.fill(r, 9.0, k.fg, 0.12); }
                    p.text(&o.name, area(r.x + 10.0, r.y, r.w - 40.0, r.h), &ty(13.0, o.on, 0.95), Side::Left);
                    if o.on { p.symbol("\u{E73E}", area(r.x + r.w - 28.0, r.y, 20.0, r.h), 13.0, k.fg, 1.0); }
                    hits.push((r, Hit::Order(Order::Out(o.id))));
                }
            }
            if end > apps {
                head(p, apps, tr("Volume de cada app"));
                for (n, a) in v.info.voices.iter().enumerate() {
                    let y = apps + 24.0 + n as f32 * 36.0;
                    let knob = Knob::Voice(a.id);
                    let mine = level.filter(|l| l.0 == knob);
                    let (mute, now) = (a.mute && mine.is_none(), mine.map_or(a.volume, |l| l.1));
                    let i = area(18.0, y + 3.0, 30.0, 30.0);
                    if over(i) { p.fill(i, 8.0, k.fg, 0.15); }
                    if mute { p.symbol("\u{E74F}", i, 15.0, k.fg, 0.8); } else if a.path.is_empty() { p.symbol("\u{E7F4}", i, 16.0, k.fg, 0.9); } else { p.icon(&a.path, &a.name, i.cut(4.0), k.accent); }
                    hits.push((i, Hit::Order(Order::VoiceMute(a.id))));
                    p.text(&a.name, area(56.0, y, 100.0, 36.0), &ty(12.5, a.live, if a.live { 1.0 } else { 0.7 }), Side::Left);
                    hits.push(rail(p, area(168.0, y + 6.0, 86.0, 24.0), knob, now, mute, mine.is_some(), k, v));
                    p.text(&format!("{:.0}%", now * 100.0), area(w - 60.0, y, 40.0, 36.0), &ty(12.0, false, 0.85), Side::Right);
                }
            }
            hits.push((button(p, end + 8.0, tr("Configurações de som")), Hit::Run("ms-settings:sound".into())));
        }
        Tab::Light => {
            for (n, l) in v.info.lights.iter().enumerate() {
                let y = n as f32 * 62.0;
                let mine = level.filter(|x| x.0 == Knob::Light(l.mon));
                let now = mine.map_or(l.value, |x| x.1);
                let name = if v.info.lights.len() == 1 { tr("Brilho da tela").into() } else { with("Monitor {}", &(n + 1).to_string()) };
                p.text(&name, area(22.0, y + 18.0, 130.0, 28.0), &ty(16.0, true, 1.0), Side::Left);
                if l.soft { p.text(tr("escurece a imagem"), area(w - 202.0, y + 19.0, 130.0, 28.0), &ty(11.0, false, 0.6), Side::Right); }
                p.text(&format!("{:.0}%", now * 100.0), area(w - 72.0, y + 18.0, 50.0, 28.0), &ty(16.0, true, 1.0), Side::Right);
                p.symbol("\u{E706}", area(16.0, y + 50.0, 36.0, 30.0), 18.0, k.fg, 0.95);
                hits.push(rail(p, area(62.0, y + 53.0, 236.0, 24.0), Knob::Light(l.mon), now, false, mine.is_some(), k, v));
            }
            hits.push((button(p, h - 52.0, tr("Configurações de tela")), Hit::Run("ms-settings:display".into())));
        }
        Tab::Music => hits.extend(crate::musica::card(p, k, v, level)),
        Tab::Tray => {
            let (wide, _, c, s) = tray_grid(v.info);
            for (n, i) in v.tray.iter().take(v.info.tray.0).enumerate() {
                let r = area(10.0 + (n % wide) as f32 * c, 10.0 + (n / wide) as f32 * c, c, c);
                if over(r) { p.fill(area(r.x + 2.0, r.y + 2.0, c - 4.0, c - 4.0), 9.0, k.fg, 0.16); }
                tray_icon(p, i, area(r.x + (c - s) / 2.0, r.y + (c - s) / 2.0, s, s));
                hits.push((r, Hit::Tray(i.id)));
            }
        }
        Tab::Notices => hits.extend(crate::avisos::draw(p, k, v, clips.scroll)),
        Tab::Clips => hits.extend(crate::copias::draw(p, k, v, clips)),
        Tab::Links => hits.extend(crate::conexoes::draw(p, k, v)),
        Tab::Focus => {
            use crate::foco::Do;
            p.text(tr("Modo foco"), area(22.0, 16.0, w - 44.0, 26.0), &ty(16.0, true, 1.0), Side::Left);
            let c = (w / 2.0, 142.0);
            let f = v.focus;
            let k = &if f.is_some_and(|f| f.rest) { crate::foco::calm(k) } else { k.clone() };
            p.ring(c, 82.0, 10.0, f.map_or(0.0, |f| f.part), k);
            let mid = area(c.0 - 80.0, c.1 - 30.0, 160.0, 48.0);
            let words = area(mid.x, mid.y + 44.0, mid.w, 22.0);
            let cell = |p: &Pen, n: usize, of: usize, s: &str, main: bool| {
                let bw = (w - 36.0 - 8.0 * (of - 1) as f32) / of as f32;
                let r = area(18.0 + n as f32 * (bw + 8.0), h - 82.0, bw, 40.0);
                p.fill(r, 11.0, if main { k.accent } else { k.fg }, if main { 0.8 } else { 0.1 } + if over(r) { 0.12 } else { 0.0 });
                p.text(s, r, &ty(13.0, true, 1.0), Side::Center);
                r
            };
            match f {
                None => {
                    // A duracao escolhida no painel vem no lugar do mes: aqui nao ha calendario.
                    let own = months.max(1) as u32;
                    p.text(&format!("{own:02}:00"), mid, &ty(38.0, true, 1.0), Side::Center);
                    p.text(tr("minutos"), words, &ty(12.0, false, 0.7), Side::Center);
                    for (n, m) in [15, own, 50].into_iter().enumerate() { hits.push((cell(p, n, 3, &format!("{m} min"), n == 1), Hit::Focus(Do::Start(m)))); }
                    let (r, on) = (area(18.0, h - 36.0, w - 36.0, 28.0), v.plan.0);
                    if over(r) { p.fill(r, 9.0, k.fg, 0.1); }
                    p.text(&with("Pausas de {} min entre os focos", &v.plan.1.to_string()), area(r.x + 8.0, r.y, r.w - 60.0, r.h), &ty(12.0, false, 0.85), Side::Left);
                    switch(p, area(r.x + r.w - 42.0, r.y + 4.0, 36.0, 20.0), on, k);
                    hits.push((r, Hit::Focus(Do::Cycle)));
                }
                Some(f) => {
                    p.text(&if f.done { tr("Pronto!").into() } else { f.clock() }, mid, &ty(38.0, true, 1.0), Side::Center);
                    p.text(if f.done { tr("Tempo concluído") } else if f.paused { tr("Pausado") } else if f.rest { tr("Pausa") } else { tr("Foco") }, words, &ty(12.0, false, 0.7), Side::Center);
                    if f.done { hits.push((cell(p, 0, 1, tr("Fechar"), true), Hit::Focus(Do::Stop))); } else {
                        hits.push((cell(p, 0, 3, if f.paused { tr("Continuar") } else { tr("Pausar") }, true), Hit::Focus(Do::Pause)));
                        hits.push((cell(p, 1, 3, "+5 min", false), Hit::Focus(Do::More)));
                        hits.push((cell(p, 2, 3, tr("Encerrar"), false), Hit::Focus(Do::Stop)));
                    }
                }
            }
        }
        _ => {}
    }
    if back {
        let r = area(10.0, h - 2.0, w - 20.0, BACK - 8.0);
        if over(r) { p.fill(r, 10.0, k.fg, 0.12); }
        p.symbol("\u{E76B}", area(r.x + 6.0, r.y, 22.0, r.h), 12.0, k.fg, 0.9);
        p.text(tr("Voltar para a central"), area(r.x + 32.0, r.y, r.w - 32.0, r.h), &ty(13.0, true, 0.9), Side::Left);
        hits.push((r, Hit::Detail(Tab::Hub)));
    }
    hits
}
/// A cor do texto em cima de `back`: a de sempre, ou preto ou branco se as duas forem parecidas.
fn on(back: Rgb, fg: Rgb) -> Rgb { let l = |c: Rgb| c[0] as f32 * 0.3 + c[1] as f32 * 0.59 + c[2] as f32 * 0.11; if (l(back) - l(fg)).abs() > 90.0 { fg } else if l(back) > 140.0 { [16, 16, 22] } else { [255; 3] } }
/// As tarefas de um texto: a linha, se esta feita e o que diz.
pub fn tasks(s: &str) -> Vec<(usize, bool, String)> {
    s.lines().enumerate().filter_map(|(n, l)| { let l = l.trim(); let (done, t) = match l.strip_prefix("[x]").or(l.strip_prefix("[X]")) { Some(t) => (true, t), None => (false, l.strip_prefix("[ ]").unwrap_or(l)) }; let t = t.trim(); (!t.is_empty()).then(|| (n, done, t.to_string())) }).collect()
}
pub fn flip_task(s: &str, line: usize) -> String {
    let Some((_, done, t)) = tasks(s).into_iter().find(|t| t.0 == line) else { return s.into() };
    s.lines().enumerate().map(|(n, l)| if n == line { if done { t.clone() } else { format!("[x] {t}") } } else { l.to_string() }).collect::<Vec<_>>().join("\n")
}
pub fn piece(p: &mut Pen, d: &Piece, v: &View) -> Hits {
    let ((w, h), k, i) = (d.size(), &d.skin, v.info);
    let mut hits = Vec::new();
    let ty = |size: f32, bold: bool, alpha: f32| Type { font: &k.font, size, bold, color: k.fg, alpha };
    p.glass(area(0.0, 0.0, w, h), k);
    let r = area(0.0, 0.0, w, h).cut(18.0);
    match d.kind {
        Kind::Relogio => {
            let s = v.now.clock(d.seconds, false);
            let size = (h * 0.52).min(w / s.len() as f32 * 1.65);
            p.text(&s, area(0.0, h * 0.08, w, h * 0.58), &ty(size, true, 1.0), Side::Center);
            p.text(&{ let (w, m, n) = (tr(dados::WEEK[v.now.week as usize % 7]), tr(dados::MONTHS[(v.now.month as usize + 11) % 12]), v.now.day); if en() { format!("{w}, {m} {n}") } else { format!("{w}, {n} de {m}") } }, area(8.0, h * 0.66, w - 16.0, h * 0.2), &ty(h * 0.12, false, 0.75), Side::Center);
        }
        Kind::Ponteiros => {
            let (cx, cy, rad) = (w / 2.0, h / 2.0, w.min(h) / 2.0 - 14.0);
            let at = |turn: f32, l: f32| { let a = turn * std::f32::consts::TAU; (cx + a.sin() * rad * l, cy - a.cos() * rad * l) };
            for t in 0..60 { let big = t % 5 == 0; p.line(at(t as f32 / 60.0, if big { 0.88 } else { 0.95 }), at(t as f32 / 60.0, 1.0), if big { 2.5 } else { 1.0 }, k.fg, if big { 0.9 } else { 0.35 }); }
            let m = v.now.m as f32 / 60.0;
            p.line((cx, cy), at((v.now.h % 12) as f32 / 12.0 + m / 12.0, 0.52), 5.5, k.fg, 1.0);
            p.line((cx, cy), at(m, 0.78), 3.5, k.fg, 1.0);
            if d.seconds { p.line(at(v.now.s as f32 / 60.0 + 0.5, 0.14), at(v.now.s as f32 / 60.0, 0.86), 1.6, k.accent, 1.0); }
            p.fill(area(cx - 5.0, cy - 5.0, 10.0, 10.0), 5.0, k.accent, 1.0);
        }
        Kind::Calendario => {
            let (first, days) = v.now.grid();
            let (cw, rows) = (r.w / 7.0, (first + days).div_ceil(7));
            let ch = (r.h - 34.0) / (rows + 1) as f32;
            p.text(&format!("{} {}", tr(dados::MONTHS[(v.now.month as usize + 11) % 12]), v.now.year), area(r.x + 4.0, r.y - 4.0, r.w, 28.0), &ty(17.0, true, 1.0), Side::Left);
            for (n, l) in dados::WEEK.iter().enumerate() { p.text(&tr(l).chars().take(1).collect::<String>().to_uppercase(), area(r.x + n as f32 * cw, r.y + 32.0, cw, ch), &ty(12.0, true, 0.5), Side::Center); }
            for day in 1..=days {
                let n = first + day - 1;
                let c = area(r.x + (n % 7) as f32 * cw, r.y + 32.0 + (n / 7 + 1) as f32 * ch, cw, ch);
                let today = day == v.now.day;
                if today { let s = cw.min(ch); p.fill(area(c.x + (cw - s) / 2.0, c.y + (ch - s) / 2.0, s, s), s / 2.0, k.accent, 0.95); }
                let t = ty(13.0, today, if today { 1.0 } else { 0.85 });
                p.text(&day.to_string(), c, &Type { color: if today { on(k.accent, k.fg) } else { k.fg }, ..t }, Side::Center);
            }
        }
        Kind::Musica => {
            let none = dados::Music { title: tr("Nada tocando").into(), ..Default::default() };
            let m = i.music.as_ref().unwrap_or(&none);
            let k = &crate::musica::tinted(k, i);
            let s = r.h;
            p.art(m, area(r.x, r.y, s, s), 14.0, k);
            let t = area(r.x + s + 14.0, r.y, r.w - s - 14.0, r.h);
            p.text(&m.title, area(t.x, t.y, t.w, 24.0), &ty(16.0, true, 1.0), Side::Left);
            p.text(&m.artist, area(t.x, t.y + 22.0, t.w, 20.0), &ty(13.0, false, 0.7), Side::Left);
            if i.music.is_some() {
                p.fill(area(t.x, t.y + 48.0, t.w, 4.0), 2.0, k.fg, 0.2);
                p.fill(area(t.x, t.y + 48.0, t.w * crate::musica::part(m), 4.0), 2.0, k.accent, 1.0);
                if m.seek && m.len > 0.0 { let bar = area(t.x, t.y + 42.0, t.w, 16.0); hits.push((bar, Hit::Slide(Knob::Seek, bar, false))); }
                let bw = 34.0;
                for (n, (g, o)) in [("\u{E892}", Order::Prev), (if m.playing { "\u{E769}" } else { "\u{E768}" }, Order::Play), ("\u{E893}", Order::Next)].into_iter().enumerate() {
                    let b = area(t.x + t.w / 2.0 - bw * 1.5 + n as f32 * bw, t.y + t.h - 28.0, bw, 28.0);
                    p.symbol(g, b, 16.0, k.fg, if v.cursor.is_some_and(|c| b.has(c)) { 1.0 } else { 0.75 });
                    hits.push((b, Hit::Order(o)));
                }
            }
        }
        Kind::Sistema => {
            let rh = r.h / 3.0;
            let gb = format!("{:.1} {} {:.0} GB", i.ram_gb.0, if crate::idioma::en() { "of" } else { "de" }, i.ram_gb.1);
            for (n, (name, now, extra)) in [("CPU", i.cpu, ""), ("GPU", i.gpu, ""), ("RAM", i.ram, gb.as_str())].into_iter().enumerate() {
                let c = area(r.x, r.y + n as f32 * rh, r.w, rh);
                p.text(name, area(c.x, c.y, 44.0, rh), &ty(14.0, true, 0.8), Side::Left);
                p.text(&format!("{:.0}%", now * 100.0), area(c.x + c.w - 50.0, c.y, 50.0, rh), &ty(16.0, true, 1.0), Side::Right);
                let g = area(c.x + 48.0, c.y + 6.0, c.w - 106.0, rh - 12.0);
                if extra.is_empty() { p.graph(&i.history[n], g, k.accent); } else {
                    p.text(extra, area(g.x, c.y + rh * 0.08, g.w, rh * 0.42), &ty(11.0, false, 0.7), Side::Left);
                    p.fill(area(g.x, c.y + rh * 0.6, g.w, 6.0), 3.0, k.fg, 0.18);
                    p.fill(area(g.x, c.y + rh * 0.6, g.w * now, 6.0), 3.0, k.accent, 1.0);
                }
            }
        }
        Kind::Tarefas => {
            let list = tasks(&d.text);
            if list.is_empty() { p.write(tr("Escreva as tarefas no painel, uma por linha"), r, &ty(14.0, false, 0.6), Side::Left, true); hits.push((r, Hit::Panel)); return hits; }
            let left = list.iter().filter(|t| !t.1).count();
            p.text(tr("Tarefas"), area(r.x, r.y - 4.0, r.w - 60.0, 24.0), &ty(16.0, true, 1.0), Side::Left);
            p.text(&format!("{}/{}", list.len() - left, list.len()), area(r.x + r.w - 60.0, r.y - 4.0, 60.0, 24.0), &ty(12.0, false, 0.6), Side::Right);
            let (top, rh) = (r.y + 28.0, d.text_size + 13.0);
            let fit = ((r.y + r.h - top) / rh).floor().max(1.0) as usize;
            // As por fazer primeiro: as feitas sao as que somem quando falta espaco.
            let order: Vec<_> = list.iter().filter(|t| !t.1).chain(list.iter().filter(|t| t.1)).collect();
            for (n, (line, done, text)) in order.into_iter().take(fit).enumerate() {
                let c = area(r.x - 6.0, top + n as f32 * rh, r.w + 12.0, rh);
                if v.cursor.is_some_and(|x| c.has(x)) { p.fill(c, 8.0, k.fg, 0.1); }
                let s = area(c.x + 7.0, c.y + (rh - 16.0) / 2.0, 16.0, 16.0);
                p.fill(s, 5.0, if *done { k.accent } else { k.fg }, if *done { 0.9 } else { 0.22 });
                if *done { p.symbol("\u{E73E}", s, 10.0, on(k.accent, k.fg), 1.0); }
                let t = area(s.x + 25.0, c.y, c.w - 38.0, rh);
                p.text(text, t, &ty(d.text_size, false, if *done { 0.45 } else { 0.95 }), Side::Left);
                if *done { let w = p.width(text, &k.font, d.text_size, false).min(t.w); p.fill(area(t.x, c.y + rh / 2.0, w, 1.2), 0.0, k.fg, 0.45); }
                hits.push((c, Hit::Task(*line)));
            }
        }
        Kind::Contagem => {
            let s = dados::until(d.when, v.now);
            let (n, name) = (s.abs() / 86400, if d.text.trim().is_empty() { tr("Contagem regressiva") } else { d.text.lines().next().unwrap_or("") });
            p.text(name, area(r.x, r.y - 4.0, r.w, 22.0), &ty(14.0, true, 0.75), Side::Center);
            let day = |n: i64| if n == 1 { tr("1 dia").to_string() } else { with("{} dias", &n.to_string()) };
            let clock = format!("{:02}:{:02}:{:02}", s.abs() / 3600 % 24, s.abs() / 60 % 60, s.abs() % 60);
            let (big, small) = match (s > 0, n) { (true, 0) => (clock, tr("Falta pouco").to_string()), (true, _) => (day(n), clock), (false, 0) => (tr("Chegou!").into(), String::new()), _ => (day(n), tr("já passaram").into()) };
            let size = (h * 0.32).min(w / big.chars().count().max(5) as f32 * 1.6);
            p.text(&big, area(r.x, r.y + 18.0, r.w, r.h * 0.55), &ty(size, true, 1.0), Side::Center);
            p.text(&small, area(r.x, r.y + r.h - 24.0, r.w, 24.0), &ty(14.0, false, 0.75), Side::Center);
        }
        Kind::Letra => crate::letra::draw(p, k, v, r, d.text_size),
        Kind::Fotos => {
            let (pic, empty) = crate::fotos::get(d.id);
            let all = area(0.0, 0.0, w, h);
            if let Some(b) = pic.and_then(|x| p.only(&format!("foto:{}:", d.id), x.n, |p| p.bitmap(x.w, x.h, &x.bgra))) { p.picture(&b, all, k.radius, 1.0); hits.push((all, Hit::Photo)); } else {
                p.symbol("\u{E91B}", area(0.0, h * 0.22, w, h * 0.3), 34.0, k.fg, 0.9);
                p.write(if empty { tr("Nenhuma foto nessa pasta") } else if d.folder.is_empty() { tr("Escolha uma pasta no painel") } else { tr("Abrindo as fotos") }, area(r.x, h * 0.56, r.w, 40.0), &ty(14.0, false, 0.7), Side::Center, true);
                hits.push((all, Hit::Panel));
            }
        }
        Kind::Notas => {
            let empty = d.text.trim().is_empty();
            p.write(if empty { tr("Escreva a nota no painel") } else { &d.text }, r, &ty(d.text_size, false, if empty { 0.5 } else { 0.95 }), Side::Left, true);
            hits.push((r, Hit::Panel));
        }
        Kind::Clima => match &i.weather {
            None => p.write(if i.weather_note.is_empty() { tr("Buscando o clima") } else { tr(&i.weather_note) }, r, &ty(15.0, false, 0.75), Side::Left, true),
            Some(t) => {
                let (face, sky) = dados::sky(t.code);
                p.text(face, area(r.x, r.y - 4.0, 58.0, 58.0), &Type { font: "Segoe UI Emoji", ..ty(42.0, false, 1.0) }, Side::Center);
                p.text(&format!("{:.0}°", t.temp), area(r.x + 64.0, r.y - 4.0, 80.0, 58.0), &ty(42.0, true, 1.0), Side::Left);
                let q = area(r.x + 146.0, r.y, r.w - 146.0, 17.0);
                p.text(&t.place, q, &ty(14.0, true, 1.0), Side::Right);
                p.text(tr(sky), area(q.x, q.y + 17.0, q.w, 17.0), &ty(12.0, false, 0.75), Side::Right);
                p.text(&format!("{:.0}% · {:.0} km/h", t.humidity, t.wind), area(q.x, q.y + 34.0, q.w, 17.0), &ty(12.0, false, 0.75), Side::Right);
                let cw = r.w / t.days.len().max(1) as f32;
                for (n, (code, max, min)) in t.days.iter().enumerate() {
                    let x = r.x + n as f32 * cw;
                    let name = if n == 0 { tr("hoje").into() } else { cut(tr(dados::WEEK[(v.now.week as usize + n) % 7])) };
                    p.text(&name, area(x, r.y + 62.0, cw, 16.0), &ty(11.0, false, 0.65), Side::Center);
                    p.text(dados::sky(*code).0, area(x, r.y + 78.0, cw, 28.0), &Type { font: "Segoe UI Emoji", ..ty(19.0, false, 1.0) }, Side::Center);
                    p.text(&format!("{max:.0}° {min:.0}°"), area(x, r.y + r.h - 26.0, cw, 18.0), &ty(12.0, false, 0.9), Side::Center);
                }
            }
        },
    }
    hits
}

/// O que o menu mostra agora.
pub struct MenuView<'a> { pub all: Option<&'a [Entry]>, pub state: &'a State, pub query: &'a str, pub found: &'a busca::Found, pub only: menu::Only, /** o item que espera a confirmacao */ pub sure: Option<&'a Extra>, /** da outra ponta da selecao ate o cursor */ pub mark: std::ops::Range<usize>, /** quanto o texto da busca esta deslocado */ pub shift: f32, pub sel: usize, pub scroll: f32, pub armed: Option<Power>, pub caret: bool, pub user: &'a str, pub cursor: Option<(f32, f32)>, /** a barra de rolagem esta sendo arrastada */ pub grip: bool }
/// Onde a lista fica dentro do menu.
pub fn menu_list(m: &Menu, size: (f32, f32)) -> Area { area(16.0, 74.0, size.0 - 32.0, size.1 - 74.0 - if m.foot() { 62.0 } else { 14.0 }) }
/// Onde fica o texto da busca, na janela.
pub fn menu_field(size: (f32, f32)) -> Area { area(60.0, 16.0, size.0 - 32.0 - 56.0, 44.0) }
/// A letra da busca mais perto de `x`, contado do comeco do texto.
pub fn menu_letter(p: &Pen, m: &Menu, query: &str, x: f32) -> usize {
    let mut best = (f32::MAX, 0);
    for (n, i) in query.char_indices().map(|c| c.0).chain([query.len()]).enumerate() {
        let d = (menu_reach(p, m, &query[..i]) - x).abs();
        if d < best.0 { best = (d, n); }
    }
    best.1
}
/// A largura de um texto na busca.
pub fn menu_reach(p: &Pen, m: &Menu, s: &str) -> f32 { p.width(s, &m.skin.font, m.font_size + 2.0, false) }
/// A parte que se arrasta da barra de rolagem; None: tudo cabe na lista.
pub fn menu_thumb(l: Area, total: f32, scroll: f32) -> Option<Area> {
    if total <= l.h { return None; }
    let bar = (l.h * l.h / total).max(32.0);
    Some(area(l.x + l.w + 4.0, l.y + (l.h - bar) * (scroll / (total - l.h)).clamp(0.0, 1.0), 8.0, bar))
}
/// A rolagem que poe o alto da barra em `y`.
pub fn menu_scroll(l: Area, total: f32, y: f32) -> f32 {
    menu_thumb(l, total, 0.0).map_or(0.0, |t| ((y - l.y) / (l.h - t.h).max(1.0)).clamp(0.0, 1.0) * (total - l.h))
}
/// O campo de busca, igual no menu e na area de transferencia.
#[allow(clippy::too_many_arguments)]
#[allow(clippy::too_many_arguments)]
fn search_line(p: &Pen, k: &Skin, w: f32, y: f32, f: f32, (query, mark, shift, caret): (&str, std::ops::Range<usize>, f32, bool), hint: &str, icon: &str, cursor: Option<(f32, f32)>) -> Hits {
    let ty = |size: f32, bold: bool, alpha: f32| Type { font: &k.font, size, bold, color: k.fg, alpha };
    let s = area(16.0, y, w - 32.0, 44.0);
    p.fill(s, 12.0, k.fg, if cursor.is_some_and(|c| s.has(c)) { 0.15 } else { 0.09 });
    p.fill(area(s.x + 12.0, s.y + s.h - 2.0, s.w - 24.0, 2.0), 1.0, k.accent, 0.9);
    p.symbol(icon, area(s.x + 6.0, s.y, 34.0, s.h), 16.0, k.accent, 1.0);
    let t = Area { y, ..menu_field((w, 0.0)) };
    if query.is_empty() { p.text(hint, t, &ty(f + 2.0, false, 0.5), Side::Left); } else {
        let part = |p: &Pen, n: usize| t.x - shift + p.width(&query[..query.char_indices().nth(n).map_or(query.len(), |c| c.0)], &k.font, f + 2.0, false);
        p.clip(area(t.x - 1.0, t.y, t.w + 3.0, t.h), true);
        let (a, b) = (part(p, mark.start.min(mark.end)), part(p, mark.start.max(mark.end)));
        if b > a { p.fill(area(a, s.y + 11.0, b - a, 22.0), 3.0, k.accent, 0.5); }
        p.text(query, area(t.x - shift, t.y, p.width(query, &k.font, f + 2.0, false) + 8.0, t.h), &ty(f + 2.0, false, 1.0), Side::Left);
        if caret { let x = part(p, mark.end); p.fill(area(x, s.y + 12.0, 1.5, 20.0), 0.0, k.accent, 1.0); }
        p.clip(t, false);
    }
    vec![(s, Hit::Search)]
}
/// O espaco do nome em uma linha da busca: o que ele pede, ate dois tercos dela. `need`: o aviso de confirmacao, que cabe inteiro antes do nome.
fn name_room(name: f32, room: f32, need: f32, alone: bool) -> f32 {
    name.min(if alone { room } else if need > 0.0 { (room - need - 12.0).max(room * 0.25) } else { room * 0.66 })
}
#[allow(clippy::too_many_arguments)]
pub fn search_box(p: &Pen, k: &Skin, w: f32, y: f32, f: &crate::campo::Field, caret: bool, hint: &str, cursor: Option<(f32, f32)>) -> Hits { text_box(p, k, w, y, f, caret, hint, "\u{E721}", cursor) }
/// Um campo de texto com o desenho `icon` no comeco.
#[allow(clippy::too_many_arguments)]
pub fn text_box(p: &Pen, k: &Skin, w: f32, y: f32, f: &crate::campo::Field, caret: bool, hint: &str, icon: &str, cursor: Option<(f32, f32)>) -> Hits { search_line(p, k, w, y, 12.0, (&f.text, f.anchor..f.caret, f.shift, caret), hint, icon, cursor) }
const RED: (Rgb, Rgb) = (c(0xE5385F), c(0xFF6F61));
/// As duas cores do tema: o destaque e a ultima da borda.
fn theme(k: &Skin) -> (Rgb, Rgb) { (k.accent, k.style.colors[3]) }
const INK: Rgb = [20, 18, 30];
/// Quanto duas cores se destacam uma da outra: de 1 (iguais) a 21 (preto e branco).
fn contrast(a: Rgb, b: Rgb) -> f32 {
    let l = |c: Rgb| { let v = c.map(|x| { let x = x as f32 / 255.0; if x <= 0.04 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) } }); v[0] * 0.2126 + v[1] * 0.7152 + v[2] * 0.0722 };
    let (a, b) = (l(a) + 0.05, l(b) + 0.05);
    a.max(b) / a.min(b)
}
/// Branco ou quase preto, se um dos dois se le nas duas pontas do degrade.
fn legible((a, b): (Rgb, Rgb)) -> Option<Rgb> { let worst = |i: Rgb| contrast(a, i).min(contrast(b, i)); if worst([255; 3]) >= 2.6 { Some([255; 3]) } else if worst(INK) >= 4.0 { Some(INK) } else { None } }
fn ink_on(cs: (Rgb, Rgb)) -> Rgb { legible(cs).unwrap_or(if contrast(cs.0, [255; 3]) >= contrast(cs.0, INK) { [255; 3] } else { INK }) }
/// As cores do tema para um botao com texto. De um tom escuro a um claro nenhuma letra se le inteira: a segunda cor se aproxima da primeira ate dar.
fn button_ink(k: &Skin) -> (Rgb, Rgb) {
    let (a, b) = theme(k);
    let at = |n: i32| (a, std::array::from_fn(|i| (b[i] as i32 + (a[i] as i32 - b[i] as i32) * n / 10) as u8));
    (0..=10).map(at).find(|cs| legible(*cs).is_some()).unwrap_or((a, a))
}
/// A margem de cada filtro e a escala da letra, para todos caberem na linha.
fn chip_fit(texts: f32, count: f32, room: f32) -> (f32, f32) {
    let left = room - 8.0 * (count - 1.0);
    let pad = ((left - texts) / count).clamp(12.0, 28.0);
    (pad, ((left - pad * count) / texts).min(1.0))
}
/// Um resultado da busca: o nome, a segunda linha, o icone do app ou um desenho colorido, e o que o clique faz.
struct Face { name: String, sub: String, app: String, sign: Option<(&'static str, (Rgb, Rgb))>, hit: Hit }
fn face(x: &Cell, v: &MenuView) -> Option<Face> {
    use busca::Kind::*;
    Some(match x {
        Cell::Row(i) | Cell::Tile(i) => { let e = v.all?.get(*i)?; Face { name: e.name.clone(), sub: "App".into(), app: e.target.clone(), sign: None, hit: Hit::Open(e.target.clone()) } }
        Cell::Extra(x) => {
            let (name, sub, app, sign) = match x {
                Extra::Sum(a, _) => (a.clone(), v.query.trim().trim_start_matches('=').trim().to_string(), String::new(), Some(("\u{E8EF}", (c(0xFF7A3D), c(0xFFC55C))))),
                Extra::Run(s) => (s.clone(), tr(if x.asks() { "Pede confirmação" } else { "Rodar o comando" }).into(), String::new(), Some(("\u{E756}", if x.asks() { RED } else { (c(0x3A4660), c(0x7D8DB0)) }))),
                Extra::Do(n) => { let d = busca::COMMANDS.get(*n)?; (tr(d.name).into(), tr(if d.asks { "Pede confirmação" } else { "Comando" }).into(), String::new(), Some((d.glyph, if d.asks { RED } else { (c(0x7A4DFF), c(0xC77DFF)) }))) }
                Extra::File(f) => (f.name.clone(), f.place.clone(), f.icon.clone(), f.kind().map(|t| match t {
                    Folder => ("\u{E8B7}", (c(0xF2A31B), c(0xFFD766))), Text => ("\u{E8A5}", (c(0x2F7DF6), c(0x5CC8FF))), Sheet => ("\u{E80A}", (c(0x12A66A), c(0x5CF2B0))), Slides => ("\u{E786}", (c(0xE8622C), c(0xFFA15C))), Pdf => ("\u{EA90}", (c(0xD92D3A), c(0xFF7A6B))),
                    Image => ("\u{E91B}", (c(0xE0528F), c(0xFFB05C))), Music => ("\u{E8D6}", (c(0xC23BD9), c(0xFF7AC6))), Video => ("\u{E714}", (c(0x5B4BE8), c(0x9B8CFF))), Zip => ("\u{E7B8}", (c(0x9A7B3F), c(0xD9B96B))), Code => ("\u{E943}", (c(0x0E8FA8), c(0x4FE0E8))), Other => ("\u{E7C3}", (c(0x55607A), c(0x93A0BF))),
                })),
            };
            Face { name, sub, app, sign, hit: Hit::Extra(x.clone()) }
        }
        _ => return None,
    })
}
/// O icone do resultado: o do programa, ou o desenho em um quadrado colorido.
fn mark(p: &mut Pen, x: &Face, r: Area, k: &Skin) {
    let Some((g, cs)) = x.sign else { return p.icon(&x.app, &x.name, r, k.accent) };
    p.blend(r, r.w * 0.28, cs, (1.0, 1.0));
    p.symbol(g, r, r.w * 0.5, [255; 3], 1.0);
}
/// O melhor resultado, com o que da para fazer com ele.
fn hero(p: &mut Pen, m: &Menu, v: &MenuView, x: &Cell, (r, seen): (Area, Area), chosen: bool, hits: &mut Hits) {
    let (k, f) = (&m.skin, m.font_size);
    let Some(x) = face(x, v) else { return };
    let (sum, asks, sure) = match &x.hit { Hit::Extra(e) => (matches!(e, Extra::Sum(..)), e.asks(), v.sure == Some(e)), _ => (false, false, false) };
    let ty = |size: f32, bold: bool, alpha: f32| Type { font: &k.font, size, bold, color: k.fg, alpha };
    let over = |r: Area| v.cursor.is_some_and(|c| r.has(c));
    let b = area(r.x, r.y, r.w, r.h - 10.0);
    let glow = if sum || asks { x.sign.map_or(theme(k), |s| s.1) } else { theme(k) };
    // Um fio de luz em volta, e o fundo por dentro.
    p.blend(b, 18.0, glow, if chosen { (0.75, 0.25) } else { (0.3, 0.1) });
    p.fill(b.cut(1.0), 17.0, k.bg, 0.72);
    p.blend(b.cut(1.0), 17.0, glow, if sure { (0.5, 0.2) } else if chosen { (0.34, 0.12) } else { (0.16, 0.06) });
    mark(p, &x, area(b.x + 18.0, b.y + (b.h - 76.0) / 2.0, 76.0, 76.0), k);
    let (at, room) = (b.x + 114.0, b.w - 130.0);
    let tight = sure && p.width(tr("Enter ou clique de novo para confirmar"), &k.font, f, true) + 46.0 > room;
    if sum {
        p.text(&x.sub, area(at, b.y + 12.0, room, 18.0), &ty(f, false, 0.65), Side::Left);
        p.text(&x.name, area(at, b.y + 30.0, room, 42.0), &ty(f + 17.0, true, 1.0), Side::Left);
    } else {
        p.text(&x.name, area(at, b.y + 16.0, room, 28.0), &ty(f + 6.0, true, 1.0), Side::Left);
        p.text(if tight { tr("Enter ou clique de novo") } else { &x.sub }, area(at, b.y + 45.0, room, 20.0), &ty(f, false, if tight { 0.95 } else { 0.65 }), Side::Left);
    }
    let first = match &x.hit { _ if tight => ("\u{E7BA}", tr("Confirmar")), _ if sure => ("\u{E7BA}", tr("Enter ou clique de novo para confirmar")), Hit::Extra(Extra::Sum(..)) => ("\u{E8C8}", tr("Copiar")), Hit::Extra(Extra::Do(_) | Extra::Run(_)) => ("\u{E768}", tr("Executar")), _ => ("\u{E8A7}", tr("Abrir")) };
    let second = match &x.hit {
        Hit::Open(t) => Some(("\u{E718}", tr(if v.state.start.contains(t) { "Desafixar" } else { "Fixar" }), Hit::Pin(t.clone()))),
        Hit::Extra(Extra::File(f)) => Some(("\u{E8B7}", tr("Mostrar na pasta"), Hit::Reveal(f.clone()))),
        _ => None,
    };
    let mut to = at;
    // Sem lugar para o aviso inteiro, ele se divide entre a segunda linha e o botao.
    for (n, (g, t, hit)) in [Some((first.0, first.1, x.hit.clone())), second].into_iter().flatten().enumerate() {
        let wide = p.width(t, &k.font, f, true) + 46.0;
        // Em um menu estreito, o segundo botao cede o lugar; o botao direito faz o mesmo.
        if n > 0 && to + wide > at + room { break; }
        let a = area(to, b.y + b.h - 48.0, wide.min(room), 34.0);
        let cs = if asks { RED } else { button_ink(k) };
        let ink = if n == 0 { p.blend(a, 11.0, cs, (1.0, 1.0)); if over(a) { p.fill(a, 11.0, [255; 3], 0.14); } ink_on(cs) } else { p.fill(a, 11.0, k.fg, if over(a) { 0.22 } else { 0.12 }); k.fg };
        p.symbol(g, area(a.x + 8.0, a.y, 24.0, a.h), 14.0, ink, 1.0);
        p.text(t, area(a.x + 34.0, a.y, a.w - 42.0, a.h), &Type { color: ink, ..ty(f, true, 1.0) }, Side::Left);
        // So a parte que aparece recebe o mouse, e o botao vem antes do cartao.
        let (top, end) = (a.y.max(seen.y), (a.y + a.h).min(seen.y + seen.h));
        if end > top { hits.push((area(a.x, top, a.w, end - top), hit)); }
        to += a.w + 8.0;
    }
    hits.push((seen, x.hit));
}
pub fn menu(p: &mut Pen, m: &Menu, size: (f32, f32), v: &MenuView) -> Hits {
    let (k, (w, h)) = (&m.skin, size);
    let ty = |size: f32, bold: bool, alpha: f32| Type { font: &k.font, size, bold, color: k.fg, alpha };
    let over = |r: Area| v.cursor.is_some_and(|c| r.has(c));
    let f = m.font_size;
    let mut hits = Vec::new();
    p.glass_over(area(0.0, 0.0, w, h), k);
    hits.extend(search_line(p, k, w, 16.0, f, (v.query, v.mark.clone(), v.shift, v.caret), tr("Digite para buscar"), "\u{E721}", v.cursor));
    let l = menu_list(m, size);
    let (cells, total) = menu::layout(m, v.all, v.state, v.query, v.found, v.only, l.w);
    if !p.dry { unsafe { p.d.PushAxisAlignedClip(&l.d2(), D2D1_ANTIALIAS_MODE_ALIASED); } }
    let mut n = 0;
    for (a, c) in &cells {
        let chosen = c.opens() && { n += 1; n - 1 == v.sel };
        let r = area(l.x + a.x, l.y + a.y - v.scroll, a.w, a.h);
        if r.y + r.h <= l.y || r.y >= l.y + l.h { continue; }
        // So a parte que aparece recebe o mouse.
        let seen = area(r.x, r.y.max(l.y), r.w, (r.y + r.h).min(l.y + l.h) - r.y.max(l.y));
        match c {
            Cell::Chips => {
                let (mut x, all) = (r.x, menu::chips(m));
                let wide = |t: &str, on: bool| p.width(tr(t), &k.font, f - 0.5, on);
                let (pad, zoom) = chip_fit(all.iter().map(|(o, t)| wide(t, *o == v.only)).sum(), all.len() as f32, r.w);
                let f = (f - 0.5) * zoom;
                for (o, t) in all {
                    let a = area(x, r.y, wide(t, o == v.only) * zoom + pad, 30.0);
                    if a.x + a.w > r.x + r.w + 0.5 { break; }
                    let c = if o == v.only { let cs = button_ink(k); p.blend(a, 15.0, cs, (1.0, 1.0)); ink_on(cs) } else { p.fill(a, 15.0, k.fg, if over(a) { 0.16 } else { 0.08 }); k.fg };
                    p.text(tr(t), area(a.x - 4.0, a.y, a.w + 8.0, a.h), &Type { color: c, ..ty(f, o == v.only, 0.95) }, Side::Center);
                    if a.y >= l.y && a.y + a.h <= l.y + l.h { hits.push((a, Hit::Only(o))); }
                    x += a.w + 8.0;
                }
            }
            Cell::Hero(c) => hero(p, m, v, c, (r, seen), chosen, &mut hits),
            Cell::Row(_) | Cell::Extra(_) if m.card() && !v.query.trim().is_empty() => {
                let Some(x) = face(c, v) else { continue };
                let sure = matches!(c, Cell::Extra(x) if v.sure == Some(x));
                if sure { p.blend(r.cut(1.5), 14.0, (RED.0, RED.0), (0.55, 0.2)); } else if chosen { p.blend(r.cut(1.5), 14.0, (k.accent, k.accent), (0.42, 0.14)); } else if over(seen) { p.fill(r.cut(1.5), 14.0, k.fg, 0.1); }
                let s = (r.h - 16.0).min(44.0);
                mark(p, &x, area(r.x + 12.0, r.y + (r.h - s) / 2.0, s, s), k);
                let (at, room) = (r.x + s + 26.0, r.w - s - 38.0);
                p.text(&x.name, area(at, r.y + r.h / 2.0 - 20.0, room, 21.0), &ty(f + 0.5, true, 0.97), Side::Left);
                p.text(if sure { tr("Enter ou clique de novo para confirmar") } else { &x.sub }, area(at, r.y + r.h / 2.0 + 1.0, room, 18.0), &ty(f - 1.0, false, if sure { 0.95 } else { 0.62 }), Side::Left);
                hits.push((seen, x.hit));
            }
            Cell::Title(t) => p.text(tr(t), area(r.x + 6.0, r.y, r.w, r.h), &ty(f, true, 0.75), Side::Left),
            Cell::Hint(t) => p.text(tr(t), area(r.x + 6.0, r.y, r.w, r.h), &ty(f, false, 0.6), Side::Left),
            Cell::Tile(i) | Cell::Row(i) => {
                let Some(e) = v.all.and_then(|x| x.get(*i)) else { continue };
                if chosen { p.fill(r.cut(1.5), 10.0, k.accent, 0.3); } else if over(seen) { p.fill(r.cut(1.5), 10.0, k.fg, 0.1); }
                if matches!(c, Cell::Tile(_)) {
                    p.icon(&e.target, &e.name, area(r.x + (r.w - m.icon) / 2.0, r.y + 8.0, m.icon, m.icon), k.accent);
                    p.text(&e.name, area(r.x + 5.0, r.y + m.icon + 11.0, r.w - 10.0, 22.0), &ty(f - 1.0, false, 0.95), if p.width(&e.name, &k.font, f - 1.0, false) > r.w - 10.0 { Side::Left } else { Side::Center });
                } else {
                    let s = r.h - 14.0;
                    p.icon(&e.target, &e.name, area(r.x + 9.0, r.y + 7.0, s, s), k.accent);
                    p.text(&e.name, area(r.x + s + 21.0, r.y, r.w - s - 30.0, r.h), &ty(f + 0.5, false, 0.95), Side::Left);
                }
                hits.push((seen, Hit::Open(e.target.clone())));
            }
            Cell::Extra(x) => {
                let sure = v.sure == Some(x);
                if sure { p.fill(r.cut(1.5), 10.0, k.accent, 0.55); } else if chosen { p.fill(r.cut(1.5), 10.0, k.accent, 0.3); } else if over(seen) { p.fill(r.cut(1.5), 10.0, k.fg, 0.1); }
                let s = r.h - 14.0;
                let at = area(r.x + 9.0, r.y + 7.0, s, s);
                let glyph = match x { Extra::Sum(..) => "\u{E8EF}", Extra::Run(_) => "\u{E756}", Extra::Do(n) => busca::COMMANDS.get(*n).map_or("", |c| c.glyph), Extra::File(_) => "" };
                if let Extra::File(f) = x { p.icon(&f.icon, &f.name, at, k.accent); } else { p.symbol(glyph, at, s * 0.72, if sure { k.fg } else { k.accent }, 1.0); }
                let (name, side) = match x { Extra::Sum(a, _) => (a.as_str(), tr("Enter copia o resultado")), Extra::Run(c) => (c.as_str(), tr("Rodar o comando")), Extra::Do(n) => (busca::COMMANDS.get(*n).map_or("", |c| tr(c.name)), ""), Extra::File(f) => (f.name.as_str(), f.folder.as_str()) };
                let side = if sure { tr("Enter ou clique de novo para confirmar") } else if x.asks() { tr("Pede confirmação") } else { side };
                let big = matches!(x, Extra::Sum(..));
                let (x0, room, size) = (r.x + s + 21.0, r.w - s - 30.0, f + if big { 3.0 } else { 0.5 });
                let need = if x.asks() { p.width(side, &k.font, f - 1.0, false) + 2.0 } else { 0.0 };
                let wide = name_room(p.width(name, &k.font, size, big) + 2.0, room, need, side.is_empty());
                p.text(name, area(x0, r.y, wide, r.h), &ty(size, big, 0.95), Side::Left);
                p.text(side, area(x0 + wide + 12.0, r.y, room - wide - 12.0, r.h), &ty(f - 1.0, false, if sure { 0.95 } else { 0.55 }), Side::Right);
                hits.push((seen, Hit::Extra(x.clone())));
            }
        }
    }
    if !p.dry { unsafe { p.d.PopAxisAlignedClip(); } }
    if let Some(t) = menu_thumb(l, total, v.scroll) {
        // Fina parada, larga com o mouse por perto; o mouse pega a faixa inteira.
        let lane = area(l.x + l.w, l.y, 16.0, l.h);
        let near = v.grip || over(lane);
        if near { p.fill(area(t.x, l.y, t.w, l.h), 4.0, k.fg, 0.08); }
        if v.grip { p.fill(t, 4.0, k.accent, 0.95); } else if near { p.fill(t, 4.0, k.fg, if over(area(lane.x, t.y, lane.w, t.h)) { 0.6 } else { 0.45 }); } else { p.fill(area(t.x + 2.0, t.y, 4.0, t.h), 2.0, k.fg, 0.35); }
        hits.push((lane, Hit::Scroll));
    }
    if m.foot() {
        let y = h - 52.0;
        p.fill(area(16.0, y - 2.0, w - 32.0, 1.0), 0.0, k.fg, 0.15);
        let mut said = if m.name { v.user } else { "" };
        let mut x = w - 16.0;
        if m.power {
            for (o, g, name, ask) in menu::POWER.iter().rev() {
                x -= 40.0;
                let r = area(x, y + 5.0, 38.0, 38.0);
                let armed = v.armed == Some(*o);
                if armed { p.fill(r, 10.0, k.accent, 0.55); } else if over(r) { p.fill(r, 10.0, k.fg, 0.14); }
                p.symbol(g, r, 17.0, k.fg, 0.95);
                if armed { said = tr(ask); } else if over(r) && v.armed.is_none() { said = tr(name); }
                hits.push((r, Hit::Power(*o)));
            }
        }
        if m.settings {
            x -= 40.0;
            let r = area(x, y + 5.0, 38.0, 38.0);
            if over(r) { p.fill(r, 10.0, k.fg, 0.14); if v.armed.is_none() { said = tr("Configurações do WinRust"); } }
            p.symbol("\u{E713}", r, 17.0, k.fg, 0.95);
            hits.push((r, Hit::Settings));
        }
        p.text(said, area(24.0, y + 5.0, x - 34.0, 38.0), &ty(f, true, 0.9), Side::Left);
    }
    hits
}

/// Dados de mentira para a previa e os testes.
pub fn sample() -> (Info, Vec<App>) {
    let wave = |a: f32, b: f32| (0..60).map(|i| (a + b * (i as f32 * 0.35).sin() + b * 0.6 * (i as f32 * 0.9).cos()).clamp(0.0, 1.0)).collect();
    let verse = |n: usize| (n as f32 * 5.0, with("Verso {} da música", &(n + 1).to_string()));
    let info = Info { ver: 1, lyrics: Some(std::sync::Arc::new(crate::letra::Lyrics { lines: (0..6).map(verse).collect() })), notices: Some(std::sync::Arc::new(crate::avisos::sample())), links: crate::conexoes::Links { net: Some(crate::conexoes::Net { name: tr("Minha rede").into(), wifi: true, speed: 866_000_000, ip: "192.168.0.10".into() }), wifi: Some(true), blue: Some(true), devices: vec![tr("Fone").into()] }, lights: vec![crate::brilho::Light { mon: 1, value: 0.7, soft: false }, crate::brilho::Light { mon: 2, value: 1.0, soft: true }],
        voices: [("Música", 0.8, true), ("Jogo", 0.35, false)].iter().enumerate().map(|(n, x)| crate::som::Voice { id: n as u64, name: x.0.into(), volume: x.1, live: x.2, ..Default::default() }).collect(),
        outs: ["Alto-falantes", "Fone"].iter().enumerate().map(|(n, x)| crate::som::Out { id: n as u64, name: x.to_string(), on: n == 0 }).collect(), cpu: 0.27, ram: 0.58, ram_gb: (18.5, 32.0), gpu: 0.41, down: 2.4e6, up: 180e3, volume: 0.64, battery: Some((82, false)), history: [wave(0.3, 0.15), wave(0.45, 0.2), wave(0.6, 0.02)],
        music: Some(dados::Music { album: tr("Álbum").into(), seek: true, shuffle: Some(false), repeat: Some(0), app: String::new(), voice: Some(crate::som::Voice { volume: 0.7, name: "Spotify".into(), ..Default::default() }), colors: None, still: None, title: tr("Nome da música").into(), artist: tr("Artista").into(), playing: true, progress: 0.4, pos: 12.0, len: 30.0, at: None, art: None }),
        weather: Some(dados::Weather { place: tr("Sua cidade").into(), temp: 24.0, code: 2, humidity: 65.0, wind: 11.0, days: vec![(2, 27.0, 18.0), (61, 23.0, 17.0), (0, 29.0, 19.0), (3, 25.0, 18.0)] }), ..Default::default() };
    let win = std::env::var("SystemRoot").unwrap_or(r"C:\Windows".into());
    let app = |n: &str, f: &str, windows, front| App { key: f.into(), target: format!("{win}\\{f}"), name: n.into(), windows, front, pinned: true, tiles: Vec::new() };
    (info, vec![app(tr("Bloco de Notas"), "notepad.exe", 1, false), app("Editor", "regedit.exe", 2, true), app(tr("Ajuda"), "hh.exe", 0, false), app("X", "nao-existe.exe", 1, false)])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tarefas_e_contagem() {
        let s = "comprar pão\n\n[x] ligar";
        assert_eq!(tasks(s), [(0, false, "comprar pão".into()), (2, true, "ligar".into())]);
        assert_eq!((flip_task(s, 0).as_str(), flip_task(s, 2).as_str(), flip_task(s, 1).as_str()), ("[x] comprar pão\n\n[x] ligar", "comprar pão\n\nligar", s));
        let n = Now { year: 2028, month: 2, day: 28, week: 1, h: 23, m: 59, s: 30 };
        assert_eq!((dados::until([2028, 2, 29, 0, 0], n), dados::until([2028, 3, 1, 0, 0], n), dados::until([2027, 2, 28, 23, 59], n)), (30, 86430, -365 * 86400 - 30));
        assert_eq!((dados::month_days(2028, 2), dados::month_days(2027, 2), dados::month_days(2027, 4)), (29, 28, 30));
    }
    #[test]
    fn os_botoes_se_leem_em_qualquer_tema() {
        let skin = |a: Rgb, b: Rgb| { let mut k = Skin { accent: a, ..Default::default() }; k.style.colors[3] = b; k };
        let k = Skin::default();
        assert_eq!((button_ink(&k), ink_on(theme(&k)), ink_on(RED)), (theme(&k), [255; 3], [255; 3]), "o de fabrica nao muda");
        let tones = [[0, 0, 0], [184, 98, 40], [236, 222, 196], [255, 255, 255], [18, 181, 122], [255, 230, 0], [120, 120, 120], [40, 60, 200]];
        for a in tones { for b in tones { let cs = button_ink(&skin(a, b)); let i = ink_on(cs); assert!(contrast(cs.0, i).min(contrast(cs.1, i)) >= 2.6, "{a:?} {b:?}"); } }
    }
    /// Aconteceu com quem usa o Windows 10: sem a fonte do 11, todos os icones da barra viravam retangulos.
    #[test]
    fn os_icones_valem_no_windows_10() {
        let (new, old) = (ICONS[0], ICONS[1]);
        assert_eq!(glyph('\u{E713}', |_, _| true), Some((new, '\u{E713}')), "no Windows 11, nada muda");
        assert_eq!(glyph('\u{E713}', |f, _| f == old), Some((old, '\u{E713}')));
        assert_eq!(glyph('\u{F384}', |f, g| f == old || g != '\u{F384}'), Some((old, '\u{F384}')), "a fonte baixada pode ter menos desenhos");
        assert_eq!(glyph('\u{F3B1}', |f, g| f == old && g < '\u{EA00}'), Some((old, '\u{E72B}')), "Windows 10 antigo: um parecido");
        assert_eq!(glyph('\u{E713}', |_, _| false), None);
        assert!(LIKE.iter().all(|l| l.1 < '\u{E900}'), "o parecido tem de existir desde o comeco");
        assert_eq!((letter("Segoe UI Variable Display", true), letter("Segoe UI Variable Display", false), letter("Arial", true)), ("Segoe UI", "Segoe UI Variable Display", "Arial"));
    }
    #[test]
    fn todos_os_filtros_cabem() {
        assert_eq!(chip_fit(250.0, 5.0, 528.0), (28.0, 1.0));
        for (texts, room) in [(290.0, 368.0), (290.0, 348.0), (600.0, 348.0)] { let (pad, zoom) = chip_fit(texts, 5.0, room); assert!(pad >= 12.0 && zoom <= 1.0 && texts * zoom + pad * 5.0 + 32.0 <= room + 0.1); }
    }
    #[test]
    fn a_confirmacao_nunca_e_cortada() {
        assert_eq!((name_room(100.0, 450.0, 0.0, false), name_room(900.0, 450.0, 0.0, false), name_room(900.0, 450.0, 0.0, true)), (100.0, 297.0, 450.0));
        assert_eq!(name_room(900.0, 450.0, 230.0, false), 208.0, "o comando longo cede o lugar");
        assert_eq!(name_room(100.0, 450.0, 230.0, false), 100.0);
        assert_eq!(name_room(900.0, 250.0, 230.0, false), 62.5, "menu estreito: ainda se ve o comeco do comando");
    }
    #[test]
    fn textos_da_barra_nao_encostam() {
        use Module::*;
        let b = Bar { spacing: 2.0, font_size: 13.0, ..Default::default() };
        assert_eq!((between(Gpu, Cpu, &b), between(Cpu, Data, &b), between(Apps, Gpu, &b), between(Inicio, Apps, &b)), (13.0, 13.0, 6.5, 2.0));
        assert_eq!(between(Gpu, Cpu, &Bar { spacing: 30.0, ..b.clone() }), 30.0, "o escolhido vale quando e maior");
        assert_eq!(between(Gpu, Cpu, &Bar { snug: true, ..b }), 2.0, "monitor estreito");
        assert_eq!((trace_top(&[0.1, 0.05].into()), trace_top(&[0.5].into()), trace_top(&[1.0].into())), (0.2, 0.575, 1.0));
    }
}
