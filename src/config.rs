//! Tudo o que da para personalizar: a camada viva (criada pelo mod) e o Windows Terminal.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type Rgb = [u8; 3];
pub const fn c(v: u32) -> Rgb { [(v >> 16) as u8, (v >> 8) as u8, v as u8] }

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config { pub lang: Lang, /** tema de dia e de noite */ pub auto: crate::tema::Auto, /** o que muda com cada programa */ pub rules: Vec<crate::regras::Rule>, pub update: Update, /** o cartao da semana */ pub week: crate::semana::Week, /** o modo jogo e a economia na bateria */ pub save: crate::poupar::Save, pub layer: Layer, pub desk: Desk, pub terminal: Terminal }
/// As versoes novas do programa.
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Update { /** posicao em UPDATES */ pub mode: u8 }
pub const UPDATES: [&str; 3] = ["Instalar sozinho", "Só avisar", "Não procurar"];
/// O idioma dos textos; `Auto` segue o Windows.
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub enum Lang { #[default] Auto, Pt, En }
impl Config {
    /// Ha algo para o motor fazer.
    pub fn alive(&self) -> bool { self.week.on || self.shows() }
    /// Ha algo para o motor desenhar.
    pub fn shows(&self) -> bool { self.layer.on || self.desk.bar.on || self.desk.pieces_on || self.desk.zones.on || self.desk.wall.on }
}

/// Junta o que mudou aqui (`mine`) com o que outro processo gravou (`disk`), os dois a partir de `base`. No mesmo ajuste, vale o daqui.
pub fn merge(base: &Config, mine: &Config, disk: &Config) -> Config {
    use serde_json::{to_value, Value};
    fn join(b: &Value, m: &Value, d: &Value) -> Value {
        if m == b { return d.clone(); }
        if d == b { return m.clone(); }
        match (b, m, d) {
            (Value::Object(b), Value::Object(m), Value::Object(d)) if b.len() == m.len() && b.len() == d.len() && b.keys().all(|k| m.contains_key(k) && d.contains_key(k)) => Value::Object(b.iter().map(|(k, v)| (k.clone(), join(v, &m[k], &d[k]))).collect()),
            // Uma lista so se junta item a item quando os itens sao os mesmos (os widgets da area de trabalho, pelo numero).
            (Value::Array(b), Value::Array(m), Value::Array(d)) if b.len() == m.len() && b.len() == d.len() && b.iter().zip(m).zip(d).all(|((b, m), d)| b.get("id").is_some() && b.get("id") == m.get("id") && b.get("id") == d.get("id")) => Value::Array(b.iter().zip(m).zip(d).map(|((b, m), d)| join(b, m, d)).collect()),
            _ => m.clone(),
        }
    }
    if mine == base { return disk.clone(); }
    let (Ok(b), Ok(m), Ok(d)) = (to_value(base), to_value(mine), to_value(disk)) else { return mine.clone() };
    serde_json::from_value(join(&b, &m, &d)).unwrap_or_else(|_| mine.clone())
}

/// O vidro de uma peca feita pelo mod: o fundo, o texto e os efeitos em volta (`style`).
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Skin { pub radius: f32, pub blur: f32, pub bg: Rgb, pub bg_opacity: f32, pub fg: Rgb, pub accent: Rgb, pub font: String, pub style: Style }
impl Default for Skin {
    fn default() -> Self { Skin { radius: 16.0, blur: 1.0, bg: c(0x12101C), bg_opacity: 0.55, fg: c(0xF4F1FF), accent: c(0x8B5CFF), font: "Segoe UI Variable Display".into(), style: Style::default() } }
}
impl Skin {
    /// Os efeitos acompanham os cantos da peca.
    pub fn overlay(&self) -> Style { Style { radius: self.radius, offset: 0.0, ..self.style.clone() } }
    /// O destaque, para texto: se ele some no fundo, a cor do texto.
    pub fn accent_ink(&self) -> Rgb { let l = |c: Rgb| c[0] as f32 * 0.3 + c[1] as f32 * 0.59 + c[2] as f32 * 0.11; if (l(self.accent) - l(self.bg)).abs() > 70.0 { self.accent } else { self.fg } }
    pub fn preset(&mut self, name: &str) { if let Some(s) = preset(name) { self.accent = s.colors[2]; self.style = s; } }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Module { Inicio, Apps, Titulo, Relogio, Data, Cpu, Ram, Gpu, Rede, Volume, Musica, Bateria, Clima, Desktop, Painel, Separador, Bandeja, Central, Brilho, Foco, Conexoes, Copias, Espectro, Captura, Janelas, Letra, Avisos }
pub const MODULES: [(Module, &str); 27] = [(Module::Captura, "Captura de tela"), (Module::Janelas, "Arranjos de janelas"), (Module::Letra, "Letra da música"), (Module::Avisos, "Notificações"), (Module::Espectro, "Ondas do som"), (Module::Conexoes, "Conexões"), (Module::Copias, "Área de transferência"), (Module::Foco, "Modo foco"), (Module::Brilho, "Brilho da tela"), (Module::Central, "Central de widgets"), (Module::Inicio, "Menu Iniciar"), (Module::Apps, "Apps abertos e fixados"), (Module::Titulo, "Título da janela"), (Module::Relogio, "Relógio"),
    (Module::Data, "Data"), (Module::Cpu, "CPU"), (Module::Ram, "Memória"), (Module::Gpu, "GPU"), (Module::Rede, "Rede"), (Module::Volume, "Volume"), (Module::Musica, "Música"),
    (Module::Bateria, "Bateria"), (Module::Clima, "Clima"), (Module::Desktop, "Mostrar área de trabalho"), (Module::Painel, "Painel do Glass Total"), (Module::Separador, "Separador"), (Module::Bandeja, "Bandeja (ícones dos programas)")];
/// A barra recolhida com som.
pub const WAVES: [&str; 4] = ["Não reagir", "Onda", "Barrinhas", "Pulso"];
pub const MARKERS: [&str; 4] = ["Nenhuma", "Ponto", "Traço", "Fundo"];

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub on: bool, pub top: bool, pub all_monitors: bool, pub hide_original: bool, pub reserve: bool, /** vira a capsula de vidro com uma janela maximizada */ pub pill: bool, /** a capsula reage ao som: posicao em WAVES */ pub wave: u8, /** segurar um app e arrastar muda a ordem, fixa e desafixa */ pub drag: bool, /** o botao direito em um app abre o nosso cartao, e nao o menu do Windows */ pub card: bool,
    pub height: f32,
    /// Porcentagem do monitor; 0 = do tamanho do conteudo.
    pub width: u8,
    pub gap: f32, pub padding: f32, pub spacing: f32, pub font_size: f32, pub bold: bool, pub icon: f32, pub zoom: f32, pub marker: u8, pub tray_icon: f32, /** os icones da bandeja soltos na barra, e nao no cartao que o botao abre */ pub tray_open: bool,
    pub seconds: bool, pub h12: bool, pub graphs: bool,
    pub left: Vec<Module>, pub center: Vec<Module>, pub right: Vec<Module>, pub skin: Skin, /** falta espaco no monitor: os textos podem encostar */ #[serde(skip)] pub snug: bool, /** recolhida por um perfil de app */ #[serde(skip)] pub tucked: bool }
/// Um monitor com barra propria, ou sem barra.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Screen { /** o nome que o Windows da ao monitor */ pub name: String, pub on: bool, pub own: bool, pub bar: Bar }
impl Default for Screen { fn default() -> Self { Screen { name: String::new(), on: true, own: false, bar: Bar::default() } } }
impl Default for Bar {
    fn default() -> Self {
        use Module::*;
        Bar { tucked: false, snug: false, on: false, top: true, all_monitors: true, hide_original: true, reserve: true, pill: true, wave: 1, drag: true, card: true, height: 46.0, width: 100, gap: 8.0, padding: 14.0, spacing: 12.0, font_size: 13.0, bold: false,
            icon: 26.0, zoom: 1.3, marker: 2, tray_icon: 18.0, tray_open: false, seconds: false, h12: false, graphs: true, left: vec![Inicio, Separador, Titulo], center: vec![Apps],
            right: vec![Musica, Cpu, Ram, Bandeja, Volume, Separador, Data, Relogio, Painel], skin: Skin { radius: 16.0, ..Default::default() } }
    }
}

/// O menu Iniciar que o botao da barra nova abre.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Menu { pub on: bool, /** a tecla Windows abre este menu */ pub key: bool, pub width: f32, pub height: f32, pub cols: u8, pub icon: f32, pub font_size: f32, pub frequent: bool, pub all: bool, pub name: bool, pub power: bool, /** a engrenagem */ pub settings: bool, /** como a busca aparece: posicao em LOOKS */ pub look: u8, /** o que a busca acha */ pub apps: bool, pub files: bool, pub sums: bool, pub commands: bool, /** quantos arquivos mostrar */ pub files_max: u8, /** pastas a mais, alem das da pessoa */ pub folders: Vec<String>, /** pula o que as ferramentas de programacao geram */ pub tidy: bool, pub skin: Skin }
pub const LOOKS: [&str; 2] = ["Cartão grande no topo", "Lista simples"];
impl Menu { /** o melhor resultado em um cartao grande */ pub fn card(&self) -> bool { self.look == 0 } /** tem algo embaixo da lista */ pub fn foot(&self) -> bool { self.name || self.power || self.settings } }
impl Default for Menu {
    fn default() -> Self { Menu { on: true, key: true, width: 560.0, height: 640.0, cols: 6, icon: 36.0, font_size: 13.0, frequent: true, all: true, name: true, power: true, settings: true, look: 0, apps: true, files: true, sums: true, commands: true, files_max: 6, folders: Vec::new(), tidy: true, skin: Skin { radius: 20.0, bg_opacity: 0.65, ..Default::default() } } }
}

/// As miniaturas das janelas ao passar o mouse em um app da barra nova.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Peek { pub on: bool, /** espera, em ms */ pub delay: u32, /** a maior largura de uma miniatura */ pub width: f32, pub title: bool, pub close: bool, pub font_size: f32, /** o mesmo vidro da barra */ pub same: bool, pub skin: Skin }
impl Default for Peek {
    fn default() -> Self { Peek { on: true, delay: 350, width: 240.0, title: true, close: true, font_size: 12.5, same: true, skin: Skin { radius: 16.0, bg_opacity: 0.65, ..Default::default() } } }
}

/// O trocador de janelas do Alt + Tab.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Swap { pub on: bool, /** posicao em SWAPS */ pub look: u8, pub width: f32, /** so as janelas do monitor em uso */ pub here: bool, /** abre no monitor do mouse, e nao no da janela em uso */ pub mouse: bool, /** com jogo ou video em tela cheia tambem */ pub full: bool, /** solto antes disto, troca sem mostrar nada */ pub delay: u32, pub font_size: f32, pub same: bool, pub skin: Skin }
pub const SWAPS: [&str; 3] = ["Grade", "Fila", "Lista"];
impl Default for Swap { fn default() -> Self { Swap { on: true, look: 0, width: 250.0, here: false, mouse: false, full: true, delay: 120, font_size: 13.0, same: true, skin: Skin { radius: 20.0, bg_opacity: 0.7, ..Default::default() } } } }
/// O cartao que aparece ao mudar o volume, o brilho ou a musica.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Osd { pub on: bool, pub volume: bool, pub light: bool, pub music: bool, /** com a barra recolhida, o aviso sai da capsula */ pub pill: bool, /** um download terminou; so na capsula */ pub files: bool, /** posicao em PLACES */ pub place: u8, /** a regua em pe */ pub tall: bool, pub scale: f32, pub secs: f32, /** por cima de jogos e videos em tela cheia */ pub full: bool, pub same: bool, pub skin: Skin }
pub const PLACES: [&str; 7] = ["Embaixo, no meio", "Em cima, no meio", "Em cima, à esquerda", "Em cima, à direita", "Embaixo, à esquerda", "Embaixo, à direita", "No meio da tela"];
impl Default for Osd { fn default() -> Self { Osd { on: true, volume: true, light: true, music: true, pill: true, files: true, place: 0, tall: false, scale: 1.0, secs: 1.8, full: true, same: true, skin: Skin { radius: 22.0, bg_opacity: 0.7, ..Default::default() } } } }
/// A musica na barra e no cartao dela.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Play { /** posicao em PLAYS */ pub look: u8, /** a maior largura do nome */ pub wide: f32, /** o andamento embaixo do nome */ pub line: bool, /** a cor da capa no modulo e no cartao */ pub color: bool, /** a cor da capa na barra toda */ pub all: bool, /** a roda do mouse muda o volume do tocador */ pub wheel: bool, /** some depois de tantos segundos em pausa; 0: nunca */ pub hide: u32, /** o tocador que vem primeiro */ pub first: String, /** Windows + Alt + P e Page Up / Page Down */ pub keys: bool }
pub const PLAYS: [&str; 3] = ["Capa, nome e botões", "Capa e botão de tocar", "Só a capa"];
impl Default for Play { fn default() -> Self { Play { look: 0, wide: 190.0, line: true, color: true, all: false, wheel: true, hide: 0, first: "Spotify".into(), keys: true } } }
/// O papel de parede que se mexe. Desligado ate a pessoa querer.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Wall { pub on: bool, /** posicao em WALLS */ pub look: u8, /** cores proprias, e nao as do tema */ pub own: bool, pub colors: [Rgb; 4], pub bg: Rgb, /** as cores da capa enquanto toca */ pub cover: bool, pub speed: f32, pub strength: f32, /** acompanha o som */ pub music: bool, pub fps: u8, /** para na bateria */ pub saver: bool, /** o tocador simples: a capa e o nome */ pub player: bool, pub spot: u8, pub size: f32, /** o palco no lugar do classico; cada um guarda os seus ajustes */ pub stage: bool, /** o desenho atras do palco, em WALLS */ pub sky: u8, /** o tamanho do palco */ pub scale: f32, /** posicao em LETTERS */ pub letters: u8, /** a fonte do nome: posicao em FACES */ pub face: u8, /** a faixa em volta do nome */ pub ring: bool, pub orbs: bool, /** o cartao com os botoes */ pub card: bool, pub clock: bool, /** o videoclipe do Spotify no lugar do desenho */ pub clip: bool, /** o que fica em destaque no palco: posicao em WORDS */ pub words: u8, /** o texto da pessoa, e o que gira em volta */ pub title: String, pub band: String, /** de 0 a 100 */ pub clip_dim: u8, pub clip_tint: u8, pub clip_smoke: u8, /** quanto da largura cortar nos clipes protegidos, em que as faixas pretas nao podem ser medidas */ pub clip_zoom: u8 }
impl Wall { /** o desenho da vez */ pub fn back(&self) -> u8 { if self.stage { self.sky } else { self.look } } /** o texto da pessoa esta em destaque; `quiet`: nada toca */ pub fn own_title(&self, quiet: bool) -> bool { self.stage && (self.words == 2 || self.words == 1 && quiet) && !self.title.trim().is_empty() } }
pub const STYLES: [&str; 2] = ["Só o fundo", "Palco da música"];
pub const WORDS: [&str; 3] = ["Nome da música", "Meu texto, quando nada toca", "Sempre o meu texto"];
pub const LETTERS: [&str; 6] = ["Vidro líquido", "Cromado", "Neon", "Liso", "Chama", "Trocar a cada música"];
pub const FACES: [&str; 4] = ["Automática", "Pesada", "A da barra", "Arredondada"];
pub const WALLS: [&str; 7] = ["Aurora boreal", "Ondas de luz", "Bolhas de vidro", "Partículas", "Tinta líquida", "Capa da música", "Nebulosa"];
impl Default for Wall { fn default() -> Self { Wall { on: false, look: 0, own: false, colors: [c(0x22E3A0), c(0x2E9BFF), c(0x8B5CFF), c(0xFF5EC4)], bg: c(0x0B0A14), cover: true, speed: 1.0, strength: 1.0, music: true, fps: 30, saver: true, player: false, spot: 4, size: 1.0, stage: false, sky: 6, scale: 1.0, letters: 0, face: 0, ring: true, orbs: true, card: true, clock: true, clip: false, words: 0, title: String::new(), band: String::new(), clip_dim: 45, clip_tint: 20, clip_smoke: 70, clip_zoom: 0 } } }
/// Gravar a tela em video ou GIF.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Rec { pub sound: bool, pub cursor: bool, pub fps: u8, /** quadros por segundo do GIF */ pub gif: u8, /** a maior largura do GIF */ pub gif_wide: u32, /** conta 3, 2, 1 antes */ pub count: bool, /** Windows + Alt + F */ pub key: bool }
impl Default for Rec { fn default() -> Self { Rec { sound: true, cursor: true, fps: 30, gif: 12, gif_wide: 800, count: true, key: true } } }

/// O que a central de widgets pode mostrar.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Block { Relogio, Calendario, Musica, Volume, Brilho, Cpu, Gpu, Ram, Rede, Clima, Bateria, Tarefas, Desktop, Painel, Ajustes, Foco, Conexoes, Copias, Captura, Avisos }
pub const BLOCKS: [(Block, &str); 20] = [(Block::Captura, "Captura de tela"), (Block::Avisos, "Notificações"), (Block::Conexoes, "Conexões"), (Block::Copias, "Área de transferência"), (Block::Foco, "Modo foco"), (Block::Relogio, "Relógio"), (Block::Calendario, "Calendário"), (Block::Musica, "Música"), (Block::Volume, "Volume"), (Block::Brilho, "Brilho da tela"), (Block::Cpu, "CPU"), (Block::Gpu, "GPU"), (Block::Ram, "Memória"),
    (Block::Rede, "Rede"), (Block::Clima, "Clima"), (Block::Bateria, "Bateria"), (Block::Tarefas, "Gerenciador de Tarefas"), (Block::Desktop, "Mostrar área de trabalho"), (Block::Painel, "Painel do Glass Total"), (Block::Ajustes, "Configurações do WinRust")];
pub const SIZES: [&str; 4] = ["Pequeno", "Largo", "Grande", "Alto"];
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Tile { pub what: Block, /** posicao em SIZES */ pub size: u8 }
/// A central: um icone na barra que abre todos os widgets juntos.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Hub { pub tiles: Vec<Tile>, pub cols: u8, /** o lado de um bloco pequeno */ pub cell: f32, pub gap: f32, pub round: f32, /** o quanto o bloco se destaca do vidro */ pub tint: f32, /** o mesmo vidro da barra */ pub same: bool, pub skin: Skin, /** abre e muda de lugar com movimento */ pub motion: bool, /** arrasta os blocos sem apertar o botao de reorganizar */ pub free: bool,
    /** esquerda, centro e direita da barra antes de ir tudo para a central */ pub before: Option<[Vec<Module>; 3]> }
impl Default for Hub {
    fn default() -> Self {
        use Block::*;
        let tiles = [(Musica, 2), (Volume, 3), (Brilho, 3), (Calendario, 2), (Relogio, 1), (Cpu, 0), (Gpu, 0), (Ram, 0), (Foco, 0), (Conexoes, 1), (Copias, 1), (Painel, 0), (Ajustes, 0), (Bateria, 1)].map(|(what, size)| Tile { what, size }).to_vec();
        Hub { tiles, cols: 4, cell: 78.0, gap: 10.0, round: 22.0, tint: 0.1, same: true, skin: Skin { radius: 28.0, bg_opacity: 0.6, ..Default::default() }, motion: true, free: false, before: None }
    }
}
/// O modo foco: quanto dura, e o que muda enquanto corre.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Focus { /** o tempo que falta aparece na capsula */ pub pill: bool, /** segura os avisos, daqui e do Windows, ate acabar */ pub mute: bool, /** foco e pausa se alternam sozinhos */ pub cycle: bool, /** os minutos da pausa */ pub pause: u32, /** quantas vezes o foco se repete */ pub rounds: u32, pub minutes: u32, /** a barra fica so com o essencial */ pub quiet: bool, /** toca um som no fim */ pub sound: bool }
impl Default for Focus { fn default() -> Self { Focus { pill: true, mute: true, cycle: false, pause: 5, rounds: 4, minutes: 25, quiet: true, sound: true } } }
/// O historico da area de transferencia. Desligado ate a pessoa querer.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Shots { /** Windows + Alt + S */ pub key: bool, /** Windows + Alt + O: direto para copiar texto */ pub text: bool, /** vazio: Imagens\Capturas */ pub folder: String }
impl Default for Shots { fn default() -> Self { Shots { key: true, text: true, folder: String::new() } } }
#[derive(Clone, Copy, PartialEq, Debug, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct Cards { /** o que o app ja oferece ao Windows */ pub tasks: bool, /** os atalhos da pessoa e a mensagem rapida */ pub own: bool, /** os botoes da musica no tocador */ pub play: bool }
impl Default for Cards { fn default() -> Self { Cards { tasks: true, own: true, play: true } } }
/// Um atalho da pessoa em um app: um link, um arquivo ou, no WhatsApp, um telefone.
#[derive(Clone, PartialEq, Debug, Default, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct Own { pub name: String, pub to: String }
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Notices { pub on: bool, /** Windows + Alt + N */ pub key: bool }
impl Default for Notices { fn default() -> Self { Notices { on: false, key: true } } }
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Clips { pub on: bool, /** quantos guarda, fora os fixados */ pub max: u32, pub images: bool, /** ao escolher, ja cola */ pub paste: bool, /** Windows + Alt + V abre */ pub key: bool, /** os nao fixados tambem ficam depois de reiniciar, cifrados */ pub keep: bool, /** os nao fixados somem depois de tantos dias; 0: nunca */ pub days: u32 }
impl Default for Clips { fn default() -> Self { Clips { on: false, max: 30, images: true, paste: true, key: true, keep: false, days: 7 } } }
/// O que a barra faz com o mouse, alem do clique.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Handy { /** a roda em um app muda so o som dele */ pub wheel: bool, /** o botao direito no vazio da barra abre os ajustes rapidos, e nao o painel */ pub quick: bool, /** segurar um app em cima de outro junta os dois */ pub groups: bool, /** o aviso com o botao de desfazer */ pub undo: bool, /** o que os ajustes rapidos mostram, em ordem */ pub items: Vec<Quick>, /** o desenho do som de antes de desligar por eles */ pub wave: u8 }
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Quick { Temas, Fundo, Widgets, Som, Foco, Copias, Captura, Lugar, Tamanho }
pub const QUICKS: [(Quick, &str); 9] = [(Quick::Temas, "Temas"), (Quick::Fundo, "Fundo vivo"), (Quick::Widgets, "Widgets"), (Quick::Som, "Barra com som"), (Quick::Foco, "Modo foco"), (Quick::Copias, "Área de transferência"), (Quick::Captura, "Captura de tela"), (Quick::Lugar, "Lugar da barra"), (Quick::Tamanho, "Tamanho da barra")];
impl Default for Handy { fn default() -> Self { use Quick::*; Handy { wheel: true, quick: true, groups: true, undo: true, items: vec![Temas, Fundo, Widgets, Som, Foco, Lugar, Tamanho], wave: 1 } } }
/// Como a pessoa prefere ver os widgets da barra.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Way { Apart, Hub, Both }
/// O que sai da barra quando fica tudo na central. O relogio continua a vista.
const GOES: [Module; 10] = [Module::Brilho, Module::Data, Module::Cpu, Module::Ram, Module::Gpu, Module::Rede, Module::Volume, Module::Musica, Module::Bateria, Module::Clima];
impl Desk {
    pub fn way(&self) -> Way {
        let has = |f: &dyn Fn(&Module) -> bool| [&self.bar.left, &self.bar.center, &self.bar.right].iter().any(|l| l.iter().any(f));
        match (has(&|m| *m == Module::Central), has(&|m| GOES.contains(m))) { (false, _) => Way::Apart, (true, false) => Way::Hub, _ => Way::Both }
    }
    pub fn set_way(&mut self, w: Way) {
        if w == self.way() { return; }
        let b = &mut self.bar;
        if w != Way::Hub {
            // De volta como estava antes de ir tudo para a central.
            if let Some([l, c, r]) = self.hub.before.take() { (b.left, b.center, b.right) = (l, c, r); }
            else if ![&b.left, &b.center, &b.right].iter().any(|l| l.iter().any(|m| GOES.contains(m))) { b.right.splice(0..0, [Module::Musica, Module::Cpu, Module::Volume, Module::Data]); }
        } else { self.hub.before = Some([&b.left, &b.center, &b.right].map(|l| l.iter().copied().filter(|m| *m != Module::Central).collect())); }
        let has = [&b.left, &b.center, &b.right].iter().any(|l| l.contains(&Module::Central));
        for l in [&mut b.left, &mut b.center, &mut b.right] { l.retain(|m| match w { Way::Apart => *m != Module::Central, Way::Hub => !GOES.contains(m), Way::Both => true }); }
        if w != Way::Apart && !has { b.right.push(Module::Central); }
    }
    pub fn hub_skin(&self) -> &Skin { if self.hub.same { &self.bar.skin } else { &self.hub.skin } }
}

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub enum Kind { #[default] Relogio, Ponteiros, Calendario, Musica, Sistema, Notas, Clima, Tarefas, Contagem, Fotos, Letra }
pub const KINDS: [(Kind, &str); 11] = [(Kind::Letra, "Letra da música"), (Kind::Tarefas, "Tarefas"), (Kind::Contagem, "Contagem regressiva"), (Kind::Fotos, "Fotos"), (Kind::Relogio, "Relógio"), (Kind::Ponteiros, "Relógio de ponteiros"), (Kind::Calendario, "Calendário"), (Kind::Musica, "Música"),
    (Kind::Sistema, "CPU, GPU e memória"), (Kind::Notas, "Notas"), (Kind::Clima, "Clima")];
impl Kind {
    pub fn label(self) -> &'static str { crate::idioma::tr(KINDS.iter().find(|k| k.0 == self).unwrap().1) }
    pub fn size(self) -> (f32, f32) {
        match self { Kind::Relogio => (300.0, 130.0), Kind::Ponteiros => (190.0, 190.0), Kind::Calendario => (270.0, 260.0), Kind::Musica => (340.0, 120.0),
            Kind::Sistema => (300.0, 170.0), Kind::Notas => (260.0, 220.0), Kind::Clima => (300.0, 170.0), Kind::Tarefas => (270.0, 230.0), Kind::Contagem => (280.0, 140.0), Kind::Fotos => (320.0, 220.0), Kind::Letra => (340.0, 200.0) }
    }
}
/// Uma peca na area de trabalho. A posicao fica em estado.json, que o motor grava ao arrastar.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Piece { pub id: u32, pub kind: Kind, pub on: bool, pub scale: f32, pub wide: f32, pub tall: f32, pub text: String, pub text_size: f32, pub seconds: bool, /** contagem: ano, mes, dia, hora e minuto */ pub when: [u32; 5], /** fotos: a pasta, e de quantos em quantos segundos troca */ pub folder: String, pub every: u32, pub skin: Skin }
impl Default for Piece {
    fn default() -> Self { Piece { id: 0, kind: Kind::Relogio, on: true, scale: 1.0, wide: 1.0, tall: 1.0, text: String::new(), text_size: 15.0, seconds: false, when: [2027, 1, 1, 0, 0], folder: String::new(), every: 30, skin: Skin { radius: 24.0, ..Default::default() } } }
}
impl Piece { pub fn size(&self) -> (f32, f32) { let (w, h) = self.kind.size(); (w * self.wide.clamp(0.5, 3.0), h * self.tall.clamp(0.5, 3.0)) } }

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Desk { pub bar: Bar, /** monitores que fogem do padrao */ pub screens: Vec<Screen>, /** a barra de cada monitor ligado agora; None: sem barra */ #[serde(skip)] pub at: Vec<(isize, Option<Bar>)>, pub menu: Menu, pub peek: Peek, pub swap: Swap, pub osd: Osd, pub play: Play, pub wall: Wall, pub rec: Rec, pub hub: Hub, pub focus: Focus, pub clips: Clips, pub shots: Shots, /** o que entra no cartao do botao direito */ pub cards: Cards, pub handy: Handy, pub notices: Notices, pub zones: crate::areas::Zones, /** busca a letra da musica na internet */ pub lyrics: bool, pub pieces_on: bool, pub locked: bool, pub snap: u32, pub city: String, pub pieces: Vec<Piece> }
impl Default for Desk {
    fn default() -> Self {
        let p = |id, kind| Piece { id, kind, ..Default::default() };
        Desk { bar: Bar::default(), screens: Vec::new(), at: Vec::new(), menu: Menu::default(), peek: Peek::default(), swap: Swap::default(), osd: Osd::default(), play: Play::default(), wall: Wall::default(), rec: Rec::default(), hub: Hub::default(), focus: Focus::default(), clips: Clips::default(), shots: Shots::default(), cards: Cards::default(), handy: Handy::default(), notices: Notices::default(), zones: Default::default(), lyrics: false, pieces_on: false, locked: false, snap: 10, city: String::new(), pieces: vec![p(1, Kind::Relogio), p(2, Kind::Musica), p(3, Kind::Sistema)] }
    }
}
impl Desk {
    pub fn bar_at(&self, mon: isize) -> &Bar { self.at.iter().find(|a| a.0 == mon).and_then(|a| a.1.as_ref()).unwrap_or(&self.bar) }
    /// Todas as barras: a comum e as de cada monitor.
    pub fn bars_mut(&mut self) -> impl Iterator<Item = &mut Bar> { std::iter::once(&mut self.bar).chain(self.screens.iter_mut().map(|s| &mut s.bar)).chain(self.at.iter_mut().filter_map(|a| a.1.as_mut())) }
    /// Decide a barra de cada monitor: (alca, nome, se e o principal).
    pub fn settle(&mut self, mons: &[(isize, String, bool)]) {
        let of = |(m, name, first): &(isize, String, bool)| {
            let b = &self.bar;
            let bar = match self.screens.iter().find(|s| s.name == *name) {
                Some(s) if !s.on => None,
                Some(s) if s.own => Some(Bar { on: b.on, all_monitors: b.all_monitors, hide_original: b.hide_original, reserve: b.reserve, pill: b.pill, wave: b.wave, drag: b.drag, card: b.card, tray_open: b.tray_open, tucked: b.tucked, ..s.bar.clone() }),
                Some(_) => Some(b.clone()),
                None => (b.all_monitors || *first).then(|| b.clone()),
            };
            (*m, bar)
        };
        self.at = mons.iter().map(of).collect();
    }
    pub fn peek_skin(&self) -> &Skin { if self.peek.same { &self.bar.skin } else { &self.peek.skin } }
}
/// Um grupo de apps da barra.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Group { pub id: u32, pub name: String, pub apps: Vec<String> }
/// O que muda pelo mouse na tela: so o motor grava enquanto roda.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct State { pub pos: BTreeMap<u32, (i32, i32)>, pub pins: Vec<String>, /** os fixados do Windows ja foram trazidos, ou a barra ja tinha os dela */ pub brought: bool, /** apps juntos em um icone so; o lugar de cada um e o `grupos::token` dele em `pins` */ pub groups: Vec<Group>, /** programas atras da seta da bandeja */ pub tucked: Vec<String>, /** fixados no menu Iniciar */ pub start: Vec<String>, /** quantas vezes cada app foi aberto por ele */ pub used: BTreeMap<String, u32>, /** monitores escurecidos por cima, pelo nome */ pub dim: BTreeMap<String, f32>, /** os atalhos da pessoa em cada app. Ficam so neste PC */ pub links: BTreeMap<String, Vec<Own>> }

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Layer {
    pub on: bool,
    pub fps: u32,
    /// Some no monitor em que um app ocupa a tela toda (jogos, videos).
    pub pause_fullscreen: bool,
    pub maximized: bool,
    /// Menos quadros enquanto ninguem mexe no PC.
    pub rest: bool,
    pub pulse: Pulse,
    pub bar: Slot, pub active: Slot, pub others: Slot, pub terminal: Slot,
    pub apps: Vec<AppRule>,
}
/// Os efeitos acompanham o som do PC.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Pulse { pub on: bool, pub strength: f32, /** na barra, nos cartoes e nos widgets */ pub own: bool, /** nas janelas */ pub windows: bool }
impl Default for Pulse { fn default() -> Self { Pulse { on: false, strength: 0.6, own: true, windows: true } } }
impl Style {
    /// O estilo no meio de uma batida. A margem nao muda: a janela da camada fica do mesmo tamanho.
    pub fn beat(&self, b: f32) -> Style { Style { glow: (self.glow * (1.0 + 1.4 * b)).min(1.0), inner: if self.inner > 0.0 { (self.inner + 0.4 * b).min(1.0) } else { 0.0 }, border: self.border * (1.0 + 0.9 * b), border_opacity: (self.border_opacity * (1.0 + b)).min(1.0), ..self.clone() } }
}
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Slot { pub on: bool, pub style: Style }
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AppRule { pub exe: String, pub on: bool, pub style: Style }

pub const MODES: [&str; 6] = ["Parada", "Fluir", "Pulsar", "Cometa", "Ondas", "Trocar de cor"];

/// Medidas em pixels a 100%; forcas e opacidades de 0 a 1.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    pub colors: [Rgb; 4],
    pub border: f32, pub border_opacity: f32, pub mode: u8, pub speed: f32, pub repeat: u8,
    /// Menor que 0: acompanha a janela.
    pub radius: f32,
    /// 2 = arco comum; mais alto = cantos de "squircle".
    pub shape: f32,
    pub offset: f32,
    pub glow: f32, pub glow_size: f32, pub breathe: f32,
    pub inner: f32, pub inner_size: f32,
    pub bevel: f32, pub prism: f32,
    pub sheen: f32, pub sheen_width: f32, pub sheen_angle: f32, pub sheen_every: f32,
    pub mouse: f32, pub mouse_radius: f32, pub mouse_inside: f32, pub mouse_color: Rgb,
    pub liquid: f32, pub waves: u8,
    pub sparks: f32, pub grain: f32,
    pub tint: f32, pub tint_color: Rgb,
}

impl Default for Style { fn default() -> Self { preset("Aurora").unwrap() } }
impl Default for Layer {
    fn default() -> Self {
        let s = Style::default();
        let quiet = Style { glow: s.glow * 0.5, sheen: 0.0, sparks: 0.0, mouse_inside: 0.0, ..s.clone() };
        Layer { on: false, fps: 60, pause_fullscreen: true, maximized: false, rest: true, pulse: Pulse::default(), bar: Slot { on: true, style: s }, active: Slot { on: true, style: quiet.clone() },
            others: Slot { on: false, style: preset("Discreto").unwrap() }, terminal: Slot { on: true, style: quiet }, apps: Vec::new() }
    }
}
impl Style {
    /// Precisa ser redesenhado mesmo com tudo parado.
    pub fn animated(&self) -> bool {
        let moving = (self.border > 0.0 || self.glow > 0.0 || self.inner > 0.0) && self.mode != 0 && self.speed > 0.0;
        moving || (self.breathe > 0.0 && (self.glow > 0.0 || self.inner > 0.0)) || self.sheen > 0.0 || self.prism > 0.0 || self.liquid > 0.0 || self.sparks > 0.0
    }
    /// Quanto a camada passa da janela.
    pub fn margin(&self) -> f32 { (if self.glow > 0.0 || self.mouse > 0.0 { self.glow_size } else { 0.0 }) + self.liquid + self.offset.max(0.0) + if self.sparks > 0.0 { 8.0 } else { 0.0 } + 2.0 }
}

pub const PRESETS: [(&str, &str); 8] = [
    ("Aurora", "Verde, azul e violeta que fluem"),
    ("Neon Líquido", "Borda que ondula, rosa e ciano"),
    ("Prisma", "Arco-íris de vidro lapidado"),
    ("Cometa", "Um rastro de luz dá a volta"),
    ("Brasa", "Laranja que pulsa, com faíscas"),
    ("Gelo Vivo", "Branco azulado, relevo e reflexo"),
    ("Esmeralda", "Verde profundo em ondas"),
    ("Discreto", "Um fio de vidro, quase sem movimento"),
];

pub fn preset(name: &str) -> Option<Style> {
    let base = Style {
        colors: [c(0x3DF5B0), c(0x38A8FF), c(0x8B5CFF), c(0xE05CFF)], border: 2.0, border_opacity: 0.95, mode: 1, speed: 1.0, repeat: 1,
        radius: -1.0, shape: 2.0, offset: 0.0, glow: 0.45, glow_size: 22.0, breathe: 0.25, inner: 0.12, inner_size: 16.0, bevel: 0.35, prism: 0.0,
        sheen: 0.10, sheen_width: 60.0, sheen_angle: 20.0, sheen_every: 7.0, mouse: 0.8, mouse_radius: 130.0, mouse_inside: 0.08, mouse_color: c(0xFFFFFF),
        liquid: 0.0, waves: 6, sparks: 0.0, grain: 0.0, tint: 0.0, tint_color: c(0x101020),
    };
    Some(match name.to_lowercase().as_str() {
        "aurora" => base,
        "neon líquido" | "neon liquido" => Style { colors: [c(0xFF2E9A), c(0xA928FF), c(0x22E6FF), c(0xA928FF)], border: 3.0, glow: 0.7, glow_size: 30.0, liquid: 2.5, waves: 9, speed: 1.4, ..base },
        "prisma" => Style { colors: [c(0xFF6B6B), c(0xFFE66B), c(0x5CF2C0), c(0x7A8CFF)], border: 1.5, prism: 0.45, bevel: 0.8, glow: 0.25, sheen: 0.16, ..base },
        "cometa" => Style { colors: [c(0x5CE1FF), c(0xFFFFFF), c(0x5CE1FF), c(0x4A7DFF)], border: 2.5, mode: 3, speed: 1.2, glow: 0.8, glow_size: 26.0, breathe: 0.0, inner: 0.0, sheen: 0.0, ..base },
        "brasa" => Style { colors: [c(0xFF5A1F), c(0xFFB02E), c(0xFF2E2E), c(0xFFD36B)], mode: 2, speed: 0.8, glow: 0.6, glow_size: 28.0, sparks: 0.9, mouse_color: c(0xFFD9A0), sheen: 0.0, ..base },
        "gelo vivo" => Style { colors: [c(0xE8F6FF), c(0xA9DBFF), c(0xFFFFFF), c(0xC4D8FF)], border: 1.5, speed: 0.4, glow: 0.3, bevel: 0.9, sheen: 0.18, prism: 0.10, sparks: 0.3, ..base },
        "esmeralda" => Style { colors: [c(0x34E5A1), c(0x0FA36B), c(0xA8FFD8), c(0x12C9A0)], mode: 4, speed: 0.7, repeat: 2, mouse_color: c(0xD8FFEE), ..base },
        "discreto" => Style { colors: [c(0xFFFFFF), c(0xC9D2E8), c(0xFFFFFF), c(0xAEB9D6)], border: 1.0, border_opacity: 0.35, mode: 0, glow: 0.0, breathe: 0.0, inner: 0.0, sheen: 0.0, mouse: 0.5, mouse_inside: 0.0, ..base },
        _ => return None,
    })
}
/// O mesmo estilo em tudo que a camada cobre; os apps com visual proprio ficam como estao.
pub fn preset_all(name: &str, l: &mut Layer) -> bool {
    let Some(s) = preset(name) else { return false };
    let quiet = Style { glow: s.glow * 0.6, sheen: 0.0, mouse_inside: 0.0, ..s.clone() };
    l.bar.style = s;
    l.active.style = quiet.clone();
    l.terminal.style = quiet;
    true
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Terminal {
    pub enabled: bool, pub opacity: u8, pub blur: bool, pub mica: bool, pub tab_opacity: u8,
    pub bg: Rgb, pub fg: Rgb, pub cursor: Rgb, pub ansi: [Rgb; 16],
    pub font: String, pub font_size: u8, pub padding: u8, pub cursor_shape: String, pub scrollbar: bool, pub retro: bool,
    pub image: String, pub image_opacity: u8, pub image_fit: String, pub image_align: String,
    /// None = a cor do cursor.
    pub selection: Option<Rgb>, pub frame: Option<Rgb>,
    pub weight: String, pub line_height: f32, pub antialias: String, pub intense: String, pub contrast: bool, pub bell: String,
    pub unfocused: bool, pub unfocused_opacity: u8,
    pub tab_width: String, pub always_tabs: bool, pub launch: String, pub cols: u16, pub rows: u16,
    /// guid do perfil -> visual proprio.
    pub profiles: BTreeMap<String, TermProfile>,
}
impl Default for Terminal {
    fn default() -> Self {
        Terminal { enabled: true, opacity: 55, blur: true, mica: false, tab_opacity: 40, bg: c(0x15101F), fg: c(0xF3ECFF), cursor: c(0xA928FF),
            ansi: ANSI_DARK, font: "Cascadia Mono".into(), font_size: 12, padding: 14, cursor_shape: "bar".into(), scrollbar: false,
            retro: false, image: String::new(), image_opacity: 30, image_fit: "uniformToFill".into(), image_align: "center".into(),
            selection: None, frame: None, weight: "normal".into(), line_height: 1.2, antialias: "grayscale".into(), intense: "bright".into(),
            contrast: false, bell: "audible".into(), unfocused: false, unfocused_opacity: 40, tab_width: "equal".into(), always_tabs: true,
            launch: "default".into(), cols: 120, rows: 30, profiles: BTreeMap::new() }
    }
}
/// Um perfil do Windows Terminal com visual so dele.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct TermProfile {
    pub on: bool, pub opacity: u8, pub blur: bool, pub bg: Rgb, pub fg: Rgb, pub cursor: Rgb, pub tab: Option<Rgb>,
    pub font_size: u8, pub cursor_shape: String, pub retro: bool, pub image: String, pub image_opacity: u8,
}
impl TermProfile {
    pub fn of(t: &Terminal) -> Self {
        TermProfile { on: false, opacity: t.opacity, blur: t.blur, bg: t.bg, fg: t.fg, cursor: t.cursor, tab: None, font_size: t.font_size,
            cursor_shape: t.cursor_shape.clone(), retro: t.retro, image: t.image.clone(), image_opacity: t.image_opacity }
    }
}
impl Default for TermProfile { fn default() -> Self { Self::of(&Terminal::default()) } }

/// Nomes no Windows Terminal, na ordem de `Terminal::ansi`.
pub const ANSI_KEYS: [&str; 16] = ["black", "red", "green", "yellow", "blue", "purple", "cyan", "white", "brightBlack",
    "brightRed", "brightGreen", "brightYellow", "brightBlue", "brightPurple", "brightCyan", "brightWhite"];
pub const ANSI_LABELS: [&str; 8] = ["Preto", "Vermelho", "Verde", "Amarelo", "Azul", "Roxo", "Ciano", "Branco"];
const ANSI_DARK: [Rgb; 16] = [c(0x2A2D3A), c(0xFF6B81), c(0x5AF2A0), c(0xFFD166), c(0x6CA0FF), c(0xC792FF), c(0x5CE1E6), c(0xD8DCEB),
    c(0x7A8099), c(0xFF8FA0), c(0x86FFC0), c(0xFFE29A), c(0x9CC0FF), c(0xDDB8FF), c(0x96F3F6), c(0xFFFFFF)];

pub fn hex(c: Rgb) -> String { format!("{:02X}{:02X}{:02X}", c[0], c[1], c[2]) }
pub fn parse_hex(s: &str) -> Option<Rgb> {
    let s = s.trim().trim_start_matches('#');
    (s.len() == 6).then(|| u32::from_str_radix(s, 16).ok()).flatten().map(c)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_pessoa_escolhe_como_ver() {
        use Module::*;
        let mut d = Desk::default();
        (d.bar.left, d.bar.center, d.bar.right) = (vec![Inicio, Cpu], vec![Apps, Gpu], vec![Data, Relogio, Volume]);
        let old = d.bar.clone();
        assert_eq!(d.way(), Way::Apart);
        d.set_way(Way::Hub);
        assert_eq!((d.way(), &d.bar.left, &d.bar.center, &d.bar.right), (Way::Hub, &vec![Inicio], &vec![Apps], &vec![Relogio, Central]));
        d.set_way(Way::Apart);
        assert_eq!((d.way(), &d.bar), (Way::Apart, &old), "volta igual");
        d.set_way(Way::Both);
        assert_eq!((d.way(), &d.bar.right), (Way::Both, &vec![Data, Relogio, Volume, Central]));
        d.set_way(Way::Hub);
        d.set_way(Way::Both);
        assert_eq!((d.way(), &d.bar.left, &d.bar.right), (Way::Both, &vec![Inicio, Cpu], &vec![Data, Relogio, Volume, Central]));
        // Sem nada guardado, os itens comuns entram.
        (d.bar.left, d.bar.center, d.bar.right, d.hub.before) = (vec![], vec![Apps], vec![Central], None);
        d.set_way(Way::Apart);
        assert_eq!(d.bar.right, vec![Musica, Cpu, Volume, Data]);
    }
}
