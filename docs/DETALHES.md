# Pryssm Win (antes, Glass Total): detalhes em português

Mod em Rust que dá um visual de vidro ao WinRust, criado do zero, sem usar os ajustes prontos dele:

- **Camada viva**: efeitos em volta da barra do WinRust, das janelas e do terminal
- **Barra nova**: apps, bandeja, relógio, música, CPU e outros módulos, com desfoque
- **Bandeja**: um botão na barra abre os ícones em um cartão, que some ao clicar fora; no painel dá para deixá-los sempre à mostra
- **Menu Iniciar**: busca de apps, arquivos, contas e comandos (cada tipo pode ser desligado), apps fixados, mais usados e botões de energia, aberto pela barra nova
- **Prévias**: miniaturas vivas das janelas ao passar o mouse em um app da barra nova
- **Cartões e central**: cada item da barra abre os detalhes dele, ou um ícone só abre todos em blocos, com volume e brilho; dá para escolher como prefere. Na central, o botão pequeno embaixo reorganiza os blocos; use o botão direito para mudar o tamanho
- **Temas**: dez prontos, os seus salvos, cores tiradas de uma imagem, arquivo `.glasstotal` para mandar a alguém e troca de dia e de noite
- **Conexões**: a rede em uso, com velocidade e endereço; botões de Wi-Fi e Bluetooth quando o PC tem
- **Área de transferência**: textos e imagens copiados, com busca e itens fixados. Vem desligada, fica na memória e respeita o que os gerenciadores de senha marcam como privado; só o que for fixado vai para o disco, cifrado
- **Som, brilho e foco**: volume de cada app, troca de saída, brilho por monitor e um cronômetro que deixa a barra discreta
- **Widgets**: relógio, ponteiros, calendário, música, CPU/GPU/memória, notas, tarefas, contagem regressiva, fotos, letra da música e clima
- **Perfis por app**: tema, barra e efeitos próprios enquanto um programa está em uso
- **Barra por monitor**: cada tela com a sua, igual às outras ou nenhuma
- **Reação à música**: a luz da borda e um visual na barra acompanham o som do PC
- **Captura de tela** (Win+Alt+S): escolhe a parte ou a janela, marca por cima, copia ou salva
- **Copiar texto da tela** (Win+Alt+O): lê o que está escrito em uma imagem, neste PC
- **Gravar a tela** (Win+Alt+F começa e para): parte ou janela, em vídeo com o som do PC ou em GIF
- **Alt + Tab**: troca de janelas com miniaturas vivas, em grade, fila ou lista
- **Avisos na tela**: um cartão ao mudar o volume, o brilho ou a música; você escolhe lugar, tamanho e tempo
- **Música**: cartão com andamento, aleatório, repetir e volume só do tocador; cor tirada da capa; Win+Alt+P e Win+Alt+Page Up/Page Down
- **Cartão da semana** (desligado de fábrica): as músicas mais ouvidas, os apps mais usados, o tempo no PC e um perfil por regras fixas, em uma imagem de 1080 x 1920 em 4 cores. Conta e guarda só no PC (`semana.json`, últimas cinco semanas), com botão de apagar tudo e lista de apps que ficam de fora
- **Fundo vivo**: sete papéis de parede que se mexem, nas cores do tema ou da capa, em dois estilos. "Só o fundo" mostra a música em um tocador simples, se você quiser; o palco da música mostra o nome em 3D, artista e álbum girando em volta, um cartão de vidro com botões e o relógio. O videoclipe do Spotify pode tocar por trás, ao vivo, quando a música tem vídeo. O nome em destaque pode ser um texto seu, sempre ou só quando nada toca. Vem desligado
- **Modo jogo e economia na bateria** (desligados de fábrica, em Início): com um jogo aberto em qualquer monitor, ou fora da tomada, o fundo vivo, o movimento dos efeitos e a escuta do som param, e tudo volta sozinho depois. Você escolhe o que parar, o limite de quadros por segundo, a carga em que a economia começa e os programas que contam ou nunca contam como jogo. Com o fundo parado, o relógio e a música nova ainda aparecem nele, mas os botões do palco só respondem quando ele volta
- **Ajustes rápidos**: o botão direito em uma parte vazia da barra abre um cartão com temas, fundo vivo, widgets, som, foco, lugar e tamanho da barra. Você escolhe os botões e a ordem; desligado, o clique abre o painel
- **Som de cada app**: a roda do mouse no ícone de um app muda só o som dele
- **Grupos de apps**: segurar um app em cima de outro junta os dois em um ícone. O grupo tem nome, "Abrir todos", e um app sai quando é puxado para fora do cartão
- **Foco na barra recolhida**: o tempo que falta, com pausar, somar 5 minutos e parar. Os avisos esperam até o fim (também os do Windows, pelo Não incomodar), e foco e pausa podem se alternar sozinhos
- **Cópias**: filtros por tipo, guardar ao reiniciar (cifrado, só no PC; desligado de fábrica) e apagar sozinho depois de alguns dias o que não foi fixado
- **Desfazer**: um botão por 5 segundos na barra depois de desafixar um app, desfazer um grupo ou apagar uma cópia
- **Organizar janelas**: áreas desenhadas por você (arrastar com Shift, ou Win+Alt+1 a 9) e arranjos guardados. Vem desligado
- **Letra da música**: no widget ou na barra. Vem desligada
- **Notificações** (Win+Alt+N): os avisos dos programas em um cartão. Vêm desligadas
- **Windows Terminal**: vidro, cores, fonte e um visual por perfil
- **Atualizações**: instala sozinho, só avisa ou não procura. Só aceita versões assinadas por quem publica, preserva os ajustes e volta para a anterior se a nova não abrir
- **Painel**: menu em grupos com busca de ajustes, prévia viva, chaves de ligar e itens da barra de arrastar
- **Primeira abertura**: em uma instalação nova, quatro passos escolhem idioma, tema, barra e extras. Nada muda antes do fim, e dá para pular ou ver de novo
- **Relatar um problema**: a pessoa lê e muda o texto inteiro antes de enviar, copiar ou salvar

