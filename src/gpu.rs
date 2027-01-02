//! O desenho: um shader proprio (camada.hlsl) em Direct3D 11. As camadas na tela e a previa do painel usam o mesmo.
use crate::{config::{Rgb, Style}, desenho::Pen};
use windows::{core::{Interface, Result}, Win32::{Foundation::HMODULE, Graphics::{Direct3D::*, Direct3D11::*, Dxgi::Common::*}}};

type V4 = [f32; 4];

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Params { rect: V4, cor: [V4; 4], a: V4, b: V4, g: V4, i: V4, s: V4, m: V4, n: V4, l: V4, mouse: V4, tint: V4 }

/// `rect`: a janela dentro da camada; `auto`: o raio dela a 100%; `cursor`: na mesma medida de `rect`.
pub fn params(st: &Style, rect: V4, auto: f32, scale: f32, time: f32, cursor: Option<(f32, f32)>, fade: f32) -> Params { params_in(st, st.margin(), rect, auto, scale, time, cursor, fade) }
/// `margin`: a do estilo parado, que decide o tamanho da camada.
#[allow(clippy::too_many_arguments)]
pub fn params_in(st: &Style, margin: f32, rect: V4, auto: f32, scale: f32, time: f32, cursor: Option<(f32, f32)>, fade: f32) -> Params {
    let k = |c: Rgb| [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, 1.0];
    let o = st.offset * scale;
    let (mx, my) = cursor.unwrap_or((-1e5, -1e5));
    Params {
        rect: [rect[0] - o, rect[1] - o, (rect[2] + 2.0 * o).max(2.0), (rect[3] + 2.0 * o).max(2.0)], cor: st.colors.map(k),
        a: [time, (if st.radius < 0.0 { auto } else { st.radius } + st.offset).max(0.0) * scale, st.border.max(0.0) * scale, st.border_opacity],
        b: [st.mode as f32, st.speed, st.repeat as f32, fade],
        g: [st.glow_size * scale, st.glow, st.breathe, margin * scale],
        i: [st.inner_size * scale, st.inner, st.bevel, st.prism],
        s: [st.sheen, st.sheen_width.max(2.0) * scale, st.sheen_angle.to_radians(), st.sheen_every],
        m: [mx, my, st.mouse_radius * scale, if cursor.is_some() { st.mouse } else { 0.0 }],
        n: [st.mouse_inside, st.grain, st.sparks, st.shape.clamp(2.0, 8.0)],
        l: [st.liquid * scale, st.waves as f32, st.tint, scale], mouse: k(st.mouse_color), tint: k(st.tint_color),
    }
}

pub struct Gpu { pub device: ID3D11Device, pub ctx: ID3D11DeviceContext, vs: ID3D11VertexShader, ps: ID3D11PixelShader, cb: ID3D11Buffer }

/// Um efeito que o build.rs ja compilou.
macro_rules! code { ($n:literal) => { include_bytes!(concat!(env!("OUT_DIR"), "/", $n, ".cso")) } }
pub(crate) use code;

impl Gpu {
    pub fn new() -> Result<Gpu> { Gpu::with(D3D_DRIVER_TYPE_HARDWARE).or_else(|_| Gpu::with(D3D_DRIVER_TYPE_WARP)) }
    /// Sem placa de video de verdade: quem desenha e o processador (o adaptador basico da Microsoft).
    pub fn soft(&self) -> bool {
        let d = || unsafe { self.device.cast::<windows::Win32::Graphics::Dxgi::IDXGIDevice>()?.GetAdapter()?.GetDesc() };
        d().is_ok_and(|d| d.VendorId == 0x1414)
    }
    /// Com a placa de video, ou so com o processador (WARP).
    fn with(kind: D3D_DRIVER_TYPE) -> Result<Gpu> {
        let (mut device, mut ctx) = (None, None);
        unsafe { D3D11CreateDevice(None, kind, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut ctx))?; }
        let (device, ctx) = (device.unwrap(), ctx.unwrap());
        let (mut vs, mut ps, mut cb) = (None, None, None);
        let d = D3D11_BUFFER_DESC { ByteWidth: size_of::<Params>() as u32, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() };
        unsafe {
            device.CreateVertexShader(code!("camada-vs"), None, Some(&mut vs))?;
            device.CreatePixelShader(code!("camada-ps"), None, Some(&mut ps))?;
            device.CreateBuffer(&d, None, Some(&mut cb))?;
        }
        Ok(Gpu { device, ctx, vs: vs.unwrap(), ps: ps.unwrap(), cb: cb.unwrap() })
    }

    pub fn target(&self, tex: &ID3D11Texture2D) -> Result<ID3D11RenderTargetView> {
        let mut v = None;
        unsafe { self.device.CreateRenderTargetView(tex, None, Some(&mut v))?; }
        Ok(v.unwrap())
    }

    pub fn draw(&self, rtv: &ID3D11RenderTargetView, w: u32, h: u32, p: &Params) {
        let c = &self.ctx;
        unsafe {
            c.UpdateSubresource(&self.cb, 0, None, p as *const _ as _, 0, 0);
            c.ClearRenderTargetView(rtv, &[0.0; 4]);
            c.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
            c.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: w as f32, Height: h as f32, MaxDepth: 1.0, ..Default::default() }]));
            c.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            c.VSSetShader(&self.vs, None);
            c.PSSetShader(&self.ps, None);
            c.PSSetConstantBuffers(0, Some(&[Some(self.cb.clone())]));
            c.Draw(3, 0);
        }
    }
}

