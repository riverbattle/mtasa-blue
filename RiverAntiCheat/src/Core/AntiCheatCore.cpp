// River AntiCheat - Core/AntiCheatCore.cpp
#include "Core/AntiCheatCore.h"
#include "Core/ApplicationLifecycle.h"
#include "Logging/Logger.h"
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

    // O Core escuta todos os eventos para registrar. Nas proximas fases o BehaviorAnalysis tambem escuta e pontua.
    m_dispatcher.Subscribe([this](const Event& e) { OnEvent(e); });

    // Fase 2: nenhum modulo de deteccao ainda. Aqui, nas fases seguintes, cada modulo e registrado:
    //   m_modules.Register(std::make_unique<FileIntegrityModule>(...));  // Fase 3
    //   m_modules.Register(std::make_unique<DllMonitorModule>(...));     // Fase 4
    // ... e assim por diante.

    ModuleContext ctx;
    ctx.dispatcher = &m_dispatcher;
    ctx.sessionId = m_sessionId;
    m_modules.StartAll(ctx);

    Logger::Instance().Info(LogCategory::Core, "Modulos ativos: " + std::to_string(m_modules.AtivosCount()));
    m_iniciado = true;
    return Status::Ok();
}

void AntiCheatCore::OnEvent(const Event& e) {
    // Por ora, registra. O peso e a correlacao entram com o BehaviorAnalysis (Fase 11).
    Logger::Instance().Info(e.category,
        "[" + std::string(ToString(e.severity)) + "] " + e.source + ": " + e.description);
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
    m_modules.StopAll();
    Logger::Instance().Close();
    m_iniciado = false;
}

}  // namespace river
