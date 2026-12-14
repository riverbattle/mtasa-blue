// River Battle - anticheat do launcher.
//
// Roda dentro do River Launcher (nao existe programa separado). Enquanto o jogo esta aberto, o launcher
// chama `varrer` a cada poucos segundos. Cada achado vem marcado como forte ou fraco:
//   forte = trapaca clara (Cheat Engine aberto, debugger grudado no jogo, arquivo do jogo alterado...).
//           O launcher tira print, manda o log e fecha o jogo.
//   fraco = suspeito, mas pode ser programa legitimo (DLL desconhecida dentro do jogo). So vira log com
//           print, pra equipe olhar; o jogo continua.
// Tudo e feito sem driver de kernel: e o nivel "usuario" do Windows, o mesmo de um programa comum.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::Path;

// Deteccao padronizada (o site guarda igual): categoria, severidade (INFO, LOW, MEDIUM, HIGH, CRITICAL),
// confianca de 0 a 100 e o modulo que achou. `forte` = o launcher fecha o jogo (BLOCKED); nunca bane:
// banimento e decisao da equipe no painel.
#[derive(Serialize, Clone)]
pub struct Achado {
    pub forte: bool,
    pub texto: String,
    pub categoria: &'static str,
    pub severidade: &'static str,
    pub confianca: u8,
    pub modulo: &'static str,
}

fn achado(forte: bool, categoria: &'static str, severidade: &'static str, confianca: u8, modulo: &'static str, texto: String) -> Achado {
    Achado { forte, texto, categoria, severidade, confianca, modulo }
}

// Estado entre varreduras (memoria do jogo: o que ja existia quando o jogo abriu)
#[derive(Default)]
pub struct Memoria {
    pub pid: u32,
    pub base: std::collections::HashSet<usize>,
    pub avisou_nova: bool,
}

// Pedacos de nome de processo de ferramentas de trapaca (comparacao em minusculas, por "contem").
pub const PROCESSOS: &[&str] = &[
    "cheatengine", "cheat engine", "ceserver", "artmoney", "squalr", "x64dbg", "x32dbg", "ollydbg", "ida64", "ida.exe",
    "ghidra", "processhacker", "systeminformer", "scylla", "reclass", "extremeinjector", "xenos", "winject", "injector",
    "kiddions", "wemod", "mod menu", "httpdebugger", "dnspy", "pe-sieve", "speedhack", "gamehack", "aimbot", "triggerbot",
];

// Pedacos de titulo de janela (pega o programa mesmo quando o .exe foi renomeado).
const JANELAS: &[&str] = &[
    "cheat engine", "x64dbg", "x32dbg", "ollydbg", "process hacker", "system informer", "artmoney", "reclass",
    "extreme injector", "xenos injector", "mod menu", "aimbot", "triggerbot", "wallhack", "speed hack", "memory viewer",
];

// Drivers do Windows que denunciam ferramenta de trapaca carregada (o Cheat Engine instala o dbk64).
const DRIVERS: &[&str] = &["dbk64", "dbk32", "kprocesshacker", "systeminformer", "ksoftice", "procexp"];

// Palavras que, no nome de uma DLL dentro do jogo, sao trapaca clara.
const DLL_SUSPEITA: &[&str] = &["inject", "hack", "cheat", "aimbot", "trigger", "wallhack", "esp_", "_esp", "speedhack", "trainer", "menu.dll"];

// Pastas de programas legitimos que costumam colocar DLL dentro de jogos (overlays, gravadores, drivers).
const DLL_LEGITIMA: &[&str] = &[
    "\\discord", "\\steam", "\\rivatuner", "\\msi afterburner", "\\obs-studio", "\\obs-studio-hook", "\\nvidia", "\\amd\\",
    "\\ati technologies", "\\overwolf", "\\medal", "\\geforce", "\\microsoft", "\\windowsapps", "\\common files",
    "\\razer", "\\logitech", "\\steelseries", "\\corsair", "\\epic games", "\\ubisoft", "\\ea desktop", "\\outplayed",
];