/// Desenha fora da tela e devolve RGBA com alfa pre-multiplicado.
pub struct Offscreen { gpu: Gpu, pen: Option<Pen>, size: (u32, u32), tex: Option<(ID3D11Texture2D, ID3D11Texture2D)> }
impl Offscreen {
    pub fn new() -> Result<Self> { Self::with(Gpu::new()?) }
    fn with(gpu: Gpu) -> Result<Self> { Ok(Offscreen { gpu, pen: None, size: (0, 0), tex: None }) }
    pub fn render(&mut self, w: u32, h: u32, p: &Params) -> Result<Vec<u8>> { self.shot(w, h, |g, _, t| { g.draw(&g.target(t)?, w, h, p); Ok(()) }) }
    /// O conteudo da barra ou de um widget.
    pub fn content(&mut self, w: u32, h: u32, scale: f32, f: impl FnOnce(&mut Pen)) -> Result<Vec<u8>> {
        if self.pen.is_none() { self.pen = Some(Pen::new(&self.gpu)?); }
        self.shot(w, h, |_, p, t| p.as_mut().unwrap().on(t, scale, f))
    }
    pub fn pen(&mut self) -> Result<&mut Pen> { if self.pen.is_none() { self.pen = Some(Pen::new(&self.gpu)?); } Ok(self.pen.as_mut().unwrap()) }
    fn shot(&mut self, w: u32, h: u32, f: impl FnOnce(&Gpu, &mut Option<Pen>, &ID3D11Texture2D) -> Result<()>) -> Result<Vec<u8>> {
        unsafe {
            if self.size != (w, h) || self.tex.is_none() {
                let mut d = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32, ..Default::default() };
                let (mut a, mut b) = (None, None);
                self.gpu.device.CreateTexture2D(&d, None, Some(&mut a))?;
                (d.Usage, d.BindFlags, d.CPUAccessFlags) = (D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0 as u32);
                self.gpu.device.CreateTexture2D(&d, None, Some(&mut b))?;
                self.tex = Some((a.unwrap(), b.unwrap()));
                self.size = (w, h);
            }
            let (a, b) = self.tex.as_ref().unwrap();
            f(&self.gpu, &mut self.pen, a)?;
            self.gpu.ctx.CopyResource(b, a);
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            let r: ID3D11Resource = b.cast()?;
            self.gpu.ctx.Map(&r, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
            let mut out = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h as usize { out.extend_from_slice(std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize), w as usize * 4)); }
            self.gpu.ctx.Unmap(&r, 0);
            Ok(out)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Quanto custa abrir: cargo test --release custo -- --ignored --nocapture --test-threads=1
    #[test]
    #[ignore]
    fn custo_de_abrir() {
        use windows::Win32::System::{ProcessStatus::*, Threading::GetCurrentProcess};
        let mem = || unsafe { let mut m = PROCESS_MEMORY_COUNTERS_EX::default(); let n = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32; let _ = GetProcessMemoryInfo(GetCurrentProcess(), &mut m as *mut _ as _, n); m.PrivateUsage as f64 / 1048576.0 };
        let soft = std::env::var("CUSTO").is_ok_and(|v| v == "sem");
        let (a, t) = (mem(), std::time::Instant::now());
        let mut g = Offscreen::with(Gpu::with(if soft { D3D_DRIVER_TYPE_WARP } else { D3D_DRIVER_TYPE_HARDWARE }).unwrap()).unwrap();
        println!("sem placa: {soft}  {:.0} ms, {:+.1} MB", t.elapsed().as_secs_f32() * 1000.0, mem() - a);
        let s = preset("Neon Liquido").unwrap();
        let mut draw = |n: u32, w: u32, h: u32| { let t = std::time::Instant::now(); for i in 0..n { g.render(w, h, &params(&s, [40.0, 40.0, w as f32 - 80.0, h as f32 - 80.0], 12.0, 1.0, i as f32 / 30.0, None, 1.0)).unwrap(); } t.elapsed().as_secs_f32() * 1000.0 / n as f32 };
        let (first, small, big) = (draw(1, 640, 260), draw(60, 640, 260), draw(60, 1300, 520));
        println!("primeiro {first:.1} ms, 640x260 {small:.1} ms, 1300x520 {big:.1} ms, {:+.1} MB", mem() - a);
    }
    use crate::config::{preset, PRESETS};
    const W: u32 = 420;
    const H: u32 = 120;
    fn px(v: &[u8], x: u32, y: u32) -> [u8; 4] { let i = ((y * W + x) * 4) as usize; v[i..i + 4].try_into().unwrap() }

