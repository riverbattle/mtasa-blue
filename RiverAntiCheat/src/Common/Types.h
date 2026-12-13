// River AntiCheat - Common/Types.h
// Tipos basicos compartilhados por todo o projeto. Sem dependencia de nenhum modulo.
#pragma once

#include <cstdint>
#include <string>
#include <chrono>

namespace river {

// Severidade de um evento/deteccao.
enum class Severity { Info, Low, Medium, High, Critical };

// Estado de uma deteccao (a decisao de verdade e do backend; aqui so classificamos).
enum class State { Clean, Suspected, UnderReview, Blocked };

// Nivel de log.
enum class LogLevel { Trace, Debug, Info, Warning, Error, Critical };

// Categoria de log, como o projeto pede.
enum class LogCategory { Core, Process, Dll, Memory, File, Screenshot, Visual, Overlay, Security, Network, Session, Performance, Error };

inline const char* ToString(Severity s) {
    switch (s) {
        case Severity::Info: return "INFO";
        case Severity::Low: return "LOW";
        case Severity::Medium: return "MEDIUM";
        case Severity::High: return "HIGH";
        case Severity::Critical: return "CRITICAL";
    }
    return "INFO";
}

inline const char* ToString(LogLevel l) {
    switch (l) {
        case LogLevel::Trace: return "TRACE";
        case LogLevel::Debug: return "DEBUG";
        case LogLevel::Info: return "INFO";
        case LogLevel::Warning: return "WARNING";
        case LogLevel::Error: return "ERROR";
        case LogLevel::Critical: return "CRITICAL";
    }
    return "INFO";
}

inline const char* ToString(LogCategory c) {
    switch (c) {
        case LogCategory::Core: return "CORE";
        case LogCategory::Process: return "PROCESS";
        case LogCategory::Dll: return "DLL";
        case LogCategory::Memory: return "MEMORY";
        case LogCategory::File: return "FILE";
        case LogCategory::Screenshot: return "SCREENSHOT";
        case LogCategory::Visual: return "VISUAL";
        case LogCategory::Overlay: return "OVERLAY";
        case LogCategory::Security: return "SECURITY";
        case LogCategory::Network: return "NETWORK";
        case LogCategory::Session: return "SESSION";
        case LogCategory::Performance: return "PERFORMANCE";
        case LogCategory::Error: return "ERROR";
    }
    return "CORE";
}

// Momento atual em milissegundos desde a epoca, util para timestamp de eventos.
inline std::int64_t NowMs() {
    using namespace std::chrono;
    return duration_cast<milliseconds>(system_clock::now().time_since_epoch()).count();
}

}  // namespace river
