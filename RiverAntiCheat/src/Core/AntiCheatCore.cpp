// River AntiCheat - Core/AntiCheatCore.cpp
#include "Core/AntiCheatCore.h"
#include "Core/ApplicationLifecycle.h"
#include "Detection/ProcessMonitor.h"
#include "Logging/Logger.h"
#include <memory>
#include <chrono>
#include <thread>
#include <random>
#include <sstream>
#include <iomanip>

namespace river {

std::string AntiCheatCore::NovaSessao() const {
    // id de sessao simples e unico o bastante para o laco local; o backend dara o id oficial na Fase 12.
    std::random_device rd;
    std::mt19937_64 gen(rd());
    std::uniform_int_distribution<std::uint64_t> dist;
    std::ostringstream os;
    os << std::hex << std::setw(16) << std::setfill('0') << dist(gen)
       << std::setw(16) << std::setfill('0') << dist(gen);
    return os.str();
}

Status AntiCheatCore::Init(const std::string& configPath) {
    Status c = m_config.Load(configPath);
    std::string logPath = m_config.GetString("log_file", "RiverAC.log");
    Logger::Instance().Open(logPath, LogLevel::Info);

    if (!c.ok()) {
        Logger::Instance().Warn(LogCategory::Core, std::string("config: ") + c.message() + " (usando padroes)");
    }

    m_tickMs = static_cast<int>(m_config.GetInt("tick_ms", 1000));
    m_heartbeatMs = static_cast<int>(m_config.GetInt("heartbeat_ms", 15000));
    m_sessionId = NovaSessao();

    Logger::Instance().Info(LogCategory::Core, "River AntiCheat iniciando, sessao " + m_sessionId);

    // Reporter: leva inicio, achados e encerramento pro site (que loga em Components V2 no Discord).
    // site_url e token vem do ac.json que o launcher grava ao abrir o anticheat.
    m_reporter.Configurar(m_config.GetString("site_url", ""), m_config.GetString("token", ""), m_sessionId);

    // O Core escuta todos os eventos: registra no log local e, se for achado serio, manda pro site.
    m_dispatcher.Subscribe([this](const Event& e) { OnEvent(e); });

    // Modulos de deteccao. Cada um e registrado aqui; o ModuleManager cuida do ciclo de vida.
    m_modules.Register(std::make_unique<ProcessMonitor>());

    ModuleContext ctx;
    ctx.dispatcher = &m_dispatcher;
    ctx.sessionId = m_sessionId;
    m_modules.StartAll(ctx);

    // Avisa o site que o anticheat subiu, com o nome do PC.
    m_reporter.Iniciado();

    Logger::Instance().Info(LogCategory::Core, "Modulos ativos: " + std::to_string(m_modules.AtivosCount()));
    m_iniciado = true;
    return Status::Ok();
}

void AntiCheatCore::OnEvent(const Event& e) {
    // Registra tudo no log local.
    Logger::Instance().Info(e.category,
        "[" + std::string(ToString(e.severity)) + "] " + e.source + ": " + e.description);
    // Achado serio (High/Critical) tambem vira log no Discord, via site.
    if (e.severity == Severity::High || e.severity == Severity::Critical)
        m_reporter.Deteccao(e);
}

void AntiCheatCore::Run() {
    if (!m_iniciado) return;
    using clock = std::chrono::steady_clock;
    auto ultimoHeartbeat = clock::now();

    while (ApplicationLifecycle::ShouldRun()) {
        m_modules.TickAll();

        auto agora = clock::now();
        if (std::chrono::duration_cast<std::chrono::milliseconds>(agora - ultimoHeartbeat).count() >= m_heartbeatMs) {
            ultimoHeartbeat = agora;
            // Batimento: enquanto este log sai, o anticheat esta vivo. Na Fase 12 isto vira um POST ao backend;
            // se o batimento parar, o backend entende que o anticheat caiu e derruba o jogador do servidor.
            Logger::Instance().Info(LogCategory::Network, "heartbeat sessao " + m_sessionId);
        }

        std::this_thread::sleep_for(std::chrono::milliseconds(m_tickMs));
    }
}

void AntiCheatCore::Shutdown() {
    if (!m_iniciado) return;
    Logger::Instance().Info(LogCategory::Core, "Encerrando, sessao " + m_sessionId);
    m_reporter.Encerrado();
    m_modules.StopAll();
    Logger::Instance().Close();
    m_iniciado = false;
}

}  // namespace river