    #[test]
    fn desenha_so_onde_deve() {
        let mut g = Offscreen::new().unwrap();
        for (n, _) in PRESETS {
            let s = preset(n).unwrap();
            let v = g.render(W, H, &params(&s, [40.0, 40.0, 340.0, 40.0], 12.0, 1.0, 1.7, None, 1.0)).unwrap();
            assert_eq!(px(&v, 0, 0), [0; 4], "{n}: longe da janela fica transparente");
            assert!((40..380).any(|x| px(&v, x, 40)[3] > 60), "{n}: a borda aparece");
            assert!(px(&v, 210, 60)[3] < 90, "{n}: o meio continua legivel");
            assert!(v.chunks(4).all(|p| p[..3].iter().all(|c| *c <= p[3].saturating_add(1))), "{n}: alfa pre-multiplicado");
            let z = g.render(W, H, &params(&s, [40.0, 40.0, 340.0, 40.0], 12.0, 1.0, 1.7, None, 0.0)).unwrap();
            assert!(z.iter().all(|b| *b == 0), "{n}: some por completo");
        }
    }
    #[test]
    fn anima_e_segue_o_mouse() {
        let mut g = Offscreen::new().unwrap();
        for (n, _) in PRESETS {
            let s = preset(n).unwrap();
            let mut at = |t, m| g.render(W, H, &params(&s, [40.0, 40.0, 340.0, 40.0], 12.0, 1.0, t, m, 1.0)).unwrap();
            assert_eq!(at(1.0, None) != at(1.6, None), s.animated(), "{n}: `animated` diz a verdade");
            assert!(at(1.0, None) != at(1.0, Some((200.0, 45.0))), "{n}: o mouse ilumina");
        }
    }
}