// Arquivos do jogo conferidos na integridade (caminho relativo a pasta do cliente).
pub const ARQUIVOS_CHAVE: &[&str] = &[
    "River Battle.exe",
    "MTA/core.dll",
    "MTA/game_sa.dll",
    "MTA/multiplayer_sa.dll",
    "MTA/netc.dll",
    "MTA/loader.dll",
    "MTA/cgui.dll",
    "mods/deathmatch/client.dll",
    "mods/deathmatch/lua5.1c.dll",
];

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct ArquivoConferido {
    pub tamanho: u64,
    pub modificado: u64,
    pub sha256: String,
}

fn minusculo(s: &str) -> String {
    s.to_lowercase()
}

fn meta(caminho: &Path) -> Option<(u64, u64)> {
    let m = std::fs::metadata(caminho).ok()?;
    let modificado = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    Some((m.len(), modificado))
}

fn hash_arquivo(caminho: &Path) -> Option<String> {
    let dados = std::fs::read(caminho).ok()?;
    Some(Sha256::digest(&dados).iter().map(|b| format!("{b:02x}")).collect())
}

// Tira a "foto" de referencia dos arquivos do jogo (logo depois de instalar ou atualizar).
pub fn base_integridade(pasta_cliente: &Path) -> HashMap<String, ArquivoConferido> {
    let mut mapa = HashMap::new();
    for rel in ARQUIVOS_CHAVE {
        let caminho = pasta_cliente.join(rel);
        if let (Some((tamanho, modificado)), Some(sha256)) = (meta(&caminho), hash_arquivo(&caminho)) {
            mapa.insert(rel.to_string(), ArquivoConferido { tamanho, modificado, sha256 });
        }
    }
    mapa
}

// Confere os arquivos contra a referencia. Barato: so recalcula o hash quando tamanho ou data mudaram.
pub fn conferir_integridade(pasta_cliente: &Path, base: &HashMap<String, ArquivoConferido>) -> Vec<Achado> {
    let mut achados = Vec::new();
    for (rel, ref_) in base {
        let caminho = pasta_cliente.join(rel);
        match meta(&caminho) {
            None => achados.push(achado(true, "integridade", "CRITICAL", 90, "integridade", format!("Arquivo do jogo apagado: {rel}"))),
            Some((tamanho, modificado)) => {
                if tamanho == ref_.tamanho && modificado == ref_.modificado {
                    continue;
                }
                if hash_arquivo(&caminho).as_deref() != Some(ref_.sha256.as_str()) {
                    achados.push(achado(true, "integridade", "CRITICAL", 90, "integridade", format!("Arquivo do jogo alterado: {rel}")));
                }
            }
        }
    }
    achados
}

