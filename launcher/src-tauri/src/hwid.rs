// River Battle - identificacao do computador (HWID) para banimento por PC.
//
// Junta varios numeros do hardware e do Windows. Cada um vira um hash (nunca o numero de verdade sai do
// PC) e vai pro site, que guarda quais contas ja usaram aquele PC. Quando uma conta e banida, todo PC que
// ela usou fica banido junto. O site decide por pontuacao: trocar um numero so (o que um "spoofer" faz)
// nao basta pra parecer outro computador.

use serde::Serialize;
use sha2::{Digest, Sha256};

#[derive(Serialize, Clone)]
pub struct Componente {
    pub t: String, // tipo: tpm, smbios, placa, bios, disco, ram, monitor, cpu, guid, mac
    pub h: String, // sha256
}

// Valores genericos que varios PCs tem iguais: nao identificam ninguem e dariam falso banimento.
fn lixo(v: &str) -> bool {
    let s = v.trim().to_lowercase();
    if s.len() < 4 {
        return true;
    }
    const GENERICOS: &[&str] = &[
        "none", "null", "default string", "to be filled by o.e.m.", "to be filled by oem", "system serial number",
        "not applicable", "not specified", "n/a", "0123456789", "123456789", "1234567890", "oem", "base board serial number",
        "chassis serial number", "invalid", "unknown", "03000200-0400-0500-0006-000700080009", "serial", "system product name",
    ];
    if GENERICOS.contains(&s.as_str()) {
        return true;
    }
    let so_letras: String = s.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    so_letras.is_empty() || so_letras.chars().all(|c| c == '0') || so_letras.chars().all(|c| c == 'f')
}

fn componente(tipo: &str, valor: &str) -> Option<Componente> {
    if lixo(valor) {
        return None;
    }
    let normal: String = valor.trim().to_uppercase().chars().filter(|c| !c.is_whitespace()).collect();
    let h: String = Sha256::digest(format!("river-hwid|{tipo}|{normal}").as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
    Some(Componente { t: tipo.to_string(), h })
}

#[cfg(windows)]
pub fn coletar() -> Vec<Componente> {
    use std::os::windows::process::CommandExt;
    // Um PowerShell so, escondido. O launcher roda como administrador, entao le o TPM tambem.
    let script = r#"$ErrorActionPreference='SilentlyContinue'
$o=[ordered]@{}
$o.smbios=@((Get-CimInstance Win32_ComputerSystemProduct).UUID)
$o.placa=@(Get-CimInstance Win32_BaseBoard|%{ if($_.SerialNumber){ "$($_.Product)|$($_.SerialNumber)" } })
$o.bios=@((Get-CimInstance Win32_BIOS).SerialNumber)
$o.disco=@(Get-CimInstance Win32_DiskDrive|?{ $_.InterfaceType -ne 'USB' }|%{ $_.SerialNumber })
$o.ram=@(Get-CimInstance Win32_PhysicalMemory|%{ $_.SerialNumber })
$o.monitor=@(Get-CimInstance -Namespace root\wmi WmiMonitorID|%{ -join ($_.SerialNumberID|?{ $_ -ne 0 }|%{ [char]$_ }) })
$o.cpu=@((Get-CimInstance Win32_Processor).ProcessorId)
$o.tpm=@((Get-TpmEndorsementKeyInfo -HashAlgorithm Sha256).PublicKeyHash)
$o.mac=@(Get-CimInstance Win32_NetworkAdapter|?{ $_.PhysicalAdapter -and $_.MACAddress -and $_.PNPDeviceID -like 'PCI*' }|%{ $_.MACAddress })
$o|ConvertTo-Json -Compress"#;
    let saida = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-Command", script])
        .creation_flags(0x0800_0000)
        .output();
    let mut lista = Vec::new();
    if let Ok(s) = saida {
        if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&s.stdout) {
            if let Some(obj) = v.as_object() {
                for (tipo, valores) in obj {
                    let itens: Vec<&serde_json::Value> = match valores {
                        serde_json::Value::Array(a) => a.iter().collect(),
                        outro => vec![outro],
                    };
                    for item in itens {
                        if let Some(texto) = item.as_str() {
                            if let Some(c) = componente(tipo, texto) {
                                lista.push(c);
                            }
                        }
                    }
                }
            }
        }
    }
    // ID da instalacao do Windows (muda ao formatar, por isso vale pouco na pontuacao)
    use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY};
    if let Ok(chave) = winreg::RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags("SOFTWARE\\Microsoft\\Cryptography", KEY_READ | KEY_WOW64_64KEY) {
        if let Ok(guid) = chave.get_value::<String, _>("MachineGuid") {
            if let Some(c) = componente("guid", &guid) {
                lista.push(c);
            }
        }
    }
    lista.sort_by(|a, b| (a.t.as_str(), a.h.as_str()).cmp(&(b.t.as_str(), b.h.as_str())));
    lista.dedup_by(|a, b| a.t == b.t && a.h == b.h);
    lista.truncate(40);
    lista
}

#[cfg(not(windows))]
pub fn coletar() -> Vec<Componente> {
    Vec::new()
}
