#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod anticheat;
mod chaves;
mod hwid;
mod seguranca;
mod tela;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

// Endereço do site. O IP do servidor, o pacote do cliente, a lista de programas proibidos
// e a versão mínima vêm de /api/launcher/config, então mudam pelo site sem gerar launcher novo.
const SITE: &str = "https://jogueriver.pro";
const ENDERECO_RESERVA: &str = "144.225.189.145:22958";
const VERSAO: &str = env!("CARGO_PKG_VERSION");
// O cliente do River é um fork do MTA e mantém o nome do executável original por dentro.
const EXE_CLIENTE: &str = "River Battle.exe";
const EXE_CLIENTE_ANTIGO: &str = "Multi Theft Auto.exe";
const ARQUIVO_TOKEN: &str = "river.token";
const EXE_LAUNCHER: &str = "River Launcher.exe";
// Nome do mutex que o launcher segura enquanto está vivo. O jogo confere este mutex: se o launcher
// for fechado (até à força), o mutex some e o jogo se fecha sozinho (fechar o launcher = cair do servidor).
const MUTEX_LAUNCHER: &str = "RiverLauncherVivo";
// Lista embutida de ferramentas de trapaça (pedaços de nome de processo). Entra junto da lista que o
// site manda (programas proibidos), pra o anticheat pegar o óbvio mesmo sem configurar nada no site.
const TRAPACAS: [&str; 20] = [
    "cheatengine", "cheat engine", "ceserver", "artmoney", "squalr", "x64dbg", "x32dbg", "ollydbg",
    "ida64", "ghidra", "processhacker", "scylla", "reclass", "extremeinjector", "xenos", "winject",
    "injector", "kiddions", "wemod", "mod menu",
];
// Versão do MTA em que o cliente do River se baseia: é o nome da chave dele no registro do Windows.
const VERSAO_MTA: &str = "1.7";
const CHAVE_MTA: &str = "SOFTWARE\\Multi Theft Auto: San Andreas All";
// O pacote do cliente só é aceito destes endereços.
const ORIGENS_CLIENTE: [&str; 2] = ["https://github.com/", "https://jogueriver.pro/"];
// Usado quando o site ainda não informa onde está o pacote do cliente.
// Aplicativo "River Battle" no Discord (o mesmo do login do site), usado na atividade do perfil
const DISCORD_APP: &str = "1563395672923705424";
const DISCORD_IMAGEM: &str = "https://jogueriver.pro/img/favicon-180.png";
// Onde o fluxo do GitHub publica cada versão nova do launcher (Release fixa "launcher" do fork).
const MANIFESTO_LAUNCHER: &str = "https://github.com/riverbattle/mtasa-blue/releases/download/launcher/launcher.json";
// Configurações do jogo que o launcher edita (arquivo MTA/config/coreconfig.xml do cliente)
const CHAVES_JOGO: [&str; 10] = [
    "nick", "fps_limit", "mastervolume", "sfxvolume", "radiovolume", "mtavolume", "voicevolume", "display_windowed", "display_fullscreen_style", "fov",
];
const MANIFESTO_PADRAO: &str = "https://github.com/riverbattle/mtasa-blue/releases/latest/download/cliente.json";

#[derive(Default, Serialize, Deserialize, Clone)]
struct Dados {
    token: Option<String>,
    cliente: Option<String>,
    // Endereço de teste (ex.: 127.0.0.1:22003). Vazio = servidor oficial.
    endereco: Option<String>,
    // Anticheat: "foto" dos arquivos do jogo tirada logo depois de instalar/atualizar
    integridade: Option<std::collections::HashMap<String, anticheat::ArquivoConferido>>,
}

#[derive(Deserialize, Clone)]
struct Manifesto {
    versao: String,
    url: String,
    sha256: String,
    tamanho: u64,
    // Assinatura Ed25519 de "versao|url|sha256|tamanho", feita no GitHub com o segredo RIVER_ASSINATURA.
    #[serde(default)]
    assinatura: String,
}

struct Estado {
    http: reqwest::Client,
    http_download: reqwest::Client,
    base: PathBuf,
    dados: Mutex<Dados>,
    proibidos: Mutex<Vec<String>>,
    manifesto: Mutex<Option<String>>,
    baixando: AtomicBool,
    presenca: Mutex<std::sync::mpsc::Sender<(String, String)>>,
    // Anticheat: o que existia na memoria do jogo quando ele abriu
    memoria: Mutex<anticheat::Memoria>,
    // Chaves dos resources protegidos, publicadas para o jogo (memoria da sessao do Windows)
    chaves: Mutex<chaves::Chaves>,
    // Aberto pelo "Desinstalar" do Windows (argumento --desinstalar)
    desinstalar: bool,
    // Identificacao do PC (banimento por PC), lida uma vez por abertura do launcher
    hwid: Mutex<Option<Vec<hwid::Componente>>>,
}

impl Estado {
    fn ler(&self) -> Dados {
        self.dados.lock().unwrap().clone()
    }
    fn gravar(&self, muda: impl FnOnce(&mut Dados)) {
        let mut d = self.dados.lock().unwrap();
        muda(&mut d);
        if let Ok(txt) = serde_json::to_string_pretty(&*d) {
            let _ = std::fs::write(self.base.join("launcher.json"), txt);
        }
    }
    fn pasta_launcher(&self) -> PathBuf {
        self.base.join("launcher")
    }
    // Instalado = rodando da pasta própria, ou de uma instalação feita pelo instalador comum
    fn instalado(&self) -> bool {
        if cfg!(debug_assertions) {
            return true;
        }
        let Ok(exe) = std::env::current_exe() else { return true };
        let Some(pasta) = exe.parent() else { return true };
        let aqui = pasta.to_string_lossy().to_lowercase();
        let alvo = self.pasta_launcher().to_string_lossy().to_lowercase();
        aqui.trim_end_matches('\\') == alvo.trim_end_matches('\\') || pasta.join("uninstall.exe").is_file()
    }
    fn pasta_cliente(&self) -> PathBuf {
        self.base.join("cliente")
    }
    // O executável do jogo: o nome novo, ou o antigo enquanto o pacote instalado ainda for de antes da troca
    fn exe_cliente(&self) -> PathBuf {
        let novo = self.pasta_cliente().join(EXE_CLIENTE);
        if novo.is_file() {
            novo
        } else {
            self.pasta_cliente().join(EXE_CLIENTE_ANTIGO)
        }
    }
    fn cliente_instalado(&self) -> Option<String> {
        if self.exe_cliente().is_file() {
            self.ler().cliente
        } else {
            None
        }
    }
}

// Atividade no perfil do Discord ("Jogando River Battle"). Roda numa thread própria e
// tenta reconectar a cada atualização, então funciona mesmo se o Discord abrir depois.
fn iniciar_presenca() -> std::sync::mpsc::Sender<(String, String)> {
    use discord_rich_presence::{activity, DiscordIpc, DiscordIpcClient};
    let (envia, recebe) = std::sync::mpsc::channel::<(String, String)>();
    std::thread::spawn(move || {
        let inicio = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        let mut cliente: Option<DiscordIpcClient> = None;
        while let Ok((detalhes, situacao)) = recebe.recv() {
            if cliente.is_none() {
                if let Ok(mut novo) = DiscordIpcClient::new(DISCORD_APP) {
                    if novo.connect().is_ok() {
                        cliente = Some(novo);
                    }
                }
            }
            let Some(c) = cliente.as_mut() else { continue };
            let mut atividade = activity::Activity::new()
                .details(&detalhes)
                .assets(activity::Assets::new().large_image(DISCORD_IMAGEM).large_text("River Battle"))
                .timestamps(activity::Timestamps::new().start(inicio))
                .buttons(vec![activity::Button::new("Jogar River Battle", "https://jogueriver.pro")]);
            if !situacao.is_empty() {
                atividade = atividade.state(&situacao);
            }
            if c.set_activity(atividade).is_err() {
                let _ = c.close();
                cliente = None;
            }
        }
    });
    envia
}

