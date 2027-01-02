//! O painel novo: o menu em grupos com busca, o Inicio com a previa viva, e a pagina da barra com itens de arrastar.
//! O conteudo das paginas fica em `ui.rs`; aqui ficam a moldura, o Inicio e a pagina da barra.
use super::*;
use crate::pincel as px;
use eframe::egui::{Align, Context, CursorIcon, FontFamily, Id, Layout, Painter, Response, Shape, TextStyle, UiBuilder, WidgetText};

/// O que so o painel novo usa.
#[derive(Default)]
pub struct Fresh {
    pub tour: Option<guia::Tour>,
    /** o que ha de novo, depois de atualizar */ pub news: Option<novidades::Look>,
    /** a aba da pagina da barra */ pub tab: u8,
    /** a ultima vez que alguem mexeu no painel */ pub used: f64,
    find: String,
    /** a pagina de agora e quando ela entrou */ came: Option<(Page, f64)>,
    /** quando o aviso de baixo apareceu, e o texto */ toast: (f64, String),
    /** o item da barra que esta na mao: parte e posicao */ drag: Option<(usize, usize)>,
    /** a aba dos apps da barra */ pub apps: fixos::Desk,
    /** a pagina do cartao da semana */ pub week: recap::Week,
    /** o modo jogo e a bateria, agora */ pub saving: thrift::Saving,
}