// Varredura completa. `extras` = lista de programas proibidos que vem do site.
pub fn varrer(extras: &[String], pasta_cliente: &Path, memoria: &mut Memoria) -> Vec<Achado> {
    let mut achados = Vec::new();

    // 1) Processos abertos
    let mut sistema = sysinfo::System::new();
    sistema.refresh_processes();
    let mut pid_jogo: Option<u32> = None;
    for (pid, p) in sistema.processes() {
        let nome = minusculo(p.name());
        if nome == "gta_sa.exe" {
            pid_jogo = Some(pid.as_u32());
        }
        if PROCESSOS.iter().any(|b| nome.contains(b)) || extras.iter().any(|b| !b.is_empty() && nome.contains(b.as_str())) {
            achados.push(achado(true, "processo", "CRITICAL", 95, "processos", format!("Programa de trapaça aberto: {}", p.name())));
        }
    }

    #[cfg(windows)]
    {
        // 2) Janelas abertas
        for titulo in janelas::titulos() {
            let t = minusculo(&titulo);
            if JANELAS.iter().any(|b| t.contains(b)) {
                achados.push(achado(true, "janela", "CRITICAL", 90, "processos", format!("Janela de trapaça aberta: {titulo}")));
            }
        }
        // 3) Drivers carregados
        for driver in drivers::nomes() {
            let d = minusculo(&driver);
            if DRIVERS.iter().any(|b| d.contains(b)) {
                achados.push(achado(true, "driver", "CRITICAL", 95, "processos", format!("Driver de trapaça carregado: {driver}")));
            }
        }
        // 4) Dentro do jogo: debugger grudado e DLLs injetadas
        if let Some(pid) = pid_jogo {
            if jogo::tem_debugger(pid) {
                achados.push(achado(true, "debugger", "CRITICAL", 95, "memoria", "Debugger grudado no processo do jogo".into()));
            }
            let windir = minusculo(&std::env::var("WINDIR").unwrap_or_else(|_| "c:\\windows".into()));
            let cliente = minusculo(&pasta_cliente.to_string_lossy()).replace('/', "\\");
            let modulos = jogo::modulos(pid);
            // pasta do gta_sa.exe (DLLs dali sao do proprio jogo)
            let gta_dir = modulos.iter().map(|x| minusculo(x).replace('/', "\\")).find(|x| x.ends_with("\\gta_sa.exe")).and_then(|x| x.rsplit_once('\\').map(|(p, _)| p.to_string())).unwrap_or_default();
            for modulo in modulos {
                let m = minusculo(&modulo).replace('/', "\\");
                let nome = m.rsplit('\\').next().unwrap_or(&m).to_string();
                if DLL_SUSPEITA.iter().any(|b| nome.contains(b)) {
                    achados.push(achado(true, "dll", "HIGH", 85, "dll", format!("DLL de trapaça dentro do jogo: {modulo}")));
                } else if !(m.starts_with(&windir) || m.starts_with(&cliente) || m.ends_with("\\gta_sa.exe") || DLL_LEGITIMA.iter().any(|b| m.contains(b))) {
                    // Fora das pastas conhecidas: so vira suspeita se a DLL NAO tiver assinatura digital valida
                    // (overlays e drivers de verdade sao assinados pelo fabricante)
                    // Falso positivo visto em teste: DLLs do proprio GTA (eax.dll, vorbis...) e de programas
                    // instalados nao sao assinadas. So conta DLL sem assinatura vinda de pasta onde trapaca
                    // costuma ficar (Temp, Downloads, Area de Trabalho, Documentos, AppData) e fora do jogo.
                    let pasta_jogo = m.rsplit_once('\\').map(|(p, _)| p.to_string()).unwrap_or_default();
                    let do_jogo = !gta_dir.is_empty() && pasta_jogo.starts_with(&gta_dir);
                    let lugar_suspeito = ["\\appdata\\local\\temp\\", "\\downloads\\", "\\desktop\\", "\\área de trabalho\\", "\\documents\\", "\\documentos\\", "\\appdata\\roaming\\", "\\appdata\\local\\"]
                        .iter()
                        .any(|l| m.contains(l));
                    if !do_jogo && lugar_suspeito && !m.contains("\\mta san andreas") && !assinatura::valida(&modulo) {
                        achados.push(achado(false, "dll", "MEDIUM", 55, "dll", format!("DLL sem assinatura dentro do jogo: {modulo}")));
                    }
                }
            }
            // 5) Memoria do jogo: programa (PE) carregado fora do Windows = DLL injetada "manualmente"
            achados.extend(memoria::varrer(pid, memoria));
            // 6) Janelas transparentes por cima do jogo (ESP / aimbot externo desenham assim)
            achados.extend(overlay::varrer(pid));
        } else {
            *memoria = Memoria::default();
        }
    }
    #[cfg(not(windows))]
    let _ = (pid_jogo, memoria);

    achados.sort_by(|a, b| a.texto.cmp(&b.texto));
    achados.dedup_by(|a, b| a.texto == b.texto);
    achados.truncate(15);
    achados
}

#[cfg(windows)]
mod janelas {
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowTextW, IsWindowVisible};

    unsafe extern "system" fn coletar(hwnd: HWND, lparam: LPARAM) -> BOOL {
        if IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        let mut buf = [0u16; 256];
        let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if n > 0 {
            let lista = &mut *(lparam as *mut Vec<String>);
            lista.push(String::from_utf16_lossy(&buf[..n as usize]));
        }
        1
    }

    pub fn titulos() -> Vec<String> {
        let mut lista: Vec<String> = Vec::new();
        unsafe {
            EnumWindows(Some(coletar), &mut lista as *mut Vec<String> as LPARAM);
        }
        lista
    }
}