As cores do painel são fixas: nenhum tema muda elas, para a leitura continuar boa.

O painel e os textos na tela têm português e inglês ("Painel e idioma", no canto inferior esquerdo do painel; "Automático" segue o Windows). Os nomes na busca (Alt+Espaço) e as respostas da linha de comando seguem o mesmo idioma; as opções (`--ligar`...) são as mesmas nos dois.

## Comandos

- `glass-total.exe`: abre o painel (`--painel barra`, `menu` ou `widgets`: direto na página)
- `--ligar` / `--desligar`: a camada
- `--recortar`: captura a tela; `--recortar texto` copia o texto e `--recortar gravar` grava, ou para a gravação em curso
- `--barra ligar|desligar` e `--widgets ligar|desligar`
- `--estilo NOME`: Aurora, Neon Liquido, Prisma, Cometa, Brasa, Gelo Vivo, Esmeralda ou Discreto (na camada)
- `--perfil NOME`: carrega um perfil salvo no painel
- `--restaurar`: desliga tudo e volta o terminal e o WinRust ao original
- `--instalar` / `--desinstalar`: adiciona ou remove o mod (busca Alt+Espaço, "Pryssm Win")

## O que ele muda fora dele

- Windows Terminal: `settings.json`, com backup.
- Com a barra nova ligada, o WinRust fica em ocultar automaticamente (`autohide.txt`) e sem a miniatura na beirada (`shelf` em `glass.txt`). Os valores anteriores voltam ao desligar.
- Com o módulo Bandeja, o mod recebe os ícones dos programas e repassa tudo ao WinRust. No WinRust 0.9.0 isso dura menos de um segundo, quando a barra liga e depois que um programa novo abre: o desenho de um ícone pode ficar desatualizado, e nesse instante atalhos como Win+Tab podem falhar.
- Com uma janela maximizada, a barra vira uma cápsula fina e a janela usa a tela toda (dá para desligar em Barra nova, Lugar). Para recolher a barra quando a pessoa digita, o programa só sabe que alguma tecla foi usada, e não qual.
- Recolhida, a cápsula reage ao som do PC e mostra por um instante a música nova, o volume e o download que terminou. Cada coisa tem o seu ajuste: Barra nova (Recolhida, reagir ao som) e Avisos na tela. O som não é gravado, e do download só se lê o nome e o tamanho, na memória.
- Com a cápsula desligada: o WinRust 0.9.1 aceita reservar a faixa da barra, mas não muda a área da tela. Nesse caso o mod encurta as janelas maximizadas, e elas voltam quando a barra sai.
- Se a barra do WinRust não responder, os programas não ficam esperando por ela.
- Com um programa de administrador na frente, a tecla Windows chega só ao WinRust. O mod percebe o menu Iniciar dele e abre o seu no lugar; a barra do WinRust pode piscar por um instante.
- Com a barra nova ligada e ainda sem apps fixados, entram os que estavam fixados na barra do Windows. Isso acontece uma vez, e nada muda no Windows. Os que abrem com opções ganham uma cópia do atalho em `fixados`, na pasta de dados.
- O clima envia só o nome da cidade escolhida ao Open-Meteo. Sem cidade, nada sai do PC.
- A letra da música, quando ligada, envia o nome da música e do artista ao LRCLIB.
- As notificações são lidas do Windows e ficam só na memória. Fechar uma no cartão também a remove do Windows.
- Com as atualizações ligadas, o programa pede a lista de versões uma vez por dia, sem mandar nada sobre o PC ou a pessoa. O relato só sai quando ela clica em Enviar.
- O som do PC é medido na hora para o visual; só a gravação de tela com som guarda algo, no arquivo que você pediu. O microfone nunca é gravado.
- Com o Alt + Tab ligado, o comum do Windows não aparece, a não ser com um programa de administrador na frente: o Windows não entrega as teclas dele a outros programas.
- O fundo vivo é uma janela dentro da área de trabalho do WinRust, por cima do seu papel de parede. Ele não é trocado, e volta quando o fundo desliga.