fn presenca(estado: &Estado, detalhes: String, situacao: String) {
    let corta = |t: String| t.chars().take(100).collect::<String>();
    let _ = estado.presenca.lock().unwrap().send((corta(detalhes), corta(situacao)));
}

async fn pedir(estado: &Estado, post: bool, caminho: &str, corpo: Value) -> Result<(u16, Value), String> {
    let url = format!("{SITE}{caminho}");
    let req = if post { estado.http.post(url).json(&corpo) } else { estado.http.get(url) };
    let resp = req.send().await.map_err(|_| "Sem conexão com o River Battle".to_string())?;
    let status = resp.status().as_u16();
    let valor = resp.json::<Value>().await.unwrap_or(Value::Null);
    Ok((status, valor))
}

fn versao_maior(a: &str, b: &str) -> bool {
    let numeros = |v: &str| v.split('.').map(|p| p.parse::<u32>().unwrap_or(0)).collect::<Vec<u32>>();
    let (x, y) = (numeros(a), numeros(b));
    for i in 0..3 {
        let (p, q) = (x.get(i).copied().unwrap_or(0), y.get(i).copied().unwrap_or(0));
        if p != q {
            return p > q;
        }
    }
    false
}

fn valor_valido(chave: &str, valor: &str) -> bool {
    let inteiro = |min: i64, max: i64| valor.parse::<i64>().map(|n| n >= min && n <= max).unwrap_or(false);
    match chave {
        "nick" => (1..=22).contains(&valor.len()) && valor.chars().all(|c| c.is_ascii_graphic() && !matches!(c, '<' | '>' | '&' | '"' | '\'')),
        "fps_limit" => valor == "0" || inteiro(25, 1000),
        "mastervolume" | "sfxvolume" | "radiovolume" | "mtavolume" | "voicevolume" => valor.parse::<f32>().map(|n| (0.0..=1.0).contains(&n)).unwrap_or(false),
        "display_windowed" => inteiro(0, 1),
        "display_fullscreen_style" => inteiro(0, 3),
        "fov" => inteiro(70, 100),
        _ => false,
    }
}

// Lê o valor de <chave> dentro de <settings>
fn ler_no(xml: &str, chave: &str) -> Option<String> {
    let ini = xml.find("<settings>")?;
    let fim = ini + xml[ini..].find("</settings>")?;
    let regiao = &xml[ini..fim];
    let abre = format!("<{chave}>");
    let a = regiao.find(&abre)? + abre.len();
    let f = regiao[a..].find(&format!("</{chave}>"))?;
    Some(regiao[a..a + f].trim().to_string())
}

// Grava <chave>valor</chave> dentro de <settings>, criando o que faltar
fn gravar_no(xml: &mut String, chave: &str, valor: &str) {
    if !xml.contains("<settings>") || !xml.contains("</settings>") {
        *xml = "<mainconfig>\n    <settings>\n    </settings>\n</mainconfig>\n".to_string();
    }
    let ini = xml.find("<settings>").unwrap_or(0);
    let fim = ini + xml[ini..].find("</settings>").unwrap_or(0);
    let novo = format!("<{chave}>{valor}</{chave}>");
    let (abre, fecha) = (format!("<{chave}>"), format!("</{chave}>"));
    if let Some(a) = xml[ini..fim].find(&abre) {
        let a = ini + a;
        if let Some(f) = xml[a..fim].find(&fecha) {
            xml.replace_range(a..a + f + fecha.len(), &novo);
            return;
        }
    }
    for vazio in [format!("<{chave} />"), format!("<{chave}/>")] {
        if let Some(a) = xml[ini..fim].find(&vazio) {
            xml.replace_range(ini + a..ini + a + vazio.len(), &novo);
            return;
        }
    }
    xml.insert_str(fim, &format!("    {novo}\n    "));
}

fn endereco_valido(e: &str) -> bool {
    !e.is_empty() && e.len() <= 80 && e.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '-'))
}

fn erro_de(valor: &Value, padrao: &str) -> String {
    valor.get("erro").and_then(|e| e.as_str()).unwrap_or(padrao).to_string()
}

#[cfg(windows)]
fn pasta_gta() -> Option<String> {
    use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY};
    use winreg::RegKey;
    let chave = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags("SOFTWARE\\Multi Theft Auto: San Andreas All\\Common", KEY_READ | KEY_WOW64_32KEY)
        .ok()?;
    let pasta = chave.get_value::<String, _>("GTA:SA Path").ok()?;
    Path::new(&pasta).join("gta_sa.exe").is_file().then_some(pasta)
}

#[cfg(not(windows))]
fn pasta_gta() -> Option<String> {
    None
}

// O cliente (como o MTA original) só abre se achar no registro a pasta em que foi instalado,
// e precisa poder gravar na chave dele e em ProgramData. O instalador oficial do MTA faz isso;
// aqui quem faz é o launcher, uma vez, com permissão de administrador.
#[cfg(windows)]
fn sistema_pronto(cliente: &Path) -> bool {
    use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY};
    use winreg::RegKey;
    let Ok(chave) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(format!("{CHAVE_MTA}\\{VERSAO_MTA}"), KEY_READ | KEY_WOW64_32KEY) else {
        return false;
    };
    let Ok(gravado) = chave.get_value::<String, _>("Last Install Location") else { return false };
    // Marca de que o serviço do anticheat já foi instalado por este launcher
    if chave.get_value::<String, _>("River Preparado").map(|v| v != "2").unwrap_or(true) {
        return false;
    }
    let dados = std::env::var("ProgramData").map(|p| Path::new(&p).join("MTA San Andreas All").join(VERSAO_MTA).is_dir()).unwrap_or(false);
    dados && gravado.trim_end_matches('\\').eq_ignore_ascii_case(cliente.to_string_lossy().trim_end_matches('\\'))
}

#[cfg(not(windows))]
fn sistema_pronto(_cliente: &Path) -> bool {
    true
}