#[cfg(windows)]
mod drivers {
    use windows_sys::Win32::System::ProcessStatus::{EnumDeviceDrivers, GetDeviceDriverBaseNameW};

    pub fn nomes() -> Vec<String> {
        let mut bases = vec![std::ptr::null_mut::<core::ffi::c_void>(); 1024];
        let mut usados: u32 = 0;
        let ok = unsafe { EnumDeviceDrivers(bases.as_mut_ptr(), (bases.len() * std::mem::size_of::<usize>()) as u32, &mut usados) };
        if ok == 0 {
            return Vec::new();
        }
        let qtd = (usados as usize / std::mem::size_of::<usize>()).min(bases.len());
        let mut nomes = Vec::new();
        for base in &bases[..qtd] {
            let mut buf = [0u16; 260];
            let n = unsafe { GetDeviceDriverBaseNameW(*base, buf.as_mut_ptr(), buf.len() as u32) };
            if n > 0 {
                nomes.push(String::from_utf16_lossy(&buf[..n as usize]));
            }
        }
        nomes
    }
}

#[cfg(windows)]
mod jogo {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::Debug::CheckRemoteDebuggerPresent;
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Module32FirstW, Module32NextW, MODULEENTRY32W, TH32CS_SNAPMODULE, TH32CS_SNAPMODULE32,
    };
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_INFORMATION};

    pub fn tem_debugger(pid: u32) -> bool {
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_INFORMATION, 0, pid);
            if h.is_null() {
                return false;
            }
            let mut presente = 0;
            let ok = CheckRemoteDebuggerPresent(h, &mut presente);
            CloseHandle(h);
            ok != 0 && presente != 0
        }
    }

    pub fn modulos(pid: u32) -> Vec<String> {
        let mut lista = Vec::new();
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, pid);
            if snap == INVALID_HANDLE_VALUE || snap.is_null() {
                return lista;
            }
            let mut me: MODULEENTRY32W = std::mem::zeroed();
            me.dwSize = std::mem::size_of::<MODULEENTRY32W>() as u32;
            if Module32FirstW(snap, &mut me) != 0 {
                loop {
                    let fim = me.szExePath.iter().position(|&c| c == 0).unwrap_or(me.szExePath.len());
                    lista.push(String::from_utf16_lossy(&me.szExePath[..fim]));
                    if Module32NextW(snap, &mut me) == 0 {
                        break;
                    }
                }
            }
            CloseHandle(snap);
        }
        lista
    }
}

// Print da tela inteira (monitor principal) em JPEG, reduzido pra no maximo 1600 px de largura.
#[cfg(windows)]
fn print_jpeg_com_tamanho() -> Option<(Vec<u8>, u32, u32)> {
    use windows_sys::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC, SelectObject,
        BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CAPTUREBLT, DIB_RGB_COLORS, SRCCOPY,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};

    unsafe {
        let largura = GetSystemMetrics(SM_CXSCREEN);
        let altura = GetSystemMetrics(SM_CYSCREEN);
        if largura <= 0 || altura <= 0 {
            return None;
        }
        let tela = GetDC(std::ptr::null_mut());
        if tela.is_null() {
            return None;
        }
        let memoria = CreateCompatibleDC(tela);
        let bitmap = CreateCompatibleBitmap(tela, largura, altura);
        let antigo = SelectObject(memoria, bitmap);
        let copiou = BitBlt(memoria, 0, 0, largura, altura, tela, 0, 0, SRCCOPY | CAPTUREBLT) != 0;

        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: largura,
            biHeight: -altura, // negativo = de cima pra baixo
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        };
        let mut bgra = vec![0u8; (largura * altura * 4) as usize];
        let linhas = if copiou {
            GetDIBits(memoria, bitmap, 0, altura as u32, bgra.as_mut_ptr() as *mut _, &mut info, DIB_RGB_COLORS)
        } else {
            0
        };

        SelectObject(memoria, antigo);
        DeleteObject(bitmap);
        DeleteDC(memoria);
        ReleaseDC(std::ptr::null_mut(), tela);
        if linhas <= 0 {
            return None;
        }

        let mut rgb = Vec::with_capacity((largura * altura * 3) as usize);
        for px in bgra.chunks_exact(4) {
            rgb.extend_from_slice(&[px[2], px[1], px[0]]);
        }
        let mut imagem = image::RgbImage::from_raw(largura as u32, altura as u32, rgb)?;
        if imagem.width() > 1600 {
            let nova_altura = (imagem.height() as u64 * 1600 / imagem.width() as u64) as u32;
            imagem = image::imageops::resize(&imagem, 1600, nova_altura.max(1), image::imageops::FilterType::Triangle);
        }
        let mut saida = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut saida, 72).encode_image(&imagem).ok()?;
        Some((saida, largura as u32, altura as u32))
    }
}