type Tint = (u32, u32);
struct Item { page: Page, glyph: &'static str, name: &'static str, tint: Tint, about: &'static str, /** as outras paginas dele, em abas */ also: &'static [(Page, &'static str)] }
const fn item(page: Page, glyph: &'static str, name: &'static str, tint: Tint, about: &'static str) -> Item { Item { page, glyph, name, tint, about, also: &[] } }
const EDGES: [(Page, &str); 5] = [(Page::Active, "Janela ativa"), (Page::Others, "Outras janelas"), (Page::Apps, "Por aplicativo"), (Page::Bar, "Barra do WinRust"), (Page::TermLayer, "Janela do terminal")];
const TERMS: [(Page, &str); 2] = [(Page::Terminal, "Dentro do terminal"), (Page::TermProfiles, "Perfis do terminal")];
const MENU: [(&str, &[Item]); 6] = [
    ("", &[item(Page::Home, "casa", "Início", (0x8B7BFF, 0x5B46E0), ""), item(Page::Themes, "tema", "Temas", (0xFF7FB6, 0xE0408A), "As cores e os efeitos de tudo, em um clique.")]),
    ("Tela", &[item(Page::NewBar, "barra", "Barra nova", (0x5CB4FF, 0x2670EA), "Fica no lugar da barra do WinRust, que volta quando você desligar esta."),
        item(Page::Menu, "menu", "Menu Iniciar", (0x5FD6F2, 0x168FC4), "Abre pelo botão Iniciar da barra nova."),
        item(Page::Hub, "central", "Central de widgets", (0x9A86FF, 0x6A49E8), "Tudo o que é rápido, em blocos de vidro."),
        item(Page::Pieces, "widgets", "Widgets", (0xFFBE62, 0xF07E2A), "Peças de vidro na área de trabalho. Arraste para mudar de lugar."),
        item(Page::Wall, "fundo", "Fundo vivo", (0x55DFA4, 0x169C6E), "Um papel de parede que se mexe. O seu papel de parede volta quando você desliga.")]),
    ("Janelas", &[Item { page: Page::Active, glyph: "borda", name: "Bordas vivas", tint: (0xFF86D2, 0xB046E6), about: "Bordas e brilho por cima das janelas, sem receber cliques.", also: &EDGES },
        item(Page::Swap, "troca", "Alt + Tab", (0x74A4FF, 0x4660E6), "Troca de janelas com o visual do seu tema. Funciona com a barra nova ligada."),
        item(Page::Zones, "areas", "Organizar janelas", (0x58D8D0, 0x168E96), "Arraste uma janela com a tecla escolhida e solte em uma área.")]),
    ("Dia a dia", &[item(Page::Play, "musica", "Música", (0xFF7F8E, 0xE83A5C), "O que toca, na barra e no cartão."),
        item(Page::Week, "perfil", "Cartão da semana", (0xC58BFF, 0x8A3FE8), "As suas músicas e os seus apps da semana, em uma imagem para postar."),
        item(Page::Osd, "aviso", "Avisos na tela", (0xFFD062, 0xE8982A), "Um cartão de vidro ao mudar o volume, o brilho ou a música. Funciona com a barra nova ligada."),
        item(Page::Shots, "captura", "Captura de tela", (0x7FE07A, 0x2E9E4C), "Fotografar, copiar o texto e gravar a tela.")]),
    ("Avançado", &[item(Page::Rules, "app", "Perfis por app", (0x9AA6C8, 0x5D6890), "O visual muda sozinho com o programa em uso."),
        item(Page::Profiles, "perfil", "Meus perfis", (0x9AA6C8, 0x5D6890), "Guarde o visual inteiro e volte a ele quando quiser."),
        Item { page: Page::Terminal, glyph: "terminal", name: "Terminal", tint: (0x7A80A0, 0x3C4058), about: "As cores e o vidro do Windows Terminal.", also: &TERMS }]),
    ("", &[item(Page::Help, "ajuda", "Ajuda e atualizações", (0x8FA0FF, 0x5566D8), "Versões novas do programa e o relato de um problema.")]),
];
fn all() -> impl Iterator<Item = &'static Item> { MENU.iter().flat_map(|g| g.1.iter()) }
fn home_of(p: Page) -> &'static Item { all().find(|i| i.page == p || i.also.iter().any(|a| a.0 == p)).unwrap_or(&MENU[0].1[0]) }
/// Pelo numero; na tela, Apps vem logo depois de Itens.
pub const TABS: [&str; 6] = ["Itens", "Tamanho e lugar", "Vidro e cores", "Miniaturas", "Monitores", "Apps"];

/// O que a busca acha: pagina, aba, secao e ajuste. Sem o ajuste, a secao.
const FINDS: [(Page, u8, &str, &str); 109] = [
    (Page::NewBar, 5, "", "Juntar apps em grupos"), (Page::NewBar, 5, "", "Mudar o som de cada app com a roda do mouse"), (Page::NewBar, 0, "", "Ajustes rápidos no botão direito da barra"), (Page::NewBar, 0, "", "Mostrar o botão Desfazer"),
    (Page::Hub, 0, "Modo foco", "Mostrar o tempo na barra recolhida"), (Page::Hub, 0, "Modo foco", "Guardar os avisos até o foco acabar"), (Page::Hub, 0, "Modo foco", "Alternar foco e pausa sozinho"), (Page::Hub, 0, "Área de transferência", "Guardar também ao reiniciar"), (Page::Hub, 0, "Área de transferência", "Apagar depois de"),
    (Page::NewBar, 5, "", "Arrastar os apps direto na barra"), (Page::NewBar, 5, "", "Cartão de vidro no botão direito dos apps"), (Page::NewBar, 5, "", "Atalhos que o app oferece"), (Page::NewBar, 5, "", "Botões de música no Spotify"), (Page::NewBar, 5, "", "Meus atalhos e mensagem rápida"),
    (Page::Home, 0, "Desempenho", "Pausar no monitor com jogo ou vídeo em tela cheia"), (Page::Home, 0, "Desempenho", ""), (Page::Home, 0, "Modo jogo e bateria", "Modo jogo: poupar com um jogo aberto"), (Page::Home, 0, "Modo jogo e bateria", "Poupar na bateria"), (Page::Home, 0, "Pulsar com o som", "Pulsar com o som do PC"), (Page::Home, 0, "Estilos", ""),
    (Page::Themes, 0, "", "Trocar sozinho de dia e de noite"), (Page::Themes, 0, "", "Trocar também as cores do terminal"),
    (Page::NewBar, 0, "", "Virar uma cápsula de vidro com janela maximizada"), (Page::NewBar, 0, "", "Recolhida, reagir ao som"), (Page::NewBar, 1, "Lugar", ""), (Page::NewBar, 1, "Lugar", "Recolher a barra do WinRust"), (Page::NewBar, 1, "Lugar", "Janelas não ficam embaixo da barra"), (Page::NewBar, 1, "Lugar", "Do tamanho do conteúdo"),
    (Page::NewBar, 1, "Lugar", "Altura"), (Page::NewBar, 1, "Lugar", "Distância da beirada"), (Page::NewBar, 1, "Lugar", "Espaço entre módulos"),
    (Page::NewBar, 1, "Apps e texto", "Tamanho dos ícones"), (Page::NewBar, 1, "Apps e texto", "Crescer perto do mouse"), (Page::NewBar, 1, "Apps e texto", "Ícones da bandeja sempre à mostra na barra"), (Page::NewBar, 1, "Apps e texto", "Tamanho do texto"),
    (Page::NewBar, 1, "Apps e texto", "Segundos no relógio"), (Page::NewBar, 1, "Apps e texto", "Relógio de 12 horas"), (Page::NewBar, 1, "Apps e texto", "Gráficos de CPU, GPU e memória"),
    (Page::NewBar, 2, "Fundo de vidro", "Desfoque do que está atrás"), (Page::NewBar, 2, "Fundo de vidro", "Opacidade do fundo"), (Page::NewBar, 2, "Fundo de vidro", "Cor do fundo"), (Page::NewBar, 2, "Fundo de vidro", "Raio dos cantos"),
    (Page::NewBar, 2, "Texto e destaque", "Cor do texto"), (Page::NewBar, 2, "Texto e destaque", "Cor de destaque"), (Page::NewBar, 3, "Prévia das janelas", "Mostrar as janelas do app ao passar o mouse"), (Page::NewBar, 4, "", "Mostrar em todos os monitores"),
    (Page::Menu, 0, "", "A tecla Windows também abre este menu"), (Page::Menu, 0, "Conteúdo", "Mais usados"), (Page::Menu, 0, "O que a busca acha", "Resultados"), (Page::Menu, 0, "Conteúdo", "Todos os apps"), (Page::Menu, 0, "Conteúdo", "Bloquear, suspender, sair, reiniciar e desligar"), (Page::Menu, 0, "O que a busca acha", "Contas"), (Page::Menu, 0, "O que a busca acha", "Comandos"), (Page::Menu, 0, "O que a busca acha", "Arquivos"),
    (Page::Hub, 0, "Blocos", ""), (Page::Hub, 0, "Modo foco", ""), (Page::Hub, 0, "Área de transferência", "Ligar o histórico"), (Page::Hub, 0, "Área de transferência", "Colar direto ao escolher"), (Page::Hub, 0, "Notificações", "Ligar as notificações"),
    (Page::Pieces, 0, "", "Travar no lugar"), (Page::Pieces, 0, "Tamanho e conteúdo", ""),
    (Page::Wall, 0, "Videoclipe", "Mostrar o videoclipe do Spotify"), (Page::Wall, 0, "Desenho", "Mexer com a música"), (Page::Wall, 0, "Cores", "Cores da capa enquanto toca"),
    (Page::Active, 0, "Cores", ""), (Page::Active, 0, "Borda viva", "Espessura"), (Page::Active, 0, "Borda viva", "Velocidade"), (Page::Active, 0, "Forma", "Borda líquida"), (Page::Active, 0, "Brilho", "Brilho em volta"), (Page::Active, 0, "Brilho", "Respiração"), (Page::Active, 0, "Vidro", "Reflexo que passa"), (Page::Active, 0, "Vidro", "Granulado"), (Page::Active, 0, "Luz do mouse", ""), (Page::Active, 0, "Faíscas", ""),
    (Page::Others, 0, "", "Mostrar nas janelas que não estão em uso"),
    (Page::Swap, 0, "Como aparece", "Disposição"), (Page::Swap, 0, "Janelas", "Só as do monitor em uso"), (Page::Swap, 0, "Janelas", "Usar também com jogos e vídeos em tela cheia"),
    (Page::Zones, 0, "", "Windows + Alt + 1 a 9 leva a janela em uso para a área"), (Page::Zones, 0, "", "Espaço entre as janelas"), (Page::Zones, 0, "", "Ao usar, abrir os programas que estiverem fechados"),
    (Page::Play, 0, "Na barra", "Linha do andamento"), (Page::Play, 0, "Na barra", "Sumir quando a música fica parada"), (Page::Play, 0, "Cores da capa", "Usar a cor da capa na música"), (Page::Play, 0, "Tocador", ""), (Page::Play, 0, "Letra da música", "Buscar a letra da música na internet"),
    (Page::Week, 0, "", "Contar as músicas e o tempo dos apps"), (Page::Week, 0, "", "Meu perfil da semana"), (Page::Week, 0, "", "Granulado brilhante"), (Page::Week, 0, "Apps que ficam de fora", ""),
    (Page::Osd, 0, "O que avisa", "Volume do PC e do tocador"), (Page::Osd, 0, "O que avisa", "Brilho da tela"), (Page::Osd, 0, "O que avisa", "Música nova"), (Page::Osd, 0, "O que avisa", "Com a barra recolhida, mostrar na cápsula"), (Page::Osd, 0, "O que avisa", "Download pronto, com a barra recolhida"), (Page::Osd, 0, "Lugar e tamanho", "Lugar na tela"), (Page::Osd, 0, "Lugar e tamanho", "Tempo na tela"),
    (Page::Shots, 0, "Gravar a tela", ""), (Page::Shots, 0, "Gravar a tela", "Contar 3, 2, 1 antes"), (Page::Shots, 0, "Gravar a tela", "Mostrar o mouse"), (Page::Shots, 0, "Gravar a tela", "Vídeo com o som do PC"),
    (Page::Help, 0, "", "Quando sair uma versão nova"), (Page::Help, 0, "", "Incluir os erros que o programa anotou"), (Page::Help, 0, "", "Incluir quais recursos estão ligados"), (Page::Help, 0, "", "O que há de novo"),
    (Page::NewBar, 2, "Efeitos em volta (borda, brilho, reflexo, mouse, faíscas)", ""), (Page::NewBar, 1, "Lugar", "Margem interna"), (Page::Menu, 0, "Tamanho", "Largura"), (Page::Osd, 0, "", "Mesmo visual da barra"),
];
/// O ajuste que a busca escolheu, ate a pessoa o ver.
#[derive(Clone, Default, PartialEq, Debug)]
struct Goal { part: String, label: String, since: f64, /** ja apareceu na pagina */ seen: bool }
fn goal() -> Id { Id::new("procurado") }
fn inside() -> Id { Id::new("secao") }

/// As letras do painel. So acrescenta familias: as outras janelas do programa seguem com a delas.
pub fn fonts(ctx: &Context) {
    use egui::{FontData, FontDefinitions};
    let flag = Id::new("letras");
    if ctx.data(|d| d.get_temp(flag)).unwrap_or(false) { return; }
    ctx.data_mut(|d| d.insert_temp(flag, true));
    let mut f = FontDefinitions::default();
    let base = f.families[&FontFamily::Proportional].clone();
    let dir = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| r"C:\Windows".into())).join("Fonts");
    for (name, file) in [("comum", "segoeui.ttf"), ("forte", "seguisb.ttf")] {
        let mut list = base.clone();
        if let Ok(v) = std::fs::read(dir.join(file)) { f.font_data.insert(name.into(), Arc::new(FontData::from_owned(v))); list.insert(0, name.into()); }
        f.families.insert(FontFamily::Name(name.into()), list);
    }
    ctx.set_fonts(f);
}
/// A roupa do painel novo, por cima da comum. As cores sao fixas: nenhum tema mexe aqui.
pub fn dress(ctx: &Context) {
    ctx.all_styles_mut(|s| {
        s.text_styles = [(TextStyle::Body, px::font(13.5)), (TextStyle::Button, px::font(13.5)), (TextStyle::Small, px::font(11.5)), (TextStyle::Heading, px::bold(17.0)), (TextStyle::Monospace, FontId::monospace(12.5))].into();
        s.spacing.item_spacing = egui::vec2(10.0, 10.0);
        s.spacing.interact_size.y = 24.0;
        let v = &mut s.visuals;
        v.slider_trailing_fill = true;
        v.panel_fill = px::BG;
        (v.window_fill, v.window_stroke) = (Color32::from_rgb(32, 29, 47), Stroke::new(1.0_f32, Color32::from_rgb(66, 61, 92)));
        v.extreme_bg_color = Color32::from_rgb(13, 11, 21);
        v.override_text_color = Some(px::INK);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, px::LINE);
        // Os textos de apoio e o que esta apagado se misturam com esta cor.
        v.widgets.noninteractive.weak_bg_fill = Color32::from_rgb(70, 66, 92);
        for (w, fill, line) in [(&mut v.widgets.inactive, 0x262336, 0x423D5C), (&mut v.widgets.hovered, 0x34304A, 0x5C5580), (&mut v.widgets.active, 0x3E3958, 0x7060F6), (&mut v.widgets.open, 0x34304A, 0x5C5580)] {
            (w.weak_bg_fill, w.bg_stroke, w.corner_radius) = (px::k(c(fill)), Stroke::new(1.0_f32, px::k(c(line))), CornerRadius::same(9));
            w.bg_fill = px::k(c(0x3A3550));
        }
    });
}

/// Um ajuste de ligar, com a chave no lugar da caixa de marcar.
pub fn tick(ui: &mut Ui, on: &mut bool, t: WidgetText) -> Response {
    let name = t.text().to_string();
    let g = t.into_galley(ui, None, ui.available_width() - 44.0, TextStyle::Button);
    let (r, mut resp) = ui.allocate_exact_size(egui::vec2(44.0 + g.size().x, g.size().y.max(24.0)), Sense::click());
    if resp.clicked() { *on = !*on; resp.mark_changed(); }
    let f = ui.ctx().animate_bool_with_time(resp.id, *on, 0.14);
    px::toggle(ui.painter(), egui::pos2(r.left() + 17.0, r.center().y), egui::vec2(32.0, 18.0), f, resp.hovered() || resp.has_focus());
    ui.painter().galley(egui::pos2(r.left() + 44.0, r.center().y - g.size().y / 2.0), g, px::INK);
    let v = *on;
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), v, &name));
    mark(ui, r, &name);
    resp
}
/// O ajuste que a busca escolheu: leva a pagina ate ele e o acende por um instante.
pub fn mark(ui: &Ui, r: Rect, label: &str) {
    let Some(mut g) = ui.data(|d| d.get_temp::<Goal>(goal())) else { return };
    if g.label != label || label.is_empty() || (!g.part.is_empty() && ui.data(|d| d.get_temp::<String>(inside())).unwrap_or_default() != g.part) { return; }
    show(ui, r, &mut g);
}
fn show(ui: &Ui, r: Rect, g: &mut Goal) {
    let now = ui.input(|i| i.time);
    if !g.seen { g.since = now; g.seen = true; }
    let t = (now - g.since) as f32;
    if t < 0.35 { ui.scroll_to_rect(r.expand(30.0), Some(Align::Center)); }
    if t < 2.4 {
        let f = (2.4 - t).min(1.0);
        ui.painter().rect_filled(r.expand2(egui::vec2(8.0, 4.0)), 9.0, px::a(px::VIVID, 0.18 * f));
        ui.painter().rect_stroke(r.expand2(egui::vec2(8.0, 4.0)), 9.0, Stroke::new(1.5_f32, px::a(px::VIVID, f)), egui::StrokeKind::Outside);
        ui.ctx().request_repaint();
    }
    ui.data_mut(|d| if t < 2.4 { d.insert_temp(goal(), g.clone()) } else { d.remove::<Goal>(goal()) });
}
/// Uma parte da pagina, em um cartao que abre e fecha.
pub fn section(ui: &mut Ui, t: &str, open: bool, f: impl FnOnce(&mut Ui)) {
    let mut st = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), ui.make_persistent_id(t), open);
    let mine = ui.data(|d| d.get_temp::<Goal>(goal())).filter(|g| g.part == t);
    if mine.as_ref().is_some_and(|g| !g.seen) { st.set_open(true); }
    let out = Frame::new().fill(px::CARD).stroke(Stroke::new(1.0_f32, px::LINE)).corner_radius(14.0).inner_margin(Margin::symmetric(16, 12)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 22.0), Sense::click());
        if resp.clicked() { st.toggle(ui); }
        let how = st.openness(ui.ctx());
        px::cut(ui.painter(), r.left_center(), t, px::bold(14.0), px::INK, r.width() - 30.0);
        let (c, ink) = (r.right_center() - egui::vec2(8.0, 0.0), if resp.hovered() || resp.has_focus() { px::INK } else { px::SOFT });
        // A seta aponta para o lado fechada, e para baixo aberta.
        let turn = egui::emath::Rot2::from_angle(how * std::f32::consts::FRAC_PI_2);
        ui.painter().add(Shape::line([(-2.0, -4.0), (2.4, 0.0), (-2.0, 4.0)].map(|(x, y)| c + turn * egui::vec2(x, y)).to_vec(), Stroke::new(1.7_f32, ink)));
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::CollapsingHeader, true, t));
        resp.on_hover_cursor(CursorIcon::PointingHand);
        let was = ui.data_mut(|d| { let was = d.get_temp::<String>(inside()); d.insert_temp(inside(), t.to_string()); was });
        st.show_body_unindented(ui, |ui| { ui.add_space(4.0); f(ui) });
        ui.data_mut(|d| d.insert_temp(inside(), was.unwrap_or_default()));
        r
    }).inner;
    if let Some(mut g) = mine.filter(|g| g.label.is_empty()) { show(ui, out, &mut g); }
}

