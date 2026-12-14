// Tela do River Launcher, desenhada direto pelo programa (egui), sem navegador por dentro.
//
// Por que existe: a tela antiga era uma pagina HTML dentro do WebView2 da Microsoft. Em PC sem o WebView2
// o launcher nem abria, e ele expunha que a tela era web. Aqui tudo e nativo: um .exe so, sem componente
// externo, mais leve. A logica (login, anticheat, download, banimento) e a mesma de antes, em main.rs;
// este arquivo so desenha e decide o que fazer em cada clique, como o app.js fazia.

use super::*;
use eframe::egui;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Sense, Stroke, StrokeKind};
use std::collections::HashSet;
use std::sync::{Arc, OnceLock};

// ---------------------------------------------------------------- cores e medidas (as mesmas do site)
const BG: Color32 = Color32::from_rgb(8, 7, 10);
const BG2: Color32 = Color32::from_rgb(13, 11, 16);
const PANEL: Color32 = Color32::from_rgb(17, 14, 20);
const PANEL2: Color32 = Color32::from_rgb(23, 19, 27);
const FG: Color32 = Color32::from_rgb(243, 239, 242);
const MUTED: Color32 = Color32::from_rgb(143, 135, 145);
const ACCENT: Color32 = Color32::from_rgb(255, 0, 110);
const ACCENT2: Color32 = Color32::from_rgb(255, 77, 152);
const ERRO: Color32 = Color32::from_rgb(255, 143, 176);
const TEXTO2: Color32 = Color32::from_rgb(207, 200, 209);
const LARGURA: f32 = 1100.0;
const ALTURA: f32 = 660.0;
const BORDAO: &str = "River Battle, seu novo Battle Royale";

fn linha() -> Color32 {
    Color32::from_white_alpha(20)
}
fn linha2() -> Color32 {
    Color32::from_white_alpha(36)
}
fn preto(a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(8, 7, 10, (a * 255.0) as u8)
}

// ---------------------------------------------------------------- estado compartilhado
#[derive(Clone, Default)]
struct Conta {
    id: i64,
    nome: String,
    avatar: String,
}

#[derive(Clone, PartialEq)]
enum Aba {
    Jogo,
    Audio,
    Launcher,
    Admin,
}

#[derive(Clone)]
enum Pergunta {
    Manutencao,
    Senha,
}

#[derive(Default, Clone)]
struct Tela {
    versao: String,
    cliente: Option<String>,
    pasta_cliente: String,
    pasta_launcher: String,
    gta: Option<String>,
    logado: bool,
    site: Option<Value>,
    sem_site: bool,
    conta: Option<Conta>,
    jogando: bool,
    entrando: Option<(String, Instant)>,
    abrindo: bool,
    alerta: bool,
    baixando: Option<(String, u64, u64)>,
    requer_senha: bool,
    admin: bool,
    manutencao: bool,
    senha_srv: String,
    banido: Option<Value>,
    aviso: Option<(String, bool)>,
    atualizando_launcher: bool,
    launcher_alterado: bool,
    endereco_teste: String,
    // fases da tela
    carregado: Option<Instant>,
    instalar: bool,
    instalando: bool,
    inst_msg: Option<(String, bool)>,
    desinstalar: bool,
    desinstalando: bool,
    des_msg: Option<(String, bool)>,
    painel: bool,
    aba: Option<Aba>,
    pergunta: Option<Pergunta>,
    // configuracoes do jogo (formulario)
    cj: Option<ConfigJogo>,
    cj_msg: (String, u8),
    // anticheat
    ac_vistos: HashSet<String>,
    ac_logado: bool,
    ac_varrendo: bool,
    ultima_varredura: Option<Instant>,
    // foto do Discord (bytes ja decodificados; a textura nasce na thread da tela)
    avatar_rgba: Option<(String, Vec<u8>, [usize; 2])>,
    ultima_presenca: String,
}

#[derive(Clone)]
struct ConfigJogo {
    nick: String,
    tela: usize,
    fps: String,
    fov: f32,
    volumes: [f32; 5],
}

const VOLUMES: [(&str, &str); 5] = [
    ("mastervolume", "Volume geral"),
    ("sfxvolume", "Efeitos do jogo"),
    ("mtavolume", "Sons do servidor"),
    ("radiovolume", "Rádio"),
    ("voicevolume", "Voz dos jogadores"),
];
const FPS: [&str; 8] = ["60", "75", "100", "120", "144", "165", "240", "0"];
const MODOS: [&str; 3] = ["Tela cheia", "Tela cheia sem borda", "Janela"];

static ESTADO: OnceLock<&'static Estado> = OnceLock::new();
static TELA: OnceLock<Arc<Mutex<Tela>>> = OnceLock::new();
static CTX: OnceLock<egui::Context> = OnceLock::new();
static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();

fn est() -> &'static Estado {
    ESTADO.get().expect("estado")
}
fn com<R>(f: impl FnOnce(&mut Tela) -> R) -> R {
    let r = f(&mut TELA.get().expect("tela").lock().unwrap());
    redesenhar();
    r
}
fn redesenhar() {
    if let Some(c) = CTX.get() {
        c.request_repaint();
    }
}
fn tarefa<F: std::future::Future<Output = ()> + Send + 'static>(f: F) {
    RT.get().expect("runtime").spawn(f);
}
fn aviso(texto: &str, erro: bool) {
    com(|t| t.aviso = if texto.is_empty() { None } else { Some((texto.to_string(), erro)) });
}

// Chamados pelo main.rs durante o download e a atualizacao do proprio launcher
pub fn progresso(fase: &str, baixado: u64, total: u64) {
    com(|t| {
        if t.baixando.is_some() {
            t.baixando = Some((fase.to_string(), baixado, total));
        }
    });
}
pub fn atualizando_launcher() {
    com(|t| {
        t.atualizando_launcher = true;
        t.aviso = Some(("Atualizando o launcher. Não feche, ele reabre sozinho".into(), false));
    });
}

// ---------------------------------------------------------------- regras da tela (iguais ao app.js antigo)
fn versao_menor(a: &str, b: &str) -> bool {
    let x: Vec<u64> = a.split('.').map(|n| n.parse().unwrap_or(0)).collect();
    let y: Vec<u64> = b.split('.').map(|n| n.parse().unwrap_or(0)).collect();
    for i in 0..3 {
        let (p, q) = (x.get(i).copied().unwrap_or(0), y.get(i).copied().unwrap_or(0));
        if p != q {
            return p < q;
        }
    }
    false
}

fn traduzir_erro(texto: &str) -> String {
    let t = texto.trim();
    let b = t.to_lowercase();
    if b.contains("entrada cancelada") {
        return "Você cancelou a senha do servidor".into();
    }
    if b.contains("incorrect password") || b.contains("senha incorreta") {
        return "Senha do servidor incorreta".into();
    }
    if b.contains("currently full") || b.contains("cheio") {
        return "O servidor está cheio, tente de novo".into();
    }
    if b.contains("launcher foi fechado") {
        return "O launcher foi fechado, você saiu do servidor".into();
    }
    if b.contains("timed out") {
        return "O servidor não respondeu a tempo".into();
    }
    if b.contains("connection") && b.contains("lost") {
        return "A conexão com o servidor caiu".into();
    }
    if b.contains("banned") {
        return "Você está banido do servidor".into();
    }
    let semprefixo = t.trim_start_matches(|c: char| c.is_alphabetic()).trim_start_matches(':').trim();
    if b.starts_with("disconnected") || b.starts_with("desconectado") {
        if !semprefixo.is_empty() {
            return semprefixo.to_string();
        }
    }
    if t.is_empty() { "O jogo fechou com um erro".into() } else { t.to_string() }
}

#[derive(Clone, Copy, PartialEq)]
enum Acao {
    Nada,
    AtualizarLauncher,
    Entrar,
    Baixar,
    Jogar,
}

fn acao(t: &Tela) -> (String, Acao) {
    let s = t.site.as_ref();
    let campo = |k: &str| s.and_then(|v| v.get(k));
    if t.atualizando_launcher {
        return ("Atualizando".into(), Acao::Nada);
    }
    if let Some(m) = campo("versaoMinima").and_then(|v| v.as_str()) {
        if versao_menor(&t.versao, m) {
            return ("Atualizar o launcher".into(), Acao::AtualizarLauncher);
        }
    }
    if t.entrando.is_some() {
        return ("Aguardando".into(), Acao::Nada);
    }
    let sem_rotas = campo("semRotas").and_then(|v| v.as_bool()).unwrap_or(false);
    if !t.logado && !sem_rotas {
        return ("Entrar com Discord".into(), Acao::Entrar);
    }
    if let Some((fase, b, total)) = &t.baixando {
        if fase == "instalando" {
            return ("Instalando".into(), Acao::Nada);
        }
        let p = if *total > 0 { b * 100 / total } else { 0 };
        return (format!("Baixando {p}%"), Acao::Nada);
    }
    if t.sem_site {
        return ("Sem conexão".into(), Acao::Nada);
    }
    let remoto = campo("clienteVersao").and_then(|v| v.as_str()).map(|v| v.to_string());
    match (&t.cliente, &remoto) {
        (None, Some(_)) => return ("Baixar o jogo".into(), Acao::Baixar),
        (None, None) => return ("Em breve".into(), Acao::Nada),
        (Some(c), Some(r)) if c != r => return ("Atualizar o jogo".into(), Acao::Baixar),
        _ => {}
    }
    if t.manutencao && !t.admin {
        return ("Em manutenção".into(), Acao::Nada);
    }
    if t.jogando {
        return ("Jogando".into(), Acao::Nada);
    }
    if t.abrindo {
        return ("Abrindo".into(), Acao::Nada);
    }
    ("Jogar".into(), Acao::Jogar)
}

// ---------------------------------------------------------------- fluxos (o que o app.js fazia)
fn presenca_tela() {
    let (detalhes, situacao) = com(|t| {
        let detalhes = if t.jogando { "Jogando River Battle" } else if t.baixando.is_some() { "Baixando o jogo" } else { "No launcher" };
        let online = t.site.as_ref().and_then(|s| s.get("online")).and_then(|v| v.as_i64()).unwrap_or(0);
        let sem_rotas = t.site.as_ref().and_then(|s| s.get("semRotas")).and_then(|v| v.as_bool()).unwrap_or(false);
        let situacao = if !sem_rotas && online > 0 { format!("{} jogando agora", milhar(online)) } else { "Battle Royale em San Andreas".into() };
        (detalhes.to_string(), situacao)
    });
    let chave = format!("{detalhes}|{situacao}");
    let mudou = com(|t| {
        if t.ultima_presenca == chave {
            false
        } else {
            t.ultima_presenca = chave.clone();
            true
        }
    });
    if mudou {
        presenca(est(), detalhes, situacao);
    }
}