#[cfg(not(windows))]
fn print_jpeg_com_tamanho() -> Option<(Vec<u8>, u32, u32)> {
    None
}

// ---------------------------------------------------------------- assinatura digital (Authenticode)
// WinVerifyTrust confere se o arquivo tem assinatura valida de um fabricante confiado pelo Windows.
// O resultado fica guardado por caminho+data, pra nao repetir a conferencia (que le o arquivo todo).
#[cfg(windows)]
pub mod assinatura {
    use std::collections::HashMap;
    use std::sync::Mutex;
    use windows_sys::Win32::Security::WinTrust::{
        WinVerifyTrust, WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_FILE_INFO, WTD_CACHE_ONLY_URL_RETRIEVAL, WTD_CHOICE_FILE,
        WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE,
    };

    static CACHE: Mutex<Option<HashMap<String, bool>>> = Mutex::new(None);

    pub fn valida(caminho: &str) -> bool {
        let data = std::fs::metadata(caminho).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
        let chave = format!("{caminho}|{data}");
        if let Some(v) = CACHE.lock().unwrap().as_ref().and_then(|c| c.get(&chave).copied()) {
            return v;
        }
        let largo: Vec<u16> = caminho.encode_utf16().chain(std::iter::once(0)).collect();
        let ok = unsafe {
            let mut arquivo: WINTRUST_FILE_INFO = std::mem::zeroed();
            arquivo.cbStruct = std::mem::size_of::<WINTRUST_FILE_INFO>() as u32;
            arquivo.pcwszFilePath = largo.as_ptr();
            let mut dados: WINTRUST_DATA = std::mem::zeroed();
            dados.cbStruct = std::mem::size_of::<WINTRUST_DATA>() as u32;
            dados.dwUIChoice = WTD_UI_NONE;
            dados.fdwRevocationChecks = WTD_REVOKE_NONE;
            dados.dwUnionChoice = WTD_CHOICE_FILE;
            dados.Anonymous.pFile = &mut arquivo;
            dados.dwStateAction = WTD_STATEACTION_VERIFY;
            dados.dwProvFlags = WTD_CACHE_ONLY_URL_RETRIEVAL;
            let mut acao = WINTRUST_ACTION_GENERIC_VERIFY_V2;
            let r = WinVerifyTrust(std::ptr::null_mut(), &mut acao, &mut dados as *mut _ as *mut core::ffi::c_void);
            dados.dwStateAction = WTD_STATEACTION_CLOSE;
            WinVerifyTrust(std::ptr::null_mut(), &mut acao, &mut dados as *mut _ as *mut core::ffi::c_void);
            r == 0
        };
        let mut c = CACHE.lock().unwrap();
        let mapa = c.get_or_insert_with(HashMap::new);
        if mapa.len() > 2000 {
            mapa.clear();
        }
        mapa.insert(chave, ok);
        ok
    }
}