/// O visual que esta valendo, como um tema.
pub fn paint(c: &Config) -> tema::Paint { let k = &c.desk.bar.skin; tema::Paint { style: k.style.clone(), bg: k.bg, fg: k.fg, accent: k.accent, opacity: k.bg_opacity } }
/// O tema pronto que esta em uso, se for um deles.
fn worn(c: &Config) -> Option<&'static str> { let p = paint(c); tema::READY.iter().map(|r| r.0).find(|n| tema::ready(n).is_some_and(|t| (t.bg, t.fg, t.accent, t.style.colors) == (p.bg, p.fg, p.accent, p.style.colors))) }
pub fn lay(b: &Bar) -> px::Lay { if !b.on { px::Lay::None } else if b.top { px::Lay::Top } else if b.width == 0 { px::Lay::Isle } else { px::Lay::Bottom } }
/// A hora e o dia que a miniatura mostra.
pub fn today() -> (String, String) {
    let n = dados::now();
    let short = |s: &str| tr(s).chars().take(3).collect::<String>();
    (n.clock(false, false), format!("{}, {} {}", short(dados::WEEK[n.week as usize % 7]), n.day, short(dados::MONTHS[(n.month as usize + 11) % 12])))
}
/// A barra do Windows na miniatura, quando a nova esta desligada.
pub fn plain_bar(p: &Painter, r: Rect, s: f32, round: u8) {
    let b = Rect::from_min_max(egui::pos2(r.left() + 1.0, r.bottom() - 30.0 * s), r.max - egui::vec2(1.0, 1.0));
    p.rect_filled(b, CornerRadius { nw: 0, ne: 0, sw: round, se: round }, Color32::from_rgb(32, 34, 42));
    for i in 0..5 { p.rect_filled(Rect::from_center_size(b.center() + egui::vec2((i as f32 - 2.0) * 23.0 * s, 0.0), egui::vec2(14.0, 14.0) * s), 3.0 * s, Color32::from_gray(140)); }
}
/// O fundo da previa das paginas: o papel de parede nas cores de agora.
pub fn backdrop(ui: &Ui, r: Rect, c: &Config, t: f32) {
    px::wall(&ui.painter_at(r), r, &paint(c), t, 0.9);
    px::corners(ui.painter(), r, 16.0, px::BG);
}
/// O cartao de um tema: a area de trabalho vestida com ele.
pub fn theme(ui: &mut Ui, name: &str, q: &tema::Paint) -> Response {
    // Tantos por linha quantos couberem, sem sobra no fim.
    let (all, gap) = (ui.max_rect().width() + 9.0, 10.0);
    let wide = (all / (all / 146.0).floor().max(1.0) - gap).min(210.0);
    let (whole, resp) = ui.allocate_exact_size(egui::vec2(wide, wide * 0.57 + 28.0), Sense::click());
    if ui.is_rect_visible(whole) { mini(ui, Rect::from_min_size(whole.min + egui::vec2(0.0, 3.0), egui::vec2(wide, wide * 0.57)), name, q, false, resp.hovered() || resp.has_focus()); }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name));
    resp.on_hover_cursor(CursorIcon::PointingHand)
}
pub fn mini(ui: &Ui, r: Rect, name: &str, q: &tema::Paint, on: bool, hover: bool) {
    let now = today();
    // Cada um em um momento diferente do movimento.
    let t = ui.input(|i| i.time) as f32 + name.bytes().map(|b| b as f32).sum::<f32>() * 0.37;
    px::scene(ui, r, q, t, r.width() / 420.0, &px::Scene { lay: px::Lay::Bottom, widgets: false, layer: true, wall: true, window: true, now: (&now.0, &now.1), song: "" }, 12.0, px::BG);
    if on || hover { ui.painter().rect_stroke(r.expand(3.0), 15.0, Stroke::new(2.0_f32, if on { px::OWN } else { Color32::from_rgb(82, 76, 116) }), egui::StrokeKind::Middle); }
    ui.painter().text(egui::pos2(r.center().x, r.bottom() + 15.0), Align2::CENTER_CENTER, name, if on { px::bold(12.5) } else { px::font(12.5) }, if on { px::INK } else { px::SOFT });
}
/// Um cartao com a chave de ligar. Devolve o clique fora da chave.
pub fn chip(ui: &mut Ui, r: Rect, icon: Option<(&str, Tint)>, name: &str, about: &str, on: &mut bool) -> Response {
    let resp = ui.interact(r, ui.id().with(("cartao", name)), Sense::click());
    let f = ui.ctx().animate_bool_with_time(resp.id.with(1), *on, 0.16);
    px::card(ui.painter(), r, f, resp.hovered() || resp.has_focus());
    let left = if let Some((g, c)) = icon { px::tile(ui.painter(), g, c, Rect::from_min_size(egui::pos2(r.left() + 12.0, r.center().y - 18.0), egui::vec2(36.0, 36.0))); 58.0 } else { 14.0 };
    let wide = r.width() - left - 55.0;
    // Um nome comprido encolhe um pouco antes de ganhar reticencias.
    let need = ui.painter().layout_no_wrap(name.into(), px::bold(13.5), px::INK).size().x;
    px::cut(ui.painter(), egui::pos2(r.left() + left, r.center().y - 9.0), name, px::bold((13.5 * (wide - 1.0) / need).clamp(11.0, 13.5)), px::INK, wide);
    px::cut(ui.painter(), egui::pos2(r.left() + left, r.center().y + 10.0), about, px::font(11.5), px::SOFT, wide);
    px::switch(ui, egui::pos2(r.right() - 32.0, r.center().y), resp.id.with(2), on);
    mark(ui, r, name);
    resp
}
/// As abas de uma pagina.
fn pills<T: PartialEq + Copy>(ui: &mut Ui, now: &mut T, names: &[(T, &str)]) -> bool {
    let was = *now;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
        for (v, n) in names {
            let on = *now == *v;
            let g = ui.painter().layout_no_wrap(tr(n).into(), if on { px::bold(13.0) } else { px::font(13.0) }, px::INK);
            let (r, resp) = ui.allocate_exact_size(egui::vec2(g.size().x + 28.0, 31.0), Sense::click());
            if on { px::slab(ui.painter(), r, 15.5, px::VIVID, px::DEEP); } else {
                ui.painter().rect_filled(r, 15.5, if resp.hovered() || resp.has_focus() { Color32::from_rgb(44, 40, 62) } else { px::CARD });
                ui.painter().rect_stroke(r, 15.5, Stroke::new(1.0_f32, px::LINE), egui::StrokeKind::Inside);
            }
            ui.painter().galley(r.center() - g.size() / 2.0, g, px::INK);
            resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, on, tr(n)));
            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() { *now = *v; }
        }
    });
    was != *now
}