#[cfg(windows)]
fn preparar_sistema(base: &Path, cliente: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let aspas = |p: &Path| p.to_string_lossy().replace('\'', "''");
    let script = format!(
        r#"$ErrorActionPreference = 'Stop'
$cliente = '{cliente}'
$raiz = 'HKLM:\SOFTWARE\WOW6432Node\Multi Theft Auto: San Andreas All'
foreach ($k in $raiz, "$raiz\Common", "$raiz\{versao}") {{ if (-not (Test-Path $k)) {{ New-Item -Path $k -Force | Out-Null }} }}
Set-ItemProperty -Path "$raiz\{versao}" -Name 'Last Install Location' -Value $cliente
$usuarios = New-Object System.Security.Principal.SecurityIdentifier('S-1-5-32-545')
$acl = Get-Acl $raiz
$acl.AddAccessRule((New-Object System.Security.AccessControl.RegistryAccessRule($usuarios, 'FullControl', 'ContainerInherit,ObjectInherit', 'None', 'Allow')))
Set-Acl -Path $raiz -AclObject $acl
$dados = Join-Path $env:ProgramData 'MTA San Andreas All'
foreach ($p in 'Common', '{versao}') {{ New-Item -ItemType Directory -Force (Join-Path $dados $p) | Out-Null }}
& icacls.exe $dados /grant '*S-1-5-32-545:(OI)(CI)M' /T /C | Out-Null
$exe = Join-Path $cliente 'River Battle.exe'
if (-not (Test-Path $exe)) {{ $exe = Join-Path $cliente 'Multi Theft Auto.exe' }}
if (Test-Path $exe) {{ Start-Process -FilePath $exe -ArgumentList '/nolaunch /kdinstall' -WorkingDirectory $cliente -Wait }}
Set-ItemProperty -Path "$raiz\{versao}" -Name 'River Preparado' -Value '2'
"#,
        cliente = aspas(cliente),
        versao = VERSAO_MTA
    );
    let arquivo = base.join("preparar.ps1");
    // Com BOM, para o PowerShell do Windows ler direito pastas de usuário com acento
    let mut conteudo = vec![0xEF, 0xBB, 0xBF];
    conteudo.extend_from_slice(script.as_bytes());
    std::fs::write(&arquivo, conteudo).map_err(|_| "Não consegui preparar a instalação do jogo".to_string())?;

    let comando = format!(
        "$p = Start-Process -FilePath powershell.exe -Verb RunAs -Wait -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile -ExecutionPolicy Bypass -File \"{}\"'; exit $p.ExitCode",
        aspas(&arquivo)
    );
    let saida = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-Command", &comando])
        .creation_flags(0x0800_0000)
        .status();
    let _ = std::fs::remove_file(&arquivo);
    match saida {
        Ok(s) if s.success() && sistema_pronto(cliente) => Ok(()),
        _ => Err("O Windows precisa da sua permissão para registrar o jogo. Clique em Jogar de novo e responda Sim".into()),
    }
}

#[cfg(not(windows))]
fn preparar_sistema(_base: &Path, _cliente: &Path) -> Result<(), String> {
    Ok(())
}

fn processos() -> Vec<String> {
    let mut sistema = sysinfo::System::new();
    sistema.refresh_processes();
    sistema.processes().values().map(|p| p.name().to_lowercase()).collect()
}

// O jogo do River cria a marca "RiverBattleJogando" enquanto roda. So o cliente do River a cria,
// entao isso nao confunde com o MTA comum (que usa os mesmos nomes de processo).
#[cfg(windows)]
fn jogo_river_aberto() -> bool {
    #[link(name = "kernel32")]
    extern "system" {
        fn OpenMutexW(acesso: u32, herdar: i32, nome: *const u16) -> *mut core::ffi::c_void;
        fn CloseHandle(h: *mut core::ffi::c_void) -> i32;
    }
    const SYNCHRONIZE: u32 = 0x0010_0000;
    let nome: Vec<u16> = "RiverBattleJogando\0".encode_utf16().collect();
    unsafe {
        let h = OpenMutexW(SYNCHRONIZE, 0, nome.as_ptr());
        if h.is_null() {
            false
        } else {
            CloseHandle(h);
            true
        }
    }
}

#[cfg(not(windows))]
fn jogo_river_aberto() -> bool {
    false
}

fn jogo_aberto() -> bool {
    jogo_river_aberto()
}

// Comando pro front-end perguntar, de forma leve, se o jogo ainda esta aberto (le o mutex do cliente).
fn jogo_esta_aberto() -> bool {
    jogo_river_aberto()
}

async fn buscar_manifesto(estado: &Estado) -> Result<Manifesto, String> {
    let url = estado.manifesto.lock().unwrap().clone().ok_or_else(|| "O jogo ainda não foi liberado para download".to_string())?;
    let resp = estado.http.get(url).send().await.map_err(|_| "Sem conexão para conferir o jogo".to_string())?;
    if !resp.status().is_success() {
        return Err("Não achei o pacote do jogo".into());
    }
    let m = resp.json::<Manifesto>().await.map_err(|_| "O pacote do jogo veio com dados inválidos".to_string())?;
    let origem_ok = ORIGENS_CLIENTE.iter().any(|o| m.url.starts_with(o));
    let hash_ok = m.sha256.len() == 64 && m.sha256.chars().all(|c| c.is_ascii_hexdigit());
    let versao_ok = !m.versao.is_empty() && m.versao.len() <= 40 && m.versao.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
    if !origem_ok || !hash_ok || !versao_ok || m.tamanho == 0 {
        return Err("O pacote do jogo veio com dados inválidos".into());
    }
    if !seguranca::manifesto_confiavel(&m.versao, &m.url, &m.sha256, m.tamanho, &m.assinatura) {
        return Err("O pacote do jogo não tem a assinatura do River. Tente de novo mais tarde".into());
    }
    Ok(m)
}

fn extrair(zip: &Path, destino: &Path) -> Result<(), String> {
    let falha = |_| "Não consegui instalar os arquivos do jogo".to_string();
    let arquivo = std::fs::File::open(zip).map_err(falha)?;
    let mut pacote = zip::ZipArchive::new(arquivo).map_err(|_| "O pacote do jogo está corrompido".to_string())?;
    for i in 0..pacote.len() {
        let mut item = pacote.by_index(i).map_err(|_| "O pacote do jogo está corrompido".to_string())?;
        // enclosed_name recusa caminhos que tentam sair da pasta de destino
        let Some(relativo) = item.enclosed_name() else { continue };
        let alvo = destino.join(relativo);
        if item.is_dir() {
            std::fs::create_dir_all(&alvo).map_err(falha)?;
            continue;
        }
        if let Some(pai) = alvo.parent() {
            std::fs::create_dir_all(pai).map_err(falha)?;
        }
        let mut saida = std::fs::File::create(&alvo).map_err(falha)?;
        std::io::copy(&mut item, &mut saida).map_err(falha)?;
    }
    Ok(())
}

