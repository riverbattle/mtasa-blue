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

#[derive(Serialize, Clone)]
pub struct Achado {
    pub forte: bool,
    pub texto: String,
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
            None => achados.push(Achado { forte: true, texto: format!("Arquivo do jogo apagado: {rel}") }),
            Some((tamanho, modificado)) => {
                if tamanho == ref_.tamanho && modificado == ref_.modificado {
                    continue;
                }
                if hash_arquivo(&caminho).as_deref() != Some(ref_.sha256.as_str()) {
                    achados.push(Achado { forte: true, texto: format!("Arquivo do jogo alterado: {rel}") });
                }
            }
        }
    }
    achados
}

// Varredura completa. `extras` = lista de programas proibidos que vem do site.
pub fn varrer(extras: &[String], pasta_cliente: &Path) -> Vec<Achado> {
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
            achados.push(Achado { forte: true, texto: format!("Programa de trapaça aberto: {}", p.name()) });
        }
    }

    #[cfg(windows)]
    {
        // 2) Janelas abertas
        for titulo in janelas::titulos() {
            let t = minusculo(&titulo);
            if JANELAS.iter().any(|b| t.contains(b)) {
                achados.push(Achado { forte: true, texto: format!("Janela de trapaça aberta: {titulo}") });
            }
        }
        // 3) Drivers carregados
        for driver in drivers::nomes() {
            let d = minusculo(&driver);
            if DRIVERS.iter().any(|b| d.contains(b)) {
                achados.push(Achado { forte: true, texto: format!("Driver de trapaça carregado: {driver}") });
            }
        }
        // 4) Dentro do jogo: debugger grudado e DLLs injetadas
        if let Some(pid) = pid_jogo {
            if jogo::tem_debugger(pid) {
                achados.push(Achado { forte: true, texto: "Debugger grudado no processo do jogo".into() });
            }
            let windir = minusculo(&std::env::var("WINDIR").unwrap_or_else(|_| "c:\\windows".into()));
            let cliente = minusculo(&pasta_cliente.to_string_lossy()).replace('/', "\\");
            for modulo in jogo::modulos(pid) {
                let m = minusculo(&modulo).replace('/', "\\");
                let nome = m.rsplit('\\').next().unwrap_or(&m).to_string();
                if DLL_SUSPEITA.iter().any(|b| nome.contains(b)) {
                    achados.push(Achado { forte: true, texto: format!("DLL de trapaça dentro do jogo: {modulo}") });
                } else if !(m.starts_with(&windir) || m.starts_with(&cliente) || m.ends_with("\\gta_sa.exe") || DLL_LEGITIMA.iter().any(|b| m.contains(b))) {
                    achados.push(Achado { forte: false, texto: format!("DLL desconhecida dentro do jogo: {modulo}") });
                }
            }
        }
    }
    #[cfg(not(windows))]
    let _ = pid_jogo;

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
pub fn print_jpeg() -> Option<Vec<u8>> {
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
        Some(saida)
    }
}

#[cfg(not(windows))]
pub fn print_jpeg() -> Option<Vec<u8>> {
    None
}