/// O icone e a cor de cada item da barra.
fn face(m: Module) -> (&'static str, Tint) {
    use Module::*;
    match m {
        Inicio => ("menu", (0x5FD6F2, 0x168FC4)), Apps => ("central", (0x9A86FF, 0x6A49E8)), Titulo => ("app", (0x9AA6C8, 0x5D6890)), Relogio | Data => ("relogio", (0xFFBE62, 0xF07E2A)),
        Cpu | Ram | Gpu => ("chip", (0x55DFA4, 0x169C6E)), Rede | Conexoes => ("rede", (0x5CB4FF, 0x2670EA)), Volume => ("volume", (0xFFD062, 0xE8982A)), Musica | Letra => ("musica", (0xFF7F8E, 0xE83A5C)),
        Bateria => ("chip", (0x7FE07A, 0x2E9E4C)), Clima => ("sol", (0x74A4FF, 0x4660E6)), Desktop => ("casa", (0x8B7BFF, 0x5B46E0)), Painel => ("ajuste", (0x8B7BFF, 0x5B46E0)), Separador => ("linha", (0x7A80A0, 0x3C4058)),
        Bandeja => ("seta", (0x7A80A0, 0x3C4058)), Central => ("widgets", (0x9A86FF, 0x6A49E8)), Brilho => ("sol", (0xFFD062, 0xE8982A)), Foco => ("relogio", (0xFF86D2, 0xB046E6)), Copias => ("app", (0x58D8D0, 0x168E96)),
        Espectro => ("som", (0xFF7FB6, 0xE0408A)), Captura => ("captura", (0x7FE07A, 0x2E9E4C)), Janelas => ("areas", (0x58D8D0, 0x168E96)), Avisos => ("aviso", (0xFFD062, 0xE8982A)),
    }
}
fn label(m: Module) -> &'static str { MODULES.iter().find(|x| x.0 == m).map_or("", |x| tr(x.1)) }
fn row(p: &Painter, r: Rect, m: Module, up: bool, hover: bool) {
    if up { p.rect_filled(r.translate(egui::vec2(0.0, 6.0)).expand(2.0), 12.0, Color32::from_black_alpha(110)); }
    p.rect_filled(r, 10.0, if up { px::mix(px::CARD, px::OWN, 0.45) } else if hover { Color32::from_rgb(40, 36, 58) } else { px::CARD });
    p.rect_stroke(r, 10.0, Stroke::new(1.0_f32, if up { px::OWN } else { px::LINE }), egui::StrokeKind::Inside);
    let at = |x: f32, s: f32| Rect::from_center_size(egui::pos2(r.left() + x, r.center().y), egui::vec2(s, s));
    px::glyph(p, "pega", at(12.0, 13.0), Color32::from_rgb(120, 115, 145));
    let (g, c) = face(m);
    px::tile(p, g, c, at(33.0, 22.0));
    px::cut(p, egui::pos2(r.left() + 51.0, r.center().y), short(label(m)), px::font(12.5), px::INK, r.width() - 78.0);
}
/// Muda um item de lugar. `to`: a parte e a posicao, contadas sem ele.
pub fn put(parts: [&mut Vec<Module>; 3], from: (usize, usize), to: (usize, usize)) {
    if from.0 > 2 || to.0 > 2 || from.1 >= parts[from.0].len() { return; }
    let m = parts[from.0].remove(from.1);
    let i = to.1.min(parts[to.0].len());
    parts[to.0].insert(i, m);
}
/// O nome sem a explicacao entre parenteses, que nao cabe na coluna.
fn short(s: &str) -> &str { s.split(" (").next().unwrap_or(s) }
/// As tres partes da barra, com os itens de arrastar.
fn modules(ui: &mut Ui, b: &mut Bar, drag: &mut Option<(usize, usize)>) {
    const ROW: f32 = 42.0;
    let gap = 12.0;
    let wide = (ui.available_width() - 2.0 * gap) / 3.0;
    let most = b.left.len().max(b.center.len()).max(b.right.len());
    let tall = 34.0 + most as f32 * ROW + if drag.is_some() { ROW } else { 0.0 } + 42.0;
    let (all, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), tall.max(170.0)), Sense::hover());
    let col = |i: usize| Rect::from_min_size(egui::pos2(all.left() + i as f32 * (wide + gap), all.top()), egui::vec2(wide, all.height()));
    let at = ui.input(|i| i.pointer.latest_pos()).unwrap_or(all.min);
    // Onde o item da mao cairia agora.
    let aim = drag.map(|d| {
        let c = (0..3).min_by(|x, y| (col(*x).center().x - at.x).abs().total_cmp(&(col(*y).center().x - at.x).abs())).unwrap_or(0);
        let n = [&b.left, &b.center, &b.right][c].len() - (c == d.0) as usize;
        (c, (((at.y - all.top() - 34.0) / ROW).floor().max(0.0) as usize).min(n))
    });
    let (mut act, mut held) = (None, false);
    for (i, (name, list)) in [("Esquerda", &b.left), ("Centro", &b.center), ("Direita", &b.right)].into_iter().enumerate() {
        let z = col(i);
        let here = aim.is_some_and(|a| a.0 == i);
        ui.painter().rect_filled(z, 14.0, Color32::from_rgb(23, 21, 35));
        ui.painter().rect_stroke(z, 14.0, Stroke::new(1.0_f32, if here { px::OWN } else { px::LINE }), egui::StrokeKind::Inside);
        ui.painter().text(z.min + egui::vec2(14.0, 18.0), Align2::LEFT_CENTER, tr(name), px::bold(13.0), px::INK);
        let line = |n: usize| Rect::from_min_size(egui::pos2(z.left() + 8.0, z.top() + 34.0 + n as f32 * ROW), egui::vec2(wide - 16.0, 36.0));
        let mut n = 0;
        let hole = |ui: &Ui, r: Rect| {
            ui.painter().rect_filled(r, 10.0, px::a(px::OWN, 0.14));
            let mut o = px::outline(r, 10.0, 6); o.push(o[0]);
            ui.painter().add(Shape::dashed_line(&o, Stroke::new(1.2_f32, px::OWN), 5.0, 4.0));
            ui.painter().text(r.center(), Align2::CENTER_CENTER, tr("Solte aqui"), px::font(12.0), px::SOFT);
        };
        let mut left = 0; // quantos ja passaram, sem o que esta na mao
        for (j, m) in list.iter().enumerate() {
            let mine = *drag == Some((i, j));
            if !mine && here && aim.is_some_and(|a| a.1 == left) { hole(ui, line(n)); n += 1; }
            let r = if mine { Rect::from_min_size(at - egui::vec2(20.0, 18.0), line(0).size()) } else { line(n) };
            let resp = ui.interact(r, ui.id().with(("item", i, j)), Sense::click_and_drag());
            if resp.drag_started() { *drag = Some((i, j)); }
            if mine {
                held |= resp.dragged();
                if resp.drag_stopped() { act = aim.map(|a| ((i, j), Some(a))); }
                let top = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::new("na mao")));
                row(&top, r, *m, true, false);
                ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                continue;
            }
            row(ui.painter(), r, *m, false, drag.is_none() && (resp.hovered() || resp.has_focus()));
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label(*m)));
            let resp = resp.on_hover_cursor(CursorIcon::Grab);
            // Sem arrastar: o botao direito, ou as setas com o item em foco.
            if resp.has_focus() { ui.input(|k| for (key, to) in [(egui::Key::Delete, None), (egui::Key::PageUp, Some((i, j.saturating_sub(1)))), (egui::Key::PageDown, Some((i, j + 1)))] { if k.key_pressed(key) { act = Some(((i, j), to)); } }); }
            resp.context_menu(|ui| {
                if ui.add_enabled(j > 0, egui::Button::new(tr("Antes"))).clicked() { act = Some(((i, j), Some((i, j - 1)))); ui.close_menu(); }
                if ui.add_enabled(j + 1 < list.len(), egui::Button::new(tr("Depois"))).clicked() { act = Some(((i, j), Some((i, j + 1)))); ui.close_menu(); }
                for (c, n) in ["Esquerda", "Centro", "Direita"].into_iter().enumerate().filter(|x| x.0 != i) { if ui.button(tr(n)).clicked() { act = Some(((i, j), Some((c, usize::MAX)))); ui.close_menu(); } }
                if ui.button(tr("Tirar")).clicked() { act = Some(((i, j), None)); ui.close_menu(); }
            });
            let x = Rect::from_center_size(egui::pos2(r.right() - 14.0, r.center().y), egui::vec2(22.0, 26.0));
            let gone = ui.interact(x, ui.id().with(("tirar", i, j)), Sense::click()).on_hover_text(tr("Tirar"));
            gone.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tr("Tirar")));
            px::glyph(ui.painter(), "x", Rect::from_center_size(x.center(), egui::vec2(11.0, 11.0)), if gone.hovered() || gone.has_focus() { px::INK } else { Color32::from_rgb(130, 125, 155) });
            if gone.clicked() { act = Some(((i, j), None)); }
            n += 1;
            left += 1;
        }
        if here && aim.is_some_and(|a| a.1 >= left) { hole(ui, line(n)); n += 1; }
        let r = line(n);
        let add = ui.interact(r, ui.id().with(("incluir", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        add.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tr("Incluir item")));
        let ink = if add.hovered() || add.has_focus() { Color32::WHITE } else { Color32::from_rgb(166, 152, 255) };
        px::glyph(ui.painter(), "mais", Rect::from_center_size(egui::pos2(r.left() + 33.0, r.center().y), egui::vec2(13.0, 13.0)), ink);
        ui.painter().text(egui::pos2(r.left() + 51.0, r.center().y), Align2::LEFT_CENTER, tr("Incluir item"), px::font(12.5), ink);
        let pop = ui.id().with(("lista", i));
        if add.clicked() { ui.memory_mut(|m| m.toggle_popup(pop)); }
        egui::popup_above_or_below_widget(ui, pop, &add, egui::AboveOrBelow::Below, egui::PopupCloseBehavior::CloseOnClick, |ui| {
            ui.set_min_width(230.0);
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| for (m, _) in MODULES { if ui.selectable_label(false, label(m)).clicked() { act = Some(((3, m as usize), Some((i, usize::MAX)))); } });
        });
    }
    // Soltou fora da janela, ou o item sumiu.
    if drag.is_some() && !held && !ui.input(|i| i.pointer.any_down()) { *drag = None; }
    match act {
        Some(((3, m), Some((i, _)))) => if let Some(m) = MODULES.iter().find(|x| x.0 as usize == m) { [&mut b.left, &mut b.center, &mut b.right][i].push(m.0); },
        Some((from, Some(to))) => { put([&mut b.left, &mut b.center, &mut b.right], from, to); *drag = None; }
        Some(((i, j), None)) => { [&mut b.left, &mut b.center, &mut b.right][i].remove(j); *drag = None; }
        None => {}
    }
}