async fn baixar_e_instalar(estado: &Estado) -> Result<String, String> {
    let m = buscar_manifesto(estado).await?;
    if jogo_aberto() {
        return Err("Feche o jogo antes de atualizar".into());
    }
    let parcial = estado.base.join("cliente.zip.parcial");
    let mut resp = estado.http_download.get(&m.url).send().await.map_err(|_| "Sem conexão para baixar o jogo".to_string())?;
    if !resp.status().is_success() {
        return Err("O download do jogo não está disponível agora".into());
    }
    let mut saida = std::fs::File::create(&parcial).map_err(|_| "Não consegui gravar na pasta do launcher".to_string())?;
    let mut hash = Sha256::new();
    let (mut baixado, mut ultimo) = (0u64, Instant::now());
    loop {
        let pedaco = resp.chunk().await.map_err(|_| "O download foi interrompido, tente de novo".to_string())?;
        let Some(pedaco) = pedaco else { break };
        saida.write_all(&pedaco).map_err(|_| "Sem espaço em disco para baixar o jogo".to_string())?;
        hash.update(&pedaco);
        baixado += pedaco.len() as u64;
        if baixado > m.tamanho {
            break;
        }
        if ultimo.elapsed() >= Duration::from_millis(250) {
            ultimo = Instant::now();
            tela::progresso("baixando", baixado, m.tamanho);
        }
    }
    drop(saida);
    let conferido: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if baixado != m.tamanho || conferido != m.sha256.to_lowercase() {
        let _ = std::fs::remove_file(&parcial);
        return Err("O arquivo baixado não confere, tente de novo".into());
    }

    tela::progresso("instalando", baixado, m.tamanho);
    let destino = estado.pasta_cliente();
    let zip = parcial.clone();
    // Extrai por cima da pasta atual: mantém as configurações e o cache de arquivos do jogador
    tokio::task::spawn_blocking(move || extrair(&zip, &destino))
        .await
        .map_err(|_| "Não consegui instalar os arquivos do jogo".to_string())??;
    let _ = std::fs::remove_file(&parcial);
    if !estado.exe_cliente().is_file() {
        return Err("O pacote do jogo veio incompleto".into());
    }
    // As telas agora vêm num arquivo único: a pasta solta de um pacote anterior sai, senão ela teria preferência
    let river = estado.pasta_cliente().join("MTA").join("river");
    if river.join("telas.riv").is_file() {
        let _ = std::fs::remove_dir_all(river.join("esc"));
    }
    // Depois da troca de nome do executável, o antigo que sobrou de um pacote anterior é apagado
    if estado.pasta_cliente().join(EXE_CLIENTE).is_file() {
        let _ = std::fs::remove_file(estado.pasta_cliente().join(EXE_CLIENTE_ANTIGO));
    }
    let versao = m.versao.clone();
    // Anticheat: tira a "foto" dos arquivos do jogo agora, que acabaram de vir conferidos pelo hash do pacote
    let pasta = estado.pasta_cliente();
    let base = tokio::task::spawn_blocking(move || anticheat::base_integridade(&pasta)).await.unwrap_or_default();
    estado.gravar(|d| {
        d.cliente = Some(versao);
        d.integridade = Some(base);
    });
    Ok(m.versao)
}

fn estado_inicial(estado: &Estado) -> Value {
    json!({
        "desinstalar": estado.desinstalar,
        "versao": VERSAO,
        "cliente": estado.cliente_instalado(),
        "pastaCliente": estado.pasta_cliente().to_string_lossy(),
        "gta": pasta_gta(),
        "logado": estado.ler().token.is_some(),
        "enderecoTeste": estado.ler().endereco,
        "instalado": estado.instalado(),
        "pastaLauncher": estado.pasta_launcher().to_string_lossy(),
    })
}

async fn config_site(estado: &Estado) -> Result<Value, String> {
    let (status, mut valor) = pedir(&estado, false, "/api/launcher/config", Value::Null).await?;
    // Site sem as rotas do launcher: responde 404 ou devolve a página do site no lugar do JSON
    let sem_rotas = status == 404 || (status == 200 && valor.get("endereco").is_none());
    if sem_rotas {
        // Funciona sem login, só para baixar e abrir o jogo
        valor = json!({ "semRotas": true, "online": 0, "endereco": ENDERECO_RESERVA, "manutencao": false, "aviso": "", "versaoMinima": "0.0.0" });
    } else if status != 200 {
        return Err(erro_de(&valor, "O site não respondeu"));
    }
    if let Some(lista) = valor.get("processos").and_then(|p| p.as_array()) {
        let nomes = lista.iter().filter_map(|n| n.as_str()).map(|n| n.to_lowercase()).filter(|n| n.len() >= 3).collect();
        *estado.proibidos.lock().unwrap() = nomes;
    }
    let manifesto = valor
        .get("cliente")
        .and_then(|c| c.as_str())
        .filter(|u| ORIGENS_CLIENTE.iter().any(|o| u.starts_with(o)))
        .map(|u| u.to_string())
        .or_else(|| Some(MANIFESTO_PADRAO.to_string()));
    *estado.manifesto.lock().unwrap() = manifesto.clone();

    // Junta a versão publicada do cliente, para a tela saber se precisa baixar ou atualizar
    let remoto = if manifesto.is_some() { buscar_manifesto(&estado).await.ok() } else { None };
    if let Some(obj) = valor.as_object_mut() {
        obj.insert("clienteVersao".into(), json!(remoto.as_ref().map(|m| m.versao.clone())));
        obj.insert("clienteTamanho".into(), json!(remoto.as_ref().map(|m| m.tamanho)));
    }
    Ok(valor)
}

async fn cliente_atualizar(estado: &Estado) -> Result<String, String> {
    if estado.baixando.swap(true, Ordering::SeqCst) {
        return Err("O download já está em andamento".into());
    }
    let resultado = baixar_e_instalar(estado).await;
    estado.baixando.store(false, Ordering::SeqCst);
    resultado
}

// Identificacao do PC: le na primeira vez (leva ~1 s) e guarda pro resto da sessao.
async fn hwid_do_pc(estado: &Estado) -> Vec<hwid::Componente> {
    if let Some(h) = estado.hwid.lock().unwrap().clone() {
        return h;
    }
    let lista = tokio::task::spawn_blocking(hwid::coletar).await.unwrap_or_default();
    *estado.hwid.lock().unwrap() = Some(lista.clone());
    lista
}

async fn entrar(estado: &Estado) -> Result<Value, String> {
    let pc = hwid_do_pc(&estado).await;
    let (status, valor) = pedir(&estado, true, "/api/launcher/iniciar", json!({ "versao": VERSAO, "hwid": pc })).await?;
    if let Some(b) = valor.get("banido").filter(|b| b.is_object()) {
        return Ok(json!({ "banido": b }));
    }
    if status != 200 {
        return Err(erro_de(&valor, "Não consegui começar o login"));
    }
    let codigo = valor.get("codigo").and_then(|c| c.as_str()).unwrap_or("");
    if codigo.is_empty() || !codigo.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err("Não consegui começar o login".into());
    }
    let _ = open::that(format!("{SITE}/launcher/vincular?c={codigo}"));
    Ok(valor)
}

async fn conferir_entrada(estado: &Estado, segredo: String) -> Result<Value, String> {
    let (status, valor) = pedir(&estado, true, "/api/launcher/token", json!({ "segredo": segredo })).await?;
    if status == 202 {
        return Ok(json!({ "pendente": true }));
    }
    if let Some(b) = valor.get("banido").filter(|b| b.is_object()) {
        return Ok(json!({ "banido": b }));
    }
    if status != 200 {
        return Err(erro_de(&valor, "O login expirou, tente de novo"));
    }
    match valor.get("token").and_then(|t| t.as_str()) {
        Some(token) => {
            let token = token.to_string();
            estado.gravar(|d| d.token = Some(token));
            Ok(json!({ "ok": true, "conta": valor.get("conta") }))
        }
        None => Err("O login expirou, tente de novo".into()),
    }
}

