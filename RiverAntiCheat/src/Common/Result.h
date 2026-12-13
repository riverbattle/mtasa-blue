// River AntiCheat - Common/Result.h
// Resultado de operacao: ou um valor, ou um erro com mensagem. Evita excecao no caminho normal.
#pragma once

#include <string>
#include <utility>
#include <optional>

namespace river {

// Codigos de erro gerais do nucleo. Modulos podem documentar os seus proprios.
enum class ErrorCode {
    None = 0,
    ConfigInvalid,
    ConfigNotFound,
    ModuleFailedToStart,
    AlreadyRunning,
    NotRunning,
    IoError,
    Unknown
};

inline const char* ToString(ErrorCode c) {
    switch (c) {
        case ErrorCode::None: return "None";
        case ErrorCode::ConfigInvalid: return "ConfigInvalid";
        case ErrorCode::ConfigNotFound: return "ConfigNotFound";
        case ErrorCode::ModuleFailedToStart: return "ModuleFailedToStart";
        case ErrorCode::AlreadyRunning: return "AlreadyRunning";
        case ErrorCode::NotRunning: return "NotRunning";
        case ErrorCode::IoError: return "IoError";
        case ErrorCode::Unknown: return "Unknown";
    }
    return "Unknown";
}

// Status: ok, ou erro com codigo e mensagem.
class Status {
public:
    Status() = default;
    static Status Ok() { return Status{}; }
    static Status Fail(ErrorCode code, std::string message) {
        Status s;
        s.m_code = code;
        s.m_message = std::move(message);
        return s;
    }

    bool ok() const { return m_code == ErrorCode::None; }
    explicit operator bool() const { return ok(); }
    ErrorCode code() const { return m_code; }
    const std::string& message() const { return m_message; }

private:
    ErrorCode m_code = ErrorCode::None;
    std::string m_message;
};

}  // namespace river