impl App {
    /// A primeira aba da pagina da barra.
    pub fn bar_items(&mut self, ui: &mut Ui) {
        ui.weak(tr("Arraste os itens entre as três partes da barra."));
        modules(ui, &mut self.cfg.desk.bar, &mut self.fresh.drag);
        let wide = (ui.available_width() - 12.0) / 2.0;
        let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 58.0), Sense::hover());
        let half = |i: f32| Rect::from_min_size(r.min + egui::vec2(i * (wide + 12.0), 0.0), egui::vec2(wide, 58.0));
        let b = &mut self.cfg.desk.bar;
        chip(ui, half(0.0), None, tr("Virar uma cápsula de vidro com janela maximizada"), tr("A janela usa a tela toda"), &mut b.pill)
            .on_hover_text(tr("A janela usa a tela toda. Deixe o mouse parado na cápsula para abrir a barra; ela se recolhe quando o mouse sai ou quando você digita."));
        if chip(ui, half(1.0), None, tr("Mostrar em todos os monitores"), tr("Ou escolha em Monitores"), &mut b.all_monitors).clicked() { self.fresh.tab = 4; }
        if self.cfg.desk.bar.pill { pick(ui, &mut self.cfg.desk.bar.wave, tr("Recolhida, reagir ao som"), &WAVES); }
        self.handy_ui(ui);
        self.bar_reset(ui);
        ui.weak(tr("Clique em um app para abrir ou minimizar, com o botão direito para fixar ou fechar. A roda do mouse muda o volume. Clique no uso do PC, na data, no volume, no clima ou na música para ver mais."));
        ui.weak(tr("Bandeja: o botão da barra abre os ícones dos programas, e um clique fora fecha. Os cliques neles vão para o programa."));
    }
    /// A chave no alto da pagina, quando ela tem uma.
    /// Sem a barra nova o menu nao aparece: a chave mostra o que vale de verdade, e ligar liga as duas.
    fn menu_on(&self) -> bool { self.cfg.desk.bar.on && self.cfg.desk.menu.on }
    fn set_menu(&mut self, on: bool) { self.cfg.desk.menu.on = on; if on { self.cfg.desk.bar.on = true; } }
    fn main_switch(&mut self) -> Option<&mut bool> {
        let d = &mut self.cfg.desk;
        Some(match self.page {
            Page::NewBar => &mut d.bar.on, Page::Pieces => &mut d.pieces_on, Page::Wall => &mut d.wall.on, Page::Swap => &mut d.swap.on, Page::Osd => &mut d.osd.on, Page::Zones => &mut d.zones.on, Page::Menu => &mut d.menu.on,
            Page::Active | Page::Others | Page::Apps | Page::Bar | Page::TermLayer => &mut self.cfg.layer.on, Page::Terminal | Page::TermProfiles => &mut self.cfg.terminal.enabled,
            _ => return None,
        })
    }
    fn go(&mut self, p: Page) { if self.page != p { self.page = p; self.name.clear(); } }
    /// Abre a pagina de um ajuste e pede para acende-lo.
    pub(super) fn seek(&mut self, ctx: &Context, (page, tab, part, label): (Page, u8, &str, &str)) {
        self.go(page);
        if page == Page::NewBar { self.fresh.tab = tab; }
        if page == Page::Themes { self.shelf.tab = tab; }
        ctx.data_mut(|d| if part.is_empty() && label.is_empty() { d.remove::<Goal>(goal()) } else { d.insert_temp(goal(), Goal { part: tr(part).into(), label: tr(label).into(), ..Default::default() }) });
        self.fresh.find.clear();
    }

    /// O painel inteiro.
    pub fn panel(&mut self, ctx: &Context) {
        egui::SidePanel::left("menu novo").resizable(false).exact_width(206.0).frame(Frame::new().fill(Color32::from_rgb(21, 19, 33))).show_separator_line(false).show(ctx, |ui| self.side(ui));
        if matches!(self.page, Page::Terminal | Page::TermProfiles) || self.cfg.terminal != self.saved.terminal {
            egui::TopBottomPanel::bottom("terminal").frame(Frame::new().fill(Color32::from_rgb(24, 22, 37)).inner_margin(Margin::symmetric(22, 10))).show_separator_line(false).show(ctx, |ui| ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(176.0, 34.0), Sense::hover());
                if px::button(ui, r, tr("Aplicar no terminal"), true).clicked() { self.apply(); }
                super::tick(ui, &mut self.live, tr("Terminal ao vivo"));
                if self.cfg.terminal != self.saved.terminal { ui.weak(tr("Há mudanças esperando.")); }
            }));
        }
        egui::CentralPanel::default().frame(Frame::new().fill(px::BG).inner_margin(Margin { left: 22, right: 22, top: 18, bottom: 0 })).show(ctx, |ui| {
            let now = ui.input(|i| i.time);
            // A pagina nova entra aos poucos.
            let since = match self.fresh.came { Some((p, t)) if p == self.page => t, _ => { let t = if self.fresh.came.is_none() { now - 1.0 } else { now }; self.fresh.came = Some((self.page, t)); t } };
            let f = ((now - since) as f32 / 0.18).clamp(0.05, 1.0);
            if f < 1.0 { ui.set_opacity(f); ctx.request_repaint(); }
            if self.page == Page::Home { self.home(ui); } else { self.sheet(ui); }
        });
        self.say(ctx);
    }
    fn side(&mut self, ui: &mut Ui) {
        let r = ui.max_rect();
        let p = ui.painter().clone();
        px::halo(&p.with_clip_rect(r), r.min + egui::vec2(30.0, 10.0), egui::vec2(230.0, 170.0), px::a(Color32::from_rgb(120, 80, 255), 0.30));
        px::halo(&p.with_clip_rect(r), r.min + egui::vec2(190.0, 0.0), egui::vec2(150.0, 100.0), px::a(Color32::from_rgb(255, 80, 140), 0.16));
        p.vline(r.right() - 0.5, r.y_range(), Stroke::new(1.0_f32, px::LINE));
        px::logo(ui, px::boxed(r.left() + 16.0, r.top() + 16.0, 34.0, 34.0));
        p.text(r.min + egui::vec2(59.0, 33.0), Align2::LEFT_CENTER, crate::casa::NAME, px::bold(16.5), px::INK);
        let s = px::boxed(r.left() + 14.0, r.top() + 60.0, 178.0, 30.0);
        let edit = ui.put(s, egui::TextEdit::singleline(&mut self.fresh.find).hint_text(RichText::new(tr("Buscar um ajuste")).color(px::SOFT)).font(px::font(12.5)).margin(Margin { left: 28, right: 8, top: 7, bottom: 6 }).desired_width(178.0));
        px::glyph(&p, "busca", px::boxed(s.left() + 8.0, s.top() + 8.0, 14.0, 14.0), px::SOFT);
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::F)) { edit.request_focus(); }
        if edit.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) { self.fresh.find.clear(); }
        let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let foot = r.bottom() - 42.0;
        let mut list = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(egui::pos2(r.left(), s.bottom() + 6.0), egui::pos2(r.right() - 1.0, foot - 4.0))).layout(Layout::top_down(Align::Min)));
        egui::ScrollArea::vertical().id_salt("menu").auto_shrink([false, false]).show(&mut list, |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            if self.fresh.find.trim().is_empty() { self.menu(ui); } else { self.found(ui, enter); }
        });
        p.hline(r.left() + 14.0..=r.right() - 14.0, foot, Stroke::new(1.0_f32, px::LINE));
        let b = px::boxed(r.left() + 10.0, foot + 6.0, 186.0, 30.0);
        let resp = ui.interact(b, ui.id().with(3), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let hot = resp.hovered() || resp.has_focus();
        if hot { p.rect_filled(b, 9.0, Color32::from_rgb(38, 35, 54)); }
        px::glyph(&p, "ajuste", px::boxed(b.left() + 10.0, b.top() + 7.0, 16.0, 16.0), px::SOFT);
        p.text(egui::pos2(b.left() + 37.0, b.center().y), Align2::LEFT_CENTER, tr("Painel e idioma"), px::font(12.5), if hot { px::INK } else { px::SOFT });
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tr("Painel e idioma")));
        if resp.clicked() { ui.memory_mut(|m| m.toggle_popup(options())); }
        egui::popup_above_or_below_widget(ui, options(), &resp, egui::AboveOrBelow::Above, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| self.options(ui));
    }
    /// O idioma, o visual do painel e o que e raro.
    fn options(&mut self, ui: &mut Ui) {
        ui.set_min_width(236.0);
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.label(RichText::new(tr("Idioma")).font(px::bold(12.5)));
        let was = self.cfg.lang;
        ui.horizontal(|ui| for (l, n) in [(Lang::Auto, tr("Automático")), (Lang::Pt, "Português"), (Lang::En, "English")] { ui.selectable_value(&mut self.cfg.lang, l, n); });
        if was != self.cfg.lang { self.spoke(); }
        ui.separator();
        let close = |ui: &Ui| ui.memory_mut(|m| m.close_popup());
        if ui.button(tr("Ver a primeira abertura")).clicked() { close(ui); self.fresh.tour = Some(guia::Tour::new(&self.cfg, false)); }
        if ui.button(tr("Restaurar original")).on_hover_text(tr("Desliga a camada, a barra nova e os widgets e volta o terminal e o WinRust ao que eram")).clicked() { close(ui); self.restore(); }
    }
    fn menu(&mut self, ui: &mut Ui) {
        for (h, items) in &MENU {
            if h.is_empty() { ui.add_space(4.0); } else {
                let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 22.0), Sense::hover());
                ui.painter().text(egui::pos2(r.left() + 20.0, r.center().y + 1.0), Align2::LEFT_CENTER, tr(h), px::bold(11.0), Color32::from_rgb(140, 135, 166));
            }
            for i in *items {
                let on = home_of(self.page).page == i.page;
                let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 28.0), Sense::click());
                let b = Rect::from_min_max(egui::pos2(r.left() + 10.0, r.top()), egui::pos2(r.left() + 196.0, r.bottom()));
                let f = ui.ctx().animate_bool_with_time(resp.id, on, 0.14);
                if resp.hovered() || resp.has_focus() { ui.painter().rect_filled(b, 9.0, Color32::from_rgb(38, 35, 54)); }
                if f > 0.0 { ui.painter().rect_filled(b, 9.0, px::a(px::OWN, 0.34 * f)); ui.painter().rect_stroke(b, 9.0, Stroke::new(1.0_f32, px::a(px::OWN, 0.8 * f)), egui::StrokeKind::Inside); }
                px::tile(ui.painter(), i.glyph, i.tint, px::boxed(b.left() + 7.0, b.top() + 3.5, 21.0, 21.0));
                px::cut(ui.painter(), egui::pos2(b.left() + 37.0, b.center().y), tr(i.name), if on { px::bold(13.0) } else { px::font(13.0) }, if on { px::INK } else { Color32::from_rgb(214, 210, 230) }, 144.0);
                resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, on, tr(i.name)));
                // Quem volta para "Bordas vivas" continua na aba em que estava.
                if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() && !on { self.go(i.page); }
            }
        }
    }
    /// O que a busca achou, no lugar do menu.
    fn found(&mut self, ui: &mut Ui, enter: bool) {
        let hits = finds(&self.fresh.find);
        if hits.is_empty() { ui.horizontal(|ui| { ui.add_space(20.0); ui.weak(tr("Nada com esse nome.")); }); return; }
        let mut go = enter.then(|| hits[0].clone());
        for h in hits.iter().take(24) {
            let i = home_of(h.page);
            let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 42.0), Sense::click());
            let b = Rect::from_min_max(egui::pos2(r.left() + 10.0, r.top() + 1.0), egui::pos2(r.left() + 196.0, r.bottom() - 1.0));
            if resp.hovered() || resp.has_focus() { ui.painter().rect_filled(b, 9.0, Color32::from_rgb(38, 35, 54)); }
            px::tile(ui.painter(), i.glyph, i.tint, px::boxed(b.left() + 7.0, b.center().y - 10.5, 21.0, 21.0));
            px::cut(ui.painter(), egui::pos2(b.left() + 37.0, b.center().y - 8.0), &h.name, px::bold(12.5), px::INK, 144.0);
            px::cut(ui.painter(), egui::pos2(b.left() + 37.0, b.center().y + 9.0), &h.place, px::font(11.0), px::SOFT, 144.0);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &h.name));
            if resp.on_hover_text(&h.name).clicked() { go = Some(h.clone()); }
        }
        let Some(h) = go else { return };
        if h.panel { self.fresh.find.clear(); ui.memory_mut(|m| m.open_popup(options())); } else { self.seek(ui.ctx(), (h.page, h.tab, h.part, h.label)); }
    }
    /// Uma pagina que nao e o Inicio: o cabecalho, a previa, as abas e os ajustes.
    fn sheet(&mut self, ui: &mut Ui) {
        let i = home_of(self.page);
        let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 42.0), Sense::hover());
        px::tile(ui.painter(), i.glyph, i.tint, Rect::from_min_size(r.min, egui::vec2(40.0, 40.0)));
        let mut wide = r.width() - 52.0;
        let id = Id::new(("chave da pagina", i.name));
        let menu = (self.page == Page::Menu).then(|| self.menu_on());
        if let Some(mut on) = menu {
            wide -= 62.0;
            px::switch(ui, egui::pos2(r.right() - 20.0, r.center().y), id, &mut on).on_hover_text(tr(if on { "Desligar" } else if self.cfg.desk.bar.on { "Ligar" } else { "Liga também a barra" }));
            if Some(on) != menu { self.set_menu(on); }
        } else if let Some(on) = self.main_switch() { wide -= 62.0; px::switch(ui, egui::pos2(r.right() - 20.0, r.center().y), id, on).on_hover_text(if *on { tr("Desligar") } else { tr("Ligar") }); }
        px::cut(ui.painter(), r.min + egui::vec2(52.0, 11.0), tr(i.name), px::bold(21.0), px::INK, wide);
        px::cut(ui.painter(), r.min + egui::vec2(52.0, 32.0), tr(i.about), px::font(12.5), px::SOFT, wide);
        ui.add_space(4.0);
        // As abas dos temas ficam acima da previa, que some na galeria: elas nao saem do lugar.
        if self.page == Page::Themes { self.theme_tabs(ui); ui.add_space(4.0); }
        let screens = self.page == Page::NewBar && self.fresh.tab == 4;
        if !screens { self.lend(); }
        if !matches!(self.page, Page::Rules | Page::Zones | Page::Shots | Page::Help | Page::Profiles | Page::Week) && !(self.page == Page::Themes && self.shelf.tab == 2) { self.preview(ui); }
        if self.page == Page::NewBar {
            pills(ui, &mut self.fresh.tab, &[0, 5, 1, 2, 3, 4].map(|n| (n as u8, TABS[n])));
            if let Some(n) = self.mons.iter().position(|m| m.1 == self.screen).filter(|_| !screens) { ui.label(RichText::new(with("Você está mudando só a barra do Monitor {}. Troque em Monitores.", &(n + 1).to_string())).color(Color32::from_rgb(255, 209, 102))); }
        } else if !i.also.is_empty() { let mut p = self.page; if pills(ui, &mut p, i.also) { self.go(p); } }
        self.scroll(ui, |a, ui| if screens && a.fresh.tab == 4 {
            ui.weak(tr("A barra pode ser a mesma em todos os monitores, ou uma só para cada um."));
            super::tick(ui, &mut a.cfg.desk.bar.all_monitors, tr("Mostrar em todos os monitores"));
            if a.mons.len() < 2 && a.cfg.desk.screens.is_empty() { ui.horizontal(|ui| { ui.weak(tr("Só há um monitor ligado agora.")); if ui.button(tr("Procurar monitores de novo")).clicked() { a.mons = mesa_screens(); } }); }
            a.screens(ui);
        } else if !screens { a.page(ui); });
        if !screens { self.lend(); }
    }
    /// A parte que rola. A barra de rolagem fica na margem, fora dos cartoes.
    fn scroll(&mut self, ui: &mut Ui, f: impl FnOnce(&mut App, &mut Ui)) {
        let r = ui.available_rect_before_wrap();
        let mut kid = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(r.min, r.max + egui::vec2(16.0, 0.0))).layout(Layout::top_down(Align::Min)));
        egui::ScrollArea::vertical().id_salt((self.page as u8, if self.page == Page::NewBar { self.fresh.tab } else { 0 })).auto_shrink([false, false]).show(&mut kid, |ui| { ui.set_max_width(r.width()); ui.add_space(4.0); f(self, ui); ui.add_space(24.0); });
        ui.advance_cursor_after_rect(r);
    }

    fn home(&mut self, ui: &mut Ui) {
        let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 46.0), Sense::hover());
        let hello = match dados::now().h { 5..=11 => "Bom dia", 12..=17 => "Boa tarde", _ => "Boa noite" };
        let who = std::env::var("USERNAME").unwrap_or_default();
        let hello = if who.is_empty() { tr(hello).to_string() } else { format!("{}, {who}", tr(hello)) };
        px::cut(ui.painter(), r.min + egui::vec2(0.0, 13.0), &hello, px::bold(23.0), px::INK, r.width() - 110.0);
        let d = &self.cfg.desk;
        let n = [d.bar.on, d.pieces_on, d.wall.on, d.zones.on, d.bar.on && d.menu.on, self.cfg.layer.on, self.cfg.layer.pulse.on].iter().filter(|x| **x).count();
        let how = match n { 0 => tr("Nada está ligado. Escolha abaixo por onde começar.").to_string(), 1 => tr("1 recurso ligado.").into(), n => with("{} recursos ligados.", &n.to_string()) };
        px::cut(ui.painter(), r.min + egui::vec2(0.0, 37.0), &how, px::font(13.0), px::SOFT, r.width() - 110.0);
        let still = Config { terminal: self.saved.terminal.clone(), ..self.cfg.clone() } == self.saved;
        let g = ui.painter().layout_no_wrap(if still { tr("Tudo salvo") } else { tr("Salvando…") }.into(), px::font(12.5), px::SOFT);
        ui.painter().circle_filled(egui::pos2(r.right() - g.size().x - 12.0, r.center().y + 2.0), 4.0, if still { Color32::from_rgb(86, 226, 154) } else { Color32::from_rgb(255, 209, 102) });
        ui.painter().galley(egui::pos2(r.right() - g.size().x, r.center().y + 2.0 - g.size().y / 2.0), g, px::SOFT);
        self.scroll(ui, |a, ui| a.home_body(ui));
    }
    fn home_body(&mut self, ui: &mut Ui) {
        let new = self.help.broke || self.help.status.found.as_ref().is_some_and(|f| crate::atualiza::newer(&f.version, crate::atualiza::VERSION));
        if new { Frame::new().fill(px::mix(px::CARD, px::OWN, 0.16)).stroke(Stroke::new(1.0_f32, px::OWN)).corner_radius(14.0).inner_margin(Margin::symmetric(16, 10)).show(ui, |ui| { ui.set_width(ui.available_width()); self.news(ui); }); }
        let t = self.t0.elapsed().as_secs_f32();
        let w = ui.available_width();
        let (r, _) = ui.allocate_exact_size(egui::vec2(w, 246.0), Sense::hover());
        let (q, now) = (paint(&self.cfg), today());
        let theme = worn(&self.cfg);
        if ui.is_rect_visible(r) {
            let (d, l) = (&self.cfg.desk, &self.cfg.layer);
            let lay = lay(&d.bar);
            px::scene(ui, r, &q, t, (w / 810.0).clamp(0.62, 0.9), &px::Scene { lay, widgets: d.pieces_on, layer: l.on && l.active.on, wall: d.wall.on, window: true, now: (&now.0, &now.1), song: tr("Luz da manhã") }, 18.0, px::BG);
            if lay == px::Lay::None { plain_bar(ui.painter(), r, 0.9, 17); }
        }
        // Com a barra em cima, as etiquetas descem para nao ficar sobre ela.
        let low = self.cfg.desk.bar.on && self.cfg.desk.bar.top;
        let tag = |ui: &mut Ui, right: bool, t: &str, id: &str| {
            let g = ui.painter().layout_no_wrap(t.into(), px::bold(12.0), px::INK);
            let size = egui::vec2(g.size().x + 26.0, 27.0);
            let b = Rect::from_min_size(egui::pos2(if right { r.right() - 14.0 - size.x } else { r.left() + 14.0 }, if low { r.bottom() - 14.0 - size.y } else { r.top() + 14.0 }), size);
            let resp = ui.interact(b, ui.id().with(id), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            ui.painter().rect_filled(b, 13.5, Color32::from_black_alpha(if resp.hovered() || resp.has_focus() { 190 } else { 125 }));
            ui.painter().galley(b.center() - g.size() / 2.0, g, px::INK);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, t));
            resp.clicked()
        };
        let name = theme.map_or(tr("Visual próprio").to_string(), |n| with("Tema {}", tr(n)));
        if tag(ui, false, &name, "tema de agora") { self.go(Page::Themes); }
        if tag(ui, true, tr("Personalizar"), "personalizar") { self.go(Page::NewBar); self.fresh.tab = 2; }

        head(ui, tr("Ligar e desligar"), None);
        let cols = if w < 640.0 { 2 } else { 3 };
        let cw = (w - 12.0 * (cols - 1) as f32) / cols as f32;
        let (all, _) = ui.allocate_exact_size(egui::vec2(w, (6 / cols) as f32 * 74.0 - 10.0), Sense::hover());
        let (d, l) = (&mut self.cfg.desk, &mut self.cfg.layer);
        let shown = d.pieces.iter().filter(|p| p.on).count();
        let (bar_on, key) = (d.bar.on, d.menu.key);
        let was = bar_on && d.menu.on;
        let mut menu = was;
        let bar = match lay(&Bar { on: true, ..d.bar.clone() }) { px::Lay::Top if d.bar.width == 0 => "Em cima, ilha", px::Lay::Top => "Em cima, inteira", px::Lay::Isle => "Embaixo, ilha", _ => "Embaixo, inteira" };
        let wall = WALLS[d.wall.back() as usize % WALLS.len()];
        let cards: [(&str, &str, String, Tint, &mut bool, Page); 6] = [
            ("barra", "Barra nova", tr(bar).into(), (0x5CB4FF, 0x2670EA), &mut d.bar.on, Page::NewBar),
            ("widgets", "Widgets", if shown == 1 { tr("1 na área de trabalho").into() } else { with("{} na área de trabalho", &shown.to_string()) }, (0xFFBE62, 0xF07E2A), &mut d.pieces_on, Page::Pieces),
            ("borda", "Bordas vivas", tr("Luz nas janelas").into(), (0xFF86D2, 0xB046E6), &mut l.on, Page::Active),
            ("fundo", "Fundo vivo", tr(wall).into(), (0x55DFA4, 0x169C6E), &mut d.wall.on, Page::Wall),
            ("som", "Pulsar com o som", tr("A luz segue a música").into(), (0xFF7F8E, 0xE83A5C), &mut l.pulse.on, Page::Home),
            ("menu", "Menu Iniciar", tr(if !bar_on { "Liga também a barra" } else if key { "Com a tecla Windows" } else { "No botão Iniciar" }).into(), (0x5FD6F2, 0x168FC4), &mut menu, Page::Menu),
        ];
        let mut go = None;
        for (i, (g, n, about, tint, on, page)) in cards.into_iter().enumerate() {
            let r = Rect::from_min_size(all.min + egui::vec2((i % cols) as f32 * (cw + 12.0), (i / cols) as f32 * 74.0), egui::vec2(cw, 64.0));
            if chip(ui, r, Some((g, tint)), tr(n), &about, on).on_hover_cursor(CursorIcon::PointingHand).clicked() { go = Some(page); }
        }
        if menu != was { self.set_menu(menu); }
        match go { Some(Page::Home) => self.seek(ui.ctx(), (Page::Home, 0, "Pulsar com o som", "Pulsar com o som do PC")), Some(p) => self.go(p), None => {} }

        if head(ui, tr("Trocar de tema"), Some(tr("Ver todos"))) { self.go(Page::Themes); self.shelf.tab = 0; }
        let mut names = ["Boreal", "Neon", "Oceano", "Vulcão", "Neve"];
        if let Some(n) = theme { if !names.contains(&n) { names[0] = n; } }
        let cw = (w - 48.0) / 5.0;
        let (all, _) = ui.allocate_exact_size(egui::vec2(w, cw * 0.56 + 30.0), Sense::hover());
        let mut pick = None;
        for (i, n) in names.into_iter().enumerate() {
            let r = Rect::from_min_size(all.min + egui::vec2(i as f32 * (cw + 12.0), 3.0), egui::vec2(cw, cw * 0.56));
            let resp = ui.interact(r.with_max_y(r.bottom() + 24.0), ui.id().with(("trocar", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, theme == Some(n), tr(n)));
            if ui.is_rect_visible(r) { if let Some(q) = tema::ready(n) { mini(ui, r, tr(n), &q, theme == Some(n), resp.hovered() || resp.has_focus()); } }
            if resp.clicked() { pick = Some(n); }
        }
        if let Some(n) = pick { self.wear(|p, c| tema::wear(p, n, c), &with("Tema {} em uso", tr(n))); }
        ui.add_space(6.0);
        for (n, t) in ["Estilos", "Pulsar com o som", "Desempenho", "Modo jogo e bateria"].into_iter().enumerate() { super::section(ui, tr(t), false, |ui| self.extras(ui, n as u8)); }
    }
    /// O aviso do que acabou de acontecer, por cima da pagina. O que deu errado fica ate um clique.
    fn say(&mut self, ctx: &Context) {
        let now = ctx.input(|i| i.time);
        if self.note.1.is_empty() { self.fresh.toast.1.clear(); return; }
        if self.fresh.toast.1 != self.note.1 { self.fresh.toast = (now, self.note.1.clone()); }
        let age = (now - self.fresh.toast.0) as f32;
        if self.note.0 && age > 4.0 { self.note.1.clear(); return; }
        let f = (age / 0.15).clamp(0.05, 1.0) * if self.note.0 { ((4.0 - age) / 0.3).clamp(0.05, 1.0) } else { 1.0 };
        let hit = egui::Area::new(Id::new("aviso do painel")).order(egui::Order::Foreground).anchor(Align2::CENTER_BOTTOM, egui::vec2(103.0, -22.0 - if matches!(self.page, Page::Terminal | Page::TermProfiles) { 52.0 } else { 0.0 })).show(ctx, |ui| {
            ui.set_opacity(f);
            ui.set_max_width(520.0);
            Frame::new().fill(Color32::from_rgb(40, 36, 60)).stroke(Stroke::new(1.0_f32, if self.note.0 { Color32::from_rgb(66, 150, 118) } else { Color32::from_rgb(196, 84, 108) })).corner_radius(12.0).inner_margin(Margin::symmetric(16, 10)).show(ui, |ui| ui.label(&self.note.1));
        }).response;
        if hit.interact(Sense::click()).clicked() { self.note.1.clear(); }
        ctx.request_repaint_after(Duration::from_millis(33));
    }
}
fn options() -> Id { Id::new("painel e idioma") }
/// Um titulo do Inicio, com um atalho na ponta.
fn head(ui: &mut Ui, t: &str, more: Option<&str>) -> bool {
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 24.0), Sense::hover());
    ui.painter().text(r.left_center() + egui::vec2(0.0, 2.0), Align2::LEFT_CENTER, t, px::bold(14.5), px::INK);
    let Some(m) = more else { return false };
    let g = ui.painter().layout_no_wrap(m.into(), px::bold(12.5), Color32::PLACEHOLDER);
    let b = Rect::from_min_size(r.right_center() - egui::vec2(g.size().x, g.size().y / 2.0 - 2.0), g.size());
    let resp = ui.interact(b.expand(5.0), ui.id().with(m), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    ui.painter().galley(b.min, g, if resp.hovered() || resp.has_focus() { Color32::WHITE } else { Color32::from_rgb(166, 152, 255) });
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, m));
    resp.clicked()
}