async fn pulso(estado: &Estado) -> Result<Value, String> {
    let jogando = jogo_river_aberto();
    let Some(token) = estado.ler().token else {
        return Ok(json!({ "deslogado": true, "jogando": jogando }));
    };
    // Anticheat embutido: varre as trapaças (lista do launcher + lista do site) e manda no pulso.
    let achados = varrer_trapacas(&estado);

    let pc = hwid_do_pc(&estado).await;
    let corpo = json!({ "token": token, "versao": VERSAO, "cliente": estado.cliente_instalado(), "jogando": jogando, "achados": achados, "hwid": pc, "exe": seguranca::hash_do_proprio_exe() });
    let (status, mut valor) = pedir(&estado, true, "/api/launcher/pulso", corpo).await?;
    if status == 401 {
        estado.gravar(|d| d.token = None);
        estado.chaves.lock().unwrap().limpar();
        let banido = valor.get("banido").filter(|b| b.is_object()).cloned();
        // Banido no meio da sessao (painel ou anticheat): o jogo fecha na hora
        if banido.is_some() {
            matar_jogo();
        }
        return Ok(json!({ "deslogado": true, "jogando": jogando && banido.is_none(), "motivo": valor.get("erro").cloned().unwrap_or(Value::Null), "banido": banido }));
    }
    if status != 200 {
        return Err(erro_de(&valor, "O site não respondeu"));
    }
    // Chaves dos resources protegidos: busca no primeiro pulso e depois a cada 5 minutos (chave revogada some)
    if estado.chaves.lock().unwrap().precisa_buscar() {
        if let Ok((200, v)) = pedir(&estado, true, "/api/launcher/chaves", json!({ "token": token })).await {
            estado.chaves.lock().unwrap().publicar(v.get("chaves").and_then(|c| c.as_array()).cloned().unwrap_or_default());
        }
    }
    if let Some(obj) = valor.as_object_mut() {
        obj.insert("jogando".into(), json!(jogando));
    }
    Ok(valor)
}

async fn conferir_senha(estado: &Estado, senha: String) -> Result<bool, String> {
    let Some(token) = estado.ler().token else { return Err("Entre com o Discord primeiro".into()); };
    let (status, valor) = pedir(&estado, true, "/api/launcher/senha", json!({ "token": token, "senha": senha })).await?;
    if status != 200 { return Err(erro_de(&valor, "Não consegui conferir a senha")); }
    Ok(valor.get("ok").and_then(|v| v.as_bool()).unwrap_or(false))
}

async fn manutencao(estado: &Estado, ligar: bool) -> Result<Value, String> {
    let Some(token) = estado.ler().token else { return Err("Entre com o Discord primeiro".into()); };
    let (status, valor) = pedir(&estado, true, "/api/launcher/manutencao", json!({ "token": token, "ligar": ligar })).await?;
    if status == 403 { return Err("Só a administração pode fazer isso".into()); }
    if status != 200 { return Err(erro_de(&valor, "Não consegui falar com o site")); }
    Ok(valor)
}

async fn sair_conta(estado: &Estado) -> Result<(), String> {
    if let Some(token) = estado.ler().token {
        let _ = pedir(&estado, true, "/api/launcher/sair", json!({ "token": token })).await;
    }
    estado.gravar(|d| d.token = None);
    estado.chaves.lock().unwrap().limpar();
    Ok(())
}

// Nome do PC e usuario do Windows, pra os logs dizerem de qual maquina veio cada evento.
// Ficha do PC para os logs (sem dado sensivel): Windows, processador, placa de video, memoria e tela.
// Coletada uma vez so por execucao do launcher.
fn sistema_pc() -> Value {
    static FICHA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    FICHA
        .get_or_init(|| {
            let mut s = sysinfo::System::new();
            s.refresh_cpu();
            s.refresh_memory();
            let cpu = s.cpus().first().map(|c| c.brand().trim().to_string()).unwrap_or_default();
            let ram = (s.total_memory() as f64 / 1024.0 / 1024.0 / 1024.0).round() as u64;
            let windows = sysinfo::System::long_os_version().unwrap_or_default();
            let (gpu, tela) = gpu_e_tela();
            json!({ "windows": windows, "cpu": cpu, "nucleos": s.cpus().len(), "ram": ram, "gpu": gpu, "tela": tela })
        })
        .clone()
}

#[cfg(windows)]
fn gpu_e_tela() -> (String, String) {
    use std::os::windows::process::CommandExt;
    let saida = std::process::Command::new("reg")
        .args(["query", r"HKLM\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}", "/s", "/v", "DriverDesc"])
        .creation_flags(0x08000000)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();
    let mut gpus: Vec<String> = saida
        .lines()
        .filter_map(|l| l.split("REG_SZ").nth(1).map(|v| v.trim().to_string()))
        .filter(|v| !v.is_empty() && !v.to_lowercase().contains("basic") && !v.to_lowercase().contains("virtual"))
        .collect();
    gpus.dedup();
    let tela = unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
        format!("{}x{}", GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN))
    };
    (gpus.join(" + "), tela)
}
#[cfg(not(windows))]
fn gpu_e_tela() -> (String, String) {
    (String::new(), String::new())
}

fn identidade_pc() -> String {
    let pc = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "?".into());
    let usuario = std::env::var("USERNAME").unwrap_or_else(|_| "?".into());
    format!("{pc} ({usuario})")
}

// Manda um evento pro SITE, que grava no painel e escreve o log em Components V2 no Discord.
// O launcher nao tem webhook nenhum: credencial do Discord nunca fica no PC do jogador.
// Deteccao vai padronizada (categoria, severidade, confianca, modulo) e, se pedido, com o print da tela
// e o hash SHA-256 dele, que o site confere antes de guardar como evidencia.
#[derive(Deserialize)]
struct Deteccao {
    categoria: String,
    severidade: String,
    confianca: u8,
    modulo: String,
    #[serde(default)]
    bloqueou: bool,
}

async fn log_evento(estado: &Estado, tipo: String, detalhe: Option<String>, print: Option<bool>, deteccao: Option<Deteccao>) -> Result<Value, String> {
    let Some(token) = estado.ler().token else { return Ok(Value::Null) };
    let foto = if print == Some(true) { tokio::task::spawn_blocking(anticheat::print_evidencia).await.ok().flatten() } else { None };
    let corpo = json!({
        "token": token,
        "tipo": tipo,
        "detalhe": detalhe.unwrap_or_default(),
        "pc": identidade_pc(),
        "versao": VERSAO,
        "cliente": estado.cliente_instalado(),
        "sistema": tokio::task::spawn_blocking(sistema_pc).await.unwrap_or(Value::Null),
        "deteccao": deteccao.map(|d| json!({ "categoria": d.categoria, "severidade": d.severidade, "confianca": d.confianca, "modulo": d.modulo, "bloqueou": d.bloqueou })),
        "print": foto,
    });
    // O print pode ter algumas centenas de KB: usa o cliente sem limite curto de tempo
    let Ok(resp) = estado.http_download.post(format!("{SITE}/api/launcher/evento")).timeout(Duration::from_secs(40)).json(&corpo).send().await else {
        return Ok(Value::Null);
    };
    let valor: Value = resp.json().await.unwrap_or(Value::Null);
    // O site baniu na hora (banimento automatico): fecha o jogo e devolve o banimento para a tela de banido
    let banido = valor.get("banido").filter(|b| b.is_object()).cloned();
    if banido.is_some() {
        matar_jogo();
        estado.gravar(|d| d.token = None);
        estado.chaves.lock().unwrap().limpar();
    }
    Ok(json!({ "banido": banido }))
}

// Este PC esta banido? Conferido assim que o launcher abre, antes de qualquer login.
async fn situacao_pc(estado: &Estado) -> Result<Value, String> {
    let pc = hwid_do_pc(&estado).await;
    let (_, valor) = pedir(&estado, true, "/api/launcher/situacao", json!({ "hwid": pc })).await?;
    Ok(json!({ "banido": valor.get("banido").filter(|b| b.is_object()).cloned() }))
}

