// River AntiCheat - Detection/ProcessMonitor.cpp
#include "Detection/ProcessMonitor.h"
#include "Logging/Logger.h"
#include <algorithm>
#include <cctype>

#ifdef _WIN32
#include <windows.h>
#include <tlhelp32.h>
#endif

namespace river {

namespace {

// Deixa um texto em minusculas pra comparar sem ligar pra maiuscula/minuscula.
[[maybe_unused]] std::string Minusculo(std::string s) {
    std::transform(s.begin(), s.end(), s.begin(), [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
    return s;
}

// Pedacos de nome de processo que denunciam ferramenta de trapaca. Comparamos por "contem",
// entao "cheatengine-x86_64.exe" bate com "cheatengine". A lista cresce nas proximas fases.
const char* const kProcessosSuspeitos[] = {
    "cheatengine", "cheat engine", "ceserver", "artmoney", "squalr",
    "x64dbg", "x32dbg", "ollydbg", "ida64.exe", "ida.exe", "ghidra",
    "processhacker", "process hacker", "scylla", "reclass",
    "extremeinjector", "xenos", "winject", "injector", "gh injector",
    "mta_cheat", "mtacheat", "d3d menu", "kiddions", "mod menu",
    "simpleassembly", "memoryeditor", "wemod",
};

// Pedacos de titulo de janela que denunciam o mesmo. Util quando o cheat renomeia o .exe
// mas deixa a janela com o nome original.
const char* const kJanelasSuspeitas[] = {
    "cheat engine", "x64dbg", "x32dbg", "ollydbg", "process hacker",
    "artmoney", "reclass", "extreme injector", "mod menu", "trainer",
};

}  // namespace

Status ProcessMonitor::Start(const ModuleContext& ctx) {
    m_dispatcher = ctx.dispatcher;
    m_sessionId = ctx.sessionId;
    m_ultimaVarreduraMs = 0;  // forca uma varredura logo no primeiro Tick
    Logger::Instance().Info(LogCategory::Process, "ProcessMonitor ligado");
    return Status::Ok();
}

void ProcessMonitor::Acusar(const std::string& oque, const std::string& onde, const std::string& evidencia) {
    // Nao repete o mesmo achado: so avisa uma vez por sessao.
    std::string chave = onde + "|" + evidencia;
    if (m_jaAcusados.count(chave)) return;
    m_jaAcusados.insert(chave);

    Event e = Event::Make("ProcessMonitor", LogCategory::Process, Severity::High,
                          "Ferramenta suspeita detectada: " + oque);
    e.sessionId = m_sessionId;
    e.evidence = onde + ": " + evidencia;
    e.confidence = 0.9;
    Logger::Instance().Warn(LogCategory::Process, e.description + " (" + e.evidence + ")");
    if (m_dispatcher) m_dispatcher->Publish(e);
}

#ifdef _WIN32

// Coletor de titulos de janela: o EnumWindows chama isto pra cada janela de topo.
static BOOL CALLBACK ColetarJanela(HWND hwnd, LPARAM lparam) {
    if (!IsWindowVisible(hwnd)) return TRUE;
    char titulo[256] = {0};
    if (GetWindowTextA(hwnd, titulo, sizeof(titulo) - 1) <= 0) return TRUE;
    auto* lista = reinterpret_cast<std::vector<std::string>*>(lparam);
    lista->emplace_back(titulo);
    return TRUE;
}

void ProcessMonitor::Varrer() {
    // 1) Processos em execucao, pelo snapshot do Toolhelp.
    HANDLE snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
    if (snap != INVALID_HANDLE_VALUE) {
        PROCESSENTRY32 pe;
        pe.dwSize = sizeof(pe);
        if (Process32First(snap, &pe)) {
            do {
                std::string nome = Minusculo(pe.szExeFile);
                for (const char* alvo : kProcessosSuspeitos) {
                    if (nome.find(alvo) != std::string::npos) {
                        Acusar(alvo, "processo", pe.szExeFile);
                        break;
                    }
                }
            } while (Process32Next(snap, &pe));
        }
        CloseHandle(snap);
    }

    // 2) Titulos de janelas visiveis.
    std::vector<std::string> janelas;
    EnumWindows(ColetarJanela, reinterpret_cast<LPARAM>(&janelas));
    for (const std::string& t : janelas) {
        std::string titulo = Minusculo(t);
        for (const char* alvo : kJanelasSuspeitas) {
            if (titulo.find(alvo) != std::string::npos) {
                Acusar(alvo, "janela", t);
                break;
            }
        }
    }
}

#else  // fora do Windows (so pra compilar; em producao roda no Windows do jogador)

void ProcessMonitor::Varrer() {}

#endif

void ProcessMonitor::Tick() {
    std::int64_t agora = NowMs();
    if (agora - m_ultimaVarreduraMs < m_intervaloMs) return;
    m_ultimaVarreduraMs = agora;
    Varrer();
}

void ProcessMonitor::Stop() {
    Logger::Instance().Info(LogCategory::Process, "ProcessMonitor desligado");
}

}  // namespace river