fn milhar(n: i64) -> String {
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

async fn logar(tipo: &str, detalhe: Option<String>) {
    let _ = log_evento(est(), tipo.to_string(), detalhe, None, None).await;
}

fn mostrar_banido(b: Option<&Value>) -> bool {
    let Some(b) = b.filter(|b| b.is_object()) else { return false };
    let b = b.clone();
    // banido com o jogo aberto: o jogo fecha na hora
    if com(|t| t.jogando || t.abrindo) {
        anticheat_derrubar();
    }
    com(|t| {
        t.banido = Some(b);
        t.jogando = false;
        t.entrando = None;
        t.logado = false;
        t.abrindo = false;
        t.painel = false;
    });
    presenca(est(), "River Battle".into(), "No launcher".into());
    true
}

async fn buscar_site() {
    match config_site(est()).await {
        Ok(v) => com(|t| {
            t.requer_senha = v.get("requerSenha").and_then(|x| x.as_bool()).unwrap_or(false);
            t.manutencao = v.get("manutencao").and_then(|x| x.as_bool()).unwrap_or(false);
            t.site = Some(v);
            t.sem_site = false;
        }),
        Err(_) => com(|t| t.sem_site = true),
    }
    presenca_tela();
}

async fn pulso_tela() {
    com(|t| t.ultima_presenca.clear());
    if let Some(erro) = erro_do_jogo(est()) {
        com(|t| {
            t.abrindo = false;
            t.aviso = Some((traduzir_erro(&erro), true));
        });
    }
    if com(|t| t.banido.is_some()) {
        return;
    }
    match pulso(est()).await {
        Ok(r) => {
            if mostrar_banido(r.get("banido")) {
                return;
            }
            if r.get("deslogado").and_then(|v| v.as_bool()).unwrap_or(false) {
                com(|t| {
                    t.jogando = r.get("jogando").and_then(|v| v.as_bool()).unwrap_or(false);
                    if t.logado {
                        let motivo = r.get("motivo").and_then(|v| v.as_str()).unwrap_or("");
                        let msg = if motivo.to_lowercase().contains("banid") { motivo.to_string() } else { "Sua sessão acabou, entre de novo com o Discord".to_string() };
                        t.aviso = Some((msg, true));
                    }
                    t.logado = false;
                    t.conta = None;
                });
            } else {
                com(|t| {
                    t.sem_site = false;
                    t.logado = true;
                    if let Some(c) = r.get("conta").filter(|c| c.is_object()) {
                        t.conta = Some(Conta {
                            id: c.get("id").and_then(|v| v.as_i64()).unwrap_or(0),
                            nome: c.get("nome").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                            avatar: c.get("avatar").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                        });
                    }
                    t.jogando = r.get("jogando").and_then(|v| v.as_bool()).unwrap_or(false);
                    if t.jogando {
                        t.abrindo = false;
                    }
                    let alerta = r.get("alerta").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    t.alerta = !alerta.is_empty();
                    if let Some(a) = r.get("admin").and_then(|v| v.as_bool()) {
                        t.admin = a;
                    }
                    if let Some(m) = r.get("manutencao").and_then(|v| v.as_bool()) {
                        t.manutencao = m;
                    }
                    if let (Some(site), Some(n)) = (t.site.as_mut(), r.get("online").and_then(|v| v.as_i64())) {
                        site["online"] = json!(n);
                    }
                    if t.alerta {
                        t.aviso = Some((format!("Feche os programas proibidos antes de jogar: {alerta}"), true));
                    } else if t.aviso.as_ref().map(|a| a.1).unwrap_or(false) {
                        t.aviso = None;
                    }
                });
                carregar_avatar();
            }
        }
        Err(_) => com(|t| t.sem_site = true),
    }
    presenca_tela();
}

// Foto do Discord da conta: baixa uma vez e decodifica fora da thread da tela
fn carregar_avatar() {
    let Some(url) = com(|t| t.conta.as_ref().map(|c| c.avatar.clone()).filter(|u| u.starts_with("https://cdn.discordapp.com/"))) else { return };
    if com(|t| t.avatar_rgba.as_ref().map(|a| a.0 == url).unwrap_or(false)) {
        return;
    }
    com(|t| t.avatar_rgba = Some((url.clone(), Vec::new(), [0, 0])));
    tarefa(async move {
        let Ok(r) = est().http.get(&url).send().await else { return };
        let Ok(bytes) = r.bytes().await else { return };
        if let Ok(img) = image::load_from_memory(&bytes) {
            let img = img.resize_to_fill(64, 64, image::imageops::FilterType::Triangle).to_rgba8();
            let (w, h) = (img.width() as usize, img.height() as usize);
            com(|t| t.avatar_rgba = Some((url, img.into_raw(), [w, h])));
        }
    });
}

async fn entrar_tela() {
    match entrar(est()).await {
        Ok(r) => {
            if mostrar_banido(r.get("banido")) {
                return;
            }
            let codigo = r.get("codigo").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let segredo = r.get("segredo").and_then(|v| v.as_str()).unwrap_or("").to_string();
            com(|t| {
                t.aviso = Some((format!("Confirme no navegador que abriu. O código desta vez é {codigo}"), false));
                t.entrando = Some((segredo, Instant::now() + Duration::from_secs(600)));
            });
            loop {
                tokio::time::sleep(Duration::from_millis(2500)).await;
                let Some((segredo, ate)) = com(|t| t.entrando.clone()) else { return };
                if Instant::now() > ate {
                    com(|t| {
                        t.entrando = None;
                        t.aviso = Some(("O tempo para confirmar acabou, tente de novo".into(), true));
                    });
                    return;
                }
                match conferir_entrada(est(), segredo).await {
                    Ok(r) => {
                        if mostrar_banido(r.get("banido")) {
                            return;
                        }
                        if r.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
                            com(|t| {
                                t.entrando = None;
                                t.logado = true;
                                t.aviso = None;
                            });
                            pulso_tela().await;
                            return;
                        }
                    }
                    Err(e) => {
                        com(|t| {
                            t.entrando = None;
                            t.aviso = Some((e, true));
                        });
                        return;
                    }
                }
            }
        }
        Err(e) => aviso(&e, true),
    }
}

async fn baixar_tela() {
    let tamanho = com(|t| t.site.as_ref().and_then(|s| s.get("clienteTamanho")).and_then(|v| v.as_u64()).unwrap_or(0));
    com(|t| {
        t.baixando = Some(("baixando".into(), 0, tamanho));
        t.aviso = Some((
            if tamanho > 0 { format!("Baixando o River Battle, {}. Não feche o launcher", tamanho_txt(tamanho)) } else { "Baixando o River Battle. Não feche o launcher".into() },
            false,
        ));
    });
    presenca_tela();
    match cliente_atualizar(est()).await {
        Ok(v) => com(|t| {
            t.cliente = Some(v);
            t.aviso = None;
        }),
        Err(e) => aviso(&e, true),
    }
    com(|t| t.baixando = None);
    presenca_tela();
}

fn tamanho_txt(b: u64) -> String {
    if b >= 1_073_741_824 {
        format!("{:.1} GB", b as f64 / 1_073_741_824.0).replace('.', ",")
    } else {
        format!("{} MB", (b as f64 / 1_048_576.0).round().max(1.0) as u64)
    }
}

// Varre e manda cada achado novo ao site como deteccao padronizada. O primeiro leva o print.
// Devolve o primeiro achado forte (o launcher fecha o jogo) e se o site baniu.
async fn anticheat_varrer_tela() -> (Option<String>, bool) {
    let achados = anticheat_varrer(est()).await.unwrap_or_default();
    let novos: Vec<anticheat::Achado> = com(|t| achados.iter().filter(|a| t.ac_vistos.insert(a.texto.clone())).cloned().collect());
    let forte = achados.iter().find(|a| a.forte).map(|a| a.texto.clone());
    for (i, a) in novos.iter().take(4).enumerate() {
        let det = Deteccao { categoria: a.categoria.into(), severidade: a.severidade.into(), confianca: a.confianca, modulo: a.modulo.into(), bloqueou: a.forte };
        let r = log_evento(est(), if a.forte { "anticheat_pegou" } else { "anticheat_suspeita" }.into(), Some(a.texto.clone()), Some(i == 0), Some(det)).await;
        if let Ok(v) = r {
            if mostrar_banido(v.get("banido")) {
                return (Some(a.texto.clone()), true);
            }
        }
    }
    (forte, false)
}

async fn jogar_tela() {
    if com(|t| t.banido.is_some()) {
        return;
    }
    com(|t| t.abrindo = true);
    let resultado: Result<(), String> = async {
        pulso_tela().await;
        if com(|t| t.alerta || t.banido.is_some()) {
            return Ok(());
        }
        if com(|t| t.launcher_alterado) {
            return Err("Este River Launcher foi alterado. Baixe de novo em jogueriver.pro/launcher".into());
        }
        // Anticheat antes de abrir: com trapaca aberta, o jogo nem abre
        let (forte, banido) = anticheat_varrer_tela().await;
        if banido {
            return Ok(());
        }
        if let Some(f) = forte {
            let curto = f.split_once(':').map(|(_, r)| r.trim().to_string()).unwrap_or(f);
            return Err(format!("Feche isto para jogar: {curto}"));
        }
        // Senha do servidor: o launcher nao pede. Se o servidor estiver com senha, o proprio jogo pede,
        // numa caixa no estilo do River. O launcher so cuida do modo manutencao.
        let (endereco, nome) = com(|t| (t.site.as_ref().and_then(|s| s.get("endereco")).and_then(|v| v.as_str()).map(|s| s.to_string()), t.conta.as_ref().map(|c| c.nome.clone())));
        let senha: Option<String> = None;
        // No jogo, o nome que aparece (e que busca a foto do Discord) e o da conta do River
        if let Some(n) = nome.filter(|n| !n.is_empty()) {
            let mut v = std::collections::HashMap::new();
            v.insert("nick".to_string(), n);
            let _ = config_jogo_gravar(est(), v);
        }
        jogar(est(), endereco.clone(), senha)?;
        logar("jogo_aberto", endereco).await;
        Ok(())
    }
    .await;
    if let Err(e) = resultado {
        com(|t| {
            t.aviso = Some((e, true));
            t.abrindo = false;
        });
        return;
    }
    // Confere com frequencia enquanto o jogo abre (desiste em 60 s)
    for _ in 0..20 {
        tokio::time::sleep(Duration::from_secs(3)).await;
        pulso_tela().await;
        if com(|t| t.jogando || !t.abrindo) {
            break;
        }
    }
    com(|t| t.abrindo = false);
}

async fn fim_de_jogo(motivo: String) {
    if com(|t| t.ac_logado) {
        logar("jogo_fechado", Some(motivo)).await;
    }
    com(|t| {
        t.ac_logado = false;
        t.ac_vistos.clear();
        t.ac_varrendo = false;
        t.jogando = false;
        t.abrindo = false;
    });
    presenca_tela();
}

// Vigia de 2 s: erro deixado pelo jogo, jogo fechado e varredura do anticheat a cada 8 s
async fn vigia() {
    loop {
        tokio::time::sleep(Duration::from_secs(2)).await;
        if com(|t| t.banido.is_some() || (!t.jogando && !t.abrindo)) {
            continue;
        }
        if let Some(erro) = erro_do_jogo(est()) {
            let msg = traduzir_erro(&erro);
            aviso(&msg, true);
            if !com(|t| t.ac_logado) {
                logar("jogo_fechado", Some(msg.clone())).await;
            }
            fim_de_jogo(msg).await;
            continue;
        }
        if !com(|t| t.jogando) {
            continue;
        }
        if !com(|t| std::mem::replace(&mut t.ac_logado, true)) {
            // a primeira varredura espera o jogo terminar de abrir (abrir o jogo e a hora mais pesada)
            com(|t| t.ultima_varredura = Some(Instant::now()));
            logar("anticheat_ativo", None).await;
        }
        if !jogo_esta_aberto() {
            fim_de_jogo("fechou normalmente".into()).await;
            continue;
        }
        let vez = com(|t| {
            let ok = !t.ac_varrendo && t.ultima_varredura.map(|u| u.elapsed() >= Duration::from_secs(20)).unwrap_or(true);
            if ok {
                t.ac_varrendo = true;
                t.ultima_varredura = Some(Instant::now());
            }
            ok
        });
        if vez {
            let (forte, banido) = anticheat_varrer_tela().await;
            if let Some(f) = forte {
                anticheat_derrubar();
                if !banido {
                    aviso(&format!("O anticheat fechou o jogo: {f}"), true);
                }
                fim_de_jogo(format!("anticheat: {f}")).await;
            }
            com(|t| t.ac_varrendo = false);
        }
    }
}