// O proprio launcher foi alterado? Compara o hash do .exe instalado com o publicado (launcher.json) para a
// mesma versao. Devolve o motivo quando nao bate; None quando confere ou nao da pra conferir.
async fn launcher_conferir(estado: &Estado) -> Result<Option<String>, String> {
    if cfg!(debug_assertions) {
        return Ok(None);
    }
    let Some(meu) = seguranca::hash_do_proprio_exe() else { return Ok(None) };
    let Ok(resp) = estado.http.get(MANIFESTO_LAUNCHER).send().await else { return Ok(None) };
    let Ok(m) = resp.json::<Manifesto>().await else { return Ok(None) };
    if m.versao != VERSAO || !seguranca::manifesto_confiavel(&m.versao, &m.url, &m.sha256, m.tamanho, &m.assinatura) {
        return Ok(None);
    }
    Ok(if m.sha256.eq_ignore_ascii_case(&meu) { None } else { Some(format!("o River Launcher.exe deste PC não é o publicado (sha256 {})", &meu[..16])) })
}

// Varredura do anticheat sob demanda (o launcher chama a cada 10s enquanto o jogo esta aberto),
// pra pegar trapaca na hora em vez de esperar o pulso de 30s.
async fn anticheat_varrer(estado: &Estado) -> Result<Vec<anticheat::Achado>, String> {
    let extras = estado.proibidos.lock().unwrap().clone();
    let pasta = estado.pasta_cliente();
    let base = estado.ler().integridade.filter(|b| !b.is_empty());
    let mut memoria = std::mem::take(&mut *estado.memoria.lock().unwrap());
    let (achados, nova_base, memoria) = tokio::task::spawn_blocking(move || {
        // Varredura em segundo plano de verdade: prioridade baixa de CPU e de disco, para nao travar o jogo
        let _leve = PrioridadeBaixa::agora();
        let mut achados = anticheat::varrer(&extras, &pasta, &mut memoria);
        match base {
            Some(b) => {
                achados.extend(anticheat::conferir_integridade(&pasta, &b));
                (achados, None, memoria)
            }
            // Instalado antes desta versao: a primeira varredura vira a referencia
            None => (achados, Some(anticheat::base_integridade(&pasta)), memoria),
        }
    })
    .await
    .map_err(|_| "Falha na varredura".to_string())?;
    *estado.memoria.lock().unwrap() = memoria;
    if let Some(b) = nova_base {
        estado.gravar(|d| d.integridade = Some(b));
    }
    Ok(achados)
}

/// Poe a thread atual em modo de fundo (CPU e disco com prioridade baixa) enquanto existir
struct PrioridadeBaixa;
impl PrioridadeBaixa {
    fn agora() -> Self {
        #[cfg(windows)]
        unsafe {
            use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN};
            SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN as i32);
        }
        PrioridadeBaixa
    }
}
impl Drop for PrioridadeBaixa {
    fn drop(&mut self) {
        #[cfg(windows)]
        unsafe {
            use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_END};
            SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_END as i32);
        }
    }
}

// Achado forte do anticheat: fecha o jogo na hora.
fn anticheat_derrubar() {
    matar_jogo();
}

// Mata o jogo a forca (pelos dois nomes possiveis do executavel). Usado quando o launcher fecha:
// fechar o launcher = cair do servidor.
#[cfg(windows)]
#[allow(dead_code)]
fn matar_jogo() {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    // gta_sa.exe e o processo do jogo de fato; os outros dois sao o abridor do River
    for nome in [EXE_CLIENTE, EXE_CLIENTE_ANTIGO, "gta_sa.exe"] {
        let _ = std::process::Command::new("taskkill").args(["/F", "/IM", nome]).creation_flags(CREATE_NO_WINDOW).output();
    }
}
#[cfg(not(windows))]
#[allow(dead_code)]
fn matar_jogo() {}

// Cria e segura o mutex do launcher enquanto o processo viver. O jogo confere este mutex: se o
// launcher for fechado (de qualquer jeito, inclusive à força no Gerenciador), o mutex some e o jogo
// se fecha sozinho. É assim que "fechar o launcher = cair do servidor" resiste até a quem mata na força.
#[cfg(windows)]
fn segurar_mutex_launcher() {
    extern "system" {
        fn CreateMutexW(attr: *mut core::ffi::c_void, dono_inicial: i32, nome: *const u16) -> *mut core::ffi::c_void;
    }
    let nome: Vec<u16> = MUTEX_LAUNCHER.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let h = CreateMutexW(std::ptr::null_mut(), 0, nome.as_ptr());
        // Não fechamos o handle de propósito: o mutex vive enquanto o launcher viver.
        std::mem::forget(h);
    }
}
#[cfg(not(windows))]
fn segurar_mutex_launcher() {}

// O anticheat roda DENTRO do launcher: a cada passo, varre os processos abertos atras de ferramentas
// de trapaca (lista embutida + a lista que o site manda) e devolve o que achou. O pulso ja leva isso
// pro site, que escreve o log em Components V2 e avisa o jogador. Nao abre nenhum programa a parte.
fn varrer_trapacas(estado: &Estado) -> Vec<String> {
    let rodando = processos();
    let proibidos = estado.proibidos.lock().unwrap().clone();
    let mut achados: Vec<String> = rodando
        .iter()
        .filter(|p| TRAPACAS.iter().any(|b| p.contains(b)) || proibidos.iter().any(|b| p.contains(b.as_str())))
        .cloned()
        .collect();
    achados.sort();
    achados.dedup();
    achados.truncate(10);
    achados
}

fn jogar(estado: &Estado, endereco: Option<String>, senha: Option<String>) -> Result<(), String> {
    let teste = estado.ler().endereco.filter(|e| endereco_valido(e));
    let endereco = teste
        .or(endereco.filter(|e| endereco_valido(e)))
        .unwrap_or_else(|| ENDERECO_RESERVA.to_string());

    let pasta = estado.pasta_cliente();
    let exe = estado.exe_cliente();
    if !exe.is_file() {
        return Err("O jogo ainda não foi baixado".into());
    }
    // O cliente só abre se achar este arquivo gravado há poucos minutos
    let marca = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let senha = senha.unwrap_or_default();
    let senha = senha.trim();
    // Linha 1: marca de tempo. Linha 2: senha do servidor (pode ficar vazia). Linha 3: numero do
    // processo do launcher, que o jogo confere pra se fechar se o launcher for fechado. Linha 4:
    // caminho do launcher, pra o jogo reabrir ele mostrando o motivo.
    let exe_launcher = std::env::current_exe().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
    let conteudo = format!("{marca:x}\n{senha}\n{}\n{exe_launcher}", std::process::id());
    std::fs::write(pasta.join(ARQUIVO_TOKEN), conteudo).map_err(|_| "Não consegui preparar o jogo para abrir".to_string())?;
    // Registro do Windows e serviço do anticheat: uma vez só, com um único pedido de permissão
    if !sistema_pronto(&pasta) {
        preparar_sistema(&estado.base, &pasta)?;
    }

    std::process::Command::new(&exe)
        .arg(format!("mtasa://{endereco}"))
        .current_dir(&pasta)
        .spawn()
        .map_err(|_| "Não consegui abrir o jogo".to_string())?;
    Ok(())
}

