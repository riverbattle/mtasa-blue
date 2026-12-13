// River AntiCheat - Core/Event.h
// Formato unico de evento que corre entre os modulos. Quem acha publica; quem decide escuta.
#pragma once

#include "Common/Types.h"
#include <string>
#include <cstdint>

namespace river {

struct Event {
    std::string id;         // id unico do evento
    std::string source;     // modulo de origem (ex.: "DllMonitor")
    LogCategory category = LogCategory::Core;
    Severity severity = Severity::Info;
    std::int64_t timestampMs = 0;
    std::string sessionId;  // sessao atual
    std::string description;
    std::string evidence;   // dados de apoio (hash, caminho, etc.)
    double confidence = 0.0;  // 0..1, quanto este sinal pesa

    static Event Make(const std::string& source, LogCategory cat, Severity sev, const std::string& desc) {
        Event e;
        e.source = source;
        e.category = cat;
        e.severity = sev;
        e.description = desc;
        e.timestampMs = NowMs();
        return e;
    }
};

}  // namespace river