// ---------------------------------------------------------------- memoria do jogo
// Le (so le, nunca escreve) o mapa de memoria do gta_sa.exe. Duas coisas:
//   - regiao executavel PRIVADA (nao vem de arquivo) que comeca com cabecalho de programa (MZ...PE):
//     e uma DLL carregada "na mao", o jeito classico de esconder trapaca do Windows. Forte.
//   - regioes executaveis privadas NOVAS e grandes que surgem depois que o jogo abriu: suspeita fraca,
//     porque o proprio jogo e alguns overlays tambem criam memoria assim (uma vez por sessao).
// Limite: um cheat que apaga o proprio cabecalho na memoria nao aparece no primeiro teste.
#[cfg(windows)]
mod memoria {
    use super::{achado, Achado, Memoria};
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    use windows_sys::Win32::System::Memory::{
        VirtualQueryEx, MEMORY_BASIC_INFORMATION, MEM_COMMIT, MEM_PRIVATE, PAGE_EXECUTE, PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE,
        PAGE_EXECUTE_WRITECOPY,
    };
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_VM_READ};

    const EXECUTAVEL: u32 = PAGE_EXECUTE | PAGE_EXECUTE_READ | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY;

    fn ler(h: *mut core::ffi::c_void, endereco: usize, buf: &mut [u8]) -> bool {
        let mut lidos = 0usize;
        unsafe { ReadProcessMemory(h, endereco as *const _, buf.as_mut_ptr() as *mut _, buf.len(), &mut lidos) != 0 && lidos == buf.len() }
    }

    pub fn varrer(pid: u32, estado: &mut Memoria) -> Vec<Achado> {
        let mut achados = Vec::new();
        let primeira = estado.pid != pid;
        if primeira {
            *estado = Memoria { pid, ..Default::default() };
        }
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, 0, pid);
            if h.is_null() {
                return achados;
            }
            let mut endereco = 0usize;
            let mut novas = (0usize, 0usize);
            let mut voltas = 0;
            loop {
                voltas += 1;
                if voltas > 200_000 {
                    break;
                }
                let mut mbi: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
                if VirtualQueryEx(h, endereco as *const _, &mut mbi, std::mem::size_of::<MEMORY_BASIC_INFORMATION>()) == 0 {
                    break;
                }
                let base = mbi.BaseAddress as usize;
                let tam = mbi.RegionSize;
                if mbi.State == MEM_COMMIT && mbi.Type == MEM_PRIVATE && (mbi.Protect & EXECUTAVEL) != 0 && tam >= 4096 {
                    let mut cab = [0u8; 2];
                    let mut eh_pe = false;
                    if ler(h, base, &mut cab) && &cab == b"MZ" {
                        let mut lfanew = [0u8; 4];
                        if ler(h, base + 0x3c, &mut lfanew) {
                            let off = u32::from_le_bytes(lfanew) as usize;
                            let mut assinatura = [0u8; 4];
                            eh_pe = off > 0 && off < 4096 && ler(h, base + off, &mut assinatura) && &assinatura == b"PE\0\0";
                        }
                    }
                    if eh_pe {
                        achados.push(achado(true, "memoria", "HIGH", 85, "memoria", format!("Programa escondido na memória do jogo (DLL injetada manualmente) em 0x{base:08x}, {} KB", tam / 1024)));
                    } else if primeira {
                        estado.base.insert(base);
                    } else if !estado.base.contains(&base) && tam >= 64 * 1024 {
                        novas.0 += 1;
                        novas.1 += tam;
                        estado.base.insert(base);
                    }
                }
                let proximo = base.saturating_add(tam);
                if proximo <= endereco {
                    break;
                }
                endereco = proximo;
            }
            CloseHandle(h);
            // Memoria executavel nova sozinha nao vira aviso: o proprio jogo e overlays criam (falso positivo)
            let _ = (novas, &mut estado.avisou_nova);
        }
        achados
    }
}