async fn inicio() {
    let e = estado_inicial(est());
    let s = |k: &str| e.get(k).and_then(|v| v.as_str()).map(|v| v.to_string());
    com(|t| {
        t.versao = s("versao").unwrap_or_default();
        t.cliente = s("cliente");
        t.pasta_cliente = s("pastaCliente").unwrap_or_default();
        t.pasta_launcher = s("pastaLauncher").unwrap_or_default();
        t.gta = s("gta");
        t.logado = e.get("logado").and_then(|v| v.as_bool()).unwrap_or(false);
        t.endereco_teste = s("enderecoTeste").unwrap_or_default();
        t.desinstalar = e.get("desinstalar").and_then(|v| v.as_bool()).unwrap_or(false);
        t.instalar = !t.desinstalar && e.get("instalado").and_then(|v| v.as_bool()) == Some(false);
    });
    if com(|t| t.desinstalar || t.instalar) {
        com(|t| t.carregado = Some(Instant::now()));
        return;
    }
    // Versao nova do launcher publicada? Baixa, troca e reabre sozinho
    if launcher_atualizar(est()).await.unwrap_or(false) {
        return;
    }
    buscar_site().await;
    // So segue com internet: tenta de 5 em 5 s (o botao do aviso tenta na hora). Sem internet a tela de
    // carregamento sai para mostrar o aviso
    if com(|t| t.sem_site) {
        com(|t| t.carregado = Some(Instant::now()));
    }
    while com(|t| t.sem_site) {
        tokio::time::sleep(Duration::from_secs(5)).await;
        buscar_site().await;
    }
    // PC banido ve a tela de banido antes de qualquer login
    if let Ok(v) = situacao_pc(est()).await {
        if mostrar_banido(v.get("banido")) {
            com(|t| { t.carregado.get_or_insert(Instant::now()); });
            return;
        }
    }
    pulso_tela().await;
    // A tela "Carregando launcher" so sai com a conta pronta: nome, ID e a foto do Discord (espera a foto ate 4 s)
    for _ in 0..40 {
        let pronta = com(|t| t.conta.is_none() || t.avatar_rgba.as_ref().map(|a| !a.1.is_empty()).unwrap_or(true));
        if pronta {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    com(|t| { t.carregado.get_or_insert(Instant::now()); });
    if com(|t| t.banido.is_some()) {
        return;
    }
    logar("launcher_aberto", None).await;
    // O proprio launcher confere se o .exe e o publicado; alterado nao abre o jogo
    tarefa(async {
        if let Ok(Some(motivo)) = launcher_conferir(est()).await {
            com(|t| t.launcher_alterado = true);
            let det = Deteccao { categoria: "integridade".into(), severidade: "CRITICAL".into(), confianca: 90, modulo: "launcher".into(), bloqueou: true };
            let _ = log_evento(est(), "launcher_alterado".into(), Some(motivo), Some(false), Some(det)).await;
        }
    });
    tarefa(async {
        // Conferencia com o site (inclui banimento): a cada 10 s com o jogo aberto, 30 s fora dele.
        // Banido no painel = o launcher mostra a tela de banido e fecha o jogo sozinho
        loop {
            let espera = if com(|t| t.jogando || t.abrindo) { 10 } else { 30 };
            tokio::time::sleep(Duration::from_secs(espera)).await;
            pulso_tela().await;
        }
    });
    tarefa(async {
        loop {
            tokio::time::sleep(Duration::from_secs(120)).await;
            buscar_site().await;
        }
    });
    tarefa(vigia());
}

async fn fechar_tudo() {
    let jogando = com(|t| t.jogando);
    let _ = tokio::time::timeout(Duration::from_secs(2), logar("launcher_fechado", Some(if jogando { "com o jogo aberto" } else { "sem jogo aberto" }.into()))).await;
    std::process::exit(0);
}

fn ler_config_jogo() -> ConfigJogo {
    let c = config_jogo_ler(est());
    let s = |k: &str| c.get(k).and_then(|v| v.as_str()).map(|v| v.to_string());
    let tela = if s("display_windowed").as_deref() == Some("1") {
        2
    } else if s("display_fullscreen_style").map(|v| v != "0").unwrap_or(false) {
        1
    } else {
        0
    };
    let mut volumes = [100.0; 5];
    for (i, (k, _)) in VOLUMES.iter().enumerate() {
        volumes[i] = (s(k).and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0) * 100.0).round();
    }
    ConfigJogo {
        nick: s("nick").unwrap_or_default(),
        tela,
        fps: s("fps_limit").unwrap_or_else(|| "100".into()),
        fov: s("fov").and_then(|v| v.parse().ok()).unwrap_or(70.0),
        volumes,
    }
}

fn salvar_config_jogo(c: &ConfigJogo) -> Result<(), String> {
    let mut v = std::collections::HashMap::new();
    v.insert("fps_limit".to_string(), c.fps.clone());
    v.insert("fov".to_string(), format!("{}", c.fov.round() as i64));
    v.insert("display_windowed".to_string(), if c.tela == 2 { "1" } else { "0" }.to_string());
    v.insert("display_fullscreen_style".to_string(), if c.tela == 1 { "1" } else { "0" }.to_string());
    if !c.nick.trim().is_empty() {
        v.insert("nick".to_string(), c.nick.trim().to_string());
    }
    for (i, (k, _)) in VOLUMES.iter().enumerate() {
        v.insert(k.to_string(), format!("{:.2}", c.volumes[i] / 100.0));
    }
    config_jogo_gravar(est(), v)
}

// ---------------------------------------------------------------- desenho
struct Recursos {
    hero: egui::TextureHandle,
    logo: egui::TextureHandle,
    avatar: Option<(String, egui::TextureHandle)>,
}

fn textura(ctx: &egui::Context, nome: &str, bytes: &[u8]) -> egui::TextureHandle {
    let img = image::load_from_memory(bytes).expect("imagem embutida").to_rgba8();
    let tamanho = [img.width() as usize, img.height() as usize];
    ctx.load_texture(nome, egui::ColorImage::from_rgba_unmultiplied(tamanho, &img.into_raw()), egui::TextureOptions::LINEAR)
}

fn clash(tam: f32) -> FontId {
    FontId::new(tam, FontFamily::Name("clash".into()))
}
// Botoes, abas e nome da conta: o site pede Clash Display 600; so existem as versoes 500 e 700, e o
// navegador da tela antiga usava a 700 nesses casos. Aqui fica igual.
fn clash_m(tam: f32) -> FontId {
    FontId::new(tam, FontFamily::Name("clash".into()))
}
fn corpo(tam: f32) -> FontId {
    FontId::new(tam, FontFamily::Proportional)
}
fn corpo_sb(tam: f32) -> FontId {
    FontId::new(tam, FontFamily::Name("corpo-sb".into()))
}
fn corpo_b(tam: f32) -> FontId {
    FontId::new(tam, FontFamily::Name("corpo-b".into()))
}

fn fontes(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::default();
    f.font_data.insert("clash".into(), Arc::new(egui::FontData::from_static(include_bytes!("../recursos/clash700.ttf"))));
    f.font_data.insert("clash500".into(), Arc::new(egui::FontData::from_static(include_bytes!("../recursos/clash500.ttf"))));
    // Corpo do texto: a fonte do proprio Windows (Segoe UI), a mesma que a tela antiga usava
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let carregar = |arq: &str| std::fs::read(Path::new(&windir).join("Fonts").join(arq)).ok();
    let base_padrao: Vec<String> = f.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut familia = |nome: &str, arq: &str, f: &mut egui::FontDefinitions| {
        let mut lista = Vec::new();
        if let Some(b) = carregar(arq) {
            f.font_data.insert(format!("win-{arq}"), Arc::new(egui::FontData::from_owned(b)));
            lista.push(format!("win-{arq}"));
        }
        lista.extend(base_padrao.iter().cloned());
        f.families.insert(FontFamily::Name(nome.into()), lista);
    };
    familia("corpo-sb", "seguisb.ttf", &mut f);
    familia("corpo-b", "segoeuib.ttf", &mut f);
    if let Some(b) = carregar("segoeui.ttf") {
        f.font_data.insert("win-segoeui".into(), Arc::new(egui::FontData::from_owned(b)));
        f.families.entry(FontFamily::Proportional).or_default().insert(0, "win-segoeui".into());
    }
    let mut com_base = |nome: &str| {
        let mut l = vec![nome.to_string()];
        l.extend(base_padrao.iter().cloned());
        f.families.insert(FontFamily::Name(nome.into()), l);
    };
    com_base("clash");
    com_base("clash500");
    ctx.set_fonts(f);
}

// Texto com espacamento entre letras (o site usa muito letter-spacing em maiusculas)
fn texto(p: &egui::Painter, pos: Pos2, ancora: Align2, s: &str, fonte: FontId, cor: Color32, espaco: f32) -> Rect {
    let mut job = egui::text::LayoutJob::default();
    job.append(s, 0.0, egui::TextFormat { font_id: fonte, color: cor, extra_letter_spacing: espaco, ..Default::default() });
    let g = p.layout_job(job);
    let r = ancora.anchor_size(pos, g.size());
    p.galley(r.min, g, cor);
    r
}
fn medir(p: &egui::Painter, s: &str, fonte: FontId, espaco: f32) -> egui::Vec2 {
    let mut job = egui::text::LayoutJob::default();
    job.append(s, 0.0, egui::TextFormat { font_id: fonte, extra_letter_spacing: espaco, ..Default::default() });
    p.layout_job(job).size()
}
// Paragrafo com quebra de linha
fn paragrafo(p: &egui::Painter, pos: Pos2, largura: f32, s: &str, fonte: FontId, cor: Color32) -> f32 {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = largura;
    job.append(s, 0.0, egui::TextFormat { font_id: fonte, color: cor, ..Default::default() });
    let g = p.layout_job(job);
    let h = g.size().y;
    p.galley(pos, g, cor);
    h
}

// Degrade em faixas (vertical ou horizontal) com varias paradas de cor
fn degrade(p: &egui::Painter, r: Rect, paradas: &[(f32, Color32)], vertical: bool) {
    let mut m = egui::Mesh::default();
    for (i, (t, c)) in paradas.iter().enumerate() {
        let (a, b) = if vertical {
            (pos2(r.left(), r.top() + r.height() * t), pos2(r.right(), r.top() + r.height() * t))
        } else {
            (pos2(r.left() + r.width() * t, r.top()), pos2(r.left() + r.width() * t, r.bottom()))
        };
        m.colored_vertex(a, *c);
        m.colored_vertex(b, *c);
        if i > 0 {
            let k = (i * 2) as u32;
            m.add_triangle(k - 2, k - 1, k);
            m.add_triangle(k - 1, k, k + 1);
        }
    }
    p.add(egui::Shape::mesh(m));
}

fn gradiente_botao(p: &egui::Painter, r: Rect, claro: bool) {
    let k = if claro { 1.12 } else { 1.0 };
    let tom = |c: Color32| Color32::from_rgb(((c.r() as f32) * k).min(255.0) as u8, ((c.g() as f32) * k).min(255.0) as u8, ((c.b() as f32) * k).min(255.0) as u8);
    degrade(p, r, &[(0.0, tom(Color32::from_rgb(255, 43, 134))), (0.55, tom(ACCENT)), (1.0, tom(Color32::from_rgb(212, 0, 91)))], false);
    p.line_segment([r.left_top() + vec2(0.0, 0.5), r.right_top() + vec2(0.0, 0.5)], Stroke::new(1.0, Color32::from_white_alpha(56)));
}

#[derive(PartialEq, Clone, Copy)]
enum Estilo {
    Rosa,
    Contorno,
    Plano,
}

// Botao com a cara do launcher. Devolve true no clique.
fn botao(ui: &mut egui::Ui, r: Rect, id: &str, rotulo: &str, estilo: Estilo, tam: f32, ativo: bool) -> bool {
    let resp = ui.interact(r, egui::Id::new(id), if ativo { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    let sobre = ativo && resp.hovered();
    let alpha = if ativo { 1.0 } else { 0.45 };
    match estilo {
        Estilo::Rosa => {
            let pp = p.clone().with_clip_rect(r);
            gradiente_botao(&pp, r, sobre);
            if !ativo {
                p.rect_filled(r, CornerRadius::ZERO, preto(0.55));
            }
        }
        Estilo::Contorno => {
            p.rect_stroke(r, CornerRadius::ZERO, Stroke::new(1.0, if sobre { ACCENT } else { linha2() }), StrokeKind::Inside);
        }
        Estilo::Plano => {
            p.rect_filled(r, CornerRadius::ZERO, if sobre { ACCENT } else { Color32::from_white_alpha(15) });
        }
    }
    let cor = match estilo {
        Estilo::Rosa => Color32::WHITE,
        _ if sobre => Color32::WHITE,
        _ => Color32::from_rgb(230, 224, 231),
    };
    texto(p, r.center(), Align2::CENTER_CENTER, &rotulo.to_uppercase(), clash_m(tam), cor.gamma_multiply(alpha), tam * 0.06);
    if sobre {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn icone(ui: &mut egui::Ui, r: Rect, id: &str, fechar: bool, desenhar: impl FnOnce(&egui::Painter, Rect, Color32)) -> bool {
    let resp = ui.interact(r, egui::Id::new(id), Sense::click());
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(r, CornerRadius::ZERO, if fechar { ACCENT } else { Color32::from_white_alpha(13) });
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let cor = if resp.hovered() { Color32::WHITE } else { Color32::from_rgb(217, 211, 218) };
    desenhar(p, Rect::from_center_size(r.center(), vec2(17.0, 17.0)), cor);
    resp.clicked()
}

// Faixa de ajuste (volume, campo de visao) no visual do site: trilho fino rosa e marcador branco
fn faixa(ui: &mut egui::Ui, r: Rect, id: &str, valor: &mut f32, min: f32, max: f32) {
    let resp = ui.interact(r, egui::Id::new(("faixa", id)), Sense::click_and_drag());
    if let Some(pos) = resp.interact_pointer_pos() {
        if resp.dragged() || resp.clicked() {
            let f = ((pos.x - r.left()) / r.width()).clamp(0.0, 1.0);
            *valor = (min + f * (max - min)).round();
        }
    }
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let p = ui.painter();
    let frac = ((*valor - min) / (max - min)).clamp(0.0, 1.0);
    let trilho = Rect::from_center_size(pos2(r.center().x, r.center().y), vec2(r.width(), 4.0));
    p.rect_filled(trilho, CornerRadius::ZERO, Color32::from_white_alpha(26));
    p.rect_filled(Rect::from_min_size(trilho.min, vec2(trilho.width() * frac, 4.0)), CornerRadius::ZERO, ACCENT);
    let x = trilho.left() + trilho.width() * frac;
    p.rect_filled(Rect::from_center_size(pos2(x.clamp(trilho.left() + 6.0, trilho.right() - 6.0), r.center().y), vec2(12.0, 18.0)), CornerRadius::ZERO, Color32::WHITE);
}

fn caixa_texto(ui: &mut egui::Ui, r: Rect, valor: &mut String, dica: &str, senha: bool, fundo: Color32, borda: bool) {
    let p = ui.painter();
    p.rect_filled(r, CornerRadius::ZERO, fundo);
    let id = egui::Id::new(("campo", dica));
    let focado = ui.memory(|m| m.has_focus(id));
    if borda {
        p.rect_stroke(r, CornerRadius::ZERO, Stroke::new(1.0, if focado { ACCENT } else { linha2() }), StrokeKind::Inside);
    }
    let dentro = r.shrink2(vec2(14.0, 0.0));
    ui.put(
        dentro,
        egui::TextEdit::singleline(valor)
            .id(id)
            .password(senha)
            .frame(egui::Frame::NONE)
            .hint_text(egui::RichText::new(dica).color(Color32::from_rgb(111, 106, 116)))
            .font(corpo(15.0))
            .text_color(Color32::WHITE)
            .vertical_align(egui::Align::Center),
    );
}

// ---------------------------------------------------------------- o app
struct App {
    rec: Recursos,
    senha_local: String,
    endereco_local: String,
    des_tudo: bool,
    icone_ok: bool,
}

/// Poe o icone do River (o mesmo do .exe) como icone grande e pequeno da janela, para a barra de tarefas
#[cfg(windows)]
fn icone_barra_tarefas() -> bool {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    unsafe {
        let titulo: Vec<u16> = "River Launcher\0".encode_utf16().collect();
        let mut janela = FindWindowW(std::ptr::null(), titulo.as_ptr());
        while !janela.is_null() {
            let mut pid = 0u32;
            GetWindowThreadProcessId(janela, &mut pid);
            if pid == GetCurrentProcessId() {
                break;
            }
            janela = FindWindowExW(std::ptr::null_mut(), janela, std::ptr::null(), titulo.as_ptr());
        }
        if janela.is_null() {
            return false;
        }
        let modulo = GetModuleHandleW(std::ptr::null());
        // icone de ID 1 dentro do .exe (posto pelo build.rs)
        let id = 1usize as *const u16;
        let grande = LoadImageW(modulo, id, IMAGE_ICON, GetSystemMetrics(SM_CXICON), GetSystemMetrics(SM_CYICON), LR_DEFAULTCOLOR);
        let pequeno = LoadImageW(modulo, id, IMAGE_ICON, GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON), LR_DEFAULTCOLOR);
        if !grande.is_null() {
            SendMessageW(janela, WM_SETICON, ICON_BIG as usize, grande as isize);
        }
        if !pequeno.is_null() {
            SendMessageW(janela, WM_SETICON, ICON_SMALL as usize, pequeno as isize);
        }
        true
    }
}

#[cfg(not(windows))]
fn icone_barra_tarefas() -> bool {
    true
}

impl App {
    fn topo(&mut self, ui: &mut egui::Ui, t: &Tela, area: Rect) {
        // Arrastar a janela pela barra de cima (a janela nao tem moldura do Windows)
        let barra = Rect::from_min_size(area.min, vec2(area.width(), 60.0));
        let arrasto = ui.interact(barra, egui::Id::new("arrastar"), Sense::click_and_drag());
        // comeca a arrastar ja no clique (sem esperar o mouse andar), e o Windows move a janela
        if arrasto.is_pointer_button_down_on() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        let p = ui.painter().clone();
        let logo = Rect::from_min_size(pos2(34.0, 20.0), vec2(20.0, 20.0));
        p.image(self.rec.logo.id(), logo, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        let r1 = texto(&p, pos2(64.0, 30.0), Align2::LEFT_CENTER, "RIVER ", clash(24.0), Color32::WHITE, 0.1);
        texto(&p, pos2(r1.right(), 30.0), Align2::LEFT_CENTER, "BATTLE", clash(24.0), ACCENT, 0.1);

        let mut x = LARGURA;
        let alto = 60.0;
        x -= 52.0;
        if icone(ui, Rect::from_min_size(pos2(x, 0.0), vec2(52.0, alto)), "fechar", true, |p, r, c| {
            p.line_segment([r.left_top() + vec2(2.5, 2.5), r.right_bottom() - vec2(2.5, 2.5)], Stroke::new(2.0, c));
            p.line_segment([r.right_top() + vec2(-2.5, 2.5), r.left_bottom() + vec2(2.5, -2.5)], Stroke::new(2.0, c));
        }) {
            tarefa(fechar_tudo());
        }
        x -= 52.0;
        if icone(ui, Rect::from_min_size(pos2(x, 0.0), vec2(52.0, alto)), "minimizar", false, |p, r, c| {
            p.line_segment([pos2(r.left() + 2.0, r.center().y), pos2(r.right() - 2.0, r.center().y)], Stroke::new(2.0, c));
        }) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
        if t.banido.is_some() || t.instalar || t.desinstalar {
            return;
        }
        x -= 52.0;
        if icone(ui, Rect::from_min_size(pos2(x, 0.0), vec2(52.0, alto)), "config", false, |p, r, c| {
            // configuracoes: tres trilhos com os marcadores em alturas diferentes
            for (i, f) in [0.72f32, 0.3, 0.58].iter().enumerate() {
                let y = r.top() + 2.5 + i as f32 * 6.0;
                p.line_segment([pos2(r.left() + 1.0, y), pos2(r.right() - 1.0, y)], Stroke::new(1.6, c));
                let mx = r.left() + 1.0 + f * (r.width() - 2.0);
                p.rect_filled(Rect::from_center_size(pos2(mx, y), vec2(4.0, 5.5)), CornerRadius::ZERO, c);
            }
        }) {
            com(|t| {
                t.painel = true;
                t.aba.get_or_insert(Aba::Jogo);
                t.cj = Some(ler_config_jogo());
                t.cj_msg = (if t.cliente.is_some() { "As mudanças valem na próxima vez que o jogo abrir" } else { "Baixe o jogo para poder configurar" }.into(), 0);
            });
            self.endereco_local = t.endereco_teste.clone();
        }
        if t.admin {
            x -= 52.0;
            let ligada = t.manutencao;
            if icone(ui, Rect::from_min_size(pos2(x, 0.0), vec2(52.0, alto)), "manut", false, |p, r, c| {
                let c = if ligada { Color32::from_rgb(255, 77, 109) } else { c };
                // cadeado: fechado e vermelho com a manutencao ligada, aberto com ela desligada
                let corpo = Rect::from_min_max(pos2(r.left() + 2.0, r.top() + 7.5), pos2(r.right() - 2.0, r.bottom() - 0.5));
                p.rect_stroke(corpo, CornerRadius::ZERO, Stroke::new(1.8, c), egui::StrokeKind::Inside);
                p.rect_filled(Rect::from_center_size(corpo.center(), vec2(2.0, 3.5)), CornerRadius::ZERO, c);
                let (cx, raio) = (r.center().x, 4.0);
                let topo = r.top() + 4.5;
                let pontos: Vec<Pos2> = (0..=12).map(|i| {
                    let a = std::f32::consts::PI + i as f32 * std::f32::consts::PI / 12.0;
                    pos2(cx + a.cos() * raio, topo + a.sin() * raio + raio * 0.0)
                }).collect();
                p.add(egui::Shape::line(pontos, Stroke::new(1.8, c)));
                let alcance = if ligada { corpo.top() } else { topo + 1.0 };
                p.line_segment([pos2(cx - raio, topo), pos2(cx - raio, corpo.top())], Stroke::new(1.8, c));
                p.line_segment([pos2(cx + raio, topo), pos2(cx + raio, alcance)], Stroke::new(1.8, c));
            }) {
                if ligada {
                    tarefa(alternar_manutencao(false));
                } else {
                    com(|t| t.pergunta = Some(Pergunta::Manutencao));
                }
            }
        }
        if let Some(c) = &t.conta {
            let nome = c.nome.to_uppercase();
            let id = format!("ID {}", c.id);
            let w_nome = medir(&p, &nome, clash_m(14.0), 0.4).x.max(medir(&p, &id, corpo_b(10.0), 1.6).x);
            let tem_foto = self.rec.avatar.is_some();
            let largura = 36.0 + w_nome + if tem_foto { 40.0 } else { 0.0 };
            x -= largura;
            let r = Rect::from_min_size(pos2(x, 0.0), vec2(largura, alto));
            let resp = ui.interact(r, egui::Id::new("conta"), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(r, CornerRadius::ZERO, Color32::from_white_alpha(10));
            }
            let mut tx = r.left() + 18.0;
            if let Some((_, tex)) = &self.rec.avatar {
                ui.painter().image(tex.id(), Rect::from_min_size(pos2(tx, 15.0), vec2(30.0, 30.0)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                tx += 40.0;
            }
            texto(ui.painter(), pos2(tx, 23.0), Align2::LEFT_CENTER, &nome, clash_m(14.0), Color32::WHITE, 0.4);
            texto(ui.painter(), pos2(tx, 39.0), Align2::LEFT_CENTER, &id, corpo_b(10.0), MUTED, 1.6);
            if resp.clicked() {
                com(|t| {
                    t.painel = true;
                    t.aba = Some(Aba::Launcher);
                    t.cj = Some(ler_config_jogo());
                });
                self.endereco_local = t.endereco_teste.clone();
            }
        }
    }

    fn principal(&mut self, ui: &mut egui::Ui, t: &Tela, area: Rect) {
        let p = ui.painter().clone();
        // Arte na janela toda (cobrindo, ancorada em 60% 22%, como o background-position do site)
        let tam = self.rec.hero.size_vec2();
        let escala = (area.width() / tam.x).max(area.height() / tam.y);
        let vis = vec2(area.width() / (tam.x * escala), area.height() / (tam.y * escala));
        let uv_min = pos2((1.0 - vis.x) * 0.60, (1.0 - vis.y) * 0.22);
        p.image(self.rec.hero.id(), area, Rect::from_min_size(uv_min, vis), Color32::WHITE);
        degrade(&p, area, &[(0.0, preto(0.72)), (0.24, preto(0.0)), (0.46, preto(0.0)), (0.82, preto(0.97)), (1.0, preto(0.97))], true);

        // Barra de baixo
        let barra = Rect::from_min_max(pos2(0.0, ALTURA - 112.0), pos2(LARGURA, ALTURA));
        p.rect_filled(barra, CornerRadius::ZERO, preto(0.9));
        p.line_segment([barra.left_top(), barra.right_top()], Stroke::new(1.0, linha()));
        if let Some((fase, b, total)) = &t.baixando {
            let frac = if fase == "instalando" { 1.0 } else if *total > 0 { *b as f32 / *total as f32 } else { 0.0 };
            let trilho = Rect::from_min_size(pos2(0.0, barra.top() - 1.0), vec2(LARGURA, 3.0));
            p.rect_filled(trilho, CornerRadius::ZERO, Color32::from_white_alpha(26));
            p.rect_filled(Rect::from_min_size(trilho.min, vec2(LARGURA * frac, 3.0)), CornerRadius::ZERO, ACCENT);
        }
        let (rotulo, ac) = acao(t);
        // o botao cresce com o texto (minimo de 250 px), igual ao min-width do site
        let rot = rotulo.to_uppercase();
        let wt = medir(&p, &rot, clash_m(22.0), 1.1).x + 32.0;
        let rb = Rect::from_min_size(pos2(34.0, barra.top() + 24.0), vec2((wt + 68.0).max(250.0), 64.0));
        let ativo = ac != Acao::Nada;
        if botao(ui, rb, "principal", "", Estilo::Rosa, 22.0, ativo) {
            match ac {
                Acao::AtualizarLauncher => {
                    let _ = abrir("/launcher".into());
                }
                Acao::Entrar => tarefa(entrar_tela()),
                Acao::Baixar => tarefa(baixar_tela()),
                Acao::Jogar => tarefa(jogar_tela()),
                Acao::Nada => {}
            }
        }
        // icone de play + texto do botao
        let a = if ativo { 1.0 } else { 0.45 };
        let x0 = rb.center().x - wt / 2.0;
        let tri = [pos2(x0 + 4.0, rb.center().y - 9.0), pos2(x0 + 4.0, rb.center().y + 9.0), pos2(x0 + 19.0, rb.center().y)];
        p.add(egui::Shape::convex_polygon(tri.to_vec(), Color32::WHITE.gamma_multiply(a), Stroke::NONE));
        texto(&p, pos2(x0 + 32.0, rb.center().y), Align2::LEFT_CENTER, &rot, clash_m(22.0), Color32::WHITE.gamma_multiply(a), 1.1);

        let s = t.site.as_ref();
        let servidor = if t.sem_site { "Sem conexão" } else if s.is_none() { "..." } else if t.manutencao { "Manutenção" } else { "Online" };
        let bom = s.is_some() && !t.manutencao && !t.sem_site;
        let xs = rb.right() + 38.0;
        texto(&p, pos2(xs, barra.top() + 46.0), Align2::LEFT_CENTER, &servidor.to_uppercase(), clash(20.0), if bom { Color32::WHITE } else { ACCENT2 }, 0.0);
        texto(&p, pos2(xs, barra.top() + 70.0), Align2::LEFT_CENTER, "SERVIDOR", corpo_b(9.5), MUTED, 1.9);
        let ws = medir(&p, "SITE", clash_m(12.5), 1.0).x + 44.0;
        if botao(ui, Rect::from_min_size(pos2(LARGURA - 34.0 - ws, barra.center().y - 21.0), vec2(ws, 42.0)), "site", "Site", Estilo::Plano, 12.5, true) {
            let _ = abrir("/".into());
        }

        // Frase do servidor, de baixo para cima
        let mut y = barra.top() - 30.0;
        let desatualizado = acao(t).1 == Acao::AtualizarLauncher;
        let aviso = if desatualizado { Some(("Seu launcher está desatualizado. Atualize para continuar jogando.".to_string(), true)) } else { t.aviso.clone() };
        if let Some((msg, erro)) = aviso {
            let mut job = egui::text::LayoutJob::default();
            job.wrap.max_width = 520.0;
            job.append(&msg, 0.0, egui::TextFormat { font_id: corpo(13.0), color: if erro { ERRO } else { TEXTO2 }, ..Default::default() });
            let g = p.layout_job(job);
            y -= g.size().y;
            p.galley(pos2(34.0, y), g, TEXTO2);
            y -= 12.0;
        }
        let lead = s.and_then(|v| v.get("aviso")).and_then(|v| v.as_str()).unwrap_or("");
        if !lead.is_empty() {
            let mut job = egui::text::LayoutJob::default();
            job.wrap.max_width = 520.0;
            job.append(lead, 0.0, egui::TextFormat { font_id: corpo(15.0), color: Color32::from_rgb(217, 211, 218), ..Default::default() });
            let g = p.layout_job(job);
            y -= g.size().y;
            p.galley(pos2(34.0, y), g, TEXTO2);
            y -= 14.0;
        }
        let frase = s.and_then(|v| v.get("bordao")).and_then(|v| v.as_str()).filter(|b| !b.is_empty()).unwrap_or(BORDAO);
        let (l1, l2) = match frase.find(',') {
            Some(i) => (frase[..=i].to_string(), frase[i + 1..].trim().to_string()),
            None => (frase.to_string(), String::new()),
        };
        if !l2.is_empty() {
            texto(&p, pos2(34.0, y), Align2::LEFT_BOTTOM, &l2.to_uppercase(), clash(54.0), ACCENT, 0.0);
            y -= 51.0;
        }
        texto(&p, pos2(34.0, y), Align2::LEFT_BOTTOM, &l1.to_uppercase(), clash(54.0), Color32::WHITE, 0.0);
        y -= 51.0 + 16.0 + 8.0;
        // selo de jogadores online
        let online = s.and_then(|v| v.get("online")).and_then(|v| v.as_i64()).unwrap_or(0);
        let num = milhar(online);
        let resto = "JOGADORES ONLINE AGORA";
        let wn = medir(&p, &num, clash(14.0), 0.0).x;
        let wr = medir(&p, resto, clash(12.0), 0.7).x;
        let selo = Rect::from_min_size(pos2(34.0, y - 34.0), vec2(16.0 + wn + 12.0 + wr + 16.0, 34.0));
        p.rect_filled(selo, CornerRadius::ZERO, preto(0.82));
        p.rect_stroke(selo, CornerRadius::ZERO, Stroke::new(1.0, linha2()), StrokeKind::Inside);
        let off = s.is_none() || t.manutencao;
        texto(&p, pos2(selo.left() + 16.0, selo.center().y), Align2::LEFT_CENTER, &num, clash(14.0), if off { MUTED } else { ACCENT }, 0.0);
        texto(&p, pos2(selo.left() + 28.0 + wn, selo.center().y), Align2::LEFT_CENTER, resto, clash(12.0), Color32::WHITE, 0.7);
    }

    fn fundo_painel(&self, ui: &mut egui::Ui, area: Rect, cor: Color32) {
        let r = Rect::from_min_max(pos2(0.0, 56.0), area.max);
        ui.painter().rect_filled(r, CornerRadius::ZERO, cor);
        // bloqueia os cliques da tela de tras
        let _ = ui.interact(r, egui::Id::new("fundo-painel"), Sense::click());
    }

    fn painel_config(&mut self, ui: &mut egui::Ui, t: &Tela, area: Rect) {
        self.fundo_painel(ui, area, preto(0.86));
        let aba = t.aba.clone().unwrap_or(Aba::Jogo);
        let aba = if aba == Aba::Admin && !t.admin { Aba::Launcher } else { aba };
        let alto = match aba {
            Aba::Launcher => 64.0 + 46.0 + 4.0 * 68.0,
            Aba::Admin => 64.0 + 46.0 + 3.0 * 68.0,
            Aba::Jogo => 64.0 + 46.0 + 4.0 * 68.0 + 74.0,
            Aba::Audio => 64.0 + 46.0 + 5.0 * 68.0 + 74.0,
        };
        let caixa = Rect::from_center_size(pos2(LARGURA / 2.0, 56.0 + (ALTURA - 56.0) / 2.0), vec2(760.0, alto));
        let p = ui.painter().clone();
        p.rect_filled(caixa, CornerRadius::ZERO, PANEL);
        texto(&p, pos2(caixa.left() + 24.0, caixa.top() + 32.0), Align2::LEFT_CENTER, "CONFIGURAÇÕES", clash(22.0), Color32::WHITE, 0.0);
        if icone(ui, Rect::from_min_size(pos2(caixa.right() - 52.0, caixa.top()), vec2(52.0, 64.0)), "painel-fechar", false, |p, r, c| {
            p.line_segment([r.left_top() + vec2(2.5, 2.5), r.right_bottom() - vec2(2.5, 2.5)], Stroke::new(2.0, c));
            p.line_segment([r.right_top() + vec2(-2.5, 2.5), r.left_bottom() + vec2(2.5, -2.5)], Stroke::new(2.0, c));
        }) {
            com(|t| t.painel = false);
            return;
        }
        let mut y = caixa.top() + 64.0;
        p.line_segment([pos2(caixa.left(), y), pos2(caixa.right(), y)], Stroke::new(1.0, linha()));
        // abas
        let mut x = caixa.left();
        // a aba ADMIN so aparece para a administracao (gerenciar o servidor pelo launcher)
        let mut abas = vec![("JOGO", Aba::Jogo), ("ÁUDIO", Aba::Audio), ("LAUNCHER", Aba::Launcher)];
        if t.admin {
            abas.push(("ADMIN", Aba::Admin));
        }
        for (nome, a) in abas {
            let w = medir(&p, nome, clash_m(13.0), 1.0).x + 48.0;
            let r = Rect::from_min_size(pos2(x, y), vec2(w, 46.0));
            let resp = ui.interact(r, egui::Id::new(("aba", nome)), Sense::click());
            let on = aba == a;
            if on {
                degrade(&p, r, &[(0.0, Color32::from_rgba_unmultiplied(255, 0, 110, 36)), (1.0, Color32::TRANSPARENT)], true);
                p.rect_filled(Rect::from_min_size(pos2(r.left(), r.bottom() - 2.0), vec2(w, 2.0)), CornerRadius::ZERO, ACCENT);
            }
            texto(&p, r.center(), Align2::CENTER_CENTER, nome, clash_m(13.0), if on || resp.hovered() { Color32::WHITE } else { MUTED }, 1.0);
            if resp.clicked() {
                com(|t| t.aba = Some(a.clone()));
            }
            x += w;
        }
        y += 46.0;
        p.line_segment([pos2(caixa.left(), y), pos2(caixa.right(), y)], Stroke::new(1.0, linha()));

        let rotulo = |p: &egui::Painter, y: f32, s: &str| {
            texto(p, pos2(caixa.left() + 24.0, y), Align2::LEFT_CENTER, &s.to_uppercase(), corpo_b(11.0), MUTED, 1.7);
        };
        let mut cj = t.cj.clone().unwrap_or_else(ler_config_jogo);
        let antes = cj.clone();
        match aba {
            Aba::Jogo | Aba::Audio => {
                let campo_x = caixa.left() + 24.0 + 240.0 + 20.0;
                let campo_w = caixa.right() - 24.0 - campo_x;
                let mut linha_campo = |ui: &mut egui::Ui, y: &mut f32, nome: &str, valor: Option<String>, f: &mut dyn FnMut(&mut egui::Ui, Rect)| {
                    let meio = *y + 34.0;
                    rotulo(&p, meio, nome);
                    if let Some(v) = valor {
                        let w = medir(&p, &nome.to_uppercase(), corpo_b(11.0), 1.7).x;
                        texto(&p, pos2(caixa.left() + 24.0 + w + 8.0, meio), Align2::LEFT_CENTER, &v, clash(13.0), Color32::WHITE, 0.5);
                    }
                    f(ui, Rect::from_min_size(pos2(campo_x, meio - 19.0), vec2(campo_w, 38.0)));
                    *y += 68.0;
                    p.line_segment([pos2(caixa.left(), *y), pos2(caixa.right(), *y)], Stroke::new(1.0, linha()));
                };
                if aba == Aba::Jogo {
                    linha_campo(ui, &mut y, "Apelido", None, &mut |ui, r| caixa_texto(ui, r, &mut cj.nick, "Seu nome no jogo", false, BG2, false));
                    linha_campo(ui, &mut y, "Modo de tela", None, &mut |ui, r| {
                        ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
                            egui::ComboBox::from_id_salt("tela").width(r.width()).selected_text(MODOS[cj.tela]).show_ui(ui, |ui| {
                                for (i, m) in MODOS.iter().enumerate() {
                                    ui.selectable_value(&mut cj.tela, i, *m);
                                }
                            });
                        });
                    });
                    linha_campo(ui, &mut y, "Limite de FPS", None, &mut |ui, r| {
                        ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
                            let nome = |v: &str| if v == "0" { "Sem limite".to_string() } else { v.to_string() };
                            egui::ComboBox::from_id_salt("fps").width(r.width()).selected_text(nome(&cj.fps)).show_ui(ui, |ui| {
                                for f in FPS {
                                    ui.selectable_value(&mut cj.fps, f.to_string(), nome(f));
                                }
                            });
                        });
                    });
                    let fov = format!("{}", cj.fov.round() as i64);
                    linha_campo(ui, &mut y, "Campo de visão", Some(fov), &mut |ui, r| {
                        faixa(ui, r, "fov", &mut cj.fov, 70.0, 100.0);
                    });
                } else {
                    for (i, (_, nome)) in VOLUMES.iter().enumerate() {
                        let v = format!("{}%", cj.volumes[i].round() as i64);
                        let mut valor = cj.volumes[i];
                        linha_campo(ui, &mut y, nome, Some(v), &mut |ui, r| {
                            faixa(ui, r, nome, &mut valor, 0.0, 100.0);
                        });
                        cj.volumes[i] = valor;
                    }
                }
                // rodape
                let rod = Rect::from_min_max(pos2(caixa.left(), caixa.bottom() - 74.0), caixa.max);
                p.line_segment([rod.left_top(), rod.right_top()], Stroke::new(1.0, linha()));
                let (msg, tipo) = &t.cj_msg;
                let cor = match tipo {
                    1 => Color32::WHITE,
                    2 => ERRO,
                    _ => MUTED,
                };
                texto(&p, pos2(rod.left() + 24.0, rod.center().y), Align2::LEFT_CENTER, msg, corpo(13.0), cor, 0.0);
                if botao(ui, Rect::from_min_size(pos2(rod.right() - 24.0 - 150.0, rod.center().y - 23.0), vec2(150.0, 46.0)), "cj-salvar", "Salvar", Estilo::Rosa, 14.0, true) {
                    let r = salvar_config_jogo(&cj);
                    com(|t| t.cj_msg = match r {
                        Ok(()) => ("Salvo".into(), 1),
                        Err(e) => (e, 2),
                    });
                }
            }
            Aba::Launcher => {
                let linha_info = |ui: &mut egui::Ui, y: &mut f32, rot: &str, valor: &str, botao_txt: Option<(&str, &str)>| -> bool {
                    rotulo(&p, *y + 22.0, rot);
                    texto(&p, pos2(caixa.left() + 24.0, *y + 44.0), Align2::LEFT_CENTER, valor, corpo(14.0), Color32::from_rgb(230, 224, 231), 0.0);
                    let mut clicou = false;
                    if let Some((txt, id)) = botao_txt {
                        let w = medir(&p, &txt.to_uppercase(), clash_m(12.5), 0.75).x + 36.0;
                        clicou = botao(ui, Rect::from_min_size(pos2(caixa.right() - 24.0 - w, *y + 15.0), vec2(w, 38.0)), id, txt, Estilo::Contorno, 12.5, true);
                    }
                    *y += 68.0;
                    p.line_segment([pos2(caixa.left(), *y), pos2(caixa.right(), *y)], Stroke::new(1.0, linha()));
                    clicou
                };
                if linha_info(ui, &mut y, "Pasta do jogo", &t.pasta_cliente, Some(("Abrir", "cfg-abrir"))) {
                    let _ = abrir_pasta(est());
                }
                linha_info(ui, &mut y, "GTA San Andreas", t.gta.as_deref().unwrap_or("Não achei, o jogo pergunta a pasta na primeira vez"), None);
                let conta = t.conta.as_ref().map(|c| format!("{} (ID {})", c.nome, c.id)).unwrap_or_else(|| "Nenhuma conta ligada".into());
                if linha_info(ui, &mut y, "Conta", &conta, if t.logado { Some(("Sair", "cfg-sair")) } else { None }) {
                    tarefa(async {
                        let _ = sair_conta(est()).await;
                        com(|t| {
                            t.logado = false;
                            t.conta = None;
                            t.alerta = false;
                            t.painel = false;
                            t.aviso = None;
                        });
                    });
                }
                let versao = format!("Launcher {}{}", t.versao, t.cliente.as_ref().map(|c| format!(" · Jogo {c}")).unwrap_or_default());
                rotulo(&p, y + 22.0, "Versão");
                texto(&p, pos2(caixa.left() + 24.0, y + 44.0), Align2::LEFT_CENTER, &versao, corpo(14.0), Color32::from_rgb(230, 224, 231), 0.0);
            }
            Aba::Admin => {
                // modo manutencao: so a administracao entra no servidor
                rotulo(&p, y + 22.0, "Modo manutenção");
                let estado = if t.manutencao { "Ligado. Só a administração entra" } else { "Desligado. O servidor está aberto para todos" };
                texto(&p, pos2(caixa.left() + 24.0, y + 44.0), Align2::LEFT_CENTER, estado, corpo(14.0), if t.manutencao { ERRO } else { Color32::from_rgb(230, 224, 231) }, 0.0);
                let txt = if t.manutencao { "Desligar" } else { "Ligar" };
                let w = medir(&p, &txt.to_uppercase(), clash_m(12.5), 0.75).x + 36.0;
                if botao(ui, Rect::from_min_size(pos2(caixa.right() - 24.0 - w, y + 15.0), vec2(w, 38.0)), "adm-manut", txt, Estilo::Contorno, 12.5, true) {
                    if t.manutencao {
                        tarefa(alternar_manutencao(false));
                    } else {
                        com(|t| {
                            t.painel = false;
                            t.pergunta = Some(Pergunta::Manutencao);
                        });
                    }
                }
                y += 68.0;
                p.line_segment([pos2(caixa.left(), y), pos2(caixa.right(), y)], Stroke::new(1.0, linha()));
                // servidor de teste
                rotulo(&p, y + 22.0, "Servidor de teste (vazio = oficial)");
                caixa_texto(ui, Rect::from_min_size(pos2(caixa.left() + 24.0, y + 32.0), vec2(500.0, 30.0)), &mut self.endereco_local, "127.0.0.1:22003", false, BG2, false);
                if botao(ui, Rect::from_min_size(pos2(caixa.right() - 24.0 - 96.0, y + 15.0), vec2(96.0, 38.0)), "cfg-endereco", "Salvar", Estilo::Contorno, 12.5, true) {
                    match definir_endereco(est(), self.endereco_local.clone()) {
                        Ok(v) => com(|t| {
                            t.endereco_teste = v.clone().unwrap_or_default();
                            t.painel = false;
                            t.aviso = v.map(|e| (format!("Modo de teste: o jogo vai entrar em {e}"), false));
                        }),
                        Err(e) => com(|t| {
                            t.painel = false;
                            t.aviso = Some((e, true));
                        }),
                    }
                }
                y += 68.0;
                p.line_segment([pos2(caixa.left(), y), pos2(caixa.right(), y)], Stroke::new(1.0, linha()));
                rotulo(&p, y + 22.0, "Painel completo");
                texto(&p, pos2(caixa.left() + 24.0, y + 44.0), Align2::LEFT_CENTER, "Banimentos, detecções e regras ficam no painel do site", corpo(14.0), Color32::from_rgb(230, 224, 231), 0.0);
            }
        }
        if cj.nick != antes.nick || cj.tela != antes.tela || cj.fps != antes.fps || cj.fov != antes.fov || cj.volumes != antes.volumes {
            com(|t| t.cj = Some(cj));
        }
    }

    fn painel_instalar(&mut self, ui: &mut egui::Ui, t: &Tela, area: Rect) {
        self.fundo_painel(ui, area, preto(0.88));
        let caixa = Rect::from_center_size(pos2(LARGURA / 2.0, 56.0 + (ALTURA - 56.0) / 2.0), vec2(620.0, 64.0 + 68.0 + 90.0));
        let p = ui.painter().clone();
        p.rect_filled(caixa, CornerRadius::ZERO, PANEL);
        texto(&p, pos2(caixa.left() + 24.0, caixa.top() + 32.0), Align2::LEFT_CENTER, "INSTALAR O RIVER BATTLE", clash(22.0), Color32::WHITE, 0.0);
        let mut y = caixa.top() + 64.0;
        p.line_segment([pos2(caixa.left(), y), pos2(caixa.right(), y)], Stroke::new(1.0, linha()));
        texto(&p, pos2(caixa.left() + 24.0, y + 22.0), Align2::LEFT_CENTER, "LOCAL DE INSTALAÇÃO", corpo_b(10.0), MUTED, 2.0);
        texto(&p, pos2(caixa.left() + 24.0, y + 44.0), Align2::LEFT_CENTER, &t.pasta_launcher, corpo(14.0), Color32::from_rgb(230, 224, 231), 0.0);
        y += 68.0;
        p.line_segment([pos2(caixa.left(), y), pos2(caixa.right(), y)], Stroke::new(1.0, linha()));
        let (msg, erro) = t.inst_msg.clone().unwrap_or(("O launcher será instalado nesta pasta e um atalho será criado na área de trabalho".into(), false));
        paragrafo(&p, pos2(caixa.left() + 24.0, y + 26.0), 380.0, &msg, corpo(13.0), if erro { ERRO } else { MUTED });
        if botao(ui, Rect::from_min_size(pos2(caixa.right() - 24.0 - 150.0, y + 22.0), vec2(150.0, 46.0)), "inst-ok", if t.instalando { "Instalando" } else { "Instalar" }, Estilo::Rosa, 14.0, !t.instalando) {
            com(|t| t.instalando = true);
            tarefa(async {
                if let Err(e) = instalar(est()) {
                    com(|t| {
                        t.instalando = false;
                        t.inst_msg = Some((e, true));
                    });
                }
            });
        }
    }

    fn painel_desinstalar(&mut self, ui: &mut egui::Ui, t: &Tela, area: Rect) {
        self.fundo_painel(ui, area, preto(0.88));
        let caixa = Rect::from_center_size(pos2(LARGURA / 2.0, 56.0 + (ALTURA - 56.0) / 2.0), vec2(620.0, 64.0 + 68.0 + 80.0 + 90.0));
        let p = ui.painter().clone();
        p.rect_filled(caixa, CornerRadius::ZERO, PANEL);
        texto(&p, pos2(caixa.left() + 24.0, caixa.top() + 32.0), Align2::LEFT_CENTER, "DESINSTALAR O RIVER BATTLE", clash(22.0), Color32::WHITE, 0.0);
        let mut y = caixa.top() + 64.0;
        p.line_segment([pos2(caixa.left(), y), pos2(caixa.right(), y)], Stroke::new(1.0, linha()));
        texto(&p, pos2(caixa.left() + 24.0, y + 22.0), Align2::LEFT_CENTER, "PASTA DO LAUNCHER", corpo_b(10.0), MUTED, 2.0);
        texto(&p, pos2(caixa.left() + 24.0, y + 44.0), Align2::LEFT_CENTER, &t.pasta_launcher, corpo(14.0), Color32::from_rgb(230, 224, 231), 0.0);
        y += 68.0;
        p.line_segment([pos2(caixa.left(), y), pos2(caixa.right(), y)], Stroke::new(1.0, linha()));
        // caixinha de marcar
        let linha_op = Rect::from_min_size(pos2(caixa.left(), y), vec2(caixa.width(), 80.0));
        if ui.interact(linha_op, egui::Id::new("des-tudo"), Sense::click()).clicked() && !t.desinstalando {
            self.des_tudo = !self.des_tudo;
        }
        let cx = Rect::from_min_size(pos2(caixa.left() + 24.0, y + 30.0), vec2(20.0, 20.0));
        if self.des_tudo {
            p.rect_filled(cx, CornerRadius::ZERO, ACCENT);
            p.line_segment([cx.center() + vec2(-5.0, 0.0), cx.center() + vec2(-1.5, 3.5)], Stroke::new(2.0, Color32::WHITE));
            p.line_segment([cx.center() + vec2(-1.5, 3.5), cx.center() + vec2(5.0, -4.0)], Stroke::new(2.0, Color32::WHITE));
        } else {
            p.rect_filled(cx, CornerRadius::ZERO, preto(0.82));
            p.rect_stroke(cx, CornerRadius::ZERO, Stroke::new(1.0, linha2()), StrokeKind::Inside);
        }
        texto(&p, pos2(cx.right() + 14.0, y + 30.0), Align2::LEFT_CENTER, "Apagar também o jogo baixado, as configurações e o login", corpo(14.0), Color32::from_rgb(230, 224, 231), 0.0);
        paragrafo(&p, pos2(cx.right() + 14.0, y + 42.0), 500.0, "Sem marcar, só o launcher sai; o jogo fica pronto se você instalar de novo", corpo(12.5), MUTED);
        y += 80.0;
        p.line_segment([pos2(caixa.left(), y), pos2(caixa.right(), y)], Stroke::new(1.0, linha()));
        let (msg, erro) = t.des_msg.clone().unwrap_or(("O River Launcher será removido deste computador".into(), false));
        paragrafo(&p, pos2(caixa.left() + 24.0, y + 28.0), 270.0, &msg, corpo(13.0), if erro { ERRO } else { MUTED });
        let ativo = !t.desinstalando;
        if botao(ui, Rect::from_min_size(pos2(caixa.right() - 24.0 - 140.0, y + 22.0), vec2(140.0, 46.0)), "des-ok", if t.desinstalando { "Desinstalando" } else { "Desinstalar" }, Estilo::Rosa, 14.0, ativo) {
            let tudo = self.des_tudo;
            com(|t| {
                t.desinstalando = true;
                t.des_msg = Some(("Removendo o River Battle, o launcher fecha sozinho".into(), false));
            });
            tarefa(async move {
                if let Err(e) = desinstalar(est(), tudo) {
                    com(|t| {
                        t.desinstalando = false;
                        t.des_msg = Some((e, true));
                    });
                }
            });
        }
        if botao(ui, Rect::from_min_size(pos2(caixa.right() - 24.0 - 140.0 - 10.0 - 140.0, y + 22.0), vec2(140.0, 46.0)), "des-cancelar", "Cancelar", Estilo::Contorno, 14.0, ativo) {
            std::process::exit(0);
        }
    }

    fn tela_banido(&mut self, ui: &mut egui::Ui, b: &Value, area: Rect) {
        let p = ui.painter().clone();
        p.rect_filled(area, CornerRadius::ZERO, BG);
        degrade(&p, area, &[(0.0, Color32::from_rgba_unmultiplied(255, 0, 110, 40)), (0.55, Color32::TRANSPARENT), (1.0, Color32::TRANSPARENT)], true);
        let arrasto = ui.interact(area, egui::Id::new("arrastar-ban"), Sense::click_and_drag());
        // comeca a arrastar ja no clique (sem esperar o mouse andar), e o Windows move a janela
        if arrasto.is_pointer_button_down_on() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        let s = |k: &str| b.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let tipo = if s("tipo").is_empty() { "Conta e computador".to_string() } else { s("tipo") };
        let data = |k: &str| b.get(k).and_then(|v| v.as_i64()).map(data_br);
        let linhas = [
            ("MOTIVO", if s("motivo").is_empty() { "Trapaça detectada".into() } else { s("motivo") }),
            ("BANIMENTO", b.get("id").and_then(|v| v.as_i64()).filter(|i| *i > 0).map(|i| format!("#{i}")).unwrap_or_else(|| "-".into())),
            ("TIPO", tipo.clone()),
            ("DESDE", data("desde").unwrap_or_else(|| "-".into())),
            ("ATÉ", data("ate").unwrap_or_else(|| "Permanente".into())),
        ];
        let x = LARGURA / 2.0 - 280.0;
        let mut y = 70.0;
        p.image(self.rec.logo.id(), Rect::from_min_size(pos2(x, y), vec2(38.0, 38.0)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        y += 52.0;
        texto(&p, pos2(x, y), Align2::LEFT_TOP, "RIVER ANTICHEAT", corpo_sb(11.0), ACCENT2, 1.8);
        y += 22.0;
        let r = texto(&p, pos2(x, y), Align2::LEFT_TOP, "VOCÊ ESTÁ ", clash(46.0), Color32::WHITE, 0.0);
        texto(&p, pos2(r.right(), y), Align2::LEFT_TOP, "BANIDO", clash(46.0), ACCENT, 0.0);
        y += 56.0;
        let sub = if tipo.to_lowercase().contains("computador") { "Esta conta e este computador não podem mais jogar o River Battle" } else { "Esta conta não pode mais jogar o River Battle" };
        texto(&p, pos2(x, y), Align2::LEFT_TOP, sub, corpo(15.0), TEXTO2, 0.0);
        y += 34.0;
        for (rot, valor) in linhas {
            let mut job = egui::text::LayoutJob::default();
            job.wrap.max_width = 560.0 - 14.0 - 120.0 - 14.0;
            job.append(&valor, 0.0, egui::TextFormat { font_id: corpo(14.0), color: FG, ..Default::default() });
            let g = p.layout_job(job);
            let h = g.size().y.max(18.0) + 22.0;
            let r = Rect::from_min_size(pos2(x, y), vec2(560.0, h));
            p.rect_filled(r, CornerRadius::ZERO, PANEL);
            texto(&p, pos2(x + 14.0, y + 11.0), Align2::LEFT_TOP, rot, corpo_sb(11.0), MUTED, 1.3);
            p.galley(pos2(x + 14.0 + 120.0 + 12.0, y + 11.0), g, FG);
            y += h + 1.0;
        }
        y += 14.0;
        texto(&p, pos2(x, y), Align2::LEFT_TOP, "Se acha que foi engano, recorra pelo Discord do River informando o número do banimento", corpo(13.0), MUTED, 0.0);
        y += 32.0;
        if botao(ui, Rect::from_min_size(pos2(x, y), vec2(140.0, 46.0)), "ban-recorrer", "Recorrer", Estilo::Rosa, 14.0, true) {
            let url = b.get("recurso").and_then(|v| v.as_str()).filter(|u| !u.is_empty()).unwrap_or("https://jogueriver.pro/#banido").to_string();
            let _ = abrir_link(url);
        }
        if botao(ui, Rect::from_min_size(pos2(x + 150.0, y), vec2(226.0, 46.0)), "ban-fechar", "Fechar o launcher", Estilo::Contorno, 14.0, true) {
            std::process::exit(0);
        }
    }

    fn modal(&mut self, ui: &mut egui::Ui, area: Rect, msg: &str, titulo: Option<&str>, botoes: &[(&str, &str, Estilo)]) -> Option<String> {
        let p = ui.painter().clone();
        p.rect_filled(area, CornerRadius::ZERO, Color32::from_black_alpha(153));
        let _ = ui.interact(area, egui::Id::new("fundo-modal"), Sense::click());
        let largura = 420.0;
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = largura - 52.0;
        if let Some(t) = titulo {
            job.append(&format!("{t}\n"), 0.0, egui::TextFormat { font_id: corpo_b(15.0), color: FG, ..Default::default() });
        }
        job.append(msg, 0.0, egui::TextFormat { font_id: corpo(15.0), color: FG, ..Default::default() });
        let g = p.layout_job(job);
        let altura = 26.0 + g.size().y + 20.0 + 46.0 + 26.0;
        let caixa = Rect::from_center_size(area.center(), vec2(largura, altura));
        p.rect_filled(caixa.expand(1.0), CornerRadius::same(15), Color32::from_white_alpha(26));
        p.rect_filled(caixa, CornerRadius::same(14), Color32::from_rgb(21, 18, 26));
        p.galley(caixa.min + vec2(26.0, 26.0), g, FG);
        let mut x = caixa.right() - 26.0;
        let mut escolhido = None;
        for (id, rot, estilo) in botoes.iter().rev() {
            let w = medir(&p, &rot.to_uppercase(), clash_m(14.0), 0.84).x + 52.0;
            x -= w;
            if botao(ui, Rect::from_min_size(pos2(x, caixa.bottom() - 26.0 - 46.0), vec2(w, 46.0)), id, rot, *estilo, 14.0, true) {
                escolhido = Some(id.to_string());
            }
            x -= 10.0;
        }
        escolhido
    }

    // Janelinha da senha do servidor (so quando o servidor esta com senha, na hora de jogar)
    fn modal_senha(&mut self, ui: &mut egui::Ui, area: Rect) -> Option<bool> {
        let p = ui.painter().clone();
        p.rect_filled(area, CornerRadius::ZERO, Color32::from_black_alpha(153));
        let _ = ui.interact(area, egui::Id::new("fundo-senha"), Sense::click());
        let caixa = Rect::from_center_size(area.center(), vec2(420.0, 220.0));
        p.rect_filled(caixa.expand(1.0), CornerRadius::same(15), Color32::from_white_alpha(26));
        p.rect_filled(caixa, CornerRadius::same(14), Color32::from_rgb(21, 18, 26));
        texto(&p, caixa.min + vec2(26.0, 26.0), Align2::LEFT_TOP, "SENHA DO SERVIDOR", corpo_b(9.5), MUTED, 1.9);
        texto(&p, caixa.min + vec2(26.0, 44.0), Align2::LEFT_TOP, "O servidor está fechado com senha", corpo(15.0), FG, 0.0);
        let campo = Rect::from_min_size(caixa.min + vec2(26.0, 80.0), vec2(368.0, 44.0));
        caixa_texto(ui, campo, &mut self.senha_local, "Digite a senha", true, preto(0.82), true);
        let enter = ui.ctx().input(|i| i.key_pressed(egui::Key::Enter)) && !self.senha_local.is_empty();
        let mut r = None;
        if botao(ui, Rect::from_min_size(pos2(caixa.right() - 26.0 - 130.0, caixa.bottom() - 26.0 - 46.0), vec2(130.0, 46.0)), "senha-ok", "Entrar", Estilo::Rosa, 14.0, !self.senha_local.is_empty()) || enter {
            r = Some(true);
        }
        if botao(ui, Rect::from_min_size(pos2(caixa.right() - 26.0 - 130.0 - 10.0 - 130.0, caixa.bottom() - 26.0 - 46.0), vec2(130.0, 46.0)), "senha-nao", "Cancelar", Estilo::Contorno, 14.0, true) {
            self.senha_local.clear();
            r = Some(false);
        }
        r
    }

    fn carregando(&self, ui: &mut egui::Ui, area: Rect, desde: Option<Instant>, inicio: f64) {
        let tempo = ui.ctx().input(|i| i.time);
        // some suavemente depois de pronto (no minimo 1,2 s de tela)
        let opac = match desde {
            Some(d) => {
                let espera = (1.2 - (tempo - inicio)).max(0.0) as f32;
                let passou = d.elapsed().as_secs_f32() - espera;
                (1.0 - passou / 0.6).clamp(0.0, 1.0)
            }
            None => 1.0,
        };
        if opac <= 0.0 {
            return;
        }
        let p = ui.painter().clone();
        p.rect_filled(area, CornerRadius::ZERO, BG.gamma_multiply(opac));
        let _ = ui.interact(area, egui::Id::new("fundo-carregando"), Sense::click());
        let c = area.center();
        let pulso = 1.0 + 0.04 * ((tempo * 4.0).sin() as f32);
        p.image(self.rec.logo.id(), Rect::from_center_size(c + vec2(0.0, -40.0), vec2(64.0, 64.0) * pulso), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE.gamma_multiply(opac));
        let w1 = medir(&p, "RIVER ", clash(22.0), 0.4).x;
        let w2 = medir(&p, "BATTLE", clash(22.0), 0.4).x;
        texto(&p, pos2(c.x - (w1 + w2) / 2.0, c.y + 12.0), Align2::LEFT_CENTER, "RIVER ", clash(22.0), Color32::WHITE.gamma_multiply(opac), 0.4);
        texto(&p, pos2(c.x - (w1 + w2) / 2.0 + w1, c.y + 12.0), Align2::LEFT_CENTER, "BATTLE", clash(22.0), ACCENT.gamma_multiply(opac), 0.4);
        let trilho = Rect::from_center_size(c + vec2(0.0, 40.0), vec2(180.0, 2.0));
        p.rect_filled(trilho, CornerRadius::ZERO, Color32::from_white_alpha(20).gamma_multiply(opac));
        let fase = (tempo % 1.0) as f32;
        let ini = trilho.left() + (fase * 3.5 - 1.0) * 72.0;
        let seg = Rect::from_min_max(pos2(ini.max(trilho.left()), trilho.top()), pos2((ini + 72.0).min(trilho.right()), trilho.bottom()));
        if seg.width() > 0.0 {
            p.rect_filled(seg, CornerRadius::ZERO, ACCENT.gamma_multiply(opac));
        }
        texto(&p, c + vec2(0.0, 62.0), Align2::CENTER_CENTER, "CARREGANDO LAUNCHER", corpo_b(10.0), MUTED.gamma_multiply(opac), 2.4);
        ui.ctx().request_repaint();
    }
}

async fn alternar_manutencao(ligar: bool) {
    match manutencao(est(), ligar).await {
        Ok(r) => {
            let m = r.get("manutencao").and_then(|v| v.as_bool()).unwrap_or(false);
            com(|t| {
                t.manutencao = m;
                t.aviso = Some((if m { "Servidor em manutenção. Só a administração entra." } else { "Manutenção desligada. O servidor voltou para todos." }.into(), false));
            });
        }
        Err(e) => aviso(&e, true),
    }
}

fn data_br(ms: i64) -> String {
    // horario de Brasilia (UTC-3), igual ao do site
    let s = ms / 1000 - 3 * 3600;
    let (dias, resto) = (s.div_euclid(86400), s.rem_euclid(86400));
    let z = dias + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let dia = doy - (153 * mp + 2) / 5 + 1;
    let mes = if mp < 10 { mp + 3 } else { mp - 9 };
    let ano = yoe + era * 400 + if mes <= 2 { 1 } else { 0 };
    format!("{dia:02}/{mes:02}/{ano} às {:02}:{:02}", resto / 3600, (resto % 3600) / 60)
}

static INICIO: OnceLock<f64> = OnceLock::new();

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // Icone grande (barra de tarefas): o eframe so poe o pequeno, entao a barra ficava sem icone
        if !self.icone_ok {
            self.icone_ok = icone_barra_tarefas();
        }
        let inicio = *INICIO.get_or_init(|| ctx.input(|i| i.time));
        // foto do Discord: vira textura aqui, na thread da tela
        let avatar = com(|t| t.avatar_rgba.clone());
        if let Some((url, px, tam)) = avatar {
            if !px.is_empty() && self.rec.avatar.as_ref().map(|a| a.0 != url).unwrap_or(true) {
                let tex = ctx.load_texture("avatar", egui::ColorImage::from_rgba_unmultiplied(tam, &px), egui::TextureOptions::LINEAR);
                self.rec.avatar = Some((url, tex));
            }
        }
        // Desenha a partir de uma copia; os cliques mudam o estado real pelo com() (sem segurar a trava)
        let t = {
            let g = TELA.get().expect("tela").lock().unwrap();
            g.clone()
        };
        let area = Rect::from_min_size(Pos2::ZERO, vec2(LARGURA, ALTURA));
        ui.painter().rect_filled(area, CornerRadius::ZERO, BG);

        // Uma copia do estado e desenhada; as mudancas feitas pelos cliques voltam pelo com()
        let copia = t;
        if let Some(b) = copia.banido.clone() {
            self.tela_banido(ui, &b, area);
            self.topo_minimo(ui, area);
        } else {
            self.principal(ui, &copia, area);
            if copia.instalar {
                self.painel_instalar(ui, &copia, area);
            } else if copia.desinstalar {
                self.painel_desinstalar(ui, &copia, area);
            } else if copia.painel {
                self.painel_config(ui, &copia, area);
            }
            self.topo(ui, &copia, area);
            if copia.sem_site && !copia.jogando && copia.carregado.is_some() {
                if self.modal(ui, area, "O River Launcher precisa de internet para abrir. Confira sua conexão.", Some("Sem conexão com a internet"), &[("offline-tentar", "Tentar de novo", Estilo::Rosa)]).is_some() {
                    tarefa(buscar_site());
                }
            }
            if let Some(Pergunta::Senha) = copia.pergunta.clone() {
                match self.modal_senha(ui, area) {
                    Some(true) => {
                        let s = std::mem::take(&mut self.senha_local);
                        com(|t| {
                            t.pergunta = None;
                            t.senha_srv = s;
                        });
                        tarefa(jogar_tela());
                    }
                    Some(false) => com(|t| t.pergunta = None),
                    None => {}
                }
            }
            if let Some(Pergunta::Manutencao) = copia.pergunta.clone() {
                match self.modal(ui, area, "Pôr o servidor em manutenção? Só a administração vai conseguir entrar.", None, &[("conf-nao", "Cancelar", Estilo::Contorno), ("conf-sim", "Confirmar", Estilo::Rosa)]).as_deref() {
                    Some("conf-sim") => {
                        com(|t| t.pergunta = None);
                        tarefa(alternar_manutencao(true));
                    }
                    Some(_) => com(|t| t.pergunta = None),
                    None => {}
                }
            }
        }
        self.carregando(ui, area, copia.carregado, inicio);
        if copia.baixando.is_some() || copia.abrindo || copia.entrando.is_some() {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
    }
}

impl App {
    // Na tela de banido so ficam minimizar e fechar
    fn topo_minimo(&mut self, ui: &mut egui::Ui, _area: Rect) {
        let t = Tela { banido: Some(Value::Null), ..Default::default() };
        self.topo(ui, &t, _area);
    }
}

pub fn rodar(estado: Estado) {
    let estado: &'static Estado = Box::leak(Box::new(estado));
    let _ = ESTADO.set(estado);
    let _ = TELA.set(Arc::new(Mutex::new(Tela::default())));
    let _ = RT.set(tokio::runtime::Builder::new_multi_thread().worker_threads(3).enable_all().build().expect("runtime"));
    #[cfg(debug_assertions)]
    if let Ok(previa) = std::env::var("RIVER_PREVIA") {
        // so para tirar print das telas em teste: nao roda o fluxo real
        com(|t| {
            t.versao = VERSAO.into();
            t.carregado = Some(Instant::now());
            t.site = Some(json!({ "online": 1284, "endereco": "45.157.16.27:22010", "clienteVersao": "river-b47" }));
            t.cliente = Some("river-b47".into());
            t.logado = true;
            t.pasta_cliente = "C:\\Users\\Jogador\\AppData\\Local\\pro.jogueriver.launcher\\cliente".into();
            t.pasta_launcher = "C:\\Users\\Jogador\\AppData\\Local\\pro.jogueriver.launcher\\launcher".into();
            t.conta = Some(Conta { id: 1, nome: "Barros".into(), avatar: String::new() });
            t.admin = true;
            match previa.as_str() {
                "config" => { t.painel = true; t.aba = Some(Aba::Jogo); t.cj = Some(ConfigJogo { nick: "Barros".into(), tela: 1, fps: "144".into(), fov: 85.0, volumes: [80.0, 100.0, 60.0, 0.0, 100.0] }); t.cj_msg = ("As mudanças valem na próxima vez que o jogo abrir".into(), 0); }
                "launcher" => { t.painel = true; t.aba = Some(Aba::Launcher); }
                "admin" => { t.painel = true; t.aba = Some(Aba::Admin); t.manutencao = true; }
                "audio" => { t.painel = true; t.aba = Some(Aba::Audio); t.cj = Some(ConfigJogo { nick: "Barros".into(), tela: 1, fps: "144".into(), fov: 85.0, volumes: [80.0, 100.0, 60.0, 0.0, 100.0] }); t.cj_msg = ("Salvo".into(), 1); }
                "banido" => t.banido = Some(json!({ "id": 37, "tipo": "Conta e computador", "motivo": "AntiCheat: Programa de trapaça aberto: cheatengine-x86_64.exe", "desde": 1797257821000i64, "ate": null })),
                "instalar" => t.instalar = true,
                "desinstalar" => t.desinstalar = true,
                "baixando" => { t.baixando = Some(("baixando".into(), 92_000_000, 221_176_471)); t.aviso = Some(("Baixando o River Battle, 211 MB. Não feche o launcher".into(), false)); }
                "erro" => { t.aviso = Some(("Feche isto para jogar: cheatengine-x86_64.exe".into(), true)); }
                "offline" => t.sem_site = true,
                _ => {}
            }
        });
    } else {
        tarefa(inicio());
    }
    #[cfg(not(debug_assertions))]
    tarefa(inicio());

    let icone = image::load_from_memory(include_bytes!("../icons/128x128.png")).ok().map(|i| {
        let i = i.to_rgba8();
        egui::IconData { width: i.width(), height: i.height(), rgba: i.into_raw() }
    });
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("River Launcher")
        .with_inner_size([LARGURA, ALTURA])
        .with_resizable(false)
        .with_maximize_button(false)
        .with_decorations(false);
    if let Some(i) = icone {
        viewport = viewport.with_icon(Arc::new(i));
    }
    // Placa de video: OpenGL primeiro (arrasta a janela liso no Windows); se o PC nao tiver, DirectX 12/Vulkan (wgpu)
    for renderer in [eframe::Renderer::Glow, eframe::Renderer::Wgpu] {
        let opcoes = eframe::NativeOptions { viewport: viewport.clone(), renderer, centered: true, ..Default::default() };
        let r = eframe::run_native(
            "River Launcher",
            opcoes,
            Box::new(|cc| {
                let _ = CTX.set(cc.egui_ctx.clone());
                fontes(&cc.egui_ctx);
                estilo(&cc.egui_ctx);
                Ok(Box::new(App {
                    rec: Recursos {
                        hero: textura(&cc.egui_ctx, "hero", include_bytes!("../recursos/hero.jpg")),
                        logo: textura(&cc.egui_ctx, "logo", include_bytes!("../recursos/r.png")),
                        avatar: None,
                    },
                    senha_local: String::new(),
                    endereco_local: String::new(),
                    des_tudo: false,
                    icone_ok: false,
                }))
            }),
        );
        if r.is_ok() {
            return;
        }
    }
}

// Visual dos componentes prontos (listas, sliders) com as cores do River
fn estilo(ctx: &egui::Context) {
    ctx.set_visuals_of(egui::Theme::Dark, {
        let mut v = egui::Visuals::dark();
        v.panel_fill = BG;
        v.window_fill = PANEL;
        v.extreme_bg_color = BG2;
        v.selection.bg_fill = ACCENT;
        v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
        v.window_corner_radius = CornerRadius::ZERO;
        v.menu_corner_radius = CornerRadius::ZERO;
        v.window_stroke = Stroke::new(1.0, linha2());
        for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            w.corner_radius = CornerRadius::ZERO;
            w.bg_stroke = Stroke::NONE;
        }
        v.widgets.inactive.bg_fill = BG2;
        v.widgets.inactive.weak_bg_fill = BG2;
        v.widgets.hovered.bg_fill = PANEL2;
        v.widgets.hovered.weak_bg_fill = PANEL2;
        v.widgets.active.bg_fill = PANEL2;
        v.widgets.active.weak_bg_fill = PANEL2;
        v.widgets.open.weak_bg_fill = PANEL2;
        v.widgets.inactive.fg_stroke = Stroke::new(1.0, Color32::from_rgb(230, 224, 231));
        v.widgets.hovered.fg_stroke = Stroke::new(1.0, Color32::WHITE);
        v.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
        v.slider_trailing_fill = true;
        v.handle_shape = egui::style::HandleShape::Rect { aspect_ratio: 0.66 };
        v
    });
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        s.spacing.slider_width = 380.0;
        s.spacing.interact_size.y = 38.0;
        s.spacing.button_padding = vec2(12.0, 9.0);
        s.text_styles.insert(egui::TextStyle::Button, corpo(14.0));
        s.text_styles.insert(egui::TextStyle::Body, corpo(14.0));
    });
}