## Código

- `src/atualiza.rs`: as versões novas; no alto do arquivo está o que toda versão futura precisa manter para a troca funcionar
- `src/relato.rs`: o texto do relato de problema
- `src/motor.rs`: roda em segundo plano (`--motor`), acompanha as janelas e desenha a camada
- `src/camada.hlsl` e `src/gpu.rs`: os efeitos de vidro
- `src/mesa.rs`: a barra e os widgets na tela (desfoque, cliques, arrastar, apps abertos)
- `src/capsula.rs`: quando a barra vira cápsula de vidro e quando abre de novo
- `src/novidades.rs`: o aviso e a página "O que há de novo", uma vez por atualização. Toda versão publicada precisa das suas linhas ali, com o passo a passo de cada função nova
- `src/onda.rs`: a cápsula reagindo ao som (onda, barrinhas ou pulso)
- `src/baixados.rs`: o aviso de download pronto, pela troca de nome que o navegador faz na pasta Downloads
- `src/bandeja.rs`: os ícones da bandeja
- `src/menu.rs`: a lista de apps, a busca e o teclado do menu Iniciar
- `src/busca.rs`: os arquivos e os comandos da busca; `src/conta.rs`: a calculadora
- `src/fixados.rs`: os apps que já estavam fixados na barra do Windows
- `src/guarda.rs`: mantém a barra do WinRust recolhida e faz a tecla Windows abrir o menu novo
- `src/previa.rs`: quando as prévias abrem e onde fica cada miniatura
- `src/icone.rs` e `build.rs`: o ícone do programa, desenhado em Rust e gravado no exe
- `src/desenho.rs`: o conteúdo da barra e dos widgets
- `src/dados.rs`: CPU, GPU, memória, rede, volume, música e clima
- `src/apply.rs`: Windows Terminal, backup e restauração
- `src/ui.rs`: as páginas do painel
- `src/painel.rs`: o painel novo: menu, busca, Início e a página da barra
- `src/guia.rs`: a primeira abertura
- `src/pincel.rs`: o desenho do painel novo: ícones, chaves e a área de trabalho em miniatura
- `src/campo.rs`: o campo de texto da busca do menu
- `src/central.rs`: a central de widgets, com os blocos em cada tamanho
- `src/brilho.rs`: o brilho de cada monitor (DDC/CI ou escurecendo a imagem) e da tela do notebook
- `src/som.rs`: volume de cada app e troca da saída de som
- `src/tema.rs`: os temas, o arquivo deles e a troca de dia e de noite
- `src/conexoes.rs`: rede, Wi-Fi e Bluetooth
- `src/copias.rs`: o histórico da área de transferência
- `src/regras.rs`: os perfis por app
- `src/pulso.rs`: as faixas do som para o visual
- `src/fotos.rs`: as fotos do widget
- `src/recorte.rs`: a captura de tela
- `src/areas.rs`: as áreas e os arranjos de janelas
- `src/letra.rs`: a letra da música
- `src/avisos.rs`: as notificações
- `src/troca.rs`: o Alt + Tab
- `src/sinal.rs`: os avisos de volume, brilho e música
- `src/musica.rs`: a música na barra e o cartão dela
- `src/leitura.rs`: o texto das imagens
- `src/gravar.rs`: a gravação em vídeo e GIF
- `src/fundo.rs` e `src/fundo.hlsl`: o fundo vivo, em um processo só dele
- `src/teclas.rs`: os atalhos com Win+Alt
- `src/foco.rs`: o cronômetro do modo foco e a barra discreta
- `src/figuras.rs`: lê os ícones dos apps em segundo plano
- `src/unica.rs`: uma janela só do painel
- `src/idioma.rs`: a tradução para o inglês; o texto em português do código é a chave