fn erro_do_jogo(estado: &Estado) -> Option<String> {
    let arq = estado.pasta_cliente().join("river-erro.txt");
    let texto = std::fs::read_to_string(&arq).ok()?;
    let _ = std::fs::remove_file(&arq);
    let t = texto.trim();
    if t.is_empty() { return None; }
    let baixo = t.to_lowercase();
    Some(if baixo.contains("password") {
        "Não consegui entrar no servidor. Tente de novo em instantes".into()
    } else if baixo.contains("banned") {
        "Você está banido deste servidor".into()
    } else if baixo.contains("version") {
        "Seu jogo está desatualizado. Clique em Atualizar o jogo".into()
    } else {
        "Não consegui entrar no servidor. Tente de novo em instantes".into()
    })
}

fn config_jogo_ler(estado: &Estado) -> Value {
    let xml = std::fs::read_to_string(estado.pasta_cliente().join("MTA").join("config").join("coreconfig.xml")).unwrap_or_default();
    let mut saida = serde_json::Map::new();
    for chave in CHAVES_JOGO {
        saida.insert(chave.to_string(), json!(ler_no(&xml, chave)));
    }
    Value::Object(saida)
}

fn config_jogo_gravar(estado: &Estado, valores: std::collections::HashMap<String, String>) -> Result<(), String> {
    if jogo_aberto() {
        return Err("Feche o jogo antes de mudar as configurações".into());
    }
    if !estado.exe_cliente().is_file() {
        return Err("Baixe o jogo antes de configurar".into());
    }
    let pasta = estado.pasta_cliente().join("MTA").join("config");
    let arquivo = pasta.join("coreconfig.xml");
    let mut xml = std::fs::read_to_string(&arquivo).unwrap_or_default();
    for (chave, valor) in &valores {
        if !CHAVES_JOGO.contains(&chave.as_str()) {
            continue;
        }
        if !valor_valido(chave, valor) {
            return Err(if chave == "nick" { "O apelido precisa ter de 1 a 22 letras ou números, sem espaços nem acentos".into() } else { format!("Valor inválido em {chave}") });
        }
        gravar_no(&mut xml, chave, valor);
    }
    std::fs::create_dir_all(&pasta).map_err(|_| "Não consegui gravar as configurações".to_string())?;
    std::fs::write(&arquivo, xml).map_err(|_| "Não consegui gravar as configurações".to_string())
}

// Atualização do próprio launcher: baixa a versão nova, confere, troca o executável e reabre
async fn launcher_atualizar(estado: &Estado) -> Result<bool, String> {
    if cfg!(debug_assertions) {
        return Ok(false);
    }
    let Ok(exe) = std::env::current_exe() else { return Ok(false) };
    let pasta = estado.pasta_launcher();
    let na_pasta = exe.parent().map(|p| p.to_string_lossy().eq_ignore_ascii_case(&pasta.to_string_lossy())).unwrap_or(false);
    if !na_pasta {
        return Ok(false);
    }
    let velho = pasta.join("River Launcher.velho.exe");
    let novo = pasta.join("River Launcher.novo.exe");
    let _ = std::fs::remove_file(&velho);

    let Ok(resp) = estado.http.get(MANIFESTO_LAUNCHER).send().await else { return Ok(false) };
    if !resp.status().is_success() {
        return Ok(false);
    }
    let Ok(m) = resp.json::<Manifesto>().await else { return Ok(false) };
    let confiavel = ORIGENS_CLIENTE.iter().any(|o| m.url.starts_with(o))
        && m.sha256.len() == 64
        && m.tamanho > 0
        && m.tamanho < 60_000_000
        && seguranca::manifesto_confiavel(&m.versao, &m.url, &m.sha256, m.tamanho, &m.assinatura);
    if !confiavel || !versao_maior(&m.versao, VERSAO) {
        return Ok(false);
    }
    // Tem versão nova de verdade: avisa a interface pra mostrar "Atualizando"
    tela::atualizando_launcher();
    let Ok(resp) = estado.http_download.get(&m.url).send().await else { return Ok(false) };
    if !resp.status().is_success() {
        return Ok(false);
    }
    let Ok(dados) = resp.bytes().await else { return Ok(false) };
    let conferido: String = Sha256::digest(&dados).iter().map(|b| format!("{b:02x}")).collect();
    if dados.len() as u64 != m.tamanho || conferido != m.sha256.to_lowercase() {
        return Ok(false);
    }
    if std::fs::write(&novo, &dados).is_err() {
        return Ok(false);
    }
    // O Windows deixa renomear um programa aberto: o atual vira ".velho" e o novo assume o nome
    if std::fs::rename(&exe, &velho).is_err() {
        let _ = std::fs::remove_file(&novo);
        return Ok(false);
    }
    if std::fs::rename(&novo, &exe).is_err() {
        let _ = std::fs::rename(&velho, &exe);
        return Ok(false);
    }
    if std::process::Command::new(&exe).current_dir(&pasta).spawn().is_err() {
        return Ok(false);
    }
    std::process::exit(0);
}

fn definir_endereco(estado: &Estado, endereco: String) -> Result<Option<String>, String> {
    let endereco = endereco.trim().trim_start_matches("mtasa://").to_string();
    if endereco.is_empty() {
        estado.gravar(|d| d.endereco = None);
        return Ok(None);
    }
    if !endereco_valido(&endereco) {
        return Err("Endereço inválido, use o formato 127.0.0.1:22003".into());
    }
    let salvar = endereco.clone();
    estado.gravar(|d| d.endereco = Some(salvar));
    Ok(Some(endereco))
}

#[cfg(windows)]
fn criar_atalho(alvo: &Path, pasta_atalho: &Path) -> bool {
    let Ok(mut atalho) = mslnk::ShellLink::new(alvo) else { return false };
    atalho.set_name(Some("River Battle".to_string()));
    if let Some(pasta) = alvo.parent() {
        atalho.set_working_dir(Some(pasta.to_string_lossy().to_string()));
    }
    atalho.create_lnk(pasta_atalho.join("River Battle.lnk")).is_ok()
}

#[cfg(not(windows))]
fn criar_atalho(_alvo: &Path, _pasta_atalho: &Path) -> bool {
    false
}

const CHAVE_DESINSTALAR: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\River Launcher";

// Registra o River em "Programas e Recursos". O botao Desinstalar do Windows abre o proprio launcher
// com --desinstalar, que mostra a tela de desinstalacao no visual do River.
#[cfg(windows)]
fn registrar_desinstalacao(exe: &Path) {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let Ok((chave, _)) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(CHAVE_DESINSTALAR) else { return };
    let caminho = exe.to_string_lossy().to_string();
    let pasta = exe.parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
    let _ = chave.set_value("DisplayName", &"River Battle");
    let _ = chave.set_value("DisplayVersion", &VERSAO);
    let _ = chave.set_value("Publisher", &"River Battle");
    let _ = chave.set_value("DisplayIcon", &caminho);
    let _ = chave.set_value("InstallLocation", &pasta);
    let _ = chave.set_value("UninstallString", &format!("\"{caminho}\" --desinstalar"));
    let _ = chave.set_value("QuietUninstallString", &format!("\"{caminho}\" --desinstalar"));
    let _ = chave.set_value("URLInfoAbout", &"https://jogueriver.pro");
    let _ = chave.set_value("NoModify", &1u32);
    let _ = chave.set_value("NoRepair", &1u32);
}
#[cfg(not(windows))]
fn registrar_desinstalacao(_exe: &Path) {}