#[derive(Clone)]
struct Hit { page: Page, tab: u8, part: &'static str, label: &'static str, name: String, place: String, /** as opcoes do proprio painel */ panel: bool }
/// Procura sem ligar para acentos nem para a ordem das palavras. As paginas vem antes dos ajustes.
fn finds(q: &str) -> Vec<Hit> {
    let plain = crate::menu::plain;
    let words: Vec<String> = plain(q).split_whitespace().map(String::from).collect();
    if words.is_empty() { return Vec::new(); }
    let fits = |s: &str| { let s = plain(s); words.iter().all(|w| s.contains(w.as_str())) };
    let mut out = Vec::new();
    let mut add = |hit: bool, h: Hit| if hit { out.push(h) };
    for i in all() {
        add(fits(tr(i.name)), Hit { page: i.page, tab: 0, part: "", label: "", name: tr(i.name).into(), place: tr("Página").into(), panel: false });
        for a in i.also { add(fits(tr(a.1)), Hit { page: a.0, tab: 0, part: "", label: "", name: tr(a.1).into(), place: tr(i.name).into(), panel: false }); }
    }
    for (n, t) in TABS.into_iter().enumerate() { add(fits(tr(t)), Hit { page: Page::NewBar, tab: n as u8, part: "", label: "", name: tr(t).into(), place: tr("Barra nova").into(), panel: false }); }
    for t in ["Idioma", "Ver a primeira abertura", "Restaurar original"] { add(fits(tr(t)), Hit { page: Page::Home, tab: 0, part: "", label: "", name: tr(t).into(), place: tr("Painel e idioma").into(), panel: true }); }
    for (page, tab, part, label) in FINDS {
        let name = tr(if label.is_empty() { part } else { label });
        let place = tr(home_of(page).name);
        // O nome da secao tambem vale: "borda" acha a espessura.
        add(fits(&format!("{name} {} {place}", tr(part))), Hit { page, tab, part, label, name: name.into(), place: place.into(), panel: false });
    }
    // Primeiro o que tem as palavras no proprio nome.
    out.sort_by_key(|h: &Hit| !fits(&h.name));
    out
}

