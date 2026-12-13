// River AntiCheat - Reporting/Reporter.cpp
#include "Reporting/Reporter.h"
#include "Logging/Logger.h"
#include <sstream>

#ifdef _WIN32
#include <windows.h>
#include <winhttp.h>
#pragma comment(lib, "winhttp.lib")
#endif

namespace river {

namespace {

// Escapa uma string pra caber dentro de um JSON sem quebrar.
[[maybe_unused]] std::string JsonEscapar(const std::string& s) {
    std::string out;
    out.reserve(s.size() + 8);
    for (char c : s) {
        switch (c) {
            case '"': out += "\\\""; break;
            case '\\': out += "\\\\"; break;
            case '\n': out += "\\n"; break;
            case '\r': out += "\\r"; break;
            case '\t': out += "\\t"; break;
            default:
                if (static_cast<unsigned char>(c) < 0x20)
                    out += ' ';
                else
                    out += c;
        }
    }
    return out;
}

// Tira o esquema (https://) e qualquer barra do fim, deixando so o host pra passar ao WinHTTP.
std::string SoHost(const std::string& url) {
    std::string h = url;
    auto p = h.find("://");
    if (p != std::string::npos) h = h.substr(p + 3);
    auto barra = h.find('/');
    if (barra != std::string::npos) h = h.substr(0, barra);
    return h;
}

}  // namespace

void Reporter::Configurar(const std::string& siteUrl, const std::string& token, const std::string& sessionId) {
    m_siteHost = SoHost(siteUrl);
    m_token = token;
    m_sessionId = sessionId;
    m_ligado = !m_siteHost.empty() && !m_token.empty();

#ifdef _WIN32
    char nome[256] = {0};
    DWORD n = sizeof(nome);
    if (GetComputerNameA(nome, &n)) m_pcNome = nome;
    char usuario[256] = {0};
    DWORD u = sizeof(usuario);
    if (GetUserNameA(usuario, &u)) m_pcUsuario = usuario;
#endif
    if (m_pcNome.empty()) m_pcNome = "desconhecido";
    if (m_pcUsuario.empty()) m_pcUsuario = "desconhecido";

    if (!m_ligado)
        Logger::Instance().Warn(LogCategory::Network, "Reporter sem site/token: os achados so vao pro log local");
}

#ifdef _WIN32

void Reporter::Enviar(const std::string& tipo, const std::string& titulo, const std::string& detalhe, const std::string& severidade) {
    if (!m_ligado) return;

    std::ostringstream corpo;
    corpo << "{"
          << "\"token\":\"" << JsonEscapar(m_token) << "\","
          << "\"sessao\":\"" << JsonEscapar(m_sessionId) << "\","
          << "\"tipo\":\"" << JsonEscapar(tipo) << "\","
          << "\"titulo\":\"" << JsonEscapar(titulo) << "\","
          << "\"detalhe\":\"" << JsonEscapar(detalhe) << "\","
          << "\"severidade\":\"" << JsonEscapar(severidade) << "\","
          << "\"pc\":\"" << JsonEscapar(m_pcNome) << "\","
          << "\"usuario\":\"" << JsonEscapar(m_pcUsuario) << "\"}";
    std::string json = corpo.str();

    // Converte o host pra wide (WinHTTP usa UTF-16).
    std::wstring host(m_siteHost.begin(), m_siteHost.end());

    HINTERNET sessao = WinHttpOpen(L"RiverAC/1.0", WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                                   WINHTTP_NO_PROXY_NAME, WINHTTP_NO_PROXY_BYPASS, 0);
    if (!sessao) return;
    HINTERNET conexao = WinHttpConnect(sessao, host.c_str(), INTERNET_DEFAULT_HTTPS_PORT, 0);
    if (!conexao) { WinHttpCloseHandle(sessao); return; }
    HINTERNET req = WinHttpOpenRequest(conexao, L"POST", L"/api/launcher/ac", nullptr,
                                       WINHTTP_NO_REFERER, WINHTTP_DEFAULT_ACCEPT_TYPES, WINHTTP_FLAG_SECURE);
    if (req) {
        const wchar_t* cab = L"Content-Type: application/json\r\n";
        WinHttpSendRequest(req, cab, -1L, (LPVOID)json.data(), (DWORD)json.size(), (DWORD)json.size(), 0);
        WinHttpReceiveResponse(req, nullptr);
        WinHttpCloseHandle(req);
    }
    WinHttpCloseHandle(conexao);
    WinHttpCloseHandle(sessao);
}

#else

void Reporter::Enviar(const std::string&, const std::string&, const std::string&, const std::string&) {}

#endif

void Reporter::Iniciado() {
    Logger::Instance().Info(LogCategory::Network, "Reporter: anticheat iniciado em " + m_pcNome);
    Enviar("iniciado", "Anticheat iniciado", "Monitorando " + m_pcNome + " (" + m_pcUsuario + ")", "INFO");
}

void Reporter::Deteccao(const Event& e) {
    Enviar("deteccao", e.description, e.evidence, ToString(e.severity));
}

void Reporter::Encerrado() {
    Enviar("encerrado", "Anticheat encerrado", "Fechou de forma limpa em " + m_pcNome, "INFO");
}

}  // namespace river