// A primeira versao do launcher usava o instalador azul (NSIS) em AppData\Local\River Launcher.
// Agora que o registro aponta pro launcher novo, a pasta e os atalhos antigos saem.
fn limpar_instalacao_antiga() {
    let Some(local) = dirs::data_local_dir() else { return };
    let antiga = local.join("River Launcher");
    if antiga.join("uninstall.exe").is_file() {
        let _ = std::fs::remove_dir_all(&antiga);
        if let Some(area) = dirs::desktop_dir() {
            let _ = std::fs::remove_file(area.join("River Launcher.lnk"));
        }
        if let Some(dados) = dirs::data_dir() {
            let menu = dados.join("Microsoft").join("Windows").join("Start Menu").join("Programs");
            let _ = std::fs::remove_file(menu.join("River Launcher.lnk"));
            let _ = std::fs::remove_dir_all(menu.join("River Launcher"));
        }
    }
}

// Desinstala: fecha o jogo, tira atalhos e registros do River e apaga a pasta do launcher depois que ele
// fechar (um programa nao consegue apagar o proprio .exe enquanto roda). `tudo` apaga tambem o jogo
// baixado, as configuracoes e o login.
fn desinstalar(estado: &Estado, tudo: bool) -> Result<(), String> {
    matar_jogo();
    if let Some(area) = dirs::desktop_dir() {
        let _ = std::fs::remove_file(area.join("River Battle.lnk"));
    }
    if let Some(dados) = dirs::data_dir() {
        let _ = std::fs::remove_file(dados.join("Microsoft").join("Windows").join("Start Menu").join("Programs").join("River Battle.lnk"));
    }
    #[cfg(windows)]
    {
        use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_ALL_ACCESS, KEY_WOW64_32KEY};
        use winreg::RegKey;
        let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(CHAVE_DESINSTALAR);
        // Registro do MTA: so desfaz o que e do River (um MTA comum instalado no PC continua funcionando)
        if let Ok(chave) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(format!("{CHAVE_MTA}\\{VERSAO_MTA}"), KEY_ALL_ACCESS | KEY_WOW64_32KEY) {
            let _ = chave.delete_value("River Preparado");
            let cliente = estado.pasta_cliente();
            if chave
                .get_value::<String, _>("Last Install Location")
                .map(|v| v.trim_end_matches('\\').eq_ignore_ascii_case(cliente.to_string_lossy().trim_end_matches('\\')))
                .unwrap_or(false)
            {
                let _ = chave.delete_value("Last Install Location");
            }
        }
        // Apaga as pastas depois que o launcher fechar
        use std::os::windows::process::CommandExt;
        let base = estado.base.clone();
        let alvo = |p: PathBuf| format!("rmdir /s /q \"{}\"", p.to_string_lossy());
        let mut passos = vec![alvo(base.join("launcher")), alvo(base.join("EBWebView"))];
        if tudo {
            passos.push(alvo(base.clone()));
        }
        let comando = format!("ping 127.0.0.1 -n 4 >nul & {}", passos.join(" & "));
        std::process::Command::new("cmd.exe")
            .args(["/c", &comando])
            .creation_flags(0x0800_0000 | 0x0000_0008)
            .spawn()
            .map_err(|_| "Não consegui terminar a desinstalação".to_string())?;
    }
    std::process::exit(0);
}

// Primeira abertura: copia o launcher para a pasta dele, cria os atalhos e reabre de lá
fn instalar(estado: &Estado) -> Result<(), String> {
    let origem = std::env::current_exe().map_err(|_| "Não consegui localizar o instalador".to_string())?;
    let pasta = estado.pasta_launcher();
    std::fs::create_dir_all(&pasta).map_err(|_| "Não consegui criar a pasta do launcher".to_string())?;
    let destino = pasta.join(EXE_LAUNCHER);
    std::fs::copy(&origem, &destino).map_err(|_| "Não consegui instalar. Feche o River Launcher, se estiver aberto, e tente de novo".to_string())?;
    registrar_desinstalacao(&destino);

    if let Some(area) = dirs::desktop_dir() {
        criar_atalho(&destino, &area);
    }
    if let Some(dados) = dirs::data_dir() {
        let menu = dados.join("Microsoft").join("Windows").join("Start Menu").join("Programs");
        if menu.is_dir() {
            criar_atalho(&destino, &menu);
        }
    }
    std::process::Command::new(&destino)
        .current_dir(&pasta)
        .spawn()
        .map_err(|_| "Instalei, mas não consegui abrir. Use o atalho River Battle na área de trabalho".to_string())?;
    std::process::exit(0);
}

fn abrir_pasta(estado: &Estado) -> Result<(), String> {
    let pasta = estado.pasta_cliente();
    let _ = std::fs::create_dir_all(&pasta);
    open::that(pasta).map_err(|_| "Não consegui abrir a pasta".to_string())
}

// Link de recurso do banimento: so Discord ou o proprio site (nada de endereco arbitrario vindo da rede)
fn abrir_link(url: String) -> Result<(), String> {
    let ok = ["https://discord.gg/", "https://discord.com/invite/", "https://jogueriver.pro/"].iter().any(|o| url.starts_with(o)) && !url.contains([' ', '\\', '"']);
    if !ok {
        return Err("Endereço não permitido".into());
    }
    open::that(url).map_err(|_| "Não consegui abrir o navegador".to_string())
}

fn abrir(caminho: String) -> Result<(), String> {
    if !caminho.starts_with('/') || caminho.starts_with("//") || caminho.contains(['\\', '@', ' ']) {
        return Err("Endereço não permitido".into());
    }
    open::that(format!("{SITE}{caminho}")).map_err(|_| "Não consegui abrir o navegador".to_string())
}

fn main() {
    // Pasta do launcher: a mesma de sempre (AppData\Local\pro.jogueriver.launcher), para quem atualiza
    // manter o login, o jogo baixado e as configuracoes
    let base = dirs::data_local_dir().unwrap_or_else(std::env::temp_dir).join("pro.jogueriver.launcher");
    let _ = std::fs::create_dir_all(&base);
    // Cache do WebView2 da tela antiga (versoes ate a 0.7): nao e mais usado e ocupa espaco
    let _ = std::fs::remove_dir_all(base.join("EBWebView"));
    // Segura o mutex do launcher: e o sinal de vida que o jogo confere.
    segurar_mutex_launcher();
    let dados = std::fs::read_to_string(base.join("launcher.json")).ok().and_then(|t| serde_json::from_str::<Dados>(&t).ok()).unwrap_or_default();
    let agente = format!("RiverLauncher/{VERSAO}");
    let http = reqwest::Client::builder().user_agent(&agente).timeout(Duration::from_secs(12)).build().expect("http");
    let http_download = reqwest::Client::builder().user_agent(&agente).connect_timeout(Duration::from_secs(15)).build().expect("http");
    let estado = Estado {
        http,
        http_download,
        base: base.clone(),
        dados: Mutex::new(dados),
        proibidos: Mutex::new(Vec::new()),
        manifesto: Mutex::new(None),
        baixando: AtomicBool::new(false),
        presenca: Mutex::new(iniciar_presenca()),
        memoria: Mutex::new(anticheat::Memoria::default()),
        chaves: Mutex::new(chaves::Chaves::default()),
        desinstalar: std::env::args().any(|a| a == "--desinstalar"),
        hwid: Mutex::new(None),
    };
    // Instalado: mantem o registro em "Programas e Recursos" do Windows (desinstalacao no visual do launcher)
    if let Ok(exe) = std::env::current_exe() {
        if exe.starts_with(base.join("launcher")) {
            registrar_desinstalacao(&exe);
            limpar_instalacao_antiga();
        }
    }
    tela::rodar(estado);
}