/// Uma folha com todos os estilos, a barra e os widgets, para conferir a olho: GLASS_TOTAL_FOLHA=pasta cargo test folha
#[cfg(test)]
mod sheet {
    use super::*;
    use crate::{config::*, dados::Now, desenho::{self, View}};
    struct Page { w: u32, h: u32, px: Vec<u8> }
    impl Page {
        fn new(w: u32, h: u32) -> Page { Page { w, h, px: (0..w * h).flat_map(|i| [24 + (i % w * 50 / w) as u8, 34, 60 + (i / w * 60 / h) as u8]).collect() } }
        fn lay(&mut self, x: u32, y: u32, w: u32, v: &[u8]) {
            for (i, p) in v.chunks(4).enumerate() {
                let (px, py) = (x + i as u32 % w, y + i as u32 / w);
                if px >= self.w || py >= self.h { continue; }
                let d = &mut self.px[((py * self.w + px) * 3) as usize..][..3];
                for k in 0..3 { d[k] = (p[k] as u32 + d[k] as u32 * (255 - p[3] as u32) / 255).min(255) as u8; }
            }
        }
        fn save(&self, name: &str) {
            let Some(d) = std::env::var_os("GLASS_TOTAL_FOLHA") else { return };
            let mut f = format!("P6\n{} {}\n255\n", self.w, self.h).into_bytes();
            f.extend(&self.px);
            std::fs::write(std::path::Path::new(&d).join(name), f).unwrap();
        }
    }
    #[test]
    fn folha() {
        if std::env::var_os("GLASS_TOTAL_FOLHA").is_none() { return; }
        let (w, h, mut g) = (1200u32, 170u32, Offscreen::new().unwrap());
        let mut page = Page::new(w, h * PRESETS.len() as u32);
        for (n, (name, _)) in PRESETS.iter().enumerate() {
            let s = preset(name).unwrap();
            for (rect, r, cur) in [([40.0, 60.0, 520.0, 40.0], 12.0, None), ([660.0, 35.0, 480.0, 100.0], 8.0, Some((760.0, 40.0)))] {
                page.lay(0, n as u32 * h, w, &g.render(w, h, &params(&s, rect, r, 1.0, 2.4, cur, 1.0)).unwrap());
            }
        }
        page.save("estilos.ppm");
    }
    /// As imagens do README, em ingles e com os dados de exemplo: GLASS_TOTAL_FOLHA=pasta cargo test imagens_do_readme
    #[test]
    fn imagens_do_readme() {
        if std::env::var_os("GLASS_TOTAL_FOLHA").is_none() { return; }
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        crate::idioma::set(Lang::En);
        let mut g = Offscreen::new().unwrap();
        let (mut info, mut apps) = desenho::sample();
        apps[2].target = apps[2].target.replace("hh.exe", "explorer.exe");
        for (v, n) in info.voices.iter_mut().zip(["Music", "Game"]) { v.name = n.into(); }
        for (o, n) in info.outs.iter_mut().zip(["Speakers", "Headphones"]) { o.name = n.into(); }
        let (apps, tray) = (&apps[..3], crate::bandeja::sample());
        let now = Now { year: 2026, month: 12, day: 28, week: 1, h: 10, m: 9, s: 36 };
        let v = View { info: &info, now, apps, title: "", cursor: None, tray: &tray, more: Some(false), mon: 0, focus: None, plan: (false, 5), rise: 1.0, hold: None };
        let z = 2.0f32;
        let put = |page: &mut Page, g: &mut Offscreen, x: f32, y: f32, w: f32, h: f32, k: &Skin, f: &mut dyn FnMut(&mut Pen)| {
            let (wi, hi, px, py) = ((w * z).ceil() as u32, (h * z).ceil() as u32, (x * z) as u32, (y * z) as u32);
            page.lay(px, py, wi, &g.content(wi, hi, z, |p| f(p)).unwrap());
            page.lay(px - 80, py - 80, wi + 160, &g.render(wi + 160, hi + 160, &params(&k.overlay(), [80.0, 80.0, w * z, h * z], 0.0, z, 2.4, None, 1.0)).unwrap());
        };
        let new = |w: f32, h: f32| Page::new((w * z) as u32, (h * z) as u32);
        let mut page = new(1280.0, 260.0);
        for (n, p) in ["Aurora", "Neon Líquido", "Brasa"].into_iter().enumerate() {
            let mut b = Bar::default();
            b.skin.preset(p);
            put(&mut page, &mut g, 40.0, 30.0 + n as f32 * 75.0, 1200.0, b.height, &b.skin.clone(), &mut |p| { desenho::bar(p, &b, 1200.0, &v); });
        }
        page.save("bar.ppm");
        let mut page = new(1580.0, 575.0);
        for (i, kind) in [Kind::Relogio, Kind::Ponteiros, Kind::Calendario, Kind::Musica, Kind::Clima].into_iter().chain(KINDS.iter().map(|k| k.0).filter(|k| !matches!(k, Kind::Relogio | Kind::Ponteiros | Kind::Calendario | Kind::Musica | Kind::Clima | Kind::Letra | Kind::Fotos | Kind::Notas))).take(8).enumerate() {
            let mut d = Piece { kind, text: if kind == Kind::Contagem { "New Year" } else { "[x] Water the plants\nCall support" }.into(), ..Default::default() };
            d.skin.preset(PRESETS[i % PRESETS.len()].0);
            let (w, h) = d.size();
            put(&mut page, &mut g, 50.0 + (i % 4) as f32 * 385.0, 45.0 + (i / 4) as f32 * 290.0, w, h, &d.skin, &mut |p| { desenho::piece(p, &d, &v); });
        }
        page.save("widgets.ppm");
        let h = crate::config::Hub::default();
        let (s, k) = (desenho::fly_size(desenho::Tab::Hub, false, &h, &info), Skin { radius: 28.0, ..Default::default() });
        let mut page = new(s.0 + 80.0, s.1 + 80.0);
        put(&mut page, &mut g, 40.0, 40.0, s.0, s.1, &k, &mut |p| { crate::central::draw(p, &h, &k, &v, false, None, &crate::central::places(&h, &info).0, None, false); });
        page.save("hub.ppm");
        let (all, st) = crate::menu::sample();
        let none = crate::busca::Found::default();
        let m = crate::config::Menu::default();
        let mut page = new(m.width * 2.0 + 120.0, m.height + 80.0);
        for (n, q) in ["", "1250 * 3 + 10%"].into_iter().enumerate() {
            let e = q.chars().count();
            let mv = desenho::MenuView { grip: false, mark: e..e, shift: 0.0, all: Some(&all), state: &st, query: q, found: &none, only: Default::default(), sure: None, sel: 0, scroll: 0.0, armed: None, caret: true, user: "User", cursor: None };
            put(&mut page, &mut g, 40.0 + n as f32 * (m.width + 40.0), 40.0, m.width, m.height, &m.skin.clone(), &mut |p| { desenho::menu(p, &m, (m.width, m.height), &mv); });
        }
        page.save("menu.ppm");
    }
    /// A barra recolhida com som e o aviso que nasce dela: os tres movimentos, em cima e embaixo, passo a passo.
    #[test]
    fn capsula_com_som() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        let mut g = Offscreen::new().unwrap();
        let mut info = desenho::sample().0;
        info.file = Some(std::sync::Arc::new(crate::baixados::File { n: 1, name: "Trabalho final de geografia.pdf".into(), size: 4_404_019, ..Default::default() }));
        use crate::{onda, sinal::{self, Show, Sign}};
        let (size, t, step) = (onda::room(1.0, (0.0, 0.0)), std::time::Instant::now(), |n: u64| std::time::Duration::from_millis(n));
        let (w, h) = (size.0.ceil() as u32, size.1.ceil() as u32);
        let times = [0u64, 150, 300, 450, 550, 750, 2100, 2250, 2400, 2550];
        let mut page = Page::new(w * 10, (h + 8) * 8);
        for row in 0..8u32 {
            let (look, top, loud) = ((row % 4).min(2) as u8 + 1, row < 4, row % 4 != 3);
            let mut e = onda::Ear::default();
            if loud { for _ in 0..90 { e.step([0.9, 0.8, 0.6, 0.7, 0.5, 0.4, 0.5, 0.3], 1.0 / 60.0); } }
            let what = [Show::Music, Show::File, Show::Volume, Show::Music][row as usize % 4];
            let (k, o) = (Skin::default(), crate::config::Osd::default());
            let sign = Sign { what, mon: 0, born: t, last: t, pill: true, x: None };
            for (n, ms) in times.into_iter().enumerate() {
                let (grow, seen) = sign.birth(2.0, t + step(ms)).unwrap();
                let z = sinal::size(what, false, true);
                let v = g.content(w, h, 1.0, |p| onda::draw(p, look, top, &e, &k, size, Some(onda::Birth::sign((grow, seen), z)))).unwrap();
                assert!(v.chunks(4).any(|p| p[3] > 100), "sempre ha um desenho na tela: {look} {ms}");
                let edge = (0..h).any(|y| v[(y * w * 4 + 3) as usize] > 0 || v[((y * w + w - 1) * 4 + 3) as usize] > 0);
                assert!(!edge, "o brilho cabe na largura da janela: {look} {ms}");
                let (x, y) = (n as u32 * w, row * (h + 8));
                page.lay(x, y, w, &v);
                let (cw, ch) = (z.0 as u32, z.1 as u32);
                let v: Vec<u8> = g.content(cw, ch, 1.0, |p| { sinal::draw(p, &o, &k, what, &info, true, &Default::default()); }).unwrap().into_iter().map(|c| (c as f32 * seen) as u8).collect();
                page.lay(x + (w - cw) / 2, y + if top { onda::GAP as u32 } else { h - ch - onda::GAP as u32 }, cw, &v);
            }
        }
        page.save("capsula.ppm");
    }
    /// O desenho do som se abrindo ate virar a borda da barra, passo a passo; a ultima linha parte de um aviso.
    #[test]
    fn capsula_vira_barra() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        let mut g = Offscreen::new().unwrap();
        use crate::onda;
        let (bar, k) = (Bar::default(), Skin::default());
        let size = onda::room(1.0, (1100.0, 8.0 + bar.height));
        let (w, h) = (size.0.ceil() as u32, size.1.ceil() as u32);
        let steps = [0.0f32, 0.05, 0.15, 0.3, 0.5, 0.7, 0.85];
        let mut page = Page::new(w * 4, h * 7);
        let mut e = onda::Ear::default();
        for _ in 0..90 { e.step([0.9, 0.8, 0.6, 0.7, 0.5, 0.4, 0.5, 0.3], 1.0 / 60.0); }
        for col in 0..4u32 {
            for (n, p) in steps.into_iter().enumerate() {
                let from = (col == 3).then(|| onda::Birth::sign((1.0, 1.0), (300.0, 60.0)));
                let b = onda::Birth::open(from, p, if p == 0.0 { 1.0 } else { 0.0 }, (1100.0, bar.height), 8.0, k.radius);
                let v = g.content(w, h, 1.0, |q| onda::draw(q, col as u8 % 3 + 1, true, &e, &k, size, b)).unwrap();
                assert!(v.chunks(4).any(|p| p[3] > 100));
                page.lay(col * w, n as u32 * h, w, &v.into_iter().map(|c| (c as f32 * onda::leave(p)) as u8).collect::<Vec<_>>());
            }
        }
        page.save("capsula-barra.ppm");
    }
    /// Os ajustes rapidos, a pastinha, o app na mao e os avisos novos, no vidro escuro e no claro.
    #[test]
    fn novas_da_barra() {
        use crate::{config::{Desk, Group, Osd}, desenho::{App, Hit}, grupos, rapido, sinal::{self, More, Show}};
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        let mut g = Offscreen::new().unwrap();
        let (mut info, mut apps) = desenho::sample();
        info.turned = Some(std::sync::Arc::new(crate::dados::Turned { n: 1, target: apps[0].target.clone(), voice: crate::som::Voice { id: 9, name: "Spotify".into(), volume: 0.55, ..Default::default() } }));
        let now = Now { year: 2026, month: 12, day: 28, week: 1, h: 10, m: 9, s: 36 };
        let inside: Vec<(App, String)> = apps.iter().map(|a| (a.clone(), a.name.clone())).collect();
        let group = Group { id: 1, name: "Trabalho".into(), apps: apps.iter().map(|a| a.target.clone()).collect() };
        apps.insert(1, App { key: grupos::token(1), target: grupos::token(1), name: group.name.clone(), windows: 2, front: false, pinned: true, tiles: group.apps.iter().take(4).cloned().collect() });
        let flat: Vec<f32> = (0..apps.len()).map(|i| i as f32).collect();
        let shown = |rest| crate::foco::Shown { left: 754, part: 0.5, paused: false, done: false, rest };
        let mut page = Page::new(1900, 1500);
        for (row, light) in [false, true].into_iter().enumerate() {
            let mut k = Skin::default();
            if light { (k.bg, k.fg, k.bg_opacity) = ([240, 242, 248], [24, 26, 34], 0.85); }
            let d = Desk::default();
            let b = Bar { left: vec![Module::Apps], center: vec![], right: vec![Module::Relogio], ..Default::default() };
            let v = View { info: &info, now, apps: &apps, title: "", cursor: Some((60.0, 70.0)), tray: &[], more: None, mon: 0, focus: Some(shown(false)), plan: (true, 5), rise: 1.0, hold: Some((3, &flat, false, Some(1))) };
            let y0 = 40 + row as u32 * 740;
            let mut put = |x: u32, y: u32, (w, h): (f32, f32), g: &mut Offscreen, f: &mut dyn FnMut(&mut Pen)| {
                let (wi, hi) = (w.ceil() as u32, h.ceil() as u32);
                let c = g.content(wi, hi, 1.0, |p| f(p)).unwrap();
                assert!(c.chunks(4).any(|p| p[3] > 200), "o conteudo aparece");
                page.lay(x, y0 + y, wi, &c);
                let o = params(&k.overlay(), [40.0, 40.0, w, h], 0.0, 1.0, 2.4, None, 1.0);
                page.lay(x - 40, y0 + y - 40, wi + 80, &g.render(wi + 80, hi + 80, &o).unwrap());
            };
            let check = |hits: &desenho::Hits, s: (f32, f32)| for (i, a) in hits.iter().enumerate() {
                assert!(a.0.x >= 0.0 && a.0.x + a.0.w <= s.0 + 0.1 && a.0.y >= 0.0 && a.0.y + a.0.h <= s.1 + 0.1, "{a:?} {s:?}");
                for c in &hits[i + 1..] { assert!(a.0.x + a.0.w <= c.0.x + 0.1 || c.0.x + c.0.w <= a.0.x + 0.1 || a.0.y + a.0.h <= c.0.y + 0.1 || c.0.y + c.0.h <= a.0.y + 0.1, "{a:?} {c:?}"); }
            };
            put(40, 640, (560.0, b.height), &mut g, &mut |p| { desenho::bar(p, &b, 560.0, &v); });
            put(660, 620, desenho::hand_size(b.icon), &mut g, &mut |p| { desenho::hand(p, &inside[0].0, b.icon, false, "Juntar", &k); });
            let mut name = crate::campo::Field::default();
            name.put(&group.name);
            for (n, edit) in [false, true].into_iter().enumerate() {
                let (s, mut hits) = (grupos::size(inside.len(), edit), Vec::new());
                put(40 + n as u32 * 420, 0, s, &mut g, &mut |p| hits = grupos::draw(p, &k, &v, &group, &inside, edit.then_some((&name, true))));
                check(&hits, s);
                assert_eq!(hits.iter().filter(|h| matches!(h.1, Hit::App(_))).count(), inside.len());
            }
            let look = rapido::Look { themes: crate::tema::READY.iter().filter_map(|r| crate::tema::ready(r.0).map(|t| rapido::Swatch { name: r.0.into(), tones: (t.accent, t.style.colors[3]) })).collect(), worn: Some(1), from: 0 };
            let (s, mut hits) = (rapido::size(&d), Vec::new());
            put(900, 0, s, &mut g, &mut |p| hits = rapido::draw(p, &d, &k, &v, &look, None));
            check(&hits, s);
            let more = |say, rest, over: bool| More { focus: Some(shown(rest)), say, left: 0.6, cursor: over.then_some((120.0, 20.0)) };
            for (n, (w, pill, m)) in [(Show::App, false, more(("Spotify", ""), false, false)), (Show::Focus(0), true, more(("", ""), false, false)), (Show::Focus(10), true, more(("", ""), false, true)), (Show::Focus(0), true, more(("", ""), true, false)), (Show::Phase, true, more(("Foco concluído", "25 minutos · 3 avisos guardados"), false, false)), (Show::Undo, true, more(("App desafixado", ""), false, false)), (Show::Undo, false, more(("Grupo desfeito", ""), false, true))].into_iter().enumerate() {
                let o = Osd::default();
                let s = sinal::size(w, o.tall, pill);
                put(1300, n as u32 * 95, s, &mut g, &mut |p| { sinal::draw(p, &o, &k, w, &info, pill, &m); });
            }
        }
        page.save("barra-nova.ppm");
    }
    #[test]
    fn barra_e_widgets() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        let mut g = Offscreen::new().unwrap();
        let (info, apps) = desenho::sample();
        let tray = crate::bandeja::sample();
        let now = Now { year: 2026, month: 12, day: 28, week: 1, h: 10, m: 9, s: 36 };
        let v = View { info: &info, now, apps: &apps, title: "Uma janela com um título bem comprido que precisa ser cortado", cursor: Some((800.0, 20.0)), tray: &tray, more: Some(false), mon: 0, focus: Some(crate::foco::Shown { left: 754, part: 0.5, paused: false, done: false, rest: false }), plan: (true, 5), rise: 1.0, hold: None };
        let mut page = Page::new(1600, 1300);
        let put = |page: &mut Page, g: &mut Offscreen, x: u32, y: u32, w: f32, h: f32, k: &Skin, f: &mut dyn FnMut(&mut Pen)| {
            let (wi, hi) = (w.ceil() as u32, h.ceil() as u32);
            let v = g.content(wi, hi, 1.0, |p| f(p)).unwrap();
            assert!(v.chunks(4).any(|p| p[3] > 200), "o conteudo aparece");
            page.lay(x, y, wi, &v);
            let o = params(&k.overlay(), [40.0, 40.0, w, h], 0.0, 1.0, 2.4, None, 1.0);
            page.lay(x - 40, y - 40, wi + 80, &g.render(wi + 80, hi + 80, &o).unwrap());
        };
        let mut b = Bar::default();
        let mut hits = Vec::new();
        // De fabrica a bandeja e so um botao; os icones ficam no cartao dele.
        put(&mut page, &mut g, 40, 1240, 1520.0, b.height, &b.skin, &mut |p| hits = desenho::bar(p, &b, 1520.0, &v));
        assert_eq!(hits.iter().filter(|h| h.1 == desenho::Hit::Detail(desenho::Tab::Tray)).count(), 1);
        assert!(!hits.iter().any(|h| matches!(h.1, desenho::Hit::Tray(_) | desenho::Hit::More)));
        b.tray_open = true;
        put(&mut page, &mut g, 40, 40, 1520.0, b.height, &b.skin, &mut |p| hits = desenho::bar(p, &b, 1520.0, &v));
        assert_eq!(hits.iter().filter(|h| matches!(h.1, desenho::Hit::App(_))).count(), 4);
        assert_eq!(hits.iter().filter(|h| matches!(h.1, desenho::Hit::Tray(_) | desenho::Hit::More)).count(), 5);
        for (i, a) in hits.iter().enumerate() { for c in &hits[i + 1..] { assert!(a.0.x + a.0.w <= c.0.x + 0.6 || c.0.x + c.0.w <= a.0.x + 0.6, "areas de clique nao se cruzam: {a:?} {c:?}"); } }
        b.left = vec![Module::Inicio, Module::Apps];
        b.center = vec![Module::Gpu, Module::Rede, Module::Clima, Module::Bateria];
        b.right = vec![Module::Desktop, Module::Relogio];
        (b.marker, b.seconds) = (3, true);
        b.skin.preset("Neon Líquido");
        let w = desenho::bar_width(g.pen().unwrap(), &b, &v);
        put(&mut page, &mut g, 40, 140, w, b.height, &b.skin, &mut |p| { desenho::bar(p, &b, w, &v); });
        for (i, (kind, _)) in KINDS.into_iter().enumerate() {
            let mut d = Piece { kind, seconds: true, text: "[x] Comprar café\nLigar para o suporte\nIdeia: uma linha comprida o bastante para quebrar sozinha".into(), ..Default::default() };
            d.skin.preset(PRESETS[i % PRESETS.len()].0);
            let (w, h) = d.size();
            put(&mut page, &mut g, 60 + (i as u32 % 4) * 385, 250 + (i as u32 / 4) * 350, w, h, &d.skin, &mut |p| { desenho::piece(p, &d, &v); });
        }
        page.save("pecas.ppm");
        let info = crate::dados::Info { tray: (18, 18.0), clips: Some(std::sync::Arc::new(crate::copias::sample())), ..info.clone() };
        let many: Vec<_> = (0..18).map(|n| { let mut i = tray[n as usize % 4].clone(); i.id = n + 1; i }).collect();
        let v = View { info: &info, tray: &many, ..v };
        let mut page = Page::new(4040, 600);
        for (n, t) in [desenho::Tab::System, desenho::Tab::Calendar, desenho::Tab::Volume, desenho::Tab::Light, desenho::Tab::Focus, desenho::Tab::Links, desenho::Tab::Clips, desenho::Tab::Notices, desenho::Tab::Tray].into_iter().enumerate() {
            let (s, k) = (desenho::detail_size(t, &info), Skin::default());
            let mut hits = Vec::new();
            put(&mut page, &mut g, 40 + n as u32 * 440, 40, s.0, s.1, &k, &mut |p| hits = desenho::detail(p, t, &k, &View { cursor: None, ..v }, n as i32, None, false, &crate::copias::Look { sel: 1, caret: true, ..Default::default() }));
            for (i, a) in hits.iter().enumerate() { assert!(a.0.x >= 0.0 && a.0.x + a.0.w <= s.0 && a.0.y + a.0.h <= s.1); for c in &hits[i + 1..] { assert!(a.0.x + a.0.w <= c.0.x || c.0.x + c.0.w <= a.0.x || a.0.y + a.0.h <= c.0.y || c.0.y + c.0.h <= a.0.y || matches!((&a.1, &c.1), (desenho::Hit::ClipPin(_) | desenho::Hit::ClipDrop(_), desenho::Hit::Clip(_)) | (desenho::Hit::Notice(_), desenho::Hit::Run(_))), "{a:?} {c:?}"); } }
        }
        page.save("cartoes.ppm");
        // O cartao do botao direito: fechado, com uma janela, com duas, e com a lista rolando; no vidro escuro e no claro.
        let mut page = Page::new(2640, 1230);
        use crate::{atalhos::{Kind, Task}, config::Own};
        let mut text = crate::campo::Field::default();
        text.put("Chego em 10 minutos");
        for (n, (wins, kind)) in [(0, Kind::Other), (1, Kind::Other), (2, Kind::Other), (12, Kind::Other), (1, Kind::WhatsApp), (1, Kind::Discord), (1, Kind::Spotify), (2, Kind::Spotify)].into_iter().enumerate() {
            for (row, light) in [false, true].into_iter().enumerate() {
                let mut k = Skin::default();
                if light { (k.bg, k.fg, k.bg_opacity) = ([240, 242, 248], [24, 26, 34], 0.85); }
                let mut c = crate::cartao::sample(desenho::App { pinned: n != 1, ..v.apps[0].clone() }, wins);
                c.kind = kind;
                if kind != Kind::Other { c.own = ["Ana", "Leo", "Uma pessoa de nome comprido", "Bia"].map(|n| Own { name: n.into(), to: "5511912345678".into() }).into(); }
                if kind == Kind::Spotify { (c.play, c.own, c.tasks) = (Some(row == 0), Vec::new(), (0..3).map(|i| Task { title: format!("Playlist {i}"), ..Default::default() }).collect()); }
                let (s, mut hits) = (c.size(), Vec::new());
                put(&mut page, &mut g, 60 + n as u32 * 320, 60 + row as u32 * 580, s.0, s.1, &k, &mut |p| hits = crate::cartao::draw(p, &c, &k, &View { cursor: Some((100.0, 80.0)), ..v }, &text, (kind == Kind::WhatsApp).then_some(true)));
                assert!(hits.iter().all(|a| a.0.x >= 0.0 && a.0.x + a.0.w <= s.0 && a.0.y + a.0.h <= s.1));
                assert_eq!(hits.iter().filter(|a| matches!(a.1, desenho::Hit::Window(_))).count(), if kind != Kind::Other && wins == 1 { 0 } else { wins.min(crate::cartao::MOST) });
                for a in &hits { if let desenho::Hit::Shut(h) = a.1 { let p = (a.0.x + a.0.w / 2.0, a.0.y + a.0.h / 2.0); assert_eq!(hits.iter().find(|b| b.0.has(p)).map(|b| &b.1), Some(&desenho::Hit::Shut(h)), "o X ganha da linha"); } }
            }
        }
        page.save("botao-direito.ppm");
        let mut page = Page::new(2500, 1250);
        for n in 0..5u8 {
            let mut h = crate::config::Hub::default();
            if n > 0 { h.tiles = crate::config::BLOCKS.iter().map(|b| crate::config::Tile { what: b.0, size: n - 1 }).collect(); }
            let (s, k) = (desenho::fly_size(desenho::Tab::Hub, false, &h, &info), Skin { radius: 28.0, ..Default::default() });
            let mut hits = Vec::new();
            put(&mut page, &mut g, 40 + n as u32 * 430, 40, s.0, s.1, &k, &mut |p| hits = crate::central::draw(p, &h, &k, &View { cursor: None, ..v }, false, None, &crate::central::places(&h, &info).0, None, false));
            for (i, a) in hits.iter().enumerate() { assert!(a.0.x >= 0.0 && a.0.x + a.0.w <= s.0 && a.0.y + a.0.h <= s.1, "{a:?}"); for c in &hits[i + 1..] { assert!(a.0.x + a.0.w <= c.0.x + 0.01 || c.0.x + c.0.w <= a.0.x + 0.01 || a.0.y + a.0.h <= c.0.y + 0.01 || c.0.y + c.0.h <= a.0.y + 0.01, "{a:?} {c:?}"); } }
        }
        page.save("central.ppm");
        let (all, st) = crate::menu::sample();
        let none = crate::busca::Found::default();
        let mut page = Page::new(1300, 760);
        let mut m = crate::config::Menu::default();
        let mut mv = desenho::MenuView { grip: false, mark: 0..0, shift: 0.0, all: Some(&all), state: &st, query: "", found: &none, only: Default::default(), sure: None, sel: 1, scroll: 0.0, armed: None, caret: true, user: "Pessoa", cursor: Some((60.0, 380.0)) };
        let mut hits = Vec::new();
        put(&mut page, &mut g, 40, 40, m.width, m.height, &m.skin.clone(), &mut |p| hits = desenho::menu(p, &m, (m.width, m.height), &mv));
        assert_eq!(hits.iter().filter(|h| matches!(h.1, desenho::Hit::Power(_))).count(), 5);
        let l = desenho::menu_list(&m, (m.width, m.height));
        assert!(hits.iter().filter(|h| matches!(h.1, desenho::Hit::Open(_))).all(|h| h.0.y >= l.y && h.0.y + h.0.h <= l.y + l.h + 0.1), "nada clicavel fora da lista");
        m.skin.preset("Brasa");
        (mv.query, mv.armed, mv.cursor) = ("de", Some(crate::menu::Power::Off), None);
        put(&mut page, &mut g, 680, 40, m.width, m.height, &m.skin.clone(), &mut |p| { desenho::menu(p, &m, (m.width, m.height), &mv); });
        page.save("menu.ppm");
        // A busca com cada tipo de resultado.
        let found = crate::busca::sample("relatorio");
        let (all, st) = (vec![crate::menu::Entry::new("Relatórios", r"C:\Windows\regedit.exe"), all[0].clone()], State::default());
        let mut page = Page::new(2500, 1440);
        for (n, (q, sure)) in [("relatorio", None), ("1.250,90 * 3 + 10%", None), ("desligar", Some(crate::busca::Extra::Do(4))), (r"> del C:\Users\Pessoa\Documents\Trabalho\rascunho.txt", Some(crate::busca::Extra::Run(r"del C:\Users\Pessoa\Documents\Trabalho\rascunho.txt".into())))].into_iter().enumerate() {
            for look in [0, 1] {
            let m = crate::config::Menu { look, ..Default::default() };
            let mv = desenho::MenuView { grip: false, mark: q.chars().count()..q.chars().count(), shift: 0.0, all: Some(&all), state: &st, query: q, found: &found, only: Default::default(), sure: sure.as_ref(), sel: 0, scroll: 0.0, armed: None, caret: true, user: "Pessoa", cursor: None };
            put(&mut page, &mut g, 40 + n as u32 * 620, 40 + look as u32 * 700, m.width, m.height, &m.skin.clone(), &mut |p| hits = desenho::menu(p, &m, (m.width, m.height), &mv));
            assert!(hits.iter().any(|h| matches!(h.1, desenho::Hit::Extra(_))), "{q}");
            }
        }
        page.save("busca.ppm");
    }
}