#[cfg(test)]
pub mod tests {
    use super::*;
    /// Toda pagina tem lugar no menu novo.
    #[test]
    fn nenhuma_pagina_fica_de_fora() { for (p, _) in PAGES { assert!(all().any(|i| i.page == p || i.also.iter().any(|a| a.0 == p)), "{p:?}"); } }
    #[test]
    fn a_busca_ignora_acentos_e_ordem() {
        let names = |q: &str| finds(q).into_iter().map(|h| h.name).collect::<Vec<_>>();
        assert_eq!(names("relogio segundos")[0], "Segundos no relógio");
        assert_eq!(names("musica")[0], "Música");
        assert!(finds("idioma")[0].panel);
        assert!(names("  ").is_empty() && names("xyzw").is_empty());
    }
    #[test]
    fn um_item_muda_de_lugar() {
        use Module::*;
        let go = |from, to| { let (mut a, mut b, mut c) = (vec![Inicio, Titulo], vec![Apps], vec![]); put([&mut a, &mut b, &mut c], from, to); (a, b, c) };
        assert_eq!(go((0, 0), (0, 1)), (vec![Titulo, Inicio], vec![Apps], vec![]));
        assert_eq!(go((0, 1), (1, 0)), (vec![Inicio], vec![Titulo, Apps], vec![]));
        assert_eq!(go((1, 0), (2, 99)), (vec![Inicio, Titulo], vec![], vec![Apps]));
        assert_eq!(go((2, 0), (0, 0)), (vec![Inicio, Titulo], vec![Apps], vec![]), "nada na mao");
    }
    /// Cada resultado da busca abre a pagina certa e acha o ajuste nela.
    pub fn reach(a: &mut App, ctx: &Context, mut step: impl FnMut(&mut App)) {
        for f in FINDS {
            a.seek(ctx, f);
            for _ in 0..4 { step(a); }
            assert!(ctx.data(|d| d.get_temp::<Goal>(goal())).is_none_or(|g| g.seen), "a busca nao acha: {f:?}");
            assert_eq!(a.page, f.0);
        }
        ctx.data_mut(|d| d.remove::<Goal>(goal()));
    }
    /// Onde esta um item na tela, para arrastar no teste.
    pub fn name(m: Module) -> &'static str { label(m) }
    pub fn options_open(ctx: &Context) { ctx.memory_mut(|m| m.open_popup(options())); }
}