// ---------------------------------------------------------------- janelas por cima do jogo
// ESP e aimbot externos desenham numa janela transparente, sempre no topo, cobrindo o jogo.
// Procura janelas de OUTRO programa, visiveis, "sempre no topo" e transparentes que cobrem boa parte
// da janela do jogo. Overlays conhecidos (Discord, NVIDIA, Steam, OBS, Xbox Game Bar, MSI Afterburner)
// e programas com assinatura digital valida ficam de fora. Analise visual por regras: a propria janela
// suspeita e fotografada e o launcher mede quanto dela tem desenho (caixas e linhas sobre fundo vazio).
// Nada disso fecha o jogo: vira suspeita com print para a equipe decidir.
#[cfg(windows)]
mod overlay {
    use super::{achado, assinatura, Achado};
    use windows_sys::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC, SelectObject, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
    };
    use windows_sys::Win32::Storage::Xps::PrintWindow;
    use windows_sys::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowLongW, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible, GWL_EXSTYLE, PW_RENDERFULLCONTENT,
        WS_EX_LAYERED, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
    };

    const CONHECIDOS: &[&str] = &[
        "discord.exe", "nvidia overlay.exe", "nvcontainer.exe", "nvsphelper64.exe", "gameoverlayui.exe", "steamwebhelper.exe", "steam.exe",
        "obs64.exe", "obs32.exe", "gamebar.exe", "gamebarftserver.exe", "gamebarpresencewriter.exe", "rtss.exe", "msiafterburner.exe",
        "river launcher.exe", "river battle.exe", "explorer.exe", "textinputhost.exe", "shellexperiencehost.exe", "searchhost.exe",
        "startmenuexperiencehost.exe", "applicationframehost.exe", "medal.exe", "overwolf.exe", "radeonsoftware.exe", "amdrsserv.exe",
        "ctfmon.exe", "lockapp.exe", "dwm.exe", "msedgewebview2.exe", "xboxpcappft.exe",
    ];

    struct Janela {
        hwnd: HWND,
        pid: u32,
        estilo: u32,
        rect: RECT,
    }

    unsafe extern "system" fn coletar(hwnd: HWND, lparam: LPARAM) -> BOOL {
        if IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        let mut rect: RECT = std::mem::zeroed();
        if GetWindowRect(hwnd, &mut rect) == 0 || rect.right <= rect.left || rect.bottom <= rect.top {
            return 1;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        let lista = &mut *(lparam as *mut Vec<Janela>);
        lista.push(Janela { hwnd, pid, estilo: GetWindowLongW(hwnd, GWL_EXSTYLE) as u32, rect });
        1
    }

    fn caminho_do_processo(pid: u32) -> String {
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                return String::new();
            }
            let mut buf = [0u16; 1024];
            let mut n = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut n) != 0;
            CloseHandle(h);
            if ok { String::from_utf16_lossy(&buf[..n as usize]) } else { String::new() }
        }
    }

    fn area(r: &RECT) -> i64 {
        ((r.right - r.left).max(0) as i64) * ((r.bottom - r.top).max(0) as i64)
    }

    // Fotografa a propria janela suspeita e devolve a fracao de pixels "desenhados" (diferentes da cor
    // de fundo dominante). None quando o Windows nao entrega a imagem.
    fn fracao_desenhada(hwnd: HWND, rect: &RECT) -> Option<f64> {
        let (l, a) = ((rect.right - rect.left).min(3840), (rect.bottom - rect.top).min(2160));
        if l <= 0 || a <= 0 {
            return None;
        }
        unsafe {
            let tela = GetDC(std::ptr::null_mut());
            let memoria = CreateCompatibleDC(tela);
            let bitmap = CreateCompatibleBitmap(tela, l, a);
            let antigo = SelectObject(memoria, bitmap);
            let ok = PrintWindow(hwnd, memoria, PW_RENDERFULLCONTENT) != 0;
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = l;
            info.bmiHeader.biHeight = -a;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            info.bmiHeader.biCompression = BI_RGB;
            let mut px = vec![0u8; (l * a * 4) as usize];
            let linhas = if ok { GetDIBits(memoria, bitmap, 0, a as u32, px.as_mut_ptr() as *mut _, &mut info, DIB_RGB_COLORS) } else { 0 };
            SelectObject(memoria, antigo);
            DeleteObject(bitmap);
            DeleteDC(memoria);
            ReleaseDC(std::ptr::null_mut(), tela);
            if linhas <= 0 {
                return None;
            }
            // cor de fundo = a mais comum numa amostra; desenho = pixels bem diferentes dela
            let mut contagem = std::collections::HashMap::<u32, u32>::new();
            for p in px.chunks_exact(4).step_by(97) {
                *contagem.entry(u32::from_le_bytes([p[0] & 0xf0, p[1] & 0xf0, p[2] & 0xf0, 0])).or_default() += 1;
            }
            let fundo = contagem.into_iter().max_by_key(|(_, n)| *n)?.0.to_le_bytes();
            let (mut desenhados, mut total) = (0u64, 0u64);
            for p in px.chunks_exact(4).step_by(7) {
                total += 1;
                let d = (p[0] as i32 - fundo[0] as i32).abs() + (p[1] as i32 - fundo[1] as i32).abs() + (p[2] as i32 - fundo[2] as i32).abs();
                if d > 90 {
                    desenhados += 1;
                }
            }
            Some(desenhados as f64 / total.max(1) as f64)
        }
    }

    pub fn varrer(pid_jogo: u32) -> Vec<Achado> {
        let mut janelas: Vec<Janela> = Vec::new();
        unsafe {
            EnumWindows(Some(coletar), &mut janelas as *mut Vec<Janela> as LPARAM);
        }
        let Some(jogo) = janelas.iter().filter(|j| j.pid == pid_jogo).max_by_key(|j| area(&j.rect)) else { return Vec::new() };
        let area_jogo = area(&jogo.rect).max(1);
        let rect_jogo = jogo.rect;
        let mut achados = Vec::new();
        for j in janelas.iter().filter(|j| j.pid != pid_jogo && j.pid != std::process::id()) {
            let transparente = j.estilo & (WS_EX_LAYERED | WS_EX_TRANSPARENT) != 0;
            if j.estilo & WS_EX_TOPMOST == 0 || !transparente {
                continue;
            }
            let inter = RECT {
                left: j.rect.left.max(rect_jogo.left),
                top: j.rect.top.max(rect_jogo.top),
                right: j.rect.right.min(rect_jogo.right),
                bottom: j.rect.bottom.min(rect_jogo.bottom),
            };
            let cobre = area(&inter) as f64 / area_jogo as f64;
            if cobre < 0.3 {
                continue;
            }
            let caminho = caminho_do_processo(j.pid);
            let nome = caminho.rsplit('\\').next().unwrap_or("").to_lowercase();
            if nome.is_empty() || CONHECIDOS.contains(&nome.as_str()) || assinatura::valida(&caminho) {
                continue;
            }
            let clique_atravessa = j.estilo & WS_EX_TRANSPARENT != 0;
            let desenho = fracao_desenhada(j.hwnd, &j.rect);
            // So vira suspeita com desenho visivel na janela (caixas e linhas): sem isso era falso positivo
            let (sev, conf, visual) = match desenho {
                Some(f) if f > 0.0005 && f < 0.35 => ("HIGH", if clique_atravessa { 85 } else { 75 }, format!("tem desenho em {:.1}% da janela", f * 100.0)),
                _ => continue,
            };
            achados.push(achado(
                false,
                "overlay",
                sev,
                conf,
                "overlay",
                format!("Janela transparente por cima do jogo: {} ({}% da tela do jogo{}; {}) {}", nome, (cobre * 100.0).round(), if clique_atravessa { ", o clique atravessa" } else { "" }, visual, caminho),
            ));
        }
        achados
    }
}

// Captura de evidencia: tela inteira (o que o jogador ve, com overlays), em JPEG, com o hash SHA-256
// calculado na hora. O site confere o hash antes de guardar o print como evidencia.
#[derive(Serialize)]
pub struct Print {
    pub jpg: String,
    pub sha256: String,
    pub origem: &'static str,
    pub largura: u32,
    pub altura: u32,
}

pub fn print_evidencia() -> Option<Print> {
    use base64::Engine;
    let (jpg, largura, altura) = print_jpeg_com_tamanho()?;
    let sha256 = Sha256::digest(&jpg).iter().map(|b| format!("{b:02x}")).collect();
    Some(Print { jpg: base64::engine::general_purpose::STANDARD.encode(&jpg), sha256, origem: "tela", largura, altura })
}