Compilar: `cargo build --release`. Se o linker der erro LNK1104, o caminho da pasta é longo demais: defina `CARGO_TARGET_DIR` com um caminho curto.
Para testar sem tocar na sua configuração, defina `GLASS_TOTAL_ROOT` com uma pasta que tenha `winrust\` e `settings.json`.

## Créditos

As letras do palco da música partem da base do View Bar, de jefimdev: a letra arredondada e engordada, e os efeitos Cromado, Neon e Chama. O vidro líquido e a forma inflada são daqui.

## App para o Windows comum

O mesmo código gera um segundo programa, `glass-total-app.exe`, para quem não usa o WinRust:

```
cargo build --release --features solo --bin glass-total-app
```

- Nome, pasta (`%LOCALAPPDATA%\Programs\Glass Total`) e configuração (`%APPDATA%\Glass Total`) próprios. Na primeira instalação, copia os ajustes e perfis do mod, se existirem.
- Aberto de fora da pasta dele, oferece instalar: entra no menu Iniciar, na lista de apps do Windows e abre com a sessão, por uma tarefa agendada só da pessoa (a lista comum de inicialização do Windows espera o PC ficar ocioso; ela fica de reserva se a tarefa não for permitida). Não pede administrador. A hora de cada etapa da abertura fica em `%APPDATA%\Glass Total\abertura.txt`.
- Com a barra nova ligada, a barra do Windows fica escondida. Um processo à parte (`--vigia`) a devolve se o app parar de repente.
- Não abre com o WinRust em uso: os dois brigariam pela barra e pela bandeja.
- O que muda entre os dois programas fica em `src/casa.rs`.

## Se algo quebrar

- Um arquivo de ajustes estragado não impede de abrir: o que ainda serve é aproveitado, e o original fica ao lado como `config.com-erro.json` (ou `estado.com-erro.json`). `config.anterior.json` é a segunda cópia, gravada junto a cada mudança.
- Se a placa de vídeo cair ou o driver for atualizado, a barra original volta e o programa tenta de novo por alguns minutos.
- `erros.txt`, na pasta de dados, diz em que linha do código o programa quebrou. Nenhum texto da pessoa vai para lá.

**Testado em um Windows 11 com o Explorer (0.18.1), em máquina virtual:** instalar, barra, bandeja, menu, faixa da tela, fundo vivo, Explorer reiniciado, app derrubado e desinstalar. Falta conferir com placa de vídeo, com dois monitores e no Windows 10.

Sem OpenGL 2 (PC sem driver de vídeo), o painel desenha pelo DirectX.
